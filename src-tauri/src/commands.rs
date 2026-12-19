//! Tauri IPC Commands
//!
//! This module contains all Tauri commands that are exposed to the frontend.

use crate::process::{ServiceMap, ServiceState, ServiceType};
use crate::runtime::deps::DependencyCheckResult;
use crate::runtime::downloader::{DownloadProgress, RuntimeDownloader};
use crate::runtime::packages::{PackageSelection, PackagesConfig};
use crate::config::AppSettings;
use crate::AppState;
use crate::ProcessManager;
use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, State};

/// Open a folder in the system's file explorer using tauri-plugin-opener
///
/// Only allows opening known app directories (runtime, download, config, project root).
#[tauri::command]
pub async fn open_folder(path: String) -> Result<(), String> {
    use tauri_plugin_opener::reveal_item_in_dir;

    let path_obj = std::path::Path::new(&path);

    // Build allowlist of known directories
    let mut allowed_dirs = Vec::new();

    let downloader = crate::runtime::downloader::RuntimeDownloader::new()?;
    if let Ok(runtime_dir) = downloader.get_runtime_dir() {
        allowed_dirs.push(runtime_dir);
    }
    allowed_dirs.push(std::env::temp_dir().join("campp-download"));

    let settings = crate::config::AppSettings::load();
    allowed_dirs.push(std::path::PathBuf::from(&settings.project_root));
    // The CAMPP base folder (install folder on Windows): projects, logs, config.
    if let Ok(base) = crate::runtime::locator::base_dir() {
        allowed_dirs.push(base);
    }

    match crate::runtime::locator::home_override() {
        Some(home) => allowed_dirs.push(home),
        None => {
            if let Some(data_dir) = dirs::data_local_dir() {
                allowed_dirs.push(data_dir.join("campp"));
            }
        }
    }

    // Canonicalize the requested path and check it's under an allowed directory
    let canonical = path_obj.canonicalize()
        .map_err(|e| format!("Path does not exist: {}", e))?;

    let is_allowed = allowed_dirs.iter().any(|dir| {
        dir.canonicalize().map(|d| canonical.starts_with(d)).unwrap_or(false)
    });

    if !is_allowed {
        return Err(format!("Access denied: path is not within an allowed directory"));
    }

    reveal_item_in_dir(&canonical)
        .map_err(|e| format!("Failed to open folder: {}", e))?;

    Ok(())
}

/// Open the user manual in the system's default application using tauri-plugin-opener
///
/// This command locates the MANUAL.html resource file and reveals it in the
/// file manager using tauri-plugin-opener for cross-platform compatibility.
/// Users can then open it with their preferred browser or HTML viewer.
#[tauri::command]
pub async fn open_manual(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    use tauri_plugin_opener::reveal_item_in_dir;

    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| format!("Failed to get resource dir: {}", e))?;

    let manual_path = resource_dir.join("MANUAL.html");

    // Ensure the manual exists
    if !manual_path.exists() {
        return Err(format!("Manual not found at: {}", manual_path.display()));
    }

    // Use tauri-plugin-opener to reveal the file in the file manager
    // This is cross-platform and lets the user choose how to open it
    reveal_item_in_dir(&manual_path)
        .map_err(|e| format!("Failed to open manual: {}", e))?;

    Ok(())
}

// Global state for download progress
static DOWNLOAD_PROGRESS: Mutex<Option<DownloadProgress>> = Mutex::new(None);

/// Start a service
#[tauri::command]
pub async fn start_service(
    service: ServiceType,
    state: State<'_, AppState>,
) -> Result<ServiceMap, String> {
    let pm = state.process_manager.clone();

    tokio::task::spawn_blocking(move || {
        let mut manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        // Initialize if needed - propagate error if this fails
        manager.initialize()?;

        // Start the service
        let result = manager.start(service);

        // Update health and return statuses regardless of start result
        manager.update_health();
        let statuses = manager.get_all_statuses();

        result?;
        Ok(statuses)
    }).await.map_err(|e| format!("Task error: {}", e))?
}

/// Stop a service
#[tauri::command]
pub async fn stop_service(
    service: ServiceType,
    state: State<'_, AppState>,
) -> Result<ServiceMap, String> {
    let pm = state.process_manager.clone();

    tokio::task::spawn_blocking(move || {
        let mut manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        // Stop the service
        manager.stop(service)?;

        // Update health and return statuses
        manager.update_health();
        Ok(manager.get_all_statuses())
    }).await.map_err(|e| format!("Task error: {}", e))?
}

/// Restart a service
#[tauri::command]
pub async fn restart_service(
    service: ServiceType,
    state: State<'_, AppState>,
) -> Result<ServiceMap, String> {
    let pm = state.process_manager.clone();

    tokio::task::spawn_blocking(move || {
        let mut manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        // Initialize if needed
        manager.initialize()?;

        // Restart the service
        let result = manager.restart(service);

        manager.update_health();
        let statuses = manager.get_all_statuses();

        result?;
        Ok(statuses)
    }).await.map_err(|e| format!("Task error: {}", e))?
}

/// Get the status of all services
#[tauri::command]
pub async fn get_all_statuses(
    state: State<'_, AppState>,
) -> Result<ServiceMap, String> {
    let mut manager = state.process_manager.lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    manager.update_health();
    Ok(manager.get_all_statuses())
}

