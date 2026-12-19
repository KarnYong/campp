//! "Open terminal": a terminal window in the projects folder with CAMPP's `php`,
//! `composer` and the active Node.js (`node`/`npm`/`npx`) first on PATH, for that
//! session only (no system PATH change, no admin).
//!
//! Launchers live in `<base>/bin` and locate PHP relative to themselves, so install paths
//! with spaces or non-ASCII characters never pass through a code page.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::runtime::locator::{get_app_data_paths, locate_runtime_binaries, RuntimePaths};

/// Forward-slash path of `target` relative to `base`, if it is inside it.
fn rel(base: &Path, target: &Path) -> Option<String> {
    let r = target.strip_prefix(base).ok()?;
    Some(r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
}

/// Command-line PHP: `php.exe` next to `php-cgi.exe` on Windows, `runtime/php` elsewhere.
fn php_cli_path(paths: &RuntimePaths, runtime_dir: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        paths.php_cgi.with_file_name("php.exe")
    } else {
        runtime_dir.join("php")
    }
}

/// Windows `.cmd` launcher body. Paths are relative to the launcher (`%~dp0`).
fn windows_launcher(php_rel: &str, ini_rel: &str, phar_rel: Option<&str>) -> String {
    let w = |p: &str| p.replace('/', "\\");
    let phar = phar_rel.map(|p| format!(" \"%~dp0..\\{}\"", w(p))).unwrap_or_default();
    format!("@\"%~dp0..\\{}\" -c \"%~dp0..\\{}\"{} %*\r\n", w(php_rel), w(ini_rel), phar)
}

/// Unix shell launcher body. Paths are relative to `<base>`.
fn unix_launcher(php_rel: &str, ini_rel: &str, phar_rel: Option<&str>) -> String {
    let phar = phar_rel.map(|p| format!(" \"$d/{p}\"")).unwrap_or_default();
    format!(
        "#!/bin/sh\nd=\"$(cd \"$(dirname \"$0\")/..\" && pwd)\"\nexec \"$d/{php_rel}\" -c \"$d/{ini_rel}\"{phar} \"$@\"\n"
    )
}

/// Single-quote a value for POSIX sh (`'` becomes `'\''`).
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

const ON_PATH: &str = "CAMPP: php, composer and node (if installed) are on PATH in this window.";

/// Unix bootstrap every terminal runs: PATH first, cd to projects, then the user's shell.
fn shell_bootstrap(bin: &Path, node: Option<&Path>, projects: &Path) -> String {
    let node = node.map(|n| format!("{}:", sh_quote(&n.to_string_lossy()))).unwrap_or_default();
    format!(
        "#!/bin/sh\nexport PATH={}:{node}\"$PATH\"\ncd {} || exit 1\necho \"{ON_PATH}\"\nexec \"${{SHELL:-/bin/sh}}\" -i\n",
        sh_quote(&bin.to_string_lossy()),
        sh_quote(&projects.to_string_lossy())
    )
}

/// `node`/`npm`/`npx` folder of the active Node.js version, if any is installed.
fn active_node_dir(runtime_dir: &Path) -> Option<PathBuf> {
    let id = crate::config::AppSettings::load().package_selection.node;
    let version = crate::runtime::packages::get_node_package(&id).map(|p| p.version).unwrap_or_default();
    crate::runtime::downloader::active_node_bin_dir(runtime_dir, &version)
}

fn write_file(path: &Path, body: &str, executable: bool) -> Result<(), String> {
    fs::write(path, body).map_err(|e| format!("Failed to write {}: {}", path.display(), e))?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to make {} executable: {}", path.display(), e))?;
    }
    #[cfg(not(unix))]
    let _ = executable;
    Ok(())
}

