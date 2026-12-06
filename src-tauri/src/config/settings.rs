use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::runtime::packages::PackageSelection;

pub const DEFAULT_PORTS: Ports = Ports {
    web: 8080,
    php: 9000,
    mysql: 3307,
    postgres: 5433,
};

#[derive(Debug, Clone, Copy)]
pub struct Ports {
    pub web: u16,
    pub php: u16,
    pub mysql: u16,
    pub postgres: u16,
}

fn default_postgres_port() -> u16 { 5433 }

/// Settings file. Without CAMPP_HOME it stays at the per-user path every install has
/// always used (FR-021); with it, it lives inside that folder so a test build never
/// reads or writes the installed CAMPP's settings.
fn settings_path_for(home: Option<PathBuf>) -> Option<PathBuf> {
    match home {
        Some(home) => Some(home.join("config").join("settings.json")),
        None => dirs::data_local_dir().map(|p| p.join("campp").join("config").join("settings.json")),
    }
}

fn default_project_root(home: Option<PathBuf>) -> PathBuf {
    match home {
        Some(home) => home.join("projects"),
        None => dirs::data_local_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default())
            .join("campp")
            .join("projects"),
    }
}

/// Theme preference: "system" (follow OS), "light", or "dark".
fn default_theme() -> String { "system".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub web_port: u16,
    pub php_port: u16,
    pub mysql_port: u16,
    #[serde(default = "default_postgres_port")]
    pub postgres_port: u16,
    pub project_root: String,
    #[serde(default)]
    pub auto_start_services: bool,
    #[serde(default)]
    pub package_selection: PackageSelection,
    #[serde(default)]
    pub mysql_root_password: String,
    #[serde(default)]
    pub postgres_root_password: String,
    #[serde(default)]
    pub listen_all_interfaces: bool,
    #[serde(default)]
    pub ngrok_authtoken: String,
    /// UI theme: "system" | "light" | "dark".
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            web_port: DEFAULT_PORTS.web,
            php_port: DEFAULT_PORTS.php,
            mysql_port: DEFAULT_PORTS.mysql,
            postgres_port: DEFAULT_PORTS.postgres,
            project_root: default_project_root(crate::runtime::locator::home_override())
                .to_string_lossy()
                .to_string(),
            auto_start_services: false,
            package_selection: PackageSelection::default(),
            mysql_root_password: String::new(),
            postgres_root_password: String::new(),
            listen_all_interfaces: false,
            ngrok_authtoken: String::new(),
            theme: default_theme(),
        }
    }
}

impl AppSettings {
    /// Returns "0.0.0.0" if listen_all_interfaces is true, "127.0.0.1" otherwise
    pub fn bind_address(&self) -> &'static str {
        if self.listen_all_interfaces { "0.0.0.0" } else { "127.0.0.1" }
    }

    /// Get the path to the settings file
    fn settings_path() -> Option<PathBuf> {
        settings_path_for(crate::runtime::locator::home_override())
    }

    /// Folder holding settings.json (follows CAMPP_HOME); also caches the online runtime catalog.
    pub fn config_dir() -> Option<PathBuf> {
        Self::settings_path().and_then(|p| p.parent().map(|d| d.to_path_buf()))
    }

    /// Load settings from file, or return defaults if file doesn't exist
    pub fn load() -> Self {
        let path = match Self::settings_path() {
            Some(p) => p,
            None => return Self::default(),
        };

        if !path.exists() {
            return Self::default();
        }

        match fs::read_to_string(&path) {
            Ok(content) => {
                match serde_json::from_str(&content) {
                    Ok(settings) => settings,
                    Err(e) => {
                        tracing::warn!("Failed to parse settings file: {}, using defaults", e);
                        Self::default()
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to read settings file: {}, using defaults", e);
                Self::default()
            }
        }
    }

    /// Save settings to file
    pub fn save(&self) -> Result<(), String> {
        let path = Self::settings_path()
            .ok_or_else(|| "Cannot determine settings file path".to_string())?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {}", e))?;
        }

        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize settings: {}", e))?;

        fs::write(&path, content)
            .map_err(|e| format!("Failed to write settings file: {}", e))?;

        Ok(())
    }

    /// Validate settings (check for port conflicts, valid paths, etc.)
    pub fn validate(&self) -> Result<Vec<String>, Vec<String>> {
        let mut warnings = Vec::new();
        let mut errors = Vec::new();

        // Check if project root exists
        let project_path = PathBuf::from(&self.project_root);
        if !project_path.exists() {
            warnings.push(format!(
                "Project root '{}' does not exist. It will be created when services start.",
                self.project_root
            ));
        }

        // Check for port conflicts
        let bind_addr = self.bind_address();
        if let Err(e) = std::net::TcpListener::bind(format!("{}:{}", bind_addr, self.web_port)) {
            warnings.push(format!(
                "Web port {} may be in use: {}",
                self.web_port, e
            ));
        }

        if let Err(e) = std::net::TcpListener::bind(format!("{}:{}", bind_addr, self.php_port)) {
            warnings.push(format!(
                "PHP-FPM port {} may be in use: {}",
                self.php_port, e
            ));
        }

        if let Err(e) = std::net::TcpListener::bind(format!("{}:{}", bind_addr, self.mysql_port)) {
            warnings.push(format!(
                "MySQL port {} may be in use: {}",
                self.mysql_port, e
            ));
        }

        if let Err(e) = std::net::TcpListener::bind(format!("{}:{}", bind_addr, self.postgres_port)) {
            warnings.push(format!(
                "PostgreSQL port {} may be in use: {}",
                self.postgres_port, e
            ));
        }

        // Check for valid port ranges
        if self.web_port == 0 || self.php_port == 0 || self.mysql_port == 0 || self.postgres_port == 0 {
            errors.push("Port numbers must be greater than 0".to_string());
        }

        if errors.is_empty() {
            Ok(warnings)
        } else {
            Err(errors)
        }
    }
}

/// Legacy function for backward compatibility
pub fn load_settings() -> AppSettings {
    AppSettings::load()
}

/// Legacy function for backward compatibility
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    settings.save()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_path_unchanged_without_campp_home() {
        let expected = dirs::data_local_dir().map(|p| p.join("campp").join("config").join("settings.json"));
        assert_eq!(settings_path_for(None), expected);
    }

    #[test]
    fn settings_and_projects_follow_campp_home() {
        let home = PathBuf::from("/e2e/home");
        assert_eq!(settings_path_for(Some(home.clone())), Some(home.join("config").join("settings.json")));
        assert_eq!(default_project_root(Some(home.clone())), home.join("projects"));
    }
}