/// Get app settings
#[tauri::command]
pub async fn get_settings() -> Result<crate::config::AppSettings, String> {
    Ok(crate::config::AppSettings::load())
}

/// Save app settings
#[tauri::command]
pub async fn save_settings(mut settings: crate::config::AppSettings, state: State<'_, AppState>) -> Result<(), String> {
    let old_settings = crate::config::AppSettings::load();
    // Theme is owned by set_theme (sidebar switch); keep the stored value so a
    // Settings page loaded earlier can't revert it with a stale copy.
    settings.theme = old_settings.theme.clone();
    let mysql_changed = old_settings.mysql_root_password != settings.mysql_root_password;
    let postgres_changed = old_settings.postgres_root_password != settings.postgres_root_password;

    // Save the settings first
    settings.save()?;

    let pm = state.process_manager.clone();

    tokio::task::spawn_blocking(move || {
        let mut manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        // If PostgreSQL password changed, remove .password_set flag so it gets re-applied on start.
        // Not via manager.get_runtime_paths(): that stays None until a service has started,
        // which is the usual state when Settings is open (it requires all services stopped).
        if postgres_changed {
            clear_postgres_password_flag();
        }

        // Get the current running services before updating ports
        let running_services: Vec<ServiceType> = manager.get_all_statuses()
            .iter()
            .filter(|(_, s)| s.state == ServiceState::Running)
            .map(|(ty, _)| *ty)
            .collect();

        // Update ports in the process manager
        manager.update_ports(&settings);

        // If MySQL password changed and MySQL is running, apply inline before restart
        if mysql_changed && running_services.contains(&ServiceType::MySQL) {
            apply_mysql_password(&manager, &settings.mysql_root_password);
        }
        // If PostgreSQL password changed and PostgreSQL is running, apply inline
        if postgres_changed && running_services.contains(&ServiceType::PostgreSQL) {
            apply_postgres_password(&manager, &settings.postgres_root_password);
        }

        // Restart any running services with new configuration
        for service in running_services {
            let _ = manager.stop(service);
            let _ = manager.start(service);
        }

        Ok(())
    }).await.map_err(|e| format!("Task error: {}", e))?
}

/// Validate settings (check port conflicts, valid paths)
#[tauri::command]
pub async fn validate_settings(settings: crate::config::AppSettings) -> Result<Vec<String>, Vec<String>> {
    settings.validate()
}

/// Check if specific ports are available
#[tauri::command]
pub async fn check_ports(web_port: u16, php_port: u16, mysql_port: u16, postgres_port: u16) -> serde_json::Value {
    let all = [web_port, php_port, mysql_port, postgres_port];
    // `port`/`available` as before; `reason`, `range`, `suggested` added (spec 006
    // contracts/check-ports.md) so the UI can say "reserved by Windows" and offer a port.
    let entry = |port: u16| {
        use crate::config::ports::{port_status, suggest_port, PortStatus};
        let status = port_status(port);
        let (reason, range) = match status {
            PortStatus::Free => (None, None),
            PortStatus::InUse => (Some("in_use"), None),
            PortStatus::Reserved { range } => (Some("reserved"), range.map(|(a, b)| [a, b])),
        };
        let avoid: Vec<u16> = all.iter().copied().filter(|p| *p != port).collect();
        let suggested = if status == PortStatus::Free { None } else { suggest_port(port, &avoid) };
        serde_json::json!({
            "port": port,
            "available": status == PortStatus::Free,
            "reason": reason,
            "range": range,
            "suggested": suggested,
        })
    };

    serde_json::json!({
        "web": entry(web_port),
        "php": entry(php_port),
        "mysql": entry(mysql_port),
        "postgres": entry(postgres_port),
    })
}

/// Check if runtime binaries are already installed
#[tauri::command]
pub async fn check_runtime_installed() -> Result<bool, String> {
    let downloader = RuntimeDownloader::new()?;
    Ok(downloader.is_installed())
}

/// The Caddy version CAMPP installs (Caddy has no version picker, so the UI just shows this).
#[tauri::command]
pub async fn get_caddy_version() -> String {
    crate::runtime::downloader::BinaryComponent::Caddy.version()
}

/// Save only the theme. Unlike save_settings it never restarts services, so it's
/// allowed while they run.
#[tauri::command]
pub async fn set_theme(theme: String) -> Result<(), String> {
    if !matches!(theme.as_str(), "system" | "light" | "dark") {
        return Err(format!("Unknown theme: {}", theme));
    }
    let mut settings = AppSettings::load();
    settings.theme = theme;
    settings.save()
}