/// (Re)write `php` and `composer` launchers in `<base>/bin`. The composer launcher is
/// removed when Composer isn't installed, so `composer` is "not found" in the terminal.
fn write_launchers(base: &Path, php: &Path, ini: &Path, phar: Option<&Path>) -> Result<PathBuf, String> {
    let bin = base.join("bin");
    fs::create_dir_all(&bin).map_err(|e| format!("Failed to create {}: {}", bin.display(), e))?;
    let outside = || format!("PHP is outside the CAMPP folder ({})", php.display());
    let php_rel = rel(base, php).ok_or_else(outside)?;
    let ini_rel = rel(base, ini).ok_or_else(outside)?;
    let phar_rel = phar.and_then(|p| rel(base, p));
    let (ext, make): (&str, fn(&str, &str, Option<&str>) -> String) = if cfg!(target_os = "windows") {
        (".cmd", windows_launcher)
    } else {
        ("", unix_launcher)
    };
    write_file(&bin.join(format!("php{ext}")), &make(&php_rel, &ini_rel, None), true)?;
    let composer = bin.join(format!("composer{ext}"));
    match phar_rel {
        Some(p) => write_file(&composer, &make(&php_rel, &ini_rel, Some(&p)), true)?,
        None => {
            let _ = fs::remove_file(&composer);
        }
    }
    Ok(bin)
}

fn no_terminal(bin: &Path) -> String {
    format!("No terminal app found. Add {} to PATH to use php and composer.", bin.display())
}

/// Open the platform terminal in the projects folder with `<base>/bin` first on PATH.
pub fn open_terminal() -> Result<String, String> {
    let (bin, projects) = prepare_launchers()?;
    let _ = fs::create_dir_all(&projects);
    let node = active_node_dir(&get_app_data_paths()?.runtime_dir);
    spawn(&bin, node.as_deref(), &projects)?;
    Ok(bin.to_string_lossy().into_owned())
}

/// Point `<base>/node` (a junction on Windows, a symlink elsewhere) at the active
/// Node.js folder that holds `node`/`npm`/`npx`, so VS Code settings can use one fixed
/// path and a version switch takes effect at once. Removed when no Node.js is installed.
/// Never touches a real folder that happens to have that name.
pub fn link_active_node() -> Option<PathBuf> {
    // Startup, switch and launcher writes can race; remove + mklink must not interleave.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let app = get_app_data_paths().ok()?;
    let link = app.base_dir.join("node");
    let is_link = fs::symlink_metadata(&link).map(|m| m.file_type().is_symlink()).unwrap_or(false);
    if link.exists() && !is_link {
        tracing::warn!("{} is a real folder; not linking Node.js there", link.display());
        return None;
    }
    if is_link {
        // remove_dir drops a junction/dir symlink itself, never its contents.
        let _ = fs::remove_dir(&link).or_else(|_| fs::remove_file(&link));
    }
    let target = active_node_dir(&app.runtime_dir)?;
    #[cfg(windows)]
    let made = crate::process::manager::configure_no_window(Command::new("cmd"))
        .args(["/C", "mklink", "/J"])
        // cmd reads a `/` in C:/x as a switch (see spawn): use `\`.
        .arg(link.to_string_lossy().replace('/', "\\"))
        .arg(target.to_string_lossy().replace('/', "\\"))
        .output()
        .map_err(|e| e.to_string())
        .and_then(|o| if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stdout).trim().to_string()) });
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, &link).map_err(|e| e.to_string());
    if let Err(e) = made {
        tracing::warn!("couldn't link {} -> {}: {e}", link.display(), target.display());
        return None;
    }
    Some(link)
}

#[derive(serde::Serialize)]
pub struct NodeRuntime {
    pub version: String,
    /// Folder to put on PATH for this version's `node`/`npm`/`npx`.
    pub dir: String,
    pub active: bool,
}

#[derive(serde::Serialize)]
pub struct CliPaths {
    /// `<base>/bin` with the `php`/`composer` launchers; `None` until PHP is installed.
    pub bin: Option<String>,
    pub node: Vec<NodeRuntime>,
}

/// Folders behind the Dashboard's Runtimes card "Copy PATH command" buttons.
pub fn cli_paths() -> Result<CliPaths, String> {
    let app = get_app_data_paths()?;
    let bin = prepare_launchers().ok().map(|(b, _)| b.to_string_lossy().into_owned());
    let active = active_node_dir(&app.runtime_dir);
    let node = crate::runtime::downloader::installed_node_dirs(&app.runtime_dir)
        .into_iter()
        .rev()
        .map(|(version, dir)| {
            let dir = if cfg!(windows) { dir } else { dir.join("bin") };
            NodeRuntime { active: active.as_ref() == Some(&dir), dir: dir.to_string_lossy().into_owned(), version }
        })
        .collect();
    Ok(CliPaths { bin, node })
}

/// VS Code workspace setting that puts CAMPP's tools first on PATH in its terminals.
fn vscode_env_key() -> &'static str {
    if cfg!(windows) {
        "terminal.integrated.env.windows"
    } else if cfg!(target_os = "macos") {
        "terminal.integrated.env.osx"
    } else {
        "terminal.integrated.env.linux"
    }
}

/// Add (or update) the PATH entry in `.vscode/settings.json`. Returns `Some(snippet)`
/// when the file exists but isn't plain JSON (comments, trailing commas): it is left
/// untouched and the user adds the snippet by hand.
fn write_vscode_settings(project: &Path, path_value: &str) -> Result<Option<String>, String> {
    let dir = project.join(".vscode");
    let file = dir.join("settings.json");
    let key = vscode_env_key();
    let mut root = match fs::read_to_string(&file) {
        Err(_) => serde_json::json!({}),
        Ok(text) if text.trim().is_empty() => serde_json::json!({}),
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) if v.is_object() => v,
            _ => {
                let snippet = serde_json::to_string_pretty(&serde_json::json!({ key: { "PATH": path_value } }))
                    .unwrap_or_default();
                return Ok(Some(snippet));
            }
        },
    };
    let env = root.as_object_mut().unwrap().entry(key).or_insert_with(|| serde_json::json!({}));
    if !env.is_object() {
        *env = serde_json::json!({});
    }
    env.as_object_mut().unwrap().insert("PATH".into(), path_value.into());
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create {}: {}", dir.display(), e))?;
    let body = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())? + "\n";
    write_file(&file, &body, false)?;
    Ok(None)
}

/// The `code` command: on PATH, else the default per-user install location (Windows).
fn vscode_command() -> Option<Command> {
    #[cfg(windows)]
    {
        let on_path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).any(|d| d.join("code.cmd").is_file()))
            .unwrap_or(false);
        if on_path {
            return Some(Command::new("code.cmd"));
        }
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        let cmd = local.join("Programs").join("Microsoft VS Code").join("bin").join("code.cmd");
        return cmd.is_file().then(|| Command::new(cmd));
    }
    #[cfg(target_os = "macos")]
    {
        // `code` is only on PATH if the user ran "Install 'code' command in PATH".
        let mut c = Command::new("open");
        c.args(["-a", "Visual Studio Code"]);
        return Some(c);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    return Some(Command::new("code"));
}

/// "Open in VS Code" for a project folder: CAMPP's php/composer/node on PATH in its
/// terminals (via `.vscode/settings.json`), then launch VS Code. Returns a snippet to
/// add by hand when the existing settings file couldn't be edited safely.
/// An empty `site` opens the whole projects folder.
pub fn open_in_vscode(site: &str) -> Result<Option<String>, String> {
    // Trust boundary: a plain folder name directly inside the projects folder.
    if site.starts_with('.') || site.contains(['/', '\\', ':']) {
        return Err(format!("Not a project folder name: {site}"));
    }
    let (bin, projects) = prepare_launchers()?;
    let project = if site.is_empty() { projects } else { projects.join(site) };
    if !project.is_dir() {
        return Err(format!("Project folder not found: {}", project.display()));
    }
    let node = link_active_node().unwrap_or_else(|| bin.with_file_name("node"));
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut path_value = format!("{}{sep}{}{sep}${{env:PATH}}", bin.display(), node.display());
    if cfg!(windows) {
        path_value = path_value.replace('/', "\\");
    }
    let manual = write_vscode_settings(&project, &path_value)?;
    let cmd = vscode_command()
        .ok_or("VS Code not found. Install it from https://code.visualstudio.com, then try again.")?;
    #[cfg(windows)]
    let cmd = crate::process::manager::configure_no_window(cmd);
    let mut cmd = cmd;
    cmd.arg(&project).spawn().map_err(|_| {
        "VS Code not found. Install it from https://code.visualstudio.com, then try again.".to_string()
    })?;
    Ok(manual)
}