/// Backups copy live database files, so every service must be stopped first.
fn ensure_all_stopped(state: &State<'_, AppState>) -> Result<(), String> {
    let manager = state.process_manager.lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;
    if manager.get_all_statuses().values()
        .any(|s| !matches!(s.state, ServiceState::Stopped | ServiceState::Error)) {
        return Err("Stop all services first.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn list_backups() -> Result<Vec<crate::backup::BackupInfo>, String> {
    crate::backup::list_backups()
}

/// Back up projects + database data. Returns the backup file name.
#[tauri::command]
pub async fn create_backup(state: State<'_, AppState>) -> Result<String, String> {
    ensure_all_stopped(&state)?;
    // Services are stopped; also end any leftover runtime process (path-scoped) so no
    // database is still writing the files we copy.
    kill_runtime_processes();
    tokio::task::spawn_blocking(|| crate::backup::create_backup(None))
        .await.map_err(|e| format!("Task error: {}", e))?
}

/// Restore a backup. Returns the name of the automatic "pre-restore" backup.
#[tauri::command]
pub async fn restore_backup(state: State<'_, AppState>, name: String) -> Result<String, String> {
    ensure_all_stopped(&state)?;
    kill_runtime_processes();
    tokio::task::spawn_blocking(move || crate::backup::restore_backup(&name))
        .await.map_err(|e| format!("Task error: {}", e))?
}

/// Danger zone: delete all projects and database data. No backup is taken.
#[tauri::command]
pub async fn delete_all_data(state: State<'_, AppState>) -> Result<(), String> {
    ensure_all_stopped(&state)?;
    kill_runtime_processes();
    tokio::task::spawn_blocking(crate::backup::delete_all_data)
        .await.map_err(|e| format!("Task error: {}", e))?
}

/// Delete a backup file. Doesn't touch live data, so services may be running.
#[tauri::command]
pub async fn delete_backup(name: String) -> Result<(), String> {
    crate::backup::delete_backup(&name)
}

#[tauri::command]
pub async fn open_backups_folder() -> Result<(), String> {
    let dir = crate::backup::backups_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create backups folder: {}", e))?;
    // open_path opens the folder itself (Explorer / Finder / xdg-open). reveal_item_in_dir
    // needs a FileManager1 D-Bus service on Linux, which many desktops don't provide.
    tauri_plugin_opener::open_path(&dir, None::<&str>).map_err(|e| format!("Failed to open folder: {}", e))
}

/// Reset installation (for testing/debug - deletes runtime directory)
#[tauri::command]
pub async fn reset_installation(state: State<'_, AppState>) -> Result<String, String> {
    let pm = state.process_manager.clone();
    do_reset_installation(pm).await
}

/// Core reset logic, usable from both Tauri commands and menu handlers
pub async fn do_reset_installation(pm: Arc<Mutex<ProcessManager>>) -> Result<String, String> {
    // Stop all managed services
    let pm_clone = pm.clone();
    tokio::task::spawn_blocking(move || {
        let mut manager = pm_clone.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;
        let _ = manager.stop_all();
        Ok::<(), String>(())
    }).await.map_err(|e| format!("Task error: {}", e))??;

    // Kill any lingering processes that may still hold file locks
    kill_runtime_processes();

    let paths = crate::runtime::locator::get_app_data_paths()?;

    // Delete runtime binaries, config, data, and logs — but preserve projects
    // Both engine datadirs: on Windows MySQL and MariaDB each keep their own.
    let mysql_data = paths.base_dir.join("mysql").join("data");
    let mariadb_data = paths.base_dir.join("mariadb").join("data");
    for dir in [&paths.runtime_dir, &paths.config_dir, &paths.mysql_data_dir, &mysql_data, &mariadb_data, &paths.pgsql_data_dir, &paths.logs_dir] {
        if dir.exists() {
            remove_dir_all_with_retry(dir)?;
        }
    }

    // Also delete the settings file so the wizard starts fresh
    let settings_path = paths.config_dir.join("settings.json");
    if settings_path.exists() {
        let _ = fs::remove_file(&settings_path);
    }

    Ok("Installation reset. Run the app again to see first-run wizard.".to_string())
}

fn kill_runtime_processes() {
    // Path-scoped to our runtime dir so a user's system-wide
    // MySQL/PostgreSQL/Caddy is never killed (see process::killer).
    if let Ok(paths) = crate::runtime::locator::get_app_data_paths() {
        crate::process::killer::kill_existing_processes(&paths.runtime_dir);
    }

    // Give processes time to fully exit and release file locks
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

pub(crate) fn remove_dir_all_with_retry(path: &std::path::Path) -> Result<(), String> {
    let mut attempts = 0;
    let max_attempts = 5;

    loop {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) if attempts < max_attempts => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(500 * attempts as u64));
                // Re-kill processes in case they restarted or are slow to release locks
                kill_runtime_processes();
            }
            Err(e) => return Err(format!(
                "Failed to remove {} after {} attempts: {}. \
                 Please stop all services manually and try again.",
                path.display(), max_attempts, e
            )),
        }
    }
}

/// Get the runtime directory path
#[tauri::command]
pub async fn get_runtime_dir() -> Result<String, String> {
    let downloader = RuntimeDownloader::new()?;
    downloader
        .get_runtime_dir()
        .map(|p| p.to_string_lossy().to_string())
}

/// Get the installation directory (where the exe is located)
#[tauri::command]
pub async fn get_install_dir() -> Result<String, String> {
    if let Some(home) = crate::runtime::locator::home_override() {
        return Ok(home.to_string_lossy().to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let exe_path = std::env::current_exe()
            .map_err(|e| format!("Failed to get exe path: {}", e))?;
        let install_dir = exe_path.parent()
            .ok_or("Failed to get installation directory")?;
        Ok(install_dir.to_string_lossy().to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        // On non-Windows, return the project root as the install dir concept doesn't apply
        let settings = crate::config::AppSettings::load();
        Ok(settings.project_root)
    }
}

/// Get the logs directory path (service logs)
#[tauri::command]
pub async fn get_logs_dir() -> Result<String, String> {
    let paths = crate::runtime::locator::get_app_data_paths()?;
    Ok(paths.logs_dir.to_string_lossy().to_string())
}

/// Get the download directory path (where ZIP files are stored)
#[tauri::command]
pub async fn get_download_dir() -> Result<String, String> {
    let temp_dir = std::env::temp_dir().join("campp-download");
    Ok(temp_dir.to_string_lossy().to_string())
}

/// Download and install runtime binaries
#[tauri::command]
pub async fn download_runtime(app: tauri::AppHandle) -> Result<String, String> {
    // Ensure config is loaded from Tauri's resource directory
    if let Ok(resource_dir) = app.path().resource_dir() {
        crate::runtime::packages::load_config_from_resource_dir(&resource_dir);
    }
    let downloader = RuntimeDownloader::new()?;
    let app_clone = app.clone();

    // Emit progress updates via Tauri events
    downloader
        .download_all(Box::new(move |progress| {
            let _ = app_clone.emit("download-progress", &progress);

            // Store latest progress
            if let Ok(mut p) = DOWNLOAD_PROGRESS.lock() {
                *p = Some(progress);
            }
        }))
        .await?;

    Ok("Runtime binaries installed successfully".to_string())
}

/// Stop all running services (for cleanup on app exit)
#[tauri::command]
pub async fn cleanup_all_services(state: State<'_, AppState>) -> Result<String, String> {
    let pm = state.process_manager.clone();

    tokio::task::spawn_blocking(move || {
        let mut manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        manager.stop_all()?;
        Ok("All services stopped".to_string())
    }).await.map_err(|e| format!("Task error: {}", e))?
}

/// Get all available runtime packages
#[tauri::command]
pub async fn get_available_packages_cmd() -> Result<PackagesConfig, String> {
    Ok(crate::runtime::packages::get_available_packages())
}

/// Download and install runtime binaries with custom package selection
#[tauri::command]
pub async fn download_runtime_with_packages(
    package_selection: PackageSelection,
    app: tauri::AppHandle,
) -> Result<String, String> {
    // Ensure config is loaded from Tauri's resource directory
    if let Ok(resource_dir) = app.path().resource_dir() {
        crate::runtime::packages::load_config_from_resource_dir(&resource_dir);
    }
    let downloader = RuntimeDownloader::with_packages(package_selection)?;
    let app_clone = app.clone();

    // Emit progress updates via Tauri events
    downloader
        .download_all(Box::new(move |progress| {
            let _ = app_clone.emit("download-progress", &progress);

            // Store latest progress
            if let Ok(mut p) = DOWNLOAD_PROGRESS.lock() {
                *p = Some(progress);
            }
        }))
        .await?;

    Ok("Runtime binaries installed successfully".to_string())
}

/// Get the current package selection from settings
#[tauri::command]
pub async fn get_package_selection() -> Result<PackageSelection, String> {
    let settings = AppSettings::load();
    Ok(settings.package_selection)
}

/// Update package selection in settings (without downloading)
#[tauri::command]
pub async fn update_package_selection(
    package_selection: PackageSelection,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut settings = AppSettings::load();
    if engine_switch_needed(
        std::env::consts::OS,
        &settings.package_selection.db_engine,
        &package_selection.db_engine,
    ) {
        if crate::backup::is_busy() {
            return Err("Can't switch database engine while a backup or restore is running".to_string());
        }
        // Stop the old engine (only one may run) and forget its located
        // binary/datadir so the next start picks up the new engine.
        let pm = state.process_manager.clone();
        tokio::task::spawn_blocking(move || {
            let mut manager = pm.lock()
                .map_err(|e| format!("Failed to acquire lock: {}", e))?;
            let _ = manager.stop(ServiceType::MySQL);
            manager.reset_runtime_paths();
            Ok::<(), String>(())
        }).await.map_err(|e| format!("Task error: {}", e))??;
    }
    settings.package_selection = package_selection;
    settings.save()?;
    Ok(())
}

/// The engine choice only exists on Windows; elsewhere db_engine is ignored.
fn engine_switch_needed(os: &str, old: &str, new: &str) -> bool {
    os == "windows"
        && crate::runtime::packages::engine_for(os, old) != crate::runtime::packages::engine_for(os, new)
}

#[cfg(test)]
mod engine_switch_tests {
    use super::engine_switch_needed;

    #[test]
    fn switch_only_counts_on_windows_and_on_a_real_change() {
        assert!(engine_switch_needed("windows", "mysql", "mariadb"));
        assert!(!engine_switch_needed("windows", "mysql", "mysql"));
        assert!(!engine_switch_needed("windows", "mysql", "bogus")); // bogus = mysql
        assert!(!engine_switch_needed("linux", "mysql", "mariadb"));
        assert!(!engine_switch_needed("macos", "mysql", "mariadb"));
    }
}

/// Update database root passwords in settings and apply to running databases
#[tauri::command]
pub async fn update_db_passwords(
    state: State<'_, AppState>,
    mysql_password: String,
    postgres_password: String,
) -> Result<(), String> {
    let old_settings = AppSettings::load();

    let mysql_changed = old_settings.mysql_root_password != mysql_password;
    let postgres_changed = old_settings.postgres_root_password != postgres_password;

    // Save new passwords to settings file
    let mut settings = old_settings;
    settings.mysql_root_password = mysql_password.clone();
    settings.postgres_root_password = postgres_password.clone();
    settings.save()?;

    // Apply password changes to running databases
    let pm = state.process_manager.clone();
    tokio::task::spawn_blocking(move || {
        let manager = pm.lock()
            .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

        if mysql_changed {
            apply_mysql_password(&manager, &mysql_password);
        }
        if postgres_changed {
            apply_postgres_password(&manager, &postgres_password);
        }

        Ok::<(), String>(())
    }).await.map_err(|e| format!("Task error: {}", e))?
}

fn apply_mysql_password(manager: &crate::ProcessManager, password: &str) {
    let paths = match manager.get_runtime_paths() {
        Some(p) => p,
        None => return,
    };

    if manager.status(ServiceType::MySQL) != ServiceState::Running {
        return;
    }

    let password_sql = crate::process::manager::mysql_string_literal(password);

    // mysql client is in the same bin/ directory as mysqld
    let mysql_bin_dir = paths.mysql.parent().unwrap_or_else(|| std::path::Path::new(""));
    #[cfg(target_os = "windows")]
    let mysql_client = mysql_bin_dir.join("mysql.exe");
    #[cfg(not(target_os = "windows"))]
    let mysql_client = mysql_bin_dir.join("mysql");

    if !mysql_client.exists() {
        tracing::warn!("MySQL client not found at {:?}, password will apply on next restart", mysql_client);
        return;
    }

    let port_str = manager.get_service_port(ServiceType::MySQL)
        .unwrap_or(crate::config::settings::DEFAULT_PORTS.mysql)
        .to_string();

    let old_password = manager.get_settings().mysql_root_password.clone();

    let sql = format!(
        "ALTER USER 'root'@'127.0.0.1' IDENTIFIED BY {}; FLUSH PRIVILEGES;",
        password_sql
    );

    let mut cmd = crate::process::manager::configure_no_window(Command::new(&mysql_client));
    cmd.arg("-h").arg("127.0.0.1")
        .arg("-P").arg(&port_str)
        .arg("-u").arg("root");

    if !old_password.is_empty() {
        cmd.arg(format!("-p{}", old_password));
    }

    cmd.arg("-e").arg(&sql)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    match cmd.status() {
        Ok(s) if s.success() => tracing::info!("MySQL password updated successfully"),
        _ => tracing::warn!("Failed to update MySQL password inline, will apply on next restart"),
    }
}

/// Remove PostgreSQL's `.password_set` marker so the saved root password is
/// (re)applied on the next start.
fn clear_postgres_password_flag() {
    if let Ok(app_paths) = crate::runtime::locator::get_app_data_paths() {
        let _ = fs::remove_file(app_paths.pgsql_data_dir.join(".password_set"));
    }
}

fn apply_postgres_password(manager: &crate::ProcessManager, password: &str) {
    let paths = match manager.get_runtime_paths() {
        Some(p) => p,
        None => {
            clear_postgres_password_flag();
            return;
        }
    };

    if manager.status(ServiceType::PostgreSQL) != ServiceState::Running {
        // Service not running — remove flag so password gets set on next start
        clear_postgres_password_flag();
        tracing::info!("PostgreSQL not running, password will be applied on next start");
        return;
    }

    #[cfg(target_os = "windows")]
    let psql_bin = paths.pgsql_dir.join("bin").join("psql.exe");
    #[cfg(not(target_os = "windows"))]
    let psql_bin = paths.pgsql_dir.join("bin").join("psql");

    if !psql_bin.exists() {
        return;
    }

    let port_str = manager.get_service_port(ServiceType::PostgreSQL)
        .unwrap_or(crate::config::settings::DEFAULT_PORTS.postgres)
        .to_string();

    let escaped_pw = password.replace('\'', "''");
    let sql = format!("ALTER USER root PASSWORD '{}';", escaped_pw);

    let mut cmd = crate::process::manager::configure_no_window(Command::new(&psql_bin));
    cmd.arg("-h").arg("127.0.0.1")
        .arg("-p").arg(&port_str)
        .arg("-U").arg("root")
        .arg("-d").arg("postgres")
        .arg("-c").arg(&sql)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    let old_password = manager.get_settings().postgres_root_password.clone();
    if !old_password.is_empty() {
        cmd.env("PGPASSWORD", &old_password);
    }
    cmd.env("PGCONNECT_TIMEOUT", "5");

    #[cfg(unix)]
    {
        let lib_dir = paths.pgsql_dir.join("lib");
        let lib_path = lib_dir.to_string_lossy().to_string();
        // Linux uses LD_LIBRARY_PATH; macOS uses DYLD_LIBRARY_PATH. Set both so
        // psql finds bundled libpq on either OS.
        if let Ok(existing) = std::env::var("LD_LIBRARY_PATH") {
            cmd.env("LD_LIBRARY_PATH", format!("{}:{}", lib_path, existing));
        } else {
            cmd.env("LD_LIBRARY_PATH", &lib_path);
        }
        if let Ok(existing) = std::env::var("DYLD_LIBRARY_PATH") {
            cmd.env("DYLD_LIBRARY_PATH", format!("{}:{}", lib_path, existing));
        } else {
            cmd.env("DYLD_LIBRARY_PATH", &lib_path);
        }
    }

    match cmd.output() {
        Ok(output) if output.status.success() => {
            tracing::info!("PostgreSQL password updated successfully");
        }
        Ok(output) => {
            tracing::warn!("Failed to update PostgreSQL password: {}",
                String::from_utf8_lossy(&output.stderr));
        }
        Err(e) => {
            tracing::warn!("Failed to run psql to update password: {}", e);
        }
    }
}

/// Get the selected package IDs from runtime-config.json
#[tauri::command]
pub async fn get_selected_package_ids() -> Result<PackageSelection, String> {
    Ok(crate::runtime::packages::get_selected_package_ids())
}

/// Reload the runtime configuration from runtime-config.json
#[tauri::command]
pub async fn reload_runtime_config() -> Result<String, String> {
    crate::runtime::packages::reload_runtime_config();
    Ok("Runtime configuration reloaded successfully".to_string())
}

/// Get the installed runtime versions
#[tauri::command]
pub async fn get_installed_versions() -> Result<std::collections::HashMap<String, String>, String> {
    let downloader = RuntimeDownloader::new()?;
    let runtime_dir = downloader.get_runtime_dir()?;

    let mut versions = std::collections::HashMap::new();

    // Read version from marker files
    for component in ["caddy", "php", "mysql", "mariadb", "phpmyadmin", "postgresql", "adminer", "ngrok", "composer", "node"] {
        let marker_file = runtime_dir.join(format!("{}_installed.txt", component));
        if let Ok(content) = fs::read_to_string(&marker_file) {
            // Parse version from format: "version=1.2.3\ninstalled_at=..."
            for line in content.lines() {
                if let Some(version) = line.strip_prefix("version=") {
                    versions.insert(component.to_string(), version.to_string());
                    break;
                }
            }
        }
    }

    Ok(versions)
}

/// Installed Node.js versions (several can sit side by side), oldest first.
#[tauri::command]
pub async fn get_node_versions() -> Result<Vec<String>, String> {
    let runtime_dir = RuntimeDownloader::new()?.get_runtime_dir()?;
    Ok(crate::runtime::downloader::installed_node_dirs(&runtime_dir).into_iter().map(|(v, _)| v).collect())
}

/// Make the Node.js line `id` the active one (on the terminal's PATH). Returns false,
/// changing nothing, when it isn't installed: the caller then installs it, which also
/// activates it.
#[tauri::command]
pub async fn switch_node(id: String) -> Result<bool, String> {
    let pkg = crate::runtime::packages::get_node_package(&id)
        .ok_or_else(|| format!("Unknown Node.js version: {id}"))?;
    let runtime_dir = RuntimeDownloader::new()?.get_runtime_dir()?;
    let Some(dir) = crate::runtime::downloader::installed_node_dir(&runtime_dir, &pkg.version) else {
        return Ok(false);
    };
    let mut settings = AppSettings::load();
    settings.package_selection.node = id;
    settings.save()?;
    // The marker carries the active version (what the Components page shows).
    let version = dir.file_name().and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("node-v")).and_then(|n| n.split('-').next())
        .unwrap_or(&pkg.version).to_string();
    fs::write(runtime_dir.join("node_installed.txt"), format!("version={version}\n"))
        .map_err(|e| format!("Failed to update Node.js marker: {e}"))?;
    crate::terminal::link_active_node();
    Ok(true)
}

/// Remove one installed Node.js version. The active one can only go when it is the
/// last (then it's a full Node.js uninstall); otherwise switch to another first.
#[tauri::command]
pub async fn uninstall_node_version(version: String) -> Result<(), String> {
    let downloader = RuntimeDownloader::new()?;
    let runtime_dir = downloader.get_runtime_dir()?;
    let dirs = crate::runtime::downloader::installed_node_dirs(&runtime_dir);
    let Some((_, dir)) = dirs.iter().find(|(v, _)| *v == version) else {
        return Err(format!("Node.js {version} isn't installed"));
    };
    if dirs.len() == 1 {
        return downloader.uninstall_component("node");
    }
    let major = |v: &str| v.split('.').next().unwrap_or_default().to_string();
    let active = crate::runtime::packages::get_node_package(&AppSettings::load().package_selection.node)
        .map(|p| major(&p.version));
    if active.as_deref() == Some(major(&version).as_str()) {
        return Err("This is the active Node.js. Switch to another version first.".into());
    }
    fs::remove_dir_all(dir).map_err(|e| {
        format!("Couldn't remove Node.js {version} (is a node process still running?): {e}")
    })?;
    crate::terminal::link_active_node();
    Ok(())
}

/// Check for existing components before download
#[tauri::command]
pub async fn check_existing_components() -> Result<std::collections::HashMap<String, String>, String> {
    let downloader = RuntimeDownloader::new()?;
    Ok(downloader.get_installed_components())
}

/// Download and install runtime binaries with option to skip existing components
#[tauri::command]
pub async fn download_runtime_with_skip(
    package_selection: PackageSelection,
    skip_list: Vec<String>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    // Ensure config is loaded from Tauri's resource directory
    if let Ok(resource_dir) = app.path().resource_dir() {
        crate::runtime::packages::load_config_from_resource_dir(&resource_dir);
    }
    let downloader = RuntimeDownloader::with_packages(package_selection)?;
    let app_clone = app.clone();

    // Convert Vec<String> to Vec<&str> for the skip_list
    let skip_refs: Vec<&str> = skip_list.iter().map(|s| s.as_str()).collect();

    // Emit progress updates via Tauri events
    downloader
        .download_all_with_skip(Box::new(move |progress| {
            let _ = app_clone.emit("download-progress", &progress);

            // Store latest progress
            if let Ok(mut p) = DOWNLOAD_PROGRESS.lock() {
                *p = Some(progress);
            }
        }), &skip_refs)
        .await?;

    // A new Node.js version may now be the active one.
    crate::terminal::link_active_node();
    Ok("Runtime binaries installed successfully".to_string())
}

/// Add Windows Defender real-time scanning exclusions for the CAMPP download
/// temp dir and runtime dir(s). This unblocks ngrok, which Defender flags as
/// "potentially unwanted software" (os error 225). Elevates via a UAC prompt;
/// returns Ok only after the exclusions were actually applied.
#[cfg(target_os = "windows")]
#[tauri::command]
pub async fn add_windows_defender_exclusion() -> Result<(), String> {
    use std::path::PathBuf;

    // Collect every folder Defender scans during a CAMPP install: the download
    // temp dir, the actual runtime extraction dir, and the app-data runtime
    // dir (~/.campp/runtime). Add-MpPreference is idempotent, so duplicates are
    // harmless; we still dedupe to keep the exclusion list tidy.
    let mut paths: Vec<PathBuf> = vec![std::env::temp_dir().join("campp-download")];
    if let Ok(downloader) = RuntimeDownloader::new() {
        if let Ok(runtime_dir) = downloader.get_runtime_dir() {
            paths.push(runtime_dir);
        }
    }
    if let Ok(app_paths) = crate::runtime::locator::get_app_data_paths() {
        paths.push(app_paths.runtime_dir);
    }

    let mut unique: Vec<String> = paths
        .into_iter()
        .filter_map(|p| p.to_str().map(|s| s.to_string()))
        .collect();
    unique.sort();
    unique.dedup();
    let ps_paths = unique
        .iter()
        .map(|p| format!("'{}'", p))
        .collect::<Vec<_>>()
        .join(",");

    let temp_base = std::env::temp_dir();
    let script_path = temp_base.join("campp-defender-exclusion.ps1");
    let result_path = temp_base.join("campp-defender-exclusion.result");

    // The elevated script adds each exclusion (tolerating "already exists"),
    // then writes OK or the error message to the result file.
    let script = format!(
        "$ErrorActionPreference = 'Stop'\n\
         try {{\n\
           foreach ($p in @({ps_paths})) {{\n\
             try {{ Add-MpPreference -ExclusionPath $p }} catch {{ }}\n\
           }}\n\
           Set-Content -Path '{result}' -Value 'OK' -NoNewline\n\
         }} catch {{\n\
           Set-Content -Path '{result}' -Value ($_.Exception.Message) -NoNewline\n\
         }}\n",
        ps_paths = ps_paths,
        result = result_path.display(),
    );

    // Remove any stale result so we don't read a previous run's outcome.
    let _ = fs::remove_file(&result_path);
    fs::write(&script_path, script)
        .map_err(|e| format!("Failed to write Defender exclusion script: {}", e))?;

    // Elevate via UAC. Start-Process -Verb RunAs -Wait blocks until the
    // elevated child exits; if UAC is declined it throws (non-zero exit), and
    // the result file simply won't be written.
    let elevate_cmd = format!(
        "Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}'",
        script_path.display(),
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", &elevate_cmd])
        .status()
        .map_err(|e| format!("Failed to launch Defender exclusion: {}", e))?;

    let _ = fs::remove_file(&script_path);
    let outcome = fs::read_to_string(&result_path).unwrap_or_default();
    let _ = fs::remove_file(&result_path);

    if outcome.trim() == "OK" {
        Ok(())
    } else {
        Err(format!(
            "Could not add the Windows Defender exclusion{detail}. \
             If you declined the UAC prompt, try again. As a manual fallback, run this \
             in an elevated PowerShell:\n  Set-MpPreference -PUAProtection Disable",
            detail = if outcome.trim().is_empty() {
                String::new()
            } else {
                format!(" ({})", outcome.trim())
            }
        ))
    }
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub async fn add_windows_defender_exclusion() -> Result<(), String> {
    Err("Windows Defender exclusions are only supported on Windows.".to_string())
}

/// Check system dependencies (libraries required by runtime binaries)
#[tauri::command]
pub async fn check_system_dependencies() -> DependencyCheckResult {
    crate::runtime::deps::check_system_dependencies()
}

/// Uninstall a specific component (stops service if running, removes binary files)
#[tauri::command]
pub async fn uninstall_component(
    component: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let valid_components = ["caddy", "php", "mysql", "mariadb", "phpmyadmin", "postgresql", "adminer", "ngrok", "composer", "node"];
    if !valid_components.contains(&component.as_str()) {
        return Err(format!("Invalid component: {}", component));
    }

    // Stop the corresponding service if it maps to one
    let service_type = match component.as_str() {
        "caddy" => Some(ServiceType::Caddy),
        "php" => Some(ServiceType::PhpFpm),
        // Only stop the database if it's the engine being removed; on Windows the
        // other engine may be installed (and running) side by side.
        "mysql" | "mariadb" if component == crate::runtime::packages::active_db_engine().key() => Some(ServiceType::MySQL),
        "postgresql" => Some(ServiceType::PostgreSQL),
        _ => None,
    };

    if let Some(st) = service_type {
        let pm = state.process_manager.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let mut manager = pm.lock()
                .map_err(|e| format!("Failed to acquire lock: {}", e))?;
            let _ = manager.stop(st);
            Ok::<(), String>(())
        }).await;
    }

    let downloader = RuntimeDownloader::new()?;
    downloader.uninstall_component(&component)?;

    Ok(())
}

/// Get the ngrok public tunnel URL (queries ngrok's local API at port 4040)
#[tauri::command]
pub async fn get_ngrok_public_url() -> Result<Option<String>, String> {
    let client = reqwest::Client::new();
    let response = client
        .get("http://127.0.0.1:4040/api/tunnels")
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await;

    match response {
        Ok(resp) => {
            if !resp.status().is_success() {
                return Ok(None);
            }
            let body: serde_json::Value = resp.json().await
                .map_err(|e| format!("Failed to parse ngrok API response: {}", e))?;
            // Extract the first tunnel's public_url
            if let Some(tunnels) = body.get("tunnels").and_then(|t| t.as_array()) {
                if let Some(first_tunnel) = tunnels.first() {
                    if let Some(public_url) = first_tunnel.get("public_url").and_then(|u| u.as_str()) {
                        return Ok(Some(public_url.to_string()));
                    }
                }
            }
            Ok(None)
        }
        Err(_) => Ok(None), // ngrok not running or API not available
    }
}

/// Path as a display string, without the Windows verbatim prefix (`\\?\C:\...`)
/// that Tauri's resource_dir() returns.
fn display_path(p: &std::path::Path) -> String {
    let s = p.to_string_lossy();
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{}", unc);
    }
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

#[cfg(test)]
mod display_path_tests {
    use super::display_path;
    use std::path::Path;

    #[test]
    fn strips_verbatim_prefix() {
        assert_eq!(display_path(Path::new(r"\\?\C:\CAMPP")), r"C:\CAMPP");
        assert_eq!(display_path(Path::new(r"\\?\UNC\server\share")), r"\\server\share");
        assert_eq!(display_path(Path::new(r"C:\CAMPP")), r"C:\CAMPP");
    }
}

/// Get debug info for troubleshooting (version, paths, config status)
#[tauri::command]
pub async fn get_debug_info(app: tauri::AppHandle) -> serde_json::Value {
    use serde_json::json;

    let version = env!("CARGO_PKG_VERSION").to_string();

    let resource_path = app.path().resource_dir();
    let config_in_resource = resource_path.as_ref()
        .map(|p| p.join("runtime-config.json").exists())
        .unwrap_or(false);
    let resource_dir = resource_path.as_deref()
        .map(display_path)
        .unwrap_or_else(|e| format!("ERROR: {}", e));

    let exe_path = std::env::current_exe()
        .map(|p| display_path(&p))
        .unwrap_or_else(|e| format!("ERROR: {}", e));

    let mut runtime_dir = "ERROR".to_string();
    if let Ok(dl) = RuntimeDownloader::new() {
        runtime_dir = dl.get_runtime_dir()
            .map(|p| display_path(&p))
            .unwrap_or_else(|e| e);
    }

    let config_loaded = crate::runtime::packages::get_config().is_some();

    let resource_files: Vec<String> = resource_path.as_ref().map_err(|_| ()).and_then(|p| std::fs::read_dir(p).map_err(|_| ()))
        .map(|entries| entries.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();

    json!({
        "version": version,
        "exePath": exe_path,
        "resourceDir": resource_dir,
        "configInResourceDir": config_in_resource,
        "resourceDirFiles": resource_files,
        "runtimeDir": runtime_dir,
        "configLoaded": config_loaded,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}

/// Open a terminal in the projects folder with CAMPP's php/composer first on PATH.
/// Returns the launcher folder.
#[tauri::command]
pub async fn open_terminal() -> Result<String, String> {
    crate::terminal::open_terminal()
}

/// PATH folders for the command-line runtimes (Dashboard Runtimes card).
#[tauri::command]
pub async fn get_cli_paths() -> Result<crate::terminal::CliPaths, String> {
    tokio::task::spawn_blocking(crate::terminal::cli_paths).await.map_err(|e| format!("Task error: {e}"))?
}

/// Open a project folder in VS Code with CAMPP's tools on its terminals' PATH.
#[tauri::command]
pub async fn open_in_vscode(site: String) -> Result<Option<String>, String> {
    crate::terminal::open_in_vscode(&site)
}

/// Project folders with their `<name>.localhost` addresses (Sites page, spec 005 US2).
#[tauri::command]
pub async fn list_sites() -> Result<crate::sites::SitesResponse, String> {
    tokio::task::spawn_blocking(crate::sites::list_sites)
        .await
        .map_err(|e| format!("Task error: {}", e))?
}