/// Write the `php`/`composer` launchers (php.ini made/upgraded first) and return
/// `(bin dir, projects dir)`. Shared by Open terminal and headless `--serve`.
pub(crate) fn prepare_launchers() -> Result<(PathBuf, PathBuf), String> {
    let app = get_app_data_paths()?;
    let paths = locate_runtime_binaries().map_err(|_| "Install PHP first to use the terminal.".to_string())?;
    if !paths.php_cgi.exists() {
        return Err("Install PHP first to use the terminal.".to_string());
    }
    let php = php_cli_path(&paths, &app.runtime_dir);
    if !php.exists() {
        return Err("Command-line PHP isn't available for this PHP version on this platform. \
                    Reinstall PHP, or choose PHP 8.2 or newer."
            .to_string());
    }
    if !paths.php_ini.exists() {
        crate::config::generator::generate_php_ini(&paths.php_ini, &paths)?;
    }
    crate::config::generator::ensure_php_ini_extensions(&paths.php_ini)?;
    let phar = app.runtime_dir.join("composer").join("composer.phar");
    let bin = write_launchers(&app.base_dir, &php, &paths.php_ini, phar.exists().then_some(phar.as_path()))?;
    link_active_node();
    Ok((bin, paths.projects_dir))
}

#[cfg(target_os = "windows")]
fn spawn(bin: &Path, node: Option<&Path>, projects: &Path) -> Result<(), String> {
    let node = node.map(|n| format!("{};", n.display())).unwrap_or_default();
    let path = format!("{};{node}{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    use std::os::windows::process::CommandExt;
    // `start` opens a new console window that inherits PATH from this (hidden) cmd.
    // Its window title must be quoted, or `start` runs it as a program: raw_arg keeps the quotes.
    crate::process::manager::configure_no_window(Command::new("cmd"))
        .args(["/C", "start"])
        .raw_arg("\"CAMPP\"")
        .arg("/D")
        // `start` reads a `/` in C:/x/y as its own switch and silently fails; use `\`.
        .arg(projects.to_string_lossy().replace('/', "\\"))
        .args(["cmd", "/K", &format!("echo {ON_PATH}")])
        .env("PATH", path)
        .spawn()
        .map(|_| ())
        .map_err(|_| no_terminal(bin))
}

#[cfg(target_os = "macos")]
fn spawn(bin: &Path, node: Option<&Path>, projects: &Path) -> Result<(), String> {
    let script = bin.join("campp-terminal.command");
    write_file(&script, &shell_bootstrap(bin, node, projects), true)?;
    Command::new("open").args(["-a", "Terminal"]).arg(&script).spawn().map(|_| ()).map_err(|_| no_terminal(bin))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn(bin: &Path, node: Option<&Path>, projects: &Path) -> Result<(), String> {
    let script = bin.join("campp-shell");
    write_file(&script, &shell_bootstrap(bin, node, projects), true)?;
    // First terminal that starts wins; each runs the same bootstrap script.
    let candidates: [(&str, &[&str]); 5] = [
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("xterm", &["-e"]),
    ];
    for (term, flag) in candidates {
        if Command::new(term).args(flag).arg(&script).current_dir(projects).spawn().is_ok() {
            return Ok(());
        }
    }
    Err(no_terminal(bin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_launcher_is_relative_to_itself() {
        let php = windows_launcher("runtime/php-8.5.12-Win32-vs17-x64/php.exe", "runtime/php-8.5.12-Win32-vs17-x64/php.ini", None);
        assert_eq!(php, "@\"%~dp0..\\runtime\\php-8.5.12-Win32-vs17-x64\\php.exe\" -c \"%~dp0..\\runtime\\php-8.5.12-Win32-vs17-x64\\php.ini\" %*\r\n");
        let composer = windows_launcher("runtime/p/php.exe", "runtime/p/php.ini", Some("runtime/composer/composer.phar"));
        assert!(composer.contains("\"%~dp0..\\runtime\\composer\\composer.phar\" %*"));
        assert!(!composer.contains(":\\"), "no absolute drive paths");
    }

    #[test]
    fn unix_launcher_runs_bundled_php_with_campp_ini() {
        let c = unix_launcher("runtime/php", "runtime/php.ini", Some("runtime/composer/composer.phar"));
        assert!(c.starts_with("#!/bin/sh\n"));
        assert!(c.contains("exec \"$d/runtime/php\" -c \"$d/runtime/php.ini\" \"$d/runtime/composer/composer.phar\" \"$@\""));
    }

    #[test]
    fn bootstrap_quotes_spaces_and_apostrophes() {
        let s = shell_bootstrap(Path::new("/home/a b/.local/share/campp/bin"), None, Path::new("/home/o'neil/projects"));
        assert!(s.contains("export PATH='/home/a b/.local/share/campp/bin':\"$PATH\""));
        let n = shell_bootstrap(Path::new("/c/bin"), Some(Path::new("/c/runtime/node-v26.15.0-linux-x64/bin")), Path::new("/p"));
        assert!(n.contains("export PATH='/c/bin':'/c/runtime/node-v26.15.0-linux-x64/bin':\"$PATH\""));
        assert!(s.contains("cd '/home/o'\\''neil/projects'"));
    }

    #[test]
    fn composer_launcher_follows_installation() {
        let base = tempfile::TempDir::new().unwrap();
        let rt = base.path().join("runtime");
        fs::create_dir_all(rt.join("composer")).unwrap();
        let (php, ini, phar) = (rt.join("php"), rt.join("php.ini"), rt.join("composer/composer.phar"));
        let ext = if cfg!(target_os = "windows") { ".cmd" } else { "" };
        let bin = write_launchers(base.path(), &php, &ini, Some(&phar)).unwrap();
        assert!(bin.join(format!("php{ext}")).exists());
        assert!(bin.join(format!("composer{ext}")).exists());
        write_launchers(base.path(), &php, &ini, None).unwrap();
        assert!(!bin.join(format!("composer{ext}")).exists(), "removed when Composer isn't installed");
        assert!(write_launchers(Path::new("/elsewhere"), &php, &ini, None).is_err());
    }
}

#[cfg(test)]
mod vscode_tests {
    use super::*;

    #[test]
    fn vscode_settings_create_merge_and_leave_jsonc_alone() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let file = p.join(".vscode").join("settings.json");
        let key = vscode_env_key();
        // Created from nothing.
        assert_eq!(write_vscode_settings(p, "A").unwrap(), None);
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v[key]["PATH"], "A");
        // Existing settings and other env vars are kept; PATH is updated.
        fs::write(&file, format!(r#"{{"editor.tabSize": 2, "{key}": {{"FOO": "1", "PATH": "old"}}}}"#)).unwrap();
        assert_eq!(write_vscode_settings(p, "B").unwrap(), None);
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((v["editor.tabSize"].clone(), v[key]["FOO"].clone(), v[key]["PATH"].clone()), (2.into(), "1".into(), "B".into()));
        // JSONC (comments) is never rewritten: a snippet comes back instead.
        let jsonc = "{\n  // mine\n  \"editor.tabSize\": 4,\n}\n";
        fs::write(&file, jsonc).unwrap();
        let snippet = write_vscode_settings(p, "C").unwrap().expect("snippet");
        assert!(snippet.contains(key) && snippet.contains("\"C\""));
        assert_eq!(fs::read_to_string(&file).unwrap(), jsonc);
    }
}
