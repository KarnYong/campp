use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use reqwest::Client;

use crate::runtime::locator::get_app_data_paths;
use crate::runtime::packages::{PackageSelection, get_php_package, get_mysql_package, get_mariadb_package, get_phpmyadmin_package, get_postgresql_package, get_adminer_package, get_ngrok_package, get_composer_package, get_node_package, get_config};
use sha2::{Digest, Sha256};

/// Runtime configuration loaded from runtime-config.json (shared with packages.rs)
pub use crate::runtime::packages::{
    RuntimeConfig, BinariesConfig, BinaryConfig, PhpMyAdminConfig, VersionInfo, VersionInfoSingleUrl, Urls, Checksums
};

/// Binary component types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryComponent {
    Caddy,
    Php,
    MySQL,
    MariaDB,
    PhpMyAdmin,
    PostgreSQL,
    Adminer,
    Ngrok,
    /// Composer (single composer.phar, run by CAMPP's PHP CLI)
    Composer,
    /// Command-line PHP on Linux/macOS; installed together with PHP, never on its own
    PhpCli,
    /// Node.js (node/npm/npx). Opt-in, and several versions can sit side by side.
    Node,
}

impl BinaryComponent {
    pub fn name(&self) -> &str {
        match self {
            BinaryComponent::Caddy => "Caddy",
            BinaryComponent::Php => "PHP",
            BinaryComponent::MySQL => "MySQL",
            BinaryComponent::MariaDB => "MariaDB",
            BinaryComponent::PhpMyAdmin => "phpMyAdmin",
            BinaryComponent::PostgreSQL => "PostgreSQL",
            BinaryComponent::Adminer => "Adminer",
            BinaryComponent::Ngrok => "ngrok",
            BinaryComponent::Composer => "Composer",
            BinaryComponent::PhpCli => "PHP CLI",
            BinaryComponent::Node => "Node.js",
        }
    }

    pub fn version(&self) -> String {
        let config = match get_config() {
            Some(c) => c,
            None => return String::new(),
        };
        match self {
            BinaryComponent::Caddy => {
                config.binaries.caddy.versions.iter()
                    .find(|v| v.selected)
                    .map(|v| v.version.clone())
                    .unwrap_or_else(|| config.binaries.caddy.versions.first().map(|v| v.version.clone()).unwrap_or_default())
            }
            BinaryComponent::Php => {
                config.binaries.php.versions.iter()
                    .find(|v| v.selected)
                    .map(|v| v.version.clone())
                    .unwrap_or_else(|| config.binaries.php.versions.first().map(|v| v.version.clone()).unwrap_or_default())
            }
            BinaryComponent::MySQL => {
                config.binaries.mysql.versions.iter()
                    .find(|v| v.selected)
                    .map(|v| v.version.clone())
                    .unwrap_or_else(|| config.binaries.mysql.versions.first().map(|v| v.version.clone()).unwrap_or_default())
            }
            BinaryComponent::MariaDB => {
                config.binaries.mariadb.as_ref()
                    .and_then(|mc| mc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .or_else(|| config.binaries.mariadb.as_ref().and_then(|mc| mc.versions.first().map(|v| v.version.clone())))
                    .unwrap_or_default()
            }
            BinaryComponent::PhpMyAdmin => {
                config.binaries.phpmyadmin.versions.iter()
                    .find(|v| v.selected)
                    .map(|v| v.version.clone())
                    .unwrap_or_else(|| config.binaries.phpmyadmin.versions.first().map(|v| v.version.clone()).unwrap_or_default())
            }
            BinaryComponent::PostgreSQL => {
                config.binaries.postgresql.as_ref()
                    .and_then(|pc| pc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .or_else(|| config.binaries.postgresql.as_ref().and_then(|pc| pc.versions.first().map(|v| v.version.clone())))
                    .unwrap_or_default()
            }
            BinaryComponent::Adminer => {
                config.binaries.adminer.as_ref()
                    .and_then(|ac| ac.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .or_else(|| config.binaries.adminer.as_ref().and_then(|ac| ac.versions.first().map(|v| v.version.clone())))
                    .unwrap_or_default()
            }
            BinaryComponent::Ngrok => {
                config.binaries.ngrok.as_ref()
                    .and_then(|nc| nc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .or_else(|| config.binaries.ngrok.as_ref().and_then(|nc| nc.versions.first().map(|v| v.version.clone())))
                    .unwrap_or_default()
            }
            BinaryComponent::Composer => {
                config.binaries.composer.as_ref()
                    .and_then(|cc| cc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .unwrap_or_default()
            }
            BinaryComponent::PhpCli => {
                config.binaries.php_cli.as_ref()
                    .and_then(|pc| pc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .unwrap_or_default()
            }
            BinaryComponent::Node => {
                config.binaries.node.as_ref()
                    .and_then(|nc| nc.versions.iter().find(|v| v.selected).map(|v| v.version.clone()))
                    .unwrap_or_default()
            }
        }
    }

    pub fn display_name(&self) -> String {
        format!("{} {}", self.name(), self.version())
    }

    pub fn binary_name(&self) -> &str {
        match self {
            BinaryComponent::Caddy => "caddy",
            BinaryComponent::Php => "php",
            BinaryComponent::MySQL => "mysql",
            BinaryComponent::MariaDB => "mariadb",
            BinaryComponent::PhpMyAdmin => "phpmyadmin",
            BinaryComponent::PostgreSQL => "postgresql",
            BinaryComponent::Adminer => "adminer",
            BinaryComponent::Ngrok => "ngrok",
            BinaryComponent::Composer => "composer",
            BinaryComponent::PhpCli => "php_cli",
            BinaryComponent::Node => "node",
        }
    }
}

impl RuntimeDownloader {
    /// Get version for a component based on current package selection
    pub fn get_component_version(&self, component: &BinaryComponent) -> String {
        if let Some(selection) = &self.package_selection {
            match component {
                BinaryComponent::Composer => {
                    if let Some(pkg) = get_composer_package(&selection.composer) {
                        return pkg.version;
                    }
                }
                BinaryComponent::PhpCli => {
                    if let Some(e) = self.php_cli_entry() {
                        return e.version;
                    }
                }
                BinaryComponent::Php => {
                    if let Some(pkg) = get_php_package(&selection.php) {
                        return pkg.version;
                    }
                }
                BinaryComponent::MySQL => {
                    if let Some(pkg) = get_mysql_package(&selection.mysql) {
                        return pkg.version;
                    }
                }
                BinaryComponent::MariaDB => {
                    if let Some(pkg) = get_mariadb_package(&selection.mariadb) {
                        return pkg.version;
                    }
                }
                BinaryComponent::PhpMyAdmin => {
                    if let Some(pkg) = get_phpmyadmin_package(&selection.phpmyadmin) {
                        return pkg.version;
                    }
                }
                BinaryComponent::PostgreSQL => {
                    if let Some(pkg) = get_postgresql_package(&selection.postgresql) {
                        return pkg.version;
                    }
                }
                BinaryComponent::Adminer => {
                    if let Some(pkg) = get_adminer_package(&selection.adminer) {
                        return pkg.version;
                    }
                }
                BinaryComponent::Ngrok => {
                    if let Some(pkg) = get_ngrok_package(&selection.ngrok) {
                        return pkg.version;
                    }
                }
                BinaryComponent::Node => {
                    if let Some(pkg) = get_node_package(&selection.node) {
                        return pkg.version;
                    }
                }
                BinaryComponent::Caddy => {
                    // Caddy uses default version
                }
            }
        }

        // Fall back to default config
        component.version()
    }
}

/// Platform information
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    WindowsX64,
    WindowsArm64,
    MacOSX64,
    MacOSArm64,
    LinuxX64,
    LinuxArm64,
}

impl Platform {
    /// Detect the current platform
    pub fn current() -> Self {
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        return Platform::WindowsX64;

        #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
        return Platform::WindowsArm64;

        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        return Platform::MacOSX64;

        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        return Platform::MacOSArm64;

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        return Platform::LinuxX64;

        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        return Platform::LinuxArm64;

        // Default to Linux x64 for unknown platforms
        Platform::LinuxX64
    }

    /// Get the platform identifier for URLs
    pub fn identifier(&self) -> &str {
        match self {
            Platform::WindowsX64 => "windows-x64",
            Platform::WindowsArm64 => "windows-arm64",
            Platform::MacOSX64 => "darwin-x64",
            Platform::MacOSArm64 => "darwin-arm64",
            Platform::LinuxX64 => "linux-x64",
            Platform::LinuxArm64 => "linux-arm64",
        }
    }

    /// Get the file extension for archives
    pub fn archive_extension(&self) -> &str {
        match self {
            Platform::WindowsX64 | Platform::WindowsArm64 => "zip",
            Platform::MacOSX64 | Platform::MacOSArm64 | Platform::LinuxX64 | Platform::LinuxArm64 => {
                "tar.gz"
            }
        }
    }

    /// Get the URL key for config lookup (matches JSON keys)
    pub fn url_key(&self) -> String {
        match self {
            Platform::WindowsX64 => "windowsX64",
            Platform::WindowsArm64 => "windowsArm64",
            Platform::LinuxX64 => "linuxX64",
            Platform::LinuxArm64 => "linuxArm64",
            Platform::MacOSX64 => "macOSX64",
            Platform::MacOSArm64 => "macOSArm64",
        }.to_string()
    }
}

/// Runtime manifest with binary URLs and checksums
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RuntimeManifest {
    pub version: String,
    pub binaries: HashMap<String, BinaryInfo>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BinaryInfo {
    pub url: String,
    pub checksum: String,
    pub size: u64,
}

/// Download progress information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub step: DownloadStep,
    pub percent: u8,
    pub current_component: String,
    pub component_display: String,
    pub version: String,
    pub total_components: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    /// Non-fatal warning (e.g. an optional component like ngrok was skipped
    /// because the antivirus blocked it). Surfaced to the UI so the user can
    /// retry from Settings. `None` on normal progress events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// Download step
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStep {
    Downloading,
    Extracting,
    Installing,
    Complete,
    Error(String),
}

pub type ProgressCallback = Box<dyn Fn(DownloadProgress) + Send + Sync>;

/// Runtime binary downloader
pub struct RuntimeDownloader {
    base_url: String,
    platform: Platform,
    client: Client,
    package_selection: Option<PackageSelection>,
}

impl RuntimeDownloader {
    /// Create a new runtime downloader
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}. This usually means no TLS backend is available. Ensure the app was compiled with rustls-tls or native-tls enabled.", e))?;
        Ok(Self {
            base_url: "https://github.com".to_string(),
            platform: Platform::current(),
            client,
            package_selection: None,
        })
    }

    /// Create a new runtime downloader with custom package selection
    pub fn with_packages(package_selection: PackageSelection) -> Result<Self, String> {
        let client = Client::builder()
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}. This usually means no TLS backend is available. Ensure the app was compiled with rustls-tls or native-tls enabled.", e))?;
        Ok(Self {
            base_url: "https://github.com".to_string(),
            platform: Platform::current(),
            client,
            package_selection: Some(package_selection),
        })
    }

    /// Get the URL for a binary component from config
    fn get_binary_url(&self, component: BinaryComponent) -> String {
        // Use selected packages if available, otherwise fall back to default config
        if let Some(selection) = &self.package_selection {
            match component {
                BinaryComponent::Composer => {
                    if let Some(pkg) = get_composer_package(&selection.composer) {
                        return pkg.url;
                    }
                }
                // Only the CLI matching the selected PHP id: a mismatched version is never used.
                BinaryComponent::PhpCli => return self.php_cli_url(),
                BinaryComponent::Php => {
                    if let Some(pkg) = get_php_package(&selection.php) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::MySQL => {
                    if let Some(pkg) = get_mysql_package(&selection.mysql) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::MariaDB => {
                    if let Some(pkg) = get_mariadb_package(&selection.mariadb) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::PhpMyAdmin => {
                    if let Some(pkg) = get_phpmyadmin_package(&selection.phpmyadmin) {
                        return pkg.url;
                    }
                }
                BinaryComponent::PostgreSQL => {
                    if let Some(pkg) = get_postgresql_package(&selection.postgresql) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::Adminer => {
                    if let Some(pkg) = get_adminer_package(&selection.adminer) {
                        return pkg.url;
                    }
                }
                BinaryComponent::Ngrok => {
                    if let Some(pkg) = get_ngrok_package(&selection.ngrok) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::Node => {
                    if let Some(pkg) = get_node_package(&selection.node) {
                        return match self.platform {
                            Platform::WindowsX64 => pkg.windows_x64,
                            Platform::WindowsArm64 => pkg.windows_arm64,
                            Platform::MacOSX64 => pkg.macos_x64,
                            Platform::MacOSArm64 => pkg.macos_arm64,
                            Platform::LinuxX64 => pkg.linux_x64,
                            Platform::LinuxArm64 => pkg.linux_arm64,
                        };
                    }
                }
                BinaryComponent::Caddy => {
                    // Caddy doesn't have package selection, use default
                }
            }
        }

        // Fall back to default config
        let config = match get_config() {
            Some(c) => c,
            None => return String::new(),
        };

        match component {
            BinaryComponent::Caddy => {
                let version_info = config.binaries.caddy.versions.iter()
                    .find(|v| v.selected)
                    .or_else(|| config.binaries.caddy.versions.first())
                    .unwrap();
                match self.platform {
                    Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                    Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                    Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                    Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                    Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                    Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                }
            }
            BinaryComponent::Php => {
                let version_info = config.binaries.php.versions.iter()
                    .find(|v| v.selected)
                    .or_else(|| config.binaries.php.versions.first())
                    .unwrap();
                match self.platform {
                    Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                    Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                    Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                    Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                    Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                    Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                }
            }
            BinaryComponent::MySQL => {
                let version_info = config.binaries.mysql.versions.iter()
                    .find(|v| v.selected)
                    .or_else(|| config.binaries.mysql.versions.first())
                    .unwrap();
                match self.platform {
                    Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                    Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                    Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                    Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                    Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                    Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                }
            }
            BinaryComponent::MariaDB => {
                if let Some(mc) = &config.binaries.mariadb {
                    let version_info = mc.versions.iter()
                        .find(|v| v.selected)
                        .or_else(|| mc.versions.first())
                        .unwrap();
                    match self.platform {
                        Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                        Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                        Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                        Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                        Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                        Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                    }
                } else {
                    String::new()
                }
            }
            BinaryComponent::PhpMyAdmin => {
                let version_info = config.binaries.phpmyadmin.versions.iter()
                    .find(|v| v.selected)
                    .or_else(|| config.binaries.phpmyadmin.versions.first())
                    .unwrap();
                version_info.url.clone()
            }
            BinaryComponent::PostgreSQL => {
                if let Some(pc) = &config.binaries.postgresql {
                    let version_info = pc.versions.iter()
                        .find(|v| v.selected)
                        .or_else(|| pc.versions.first())
                        .unwrap();
                    match self.platform {
                        Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                        Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                        Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                        Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                        Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                        Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                    }
                } else {
                    String::new()
                }
            }
            BinaryComponent::Adminer => {
                if let Some(ac) = &config.binaries.adminer {
                    let version_info = ac.versions.iter()
                        .find(|v| v.selected)
                        .or_else(|| ac.versions.first())
                        .unwrap();
                    version_info.url.clone()
                } else {
                    String::new()
                }
            }
            BinaryComponent::Ngrok => {
                if let Some(nc) = &config.binaries.ngrok {
                    let version_info = nc.versions.iter()
                        .find(|v| v.selected)
                        .or_else(|| nc.versions.first())
                        .unwrap();
                    match self.platform {
                        Platform::WindowsX64 => version_info.urls.windows_x64.clone().unwrap_or_default(),
                        Platform::WindowsArm64 => version_info.urls.windows_arm64.clone().unwrap_or_default(),
                        Platform::MacOSX64 => version_info.urls.macos_x64.clone().unwrap_or_default(),
                        Platform::MacOSArm64 => version_info.urls.macos_arm64.clone().unwrap_or_default(),
                        Platform::LinuxX64 => version_info.urls.linux_x64.clone().unwrap_or_default(),
                        Platform::LinuxArm64 => version_info.urls.linux_arm64.clone().unwrap_or_default(),
                    }
                } else {
                    String::new()
                }
            }
            BinaryComponent::Composer => config.binaries.composer.as_ref()
                .and_then(|cc| cc.versions.iter().find(|v| v.selected).map(|v| v.url.clone()))
                .unwrap_or_default(),
            BinaryComponent::PhpCli => self.php_cli_url(),
            BinaryComponent::Node => config.binaries.node.as_ref()
                .and_then(|nc| nc.versions.iter().find(|v| v.selected).cloned())
                .and_then(|v| v.urls.for_key(&self.platform.url_key()))
                .unwrap_or_default(),
        }
    }

    /// The `php_cli` entry whose id equals the selected PHP id. No fallback to the
    /// default entry: a CLI of a different version than php-fpm must never be installed.
    fn php_cli_entry(&self) -> Option<VersionInfo> {
        let id = self.package_selection.as_ref().map(|s| s.php.clone())
            .unwrap_or_else(|| crate::runtime::packages::get_selected_package_ids().php);
        get_config()?.binaries.php_cli?.versions.into_iter().find(|v| v.id == id)
    }

    fn php_cli_url(&self) -> String {
        self.php_cli_entry()
            .and_then(|e| e.urls.for_key(&self.platform.url_key()))
            .unwrap_or_default()
    }

    /// Extract file extension from URL
    fn get_extension_from_url(url: &str) -> String {
        // Get the filename from the URL
        if let Some(filename) = url.split('/').last() {
            // Check for .tar.gz first (compound extension). .tgz is the same
            // gzip-compressed tar (ngrok ships Linux/macOS builds as .tgz).
            if filename.ends_with(".tar.gz") || filename.ends_with(".tgz") {
                return "tar.gz".to_string();
            }
            // Otherwise get the extension after the last dot
            if let Some(ext) = filename.split('.').last() {
                return ext.to_string();
            }
        }
        // Default to zip if we can't determine
        "zip".to_string()
    }

    /// Download a single binary component: the configured (mirror) URL first, then
    /// the upstream fallback URL if the mirror fails for any reason (network, HTTP,
    /// wrong file type, checksum). Both must match the same checksum.
    async fn download_component(
        &self,
        component: BinaryComponent,
        dest_dir: &Path,
        progress_cb: &ProgressCallback,
        current: u8,
        total: u8,
    ) -> Result<PathBuf, String> {
        let url = self.get_binary_url(component);
        match self.download_component_from(component, &url, dest_dir, progress_cb, current, total).await {
            Ok(path) => Ok(path),
            Err(e) => match self.get_fallback_url(&component).filter(|f| !f.is_empty() && *f != url) {
                Some(fallback) => {
                    tracing::warn!("{} download failed ({}); trying upstream {}", component.name(), e, fallback);
                    self.download_component_from(component, &fallback, dest_dir, progress_cb, current, total)
                        .await
                        .map_err(|e2| format!("{}\n\nUpstream fallback also failed: {}", e, e2))
                }
                None => Err(e),
            },
        }
    }

    async fn download_component_from(
        &self,
        component: BinaryComponent,
        url: &str,
        dest_dir: &Path,
        progress_cb: &ProgressCallback,
        _current: u8,
        total: u8,
    ) -> Result<PathBuf, String> {
        let url = url.to_string();
        let extension = Self::get_extension_from_url(&url);

        tracing::debug!("Platform: {:?}", self.platform);
        tracing::info!("Downloading {} from: {}", component.name(), url);
        tracing::debug!("Full URL ({} chars): {}", url.len(), url);

        if url.is_empty() {
            let config_loaded = crate::runtime::packages::get_config().is_some();
            let runtime_dir = self.get_runtime_dir().map(|p| p.display().to_string()).unwrap_or_else(|e| e);
            let exe_path = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|e| format!("ERROR: {}", e));
            let version = env!("CARGO_PKG_VERSION");
            return Err(format!(
                "No download URL configured for {} on platform {:?}.\n\
                 App version: {}\n\
                 Config loaded: {}\n\
                 Exe path: {}\n\
                 Runtime dir: {}\n\
                 OS: {} / {}\n\
                 \n\
                 This usually means runtime-config.json was not found or failed to parse.",
                component.name(), self.platform, version, config_loaded, exe_path, runtime_dir,
                std::env::consts::OS, std::env::consts::ARCH
            ));
        }

        // Set platform-appropriate User-Agent
        let user_agent = match self.platform {
            Platform::LinuxX64 | Platform::LinuxArm64 => "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            Platform::MacOSX64 | Platform::MacOSArm64 => "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            Platform::WindowsX64 | Platform::WindowsArm64 => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        };

        // MySQL downloads require specific headers to bypass their gateway
        let mut request = self.client.get(&url)
            .header("User-Agent", user_agent);

        // Add Referer header for MySQL downloads (required by dev.mysql.com gateway)
        if component == BinaryComponent::MySQL && url.contains("dev.mysql.com") {
            request = request.header("Referer", "https://dev.mysql.com/downloads/mysql/")
                .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8");
        }

        let mut response = request
            .send()
            .await
            .map_err(|e| {
                let is_tls = e.is_connect() || e.to_string().contains("tls") || e.to_string().contains("certificate") || e.to_string().contains("builder");
                if is_tls {
                    format!(
                        "Failed to fetch {} (TLS/HTTPS error): {}\n\
                         Platform: {:?}\n\
                         URL: {}\n\
                         \n\
                         This is a TLS/HTTPS connection error. The app needs a TLS library to download binaries.\n\
                         Ensure reqwest was compiled with the 'rustls-tls' or 'native-tls' feature enabled.",
                        component.name(), e, self.platform, url
                    )
                } else {
                    format!(
                        "Failed to fetch {}: {}\nPlatform: {:?}\nURL: {}",
                        component.name(), e, self.platform, url
                    )
                }
            })?;

        // Check status code
        let status = response.status();
        if !status.is_success() {
            return Err(format!(
                "HTTP error {}: Failed to download {}\nURL: {}",
                status.as_u16(),
                component.name(),
                url
            ));
        }

        // Get final URL after redirects
        let final_url = response.url().clone();
        if final_url.as_str() != url {
            tracing::info!("Redirected: {} -> {}", url, final_url);
        }

        // Check content type
        if let Some(content_type) = response.headers().get("content-type") {
            if let Ok(ct) = content_type.to_str() {
                if ct.contains("text/html") {
                    return Err(format!(
                        "Server returned HTML instead of binary. URL may be incorrect: {}",
                        final_url
                    ));
                }
            }
        }

        let total_bytes = response.content_length().unwrap_or(0);
        let version = self.get_component_version(&component);
        let file_path = dest_dir.join(format!(
            "{}-{}.{}",
            component.binary_name(),
            version,
            extension
        ));

        // Create parent directory if it doesn't exist
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        let mut file = File::create(&file_path)
            .map_err(|e| format!("Failed to create file: {}", e))?;

        // Stream the body in chunks so we can report real download progress
        // (bytes() downloads the whole file before returning, so the bar never
        // moved). Accumulate into a buffer too — the magic-byte and checksum
        // checks below need the full contents.
        let mut bytes: Vec<u8> = Vec::with_capacity(total_bytes as usize);
        let mut received: u64 = 0;
        let mut last_emit: u64 = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("Failed to download {}: {}", component.name(), e))?
        {
            bytes.extend_from_slice(&chunk);
            received += chunk.len() as u64;

            // Throttle to ~every 256 KB so we don't flood the UI event loop.
            if received - last_emit >= 262_144 {
                last_emit = received;
                let percent = if total_bytes > 0 {
                    ((received as f64 / total_bytes as f64) * 100.0).min(100.0) as u8
                } else {
                    0
                };
                progress_cb(DownloadProgress {
                    step: DownloadStep::Downloading,
                    percent,
                    current_component: component.name().to_string(),
                    component_display: component.display_name(),
                    version: version.clone(),
                    total_components: total,
                    downloaded_bytes: received,
                    total_bytes,
                    warning: None,
                });
            }
        }

        // Verify the file is valid by checking magic bytes
        if bytes.len() < 4 {
            return Err(format!(
                "Downloaded file is too small ({} bytes) to be a valid archive",
                bytes.len()
            ));
        }

        // Check if it's a ZIP file (starts with PK)
        let is_zip = bytes[0] == 0x50 && bytes[1] == 0x4B;
        // Check if it's gzip (starts with 0x1f 0x8b)
        let is_gzip = bytes[0] == 0x1f && bytes[1] == 0x8b;

        if extension == "zip" && !is_zip {
            return Err(format!(
                "Expected ZIP file but downloaded file doesn't have ZIP magic bytes. URL may have redirected to HTML page."
            ));
        }

        if (extension == "gz" || extension == "tar.gz") && !is_gzip {
            return Err(format!(
                "Expected gzip file but downloaded file doesn't have gzip magic bytes."
            ));
        }

        let downloaded_bytes = bytes.len() as u64;
        file.write_all(&bytes)
            .map_err(|e| format!("Failed to write to file: {}", e))?;

        // Verify checksum if available
        if let Some(expected_checksum) = self.get_expected_checksum(&component, &url) {
            let actual_checksum = self.calculate_checksum_from_bytes(&bytes)
                .map_err(|e| format!("Failed to calculate checksum: {}", e))?;

            if actual_checksum.to_lowercase() != expected_checksum.to_lowercase() {
                return Err(format!(
                    "Checksum verification failed for {}.\nExpected: {}\nActual: {}\n\nThe downloaded file may be corrupted or tampered with.",
                    component.name(),
                    expected_checksum,
                    actual_checksum
                ));
            }
            tracing::info!("Checksum verified for {}: {}", component.name(), actual_checksum);
        } else {
            tracing::warn!("No checksum configured for {} — integrity not verified", component.name());
        }

        let percent = if total_bytes > 0 {
            ((downloaded_bytes as f64 / total_bytes as f64) * 100.0) as u8
        } else {
            100
        };

        progress_cb(DownloadProgress {
            step: DownloadStep::Downloading,
            percent,
            current_component: component.name().to_string(),
            component_display: component.display_name(),
            version: self.get_component_version(&component),
            total_components: total,
            downloaded_bytes,
            total_bytes,
            warning: None,
        });

        Ok(file_path)
    }

    /// Calculate SHA256 checksum of a file
    fn calculate_checksum(&self, path: &Path) -> Result<String, String> {
        let mut file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 8192];

        loop {
            let n = file
                .read(&mut buffer)
                .map_err(|e| format!("Failed to read file: {}", e))?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }

        Ok(hex::encode(hasher.finalize()))
    }

    /// Calculate SHA256 checksum from bytes
    fn calculate_checksum_from_bytes(&self, bytes: &[u8]) -> Result<String, String> {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(hex::encode(hasher.finalize()))
    }

    /// Get the expected checksum for a component based on current platform
    fn get_expected_checksum(&self, component: &BinaryComponent, _url: &str) -> Option<String> {
        let config = get_config()?;
        let platform_key = self.platform.url_key();

        match component {
            BinaryComponent::Php | BinaryComponent::MySQL | BinaryComponent::MariaDB | BinaryComponent::Caddy | BinaryComponent::PostgreSQL | BinaryComponent::Ngrok | BinaryComponent::Node => {
                let version_info: Box<dyn Iterator<Item = &VersionInfo>> = match component {
                    BinaryComponent::Caddy => Box::new(config.binaries.caddy.versions.iter()),
                    BinaryComponent::Php => Box::new(config.binaries.php.versions.iter()),
                    BinaryComponent::MySQL => Box::new(config.binaries.mysql.versions.iter()),
                    BinaryComponent::MariaDB => {
                        match &config.binaries.mariadb {
                            Some(mc) => Box::new(mc.versions.iter()),
                            None => return None,
                        }
                    }
                    BinaryComponent::PostgreSQL => {
                        match &config.binaries.postgresql {
                            Some(pc) => Box::new(pc.versions.iter()),
                            None => return None,
                        }
                    }
                    BinaryComponent::Ngrok => {
                        match &config.binaries.ngrok {
                            Some(nc) => Box::new(nc.versions.iter()),
                            None => return None,
                        }
                    }
                    BinaryComponent::Node => {
                        match &config.binaries.node {
                            Some(nc) => Box::new(nc.versions.iter()),
                            None => return None,
                        }
                    }
                    _ => return None,
                };

                // Determine which version ID to look for based on package selection
                let target_id = if let Some(ref selection) = self.package_selection {
                    match component {
                        BinaryComponent::Php => Some(selection.php.as_str()),
                        BinaryComponent::MySQL => Some(selection.mysql.as_str()),
                        BinaryComponent::MariaDB => Some(selection.mariadb.as_str()),
                        BinaryComponent::PostgreSQL => Some(selection.postgresql.as_str()),
                        BinaryComponent::Ngrok => Some(selection.ngrok.as_str()),
                        BinaryComponent::Node => Some(selection.node.as_str()),
                        _ => None,
                    }
                } else {
                    None
                };

                for version in version_info {
                    if target_id.is_some() && version.id == target_id.unwrap() {
                        // Use the package selection
                        return match platform_key.as_str() {
                            "windowsX64" => version.checksums.windows_x64.clone(),
                            "windowsArm64" => version.checksums.windows_arm64.clone(),
                            "linuxX64" => version.checksums.linux_x64.clone(),
                            "linuxArm64" => version.checksums.linux_arm64.clone(),
                            "macOSX64" => version.checksums.macos_x64.clone(),
                            "macOSArm64" => version.checksums.macos_arm64.clone(),
                            _ => None,
                        };
                    } else if target_id.is_none() && version.selected {
                        // Fall back to selected flag
                        return match platform_key.as_str() {
                            "windowsX64" => version.checksums.windows_x64.clone(),
                            "windowsArm64" => version.checksums.windows_arm64.clone(),
                            "linuxX64" => version.checksums.linux_x64.clone(),
                            "linuxArm64" => version.checksums.linux_arm64.clone(),
                            "macOSX64" => version.checksums.macos_x64.clone(),
                            "macOSArm64" => version.checksums.macos_arm64.clone(),
                            _ => None,
                        };
                    }
                }
                None
            }
            // Single-file components: the chosen version's checksum (it used to
            // always take the default's, so picking a non-default version failed).
            BinaryComponent::PhpMyAdmin | BinaryComponent::Adminer | BinaryComponent::Composer => {
                self.single_file_entry(&config, component)?.checksum
            }
            BinaryComponent::PhpCli => {
                let c = self.php_cli_entry()?.checksums;
                match platform_key.as_str() {
                    "linuxX64" => c.linux_x64,
                    "linuxArm64" => c.linux_arm64,
                    "macOSX64" => c.macos_x64,
                    "macOSArm64" => c.macos_arm64,
                    _ => None,
                }
            }
        }
    }

    /// Config entry a single-file component (phpMyAdmin/Adminer) download targets:
    /// the package selection's id, else the `selected` default.
    fn single_file_entry(
        &self,
        config: &crate::runtime::packages::RuntimeConfig,
        component: &BinaryComponent,
    ) -> Option<crate::runtime::packages::VersionInfoSingleUrl> {
        let (versions, id) = match component {
            BinaryComponent::PhpMyAdmin => (
                &config.binaries.phpmyadmin.versions,
                self.package_selection.as_ref().map(|s| s.phpmyadmin.clone()),
            ),
            BinaryComponent::Adminer => (
                &config.binaries.adminer.as_ref()?.versions,
                self.package_selection.as_ref().map(|s| s.adminer.clone()),
            ),
            BinaryComponent::Composer => (
                &config.binaries.composer.as_ref()?.versions,
                self.package_selection.as_ref().map(|s| s.composer.clone()),
            ),
            _ => return None,
        };
        versions.iter()
            .find(|v| id.as_deref() == Some(v.id.as_str()))
            .or_else(|| versions.iter().find(|v| v.selected))
            .cloned()
    }

    /// Upstream fallback URL for the version/platform this download targets.
    fn get_fallback_url(&self, component: &BinaryComponent) -> Option<String> {
        let config = get_config()?;
        if matches!(component, BinaryComponent::PhpMyAdmin | BinaryComponent::Adminer | BinaryComponent::Composer) {
            return self.single_file_entry(&config, component)?.fallback_url;
        }
        if *component == BinaryComponent::PhpCli {
            return self.php_cli_entry()?.fallback_urls?.for_key(&self.platform.url_key());
        }
        let (versions, id) = match component {
            BinaryComponent::Caddy => (Some(&config.binaries.caddy), None),
            BinaryComponent::Php => (Some(&config.binaries.php), self.package_selection.as_ref().map(|s| s.php.clone())),
            BinaryComponent::MySQL => (Some(&config.binaries.mysql), self.package_selection.as_ref().map(|s| s.mysql.clone())),
            BinaryComponent::MariaDB => (config.binaries.mariadb.as_ref(), self.package_selection.as_ref().map(|s| s.mariadb.clone())),
            BinaryComponent::PostgreSQL => (config.binaries.postgresql.as_ref(), self.package_selection.as_ref().map(|s| s.postgresql.clone())),
            BinaryComponent::Ngrok => (config.binaries.ngrok.as_ref(), self.package_selection.as_ref().map(|s| s.ngrok.clone())),
            BinaryComponent::Node => (config.binaries.node.as_ref(), self.package_selection.as_ref().map(|s| s.node.clone())),
            _ => return None,
        };
        let versions = &versions?.versions;
        let entry = versions.iter()
            .find(|v| id.as_deref() == Some(v.id.as_str()))
            .or_else(|| versions.iter().find(|v| v.selected))?;
        entry.fallback_urls.as_ref()?.for_key(&self.platform.url_key())
    }

    /// Append antivirus-quarantine guidance to an error when Windows Defender
    /// blocked a file. Defender flags ngrok (and sometimes its archive) as
    /// "potentially unwanted software" (PUA) — os error 225,
    /// "file contains a virus or potentially unwanted software". ngrok is a
    /// legitimate tunneling tool that AV engines frequently misidentify, so this
    /// is almost always a false positive. The app cannot bypass Defender; this
    /// turns the cryptic OS error into actionable instructions.
    fn maybe_av_hint(base: String, path: &Path, e: &std::io::Error) -> String {
        let flagged = e.raw_os_error() == Some(225)
            || e.to_string().to_lowercase().contains("virus")
            || e.to_string().to_lowercase().contains("unwanted software");
        if !flagged {
            return base;
        }

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("the file");
        let temp_dir = std::env::temp_dir().join("campp-download");
        let runtime_dir = crate::runtime::locator::get_app_data_paths()
            .map(|p| p.runtime_dir.display().to_string())
            .unwrap_or_else(|_| "the CAMPP runtime folder".to_string());

        format!(
            "{base}\n\n\
             Antivirus notice: your antivirus (likely Windows Defender) blocked {name} because it \
             flagged it as \"potentially unwanted software\". ngrok is a legitimate tunneling tool \
             that AV engines frequently misidentify — this is almost always a false positive, not a \
             real infection.\n\n\
             To install ngrok, exclude the CAMPP folders from real-time scanning, then retry:\n  \
             • {temp_dir}\n  • {runtime_dir}\n\n\
             Run this in an elevated PowerShell, then retry the install:\n  \
             Add-MpPreference -ExclusionPath \"{temp_dir}\"; Add-MpPreference -ExclusionPath \"{runtime_dir}\"\n\n\
             (Or temporarily disable real-time protection during install.)",
            base = base,
            name = name,
            temp_dir = temp_dir.display(),
            runtime_dir = runtime_dir,
        )
    }

    /// Extract a ZIP archive
    pub(crate) fn extract_zip(&self, archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
        let file = File::open(archive_path).map_err(|e| Self::maybe_av_hint(format!("Failed to open archive: {}", e), archive_path, &e))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Failed to read ZIP: {}", e))?;
        // Symlinks are created after every regular file, so no later entry can be
        // written through a link to somewhere outside dest_dir.
        #[cfg_attr(not(unix), allow(unused_mut, unused_variables))]
        let mut symlinks: Vec<(PathBuf, String)> = Vec::new();

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("Failed to get file: {}", e))?;
            let outpath = dest_dir.join(file.enclosed_name().ok_or("Invalid path")?);

            if file.is_symlink() {
                // Only CAMPP backups made on macOS/Linux contain links. Windows can't
                // create them without admin rights, so they're skipped there.
                #[cfg(unix)]
                {
                    let mut target = String::new();
                    io::Read::read_to_string(&mut file, &mut target)
                        .map_err(|e| format!("Failed to read link: {}", e))?;
                    symlinks.push((outpath, target));
                }
                continue;
            }

            if file.name().ends_with('/') {
                fs::create_dir_all(&outpath)
                    .map_err(|e| format!("Failed to create directory: {}", e))?;
            } else {
                if let Some(parent) = outpath.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed to create parent directory: {}", e))?;
                }
                let mut outfile = create_file_with_retry(&outpath)?;
                io::copy(&mut file, &mut outfile)
                    .map_err(|e| format!("Failed to write file: {}", e))?;

                // Unix: restore the mode stored in the zip (backups keep it), then make
                // sure known runtime binaries are executable either way.
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Some(mode) = file.unix_mode().map(|m| m & 0o7777).filter(|m| *m != 0) {
                        fs::set_permissions(&outpath, fs::Permissions::from_mode(mode))
                            .map_err(|e| format!("Failed to set permissions: {}", e))?;
                    }
                    if is_executable(&file.name()) {
                        let mut perms = fs::metadata(&outpath)
                            .map_err(|e| format!("Failed to get metadata: {}", e))?
                            .permissions();
                        perms.set_mode(0o755);
                        fs::set_permissions(&outpath, perms)
                            .map_err(|e| format!("Failed to set permissions: {}", e))?;
                    }
                }
            }
        }

        #[cfg(unix)]
        for (link, target) in symlinks {
            if let Some(parent) = link.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Failed to create parent directory: {}", e))?;
            }
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(&target, &link)
                .map_err(|e| format!("Failed to create link {}: {}", link.display(), e))?;
        }

        Ok(())
    }

    /// Extract a tar.gz archive
    fn extract_tar_gz(&self, archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
        use flate2::read::GzDecoder;

        let file = File::open(archive_path).map_err(|e| Self::maybe_av_hint(format!("Failed to open archive: {}", e), archive_path, &e))?;
        let decoder = GzDecoder::new(file);
        let mut archive = tar::Archive::new(decoder);

        extract_tar_entries(&mut archive, dest_dir, archive_path)?;

        Self::set_binary_permissions(dest_dir);
        Ok(())
    }

    fn extract_tar_xz(&self, archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
        use xz2::read::XzDecoder;

        let file = File::open(archive_path).map_err(|e| Self::maybe_av_hint(format!("Failed to open archive: {}", e), archive_path, &e))?;
        let decoder = XzDecoder::new(file);
        let mut archive = tar::Archive::new(decoder);

        extract_tar_entries(&mut archive, dest_dir, archive_path)?;

        Self::set_binary_permissions(dest_dir);
        Ok(())
    }

    fn set_binary_permissions(dest_dir: &Path) {
        // Delegates to the shared self-heal routine in the locator module so the
        // exact same execute-bit logic runs both after extraction (here) and at
        // runtime init (so pre-existing installs are fixed without re-download).
        crate::runtime::locator::ensure_runtime_executables(dest_dir);
    }

    /// Download and install all runtime binaries
    pub async fn download_all(
        &self,
        progress_cb: ProgressCallback,
    ) -> Result<Vec<PathBuf>, String> {
        self.download_all_impl(progress_cb, &[]).await
    }

    /// Download and install runtime binaries with option to skip existing components
    pub async fn download_all_with_skip(
        &self,
        progress_cb: ProgressCallback,
        skip_list: &[&str],
    ) -> Result<Vec<PathBuf>, String> {
        self.download_all_impl(progress_cb, skip_list).await
    }

    async fn download_all_impl(
        &self,
        progress_cb: ProgressCallback,
        skip_list: &[&str],
    ) -> Result<Vec<PathBuf>, String> {
        // Kill any lingering service processes that may lock files in the runtime dir
        kill_runtime_processes();
        // Clean up any stale temp downloads
        let temp_dir = std::env::temp_dir().join("campp-download");
        let _ = fs::remove_dir_all(&temp_dir);

        // Linux: MariaDB; macOS: MySQL; Windows: the user's choice
        let active_db = match crate::runtime::packages::active_db_engine() {
            crate::runtime::packages::DbEngine::MariaDb => BinaryComponent::MariaDB,
            crate::runtime::packages::DbEngine::MySql => BinaryComponent::MySQL,
        };
        // Windows can hold both engines. A targeted install of the inactive one
        // (skip list excludes it but includes the active one) downloads it;
        // a full install only ever fetches the active engine.
        let db_component = db_for_download(cfg!(target_os = "windows"), active_db, skip_list);

        // Build the effective download list with the skip logic applied once.
        // Caddy and PHP are required: they are only skipped when already
        // installed, so a skip list can never leave the stack without them.
        // Every other component (including the DB and phpMyAdmin) is optional
        // and is dropped when present in the skip list. This is what lets the
        // Settings "reinstall" flow target a single component.
        let installed = self.get_installed_components();
        let candidates = [
            BinaryComponent::Caddy,
            BinaryComponent::Php,
            db_component,
            BinaryComponent::PhpMyAdmin,
            BinaryComponent::PostgreSQL,
            BinaryComponent::Adminer,
            BinaryComponent::Ngrok,
            BinaryComponent::Composer,
            BinaryComponent::Node,
        ];
        let to_download: Vec<BinaryComponent> = candidates
            .into_iter()
            .filter(|c| {
                let required = matches!(c, BinaryComponent::Caddy | BinaryComponent::Php)
                    && !installed.contains_key(c.binary_name());
                required || (!skip_list.contains(&c.binary_name())
                    && (*c != BinaryComponent::Node || node_targeted(skip_list)))
            })
            .collect();

        // Linux/macOS: the command-line PHP comes with PHP, same version (FR-004). Only
        // when a php_cli entry matches the selected PHP; never a mismatched one.
        let mut to_download = to_download;
        if !cfg!(target_os = "windows") {
            if let Some(pos) = to_download.iter().position(|c| *c == BinaryComponent::Php) {
                if self.php_cli_url().is_empty() {
                    tracing::warn!("no command-line PHP for the selected PHP on {:?}", self.platform);
                } else {
                    to_download.insert(pos + 1, BinaryComponent::PhpCli);
                }
            }
        }

        let total = to_download.len() as u8;
        // Number of *optional* (non-Caddy/PHP) components being installed this
        // run. Used to decide whether a blocked ngrok should be non-fatal: only
        // when it is not the user's sole targeted component (i.e. a bulk install
        // rather than a targeted reinstall of ngrok alone).
        let optional_targeted = to_download
            .iter()
            .filter(|c| !matches!(c, BinaryComponent::Caddy | BinaryComponent::Php | BinaryComponent::PhpCli))
            .count();

        // Create temp directory for downloads
        let temp_dir = std::env::temp_dir().join("campp-download");
        fs::create_dir_all(&temp_dir)
            .map_err(|e| format!("Failed to create temp directory: {}", e))?;

        let mut downloaded_files = Vec::new();
        // Accumulated non-fatal warning (e.g. ngrok skipped by antivirus).
        let mut install_warning: Option<String> = None;

        for (i, component) in to_download.iter().enumerate() {
            let current = (i + 1) as u8;

            match self
                .process_component(*component, &temp_dir, &progress_cb, current, total)
                .await
            {
                Ok(path) => downloaded_files.push(path),
                Err(e) => {
                    // ngrok is a known antivirus false-positive (Defender flags
                    // it as "potentially unwanted software", os error 225). In a
                    // bulk install (more than one optional component targeted), a
                    // blocked ngrok must not abort the core stack — record a
                    // warning and continue. When ngrok is the user's sole
                    // targeted optional component (a reinstall), stay fatal so
                    // the caller can surface the error and offer a retry.
                    if *component == BinaryComponent::Ngrok && optional_targeted > 1 {
                        tracing::warn!(
                            "Optional component ngrok failed, skipping (non-fatal): {}",
                            e
                        );
                        install_warning = Some(
                            "ngrok was skipped — your antivirus blocked the download. \
                             You can retry it from Settings → Components."
                                .to_string(),
                        );
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        // Create all application directories (config, logs, mysql/data, projects)
        if let Ok(app_paths) = get_app_data_paths() {
            if let Err(e) = app_paths.ensure_directories() {
                tracing::warn!("Failed to create app directories: {}", e);
            }
        }

        progress_cb(DownloadProgress {
            step: DownloadStep::Complete,
            percent: 100,
            current_component: "All".to_string(),
            component_display: "All Components".to_string(),
            version: String::new(),
            total_components: total,
            downloaded_bytes: 0,
            total_bytes: 0,
            warning: install_warning,
        });

        // Keep temp files for user to access if needed
        // Uncomment to cleanup: let _ = fs::remove_dir_all(temp_dir);

        Ok(downloaded_files)
    }

    /// Download, verify, extract, and install a single component. Returns the
    /// downloaded archive path on success. Extracted from the
    /// `download_all_impl` loop so the caller can decide whether an error is
    /// fatal (see the ngrok non-fatal branch above).
    async fn process_component(
        &self,
        component: BinaryComponent,
        temp_dir: &Path,
        progress_cb: &ProgressCallback,
        current: u8,
        total: u8,
    ) -> Result<PathBuf, String> {
        // Download (checksum is verified inside download_component)
        let downloaded_path = self
            .download_component(component, temp_dir, progress_cb, current, total)
            .await?;

        progress_cb(DownloadProgress {
            step: DownloadStep::Extracting,
            percent: 0,
            current_component: component.name().to_string(),
            component_display: component.display_name(),
            version: self.get_component_version(&component),
            total_components: total,
            downloaded_bytes: 0,
            total_bytes: 0,
            warning: None,
        });

        let runtime_dir = self.get_runtime_dir()?;
        fs::create_dir_all(&runtime_dir)
            .map_err(|e| format!("Failed to create runtime directory: {}", e))?;

        // These unpack into a versioned folder (postgresql-18.6.0-...). Remove older ones
        // first: the locator takes the first match, so a leftover old version could keep
        // running after a reinstall to another version. Data lives outside runtime/.
        if let Some(prefix) = versioned_dir_prefix(component) {
            Self::remove_versioned_dirs(&runtime_dir, prefix)?;
        }
        // Node: other lines stay installed (switchable); only this line's older patch goes.
        if component == BinaryComponent::Node {
            let major = self.get_component_version(&component).split('.').next().unwrap_or_default().to_string();
            if !major.is_empty() {
                Self::remove_versioned_dirs(&runtime_dir, &format!("node-v{major}."))?;
            }
        }

        // Determine extraction method based on file extension
        let extension = downloaded_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let is_tar_gz = downloaded_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.ends_with(".tar.gz"))
            .unwrap_or(false);

        let is_tar_xz = downloaded_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.ends_with(".tar.xz"))
            .unwrap_or(false);

        if is_tar_gz || extension == "gz" {
            self.extract_tar_gz(&downloaded_path, &runtime_dir)?;
            // static-php CLI tarball holds a single `php`; tar extraction drops the exec bit
            if component == BinaryComponent::PhpCli {
                crate::runtime::locator::ensure_executable(&runtime_dir.join("php"));
            }
        } else if is_tar_xz || extension == "xz" {
            self.extract_tar_xz(&downloaded_path, &runtime_dir)?;
        } else if extension == "zip" {
            self.extract_zip(&downloaded_path, &runtime_dir)?;
        } else if extension == "php" || extension == "phar" {
            // Single PHP file (e.g., Adminer) — copy to component directory
            let component_dir = runtime_dir.join(component.binary_name());
            fs::create_dir_all(&component_dir)
                .map_err(|e| format!("Failed to create {} directory: {}", component.name(), e))?;
            let dest_path = component_dir.join(downloaded_path.file_name().unwrap_or_default());
            fs::copy(&downloaded_path, &dest_path)
                .map_err(|e| format!("Failed to copy {}: {}", component.name(), e))?;
            // Also create a generic adminer.php for easy routing
            if component == BinaryComponent::Adminer {
                let generic_dest = component_dir.join("adminer.php");
                let _ = fs::copy(&downloaded_path, &generic_dest);
            }
            // Fixed name the terminal launchers point at, whatever the version
            if component == BinaryComponent::Composer {
                fs::copy(&downloaded_path, component_dir.join("composer.phar"))
                    .map_err(|e| format!("Failed to copy composer.phar: {}", e))?;
            }
        } else if extension.is_empty() {
            // Bare binary - copy directly to runtime directory
            let binary_name = downloaded_path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("Invalid binary name")?;

            let dest_path = runtime_dir.join(binary_name);
            fs::copy(&downloaded_path, &dest_path)
                .map_err(|e| format!("Failed to copy binary: {}", e))?;

            // Set executable permission on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&dest_path)
                    .map_err(|e| format!("Failed to get metadata: {}", e))?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&dest_path, perms)
                    .map_err(|e| format!("Failed to set permissions: {}", e))?;
            }
        } else {
            return Err(format!("Unsupported archive format: {}", extension));
        }

        // Create marker file to indicate component was installed with version
        let version = self.get_component_version(&component);
        let marker_file = runtime_dir.join(format!("{}_installed.txt", component.binary_name()));
        if let Some(parent) = marker_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&marker_file, format!("version={}\ninstalled_at={:?}", version, std::time::SystemTime::now()))
            .map_err(|e| format!("Failed to create marker file: {}", e))?;

        Ok(downloaded_path)
    }

    /// Get the runtime directory
    pub fn get_runtime_dir(&self) -> Result<PathBuf, String> {
        Ok(crate::runtime::locator::base_dir()?.join("runtime"))
    }

    /// Check if runtime binaries are already installed
    pub fn is_installed(&self) -> bool {
        let runtime_dir = match self.get_runtime_dir() {
            Ok(dir) => dir,
            Err(_) => return false,
        };

        // Check for marker files created during simulation or actual binaries
        let caddy_marker = runtime_dir.join("caddy_installed.txt");
        let php_marker = runtime_dir.join("php_installed.txt");
        let mysql_marker = runtime_dir.join("mysql_installed.txt");
        let mariadb_marker = runtime_dir.join("mariadb_installed.txt");
        let phpmyadmin_marker = runtime_dir.join("phpmyadmin_installed.txt");

        // Also check for actual binaries
        #[cfg(target_os = "windows")]
        let bin_check = {
            let caddy_exe = runtime_dir.join("caddy").join("caddy.exe");
            let php_exe = runtime_dir.join("php").join("php.exe");
            let mysql_exe = runtime_dir.join("mysql").join("bin").join("mysqld.exe");
            let mariadb_exe = runtime_dir.join("mariadb").join("bin").join("mariadbd.exe");
            caddy_exe.exists() || php_exe.exists() || mysql_exe.exists() || mariadb_exe.exists()
        };
        #[cfg(not(target_os = "windows"))]
        let bin_check = {
            let caddy_bin = runtime_dir.join("caddy");
            let php_fpm = runtime_dir.join("php-fpm");
            let php_cgi = runtime_dir.join("php-cgi");
            let mysql_bin = runtime_dir.join("mysql").join("bin").join("mysqld");
            let mariadbd_bin = runtime_dir.join("mariadb").join("bin").join("mariadbd");
            caddy_bin.exists() || php_fpm.exists() || php_cgi.exists()
                || mysql_bin.exists() || mariadbd_bin.exists()
        };

        caddy_marker.exists() || php_marker.exists() || mysql_marker.exists()
            || mariadb_marker.exists() || phpmyadmin_marker.exists() || bin_check
    }

    /// Check which components are already installed with their versions
    pub fn get_installed_components(&self) -> std::collections::HashMap<String, String> {
        let mut installed = std::collections::HashMap::new();
        let runtime_dir = match self.get_runtime_dir() {
            Ok(dir) => dir,
            Err(_) => return installed,
        };

        for component in ["caddy", "php", "mysql", "mariadb", "phpmyadmin", "postgresql", "adminer", "ngrok", "composer", "node"] {
            let marker_file = runtime_dir.join(format!("{}_installed.txt", component));
            if let Ok(content) = fs::read_to_string(&marker_file) {
                // Parse version from format: "version=1.2.3\ninstalled_at=..."
                for line in content.lines() {
                    if let Some(version) = line.strip_prefix("version=") {
                        installed.insert(component.to_string(), version.to_string());
                        break;
                    }
                }
            }
        }

        installed
    }

    /// Uninstall a specific component by removing its marker file and binary files
    pub fn uninstall_component(&self, component: &str) -> Result<(), String> {
        let valid_components = ["caddy", "php", "mysql", "mariadb", "phpmyadmin", "postgresql", "adminer", "ngrok", "composer", "node"];
        if !valid_components.contains(&component) {
            return Err(format!("Invalid component: {}", component));
        }

        let runtime_dir = self.get_runtime_dir()?;

        // Remove marker file
        let marker = runtime_dir.join(format!("{}_installed.txt", component));
        if marker.exists() {
            fs::remove_file(&marker)
                .map_err(|e| format!("Failed to remove marker file: {}", e))?;
        }

        // Remove binary files/directories
        match component {
            "caddy" => {
                Self::remove_entries(&runtime_dir, &["caddy"])?;
            }
            "php" => {
                // Versioned dirs (php-8.4.16-Win32-vs17-x64), buildroot, php/, standalone binaries
                let mut removed = Self::remove_entries(&runtime_dir, &["php"])?;
                removed |= Self::remove_versioned_dirs(&runtime_dir, "php-")?;
                // Static-php buildroot
                let buildroot = runtime_dir.join("buildroot");
                if buildroot.exists() {
                    fs::remove_dir_all(&buildroot)
                        .map_err(|e| format!("Failed to remove buildroot: {}", e))?;
                    removed = true;
                }
                // Standalone binaries
                for name in ["php-fpm", "php-cgi", "php-fpm.exe", "php-cgi.exe", "php.exe"] {
                    let p = runtime_dir.join(name);
                    if p.exists() {
                        let _ = fs::remove_file(&p);
                    }
                }
                if !removed {
                    // Also try php/ directory
                    let php_dir = runtime_dir.join("php");
                    if php_dir.exists() {
                        fs::remove_dir_all(&php_dir)
                            .map_err(|e| format!("Failed to remove php dir: {}", e))?;
                    }
                }
            }
            "mysql" | "mariadb" => Self::remove_db_engine(&runtime_dir, component)?,
            // Every installed Node.js version
            "node" => {
                Self::remove_versioned_dirs(&runtime_dir, "node-v")?;
            }
            // runtime/composer/ only; PHP (and its CLI at runtime/php) stay
            "composer" => {
                Self::remove_entries(&runtime_dir, &["composer"])?;
            }
            "phpmyadmin" => {
                Self::remove_versioned_dirs(&runtime_dir, "phpMyAdmin")?;
                // Also lowercase variants
                let mut entries_to_remove = Vec::new();
                if let Ok(entries) = fs::read_dir(&runtime_dir) {
                    for entry in entries.flatten() {
                        if let Ok(name) = entry.file_name().into_string() {
                            let lower = name.to_lowercase();
                            if lower.starts_with("phpmyadmin") && entry.path().is_dir() {
                                entries_to_remove.push(entry.path());
                            }
                        }
                    }
                }
                for path in entries_to_remove {
                    fs::remove_dir_all(&path)
                        .map_err(|e| format!("Failed to remove phpmyadmin dir: {}", e))?;
                }
                // Also phpmyadmin/ (lowercase, non-versioned)
                let pma_dir = runtime_dir.join("phpmyadmin");
                if pma_dir.exists() {
                    fs::remove_dir_all(&pma_dir)
                        .map_err(|e| format!("Failed to remove phpmyadmin dir: {}", e))?;
                }
            }
            "postgresql" => {
                Self::remove_versioned_dirs(&runtime_dir, "postgresql-")?;
                let pg_dir = runtime_dir.join("postgresql");
                if pg_dir.exists() {
                    fs::remove_dir_all(&pg_dir)
                        .map_err(|e| format!("Failed to remove postgresql dir: {}", e))?;
                }
            }
            "adminer" => {
                let adminer_dir = runtime_dir.join("adminer");
                if adminer_dir.exists() {
                    fs::remove_dir_all(&adminer_dir)
                        .map_err(|e| format!("Failed to remove adminer dir: {}", e))?;
                }
                // Also remove standalone adminer PHP files
                for name in ["adminer.php", "adminer-mysql.php"] {
                    let p = runtime_dir.join(name);
                    if p.exists() {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
            "ngrok" => {
                Self::remove_entries(&runtime_dir, &["ngrok"])?;
                // Also remove ngrok/ directory if it exists
                let ngrok_dir = runtime_dir.join("ngrok");
                if ngrok_dir.exists() {
                    fs::remove_dir_all(&ngrok_dir)
                        .map_err(|e| format!("Failed to remove ngrok dir: {}", e))?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    /// Remove entries (files or directories) in runtime_dir that match exact names
    /// Remove one database engine's binaries only. On Windows MySQL and MariaDB can
    /// be installed side by side, so uninstalling one must never touch the other.
    /// Data directories are never touched here.
    fn remove_db_engine(runtime_dir: &Path, engine: &str) -> Result<(), String> {
        Self::remove_entries(runtime_dir, &[engine])?;
        Self::remove_versioned_dirs(runtime_dir, &format!("{engine}-"))?;
        let bins: &[&str] = if engine == "mysql" { &["mysqld", "mysqld.exe"] } else { &["mariadbd", "mariadbd.exe"] };
        for name in bins {
            let _ = fs::remove_file(runtime_dir.join(name));
        }
        Ok(())
    }

    fn remove_entries(runtime_dir: &Path, names: &[&str]) -> Result<bool, String> {
        let mut removed = false;
        for name in names {
            let path = runtime_dir.join(name);
            if path.exists() {
                if path.is_dir() {
                    fs::remove_dir_all(&path)
                        .map_err(|e| format!("Failed to remove {}: {}", name, e))?;
                } else {
                    fs::remove_file(&path)
                        .map_err(|e| format!("Failed to remove {}: {}", name, e))?;
                }
                removed = true;
            }
            // Also check with .exe extension
            let exe_path = runtime_dir.join(format!("{}.exe", name));
            if exe_path.exists() {
                let _ = fs::remove_file(&exe_path);
                removed = true;
            }
        }
        Ok(removed)
    }

    /// Remove directories in runtime_dir whose names start with a given prefix
    fn remove_versioned_dirs(runtime_dir: &Path, prefix: &str) -> Result<bool, String> {
        let mut removed = false;
        if let Ok(entries) = fs::read_dir(runtime_dir) {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    if name.starts_with(prefix) && entry.path().is_dir() {
                        fs::remove_dir_all(&entry.path())
                            .map_err(|e| format!("Failed to remove {}: {}", name, e))?;
                        removed = true;
                    }
                }
            }
        }
        Ok(removed)
    }
}

impl Default for RuntimeDownloader {
    fn default() -> Self {
        Self::new().expect("Failed to create RuntimeDownloader: no TLS backend available")
    }
}

/// Node.js is opt-in: only a targeted install (a skip list that leaves `node` out)
/// fetches it. A full install (empty skip list) and the first-run wizard never do.
fn node_targeted(skip_list: &[&str]) -> bool {
    !skip_list.is_empty() && !skip_list.contains(&"node")
}

/// Installed Node.js versions: `runtime/node-v<version>-<os>-<arch>/` folders.
pub fn installed_node_dirs(runtime_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = fs::read_dir(runtime_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let version = name.strip_prefix("node-v")?.split('-').next()?.to_string();
            Some((version, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// Installed folder of the Node.js line `version` belongs to (matched by major, so a
/// catalog patch bump doesn't orphan the installed copy).
pub fn installed_node_dir(runtime_dir: &Path, version: &str) -> Option<PathBuf> {
    let major = |v: &str| v.split('.').next().unwrap_or_default().to_string();
    installed_node_dirs(runtime_dir).into_iter().find(|(v, _)| major(v) == major(version)).map(|(_, d)| d)
}

/// Folder holding `node`/`npm`/`npx` for the active Node.js (`version`'s line, else
/// any installed one). Windows keeps them at the folder root, Linux/macOS in `bin/`.
pub fn active_node_bin_dir(runtime_dir: &Path, version: &str) -> Option<PathBuf> {
    let dir = installed_node_dir(runtime_dir, version)
        .or_else(|| installed_node_dirs(runtime_dir).pop().map(|(_, d)| d))?;
    Some(if cfg!(target_os = "windows") { dir } else { dir.join("bin") })
}

/// Folder-name prefix of components whose archives extract to a versioned directory.
fn versioned_dir_prefix(component: BinaryComponent) -> Option<&'static str> {
    match component {
        BinaryComponent::MySQL => Some("mysql-"),
        BinaryComponent::MariaDB => Some("mariadb-"),
        BinaryComponent::PostgreSQL => Some("postgresql-"),
        BinaryComponent::PhpMyAdmin => Some("phpMyAdmin-"),
        _ => None,
    }
}

/// Check if a file is executable based on its name
#[cfg(unix)]
fn is_executable(name: &str) -> bool {
    name.ends_with("caddy")
        || name.ends_with("php")
        || name.ends_with("php-cgi")
        || name.ends_with("php-fpm")
        || name.ends_with("mysqld")
        || name.ends_with("mysql")
        || name.ends_with("postgres")
        || name.ends_with("pg_ctl")
        || name.ends_with("initdb")
        || name.ends_with("ngrok")
        || name.contains("bin/")
}

/// Kill CAMPP service processes that may hold file locks in the runtime
/// directory. Path-scoped to our runtime dir so a user's system-wide
/// MySQL/PostgreSQL/Caddy is never killed.
fn kill_runtime_processes() {
    if let Ok(paths) = crate::runtime::locator::get_app_data_paths() {
        crate::process::killer::kill_existing_processes(&paths.runtime_dir);
    }
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

/// Create a file with retry on Windows to handle transient file-locking errors (os error 32)
fn create_file_with_retry(path: &Path) -> Result<File, String> {
    let mut attempts = 0;
    let max_attempts = 5;

    loop {
        match File::create(path) {
            Ok(f) => return Ok(f),
            Err(e) if attempts < max_attempts => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(500 * attempts as u64));
                // Try killing processes that might be locking the file
                kill_runtime_processes();
            }
            Err(e) => return Err(format!(
                "Failed to create file '{}' after {} attempts: {}",
                path.display(), max_attempts, e
            )),
        }
    }
}

/// Extract tar archive entries with retry on file creation (handles Windows file locking)
fn extract_tar_entries<R: std::io::Read>(
    archive: &mut tar::Archive<R>,
    dest_dir: &Path,
    archive_path: &Path,
) -> Result<(), String> {
    let entries = archive.entries()
        .map_err(|e| format!("Failed to read entries from {}: {}", archive_path.display(), e))?;

    for entry_result in entries {
        let mut entry = entry_result
            .map_err(|e| format!("Failed to read entry from {}: {}", archive_path.display(), e))?;

        let entry_path = entry.path()
            .map_err(|e| format!("Invalid entry path: {}", e))?;
        let outpath = dest_dir.join(&entry_path);
        let entry_type = entry.header().entry_type();

        if entry_type.is_dir() {
            fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create directory '{}': {}", outpath.display(), e))?;
            continue;
        }

        // Ensure the parent directory exists for files and links.
        if let Some(parent) = outpath.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        // Symlinks and hardlinks carry no data payload — their target lives in
        // the entry header, so naively io::copy-ing them writes a 0-byte file.
        // Versioned shared-library links such as PostgreSQL's lib/libpq.so.5
        // (-> libpq.so.5.18) then land as empty files, and the dynamic loader
        // rejects them with "file too short". Recreate them as real links on
        // Unix. (Windows uses ZIP for the affected components, so this branch is
        // Unix-only; on Windows link entries fall through to the regular-file
        // path below, preserving prior behavior.)
        #[cfg(unix)]
        {
            if entry_type.is_symlink() {
                let target = entry
                    .link_name()
                    .map_err(|e| format!("Invalid symlink target for '{}': {}", outpath.display(), e))?
                    .ok_or_else(|| format!("Missing symlink target for '{}'", outpath.display()))?;
                let _ = fs::remove_file(&outpath); // clear stale placeholder from a prior extract
                std::os::unix::fs::symlink(target.as_ref(), &outpath)
                    .map_err(|e| format!("Failed to create symlink '{}' -> '{}': {}", outpath.display(), target.display(), e))?;
                continue;
            }
            if entry_type.is_hard_link() {
                let target = entry
                    .link_name()
                    .map_err(|e| format!("Invalid hardlink target for '{}': {}", outpath.display(), e))?
                    .ok_or_else(|| format!("Missing hardlink target for '{}'", outpath.display()))?;
                let target_path = dest_dir.join(&target);
                let _ = fs::remove_file(&outpath);
                fs::hard_link(&target_path, &outpath)
                    .map_err(|e| format!("Failed to create hardlink '{}' -> '{}': {}", outpath.display(), target_path.display(), e))?;
                continue;
            }
        }

        // Regular file (or, on non-Unix, a link entry — none of our tarballs
        // hit that path for components that matter on Windows, which use ZIP).
        let mut outfile = create_file_with_retry(&outpath)?;
        io::copy(&mut entry, &mut outfile)
            .map_err(|e| format!("Failed to write file '{}': {}", outpath.display(), e))?;
    }

    Ok(())
}

/// Which database engine a download run should fetch (see `download_all_with_skip`).
fn db_for_download(windows: bool, active: BinaryComponent, skip_list: &[&str]) -> BinaryComponent {
    let other = match active {
        BinaryComponent::MySQL => BinaryComponent::MariaDB,
        _ => BinaryComponent::MySQL,
    };
    if windows && skip_list.contains(&active.binary_name()) && !skip_list.contains(&other.binary_name()) {
        other
    } else {
        active
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeDownloader;

    #[test]
    fn reinstall_removes_only_older_versions_of_the_same_component() {
        use super::{versioned_dir_prefix, BinaryComponent};
        let dir = tempfile::TempDir::new().unwrap();
        let rt = dir.path();
        for d in ["postgresql-18.6.1-x86_64-unknown-linux-gnu/bin", "postgresql-18.3.0-x86_64-unknown-linux-gnu/bin",
                  "mariadb-12.3.3-linux-systemd-x86_64/bin", "phpMyAdmin-5.2.3-all-languages", "adminer"] {
            std::fs::create_dir_all(rt.join(d)).unwrap();
        }
        std::fs::write(rt.join("postgresql_installed.txt"), "version=18.6.1").unwrap();

        let prefix = versioned_dir_prefix(BinaryComponent::PostgreSQL).unwrap();
        RuntimeDownloader::remove_versioned_dirs(rt, prefix).unwrap();

        let left: Vec<String> = std::fs::read_dir(rt).unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert!(!left.iter().any(|n| n.starts_with("postgresql-")), "{left:?}");
        for keep in ["mariadb-12.3.3-linux-systemd-x86_64", "phpMyAdmin-5.2.3-all-languages", "adminer", "postgresql_installed.txt"] {
            assert!(left.iter().any(|n| n == keep), "{keep} must stay: {left:?}");
        }
        assert_eq!(versioned_dir_prefix(BinaryComponent::Caddy), None, "flat components untouched");
    }

    #[test]
    fn targeted_install_can_fetch_the_inactive_engine_on_windows_only() {
        use super::db_for_download;
        use super::BinaryComponent::{MariaDB, MySQL};
        let reinstall_mariadb = ["caddy", "php", "mysql", "phpmyadmin", "postgresql", "adminer", "ngrok"];
        assert_eq!(db_for_download(true, MySQL, &reinstall_mariadb), MariaDB);
        assert_eq!(db_for_download(false, MariaDB, &reinstall_mariadb), MariaDB); // Linux: fixed
        // Full install (nothing skipped) fetches only the active engine
        assert_eq!(db_for_download(true, MySQL, &[]), MySQL);
        // Reinstalling the active engine
        let reinstall_mysql = ["caddy", "php", "mariadb", "phpmyadmin", "postgresql", "adminer", "ngrok"];
        assert_eq!(db_for_download(true, MySQL, &reinstall_mysql), MySQL);
    }

    #[test]
    fn node_is_opt_in_and_versions_sit_side_by_side() {
        use super::{active_node_bin_dir, installed_node_dir, installed_node_dirs, node_targeted};
        assert!(!node_targeted(&[]), "a full install never fetches Node");
        assert!(!node_targeted(&["caddy", "node"]));
        assert!(node_targeted(&["caddy", "php"]), "a targeted install does");

        let rt = tempfile::TempDir::new().unwrap();
        for d in ["node-v22.24.0-win-x64", "node-v26.15.0-linux-x64", "php"] {
            std::fs::create_dir_all(rt.path().join(d)).unwrap();
        }
        let versions: Vec<String> = installed_node_dirs(rt.path()).into_iter().map(|(v, _)| v).collect();
        assert_eq!(versions, ["22.24.0", "26.15.0"]);
        // Matched by major: a catalog patch bump still finds the installed copy.
        assert!(installed_node_dir(rt.path(), "26.16.0").unwrap().ends_with("node-v26.15.0-linux-x64"));
        assert!(installed_node_dir(rt.path(), "24.24.0").is_none());
        // Active falls back to the newest installed line.
        assert!(active_node_bin_dir(rt.path(), "24.24.0").unwrap().to_string_lossy().contains("node-v26.15.0"));

        RuntimeDownloader::remove_versioned_dirs(rt.path(), "node-v").unwrap();
        assert!(installed_node_dirs(rt.path()).is_empty());
        assert!(rt.path().join("php").exists(), "uninstalling Node leaves other runtimes");
    }

    #[test]
    fn removing_composer_keeps_php_cli() {
        let rt = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(rt.path().join("composer")).unwrap();
        std::fs::write(rt.path().join("composer/composer.phar"), "phar").unwrap();
        std::fs::write(rt.path().join("php"), "cli").unwrap();
        RuntimeDownloader::remove_entries(rt.path(), &["composer"]).unwrap();
        assert!(!rt.path().join("composer").exists());
        assert!(rt.path().join("php").exists());
    }

    #[test]
    fn uninstalling_one_db_engine_keeps_the_other() {
        let rt = tempfile::TempDir::new().unwrap();
        for d in ["mysql-8.4.13-winx64/bin", "mariadb-11.8.10-winx64/bin"] {
            std::fs::create_dir_all(rt.path().join(d)).unwrap();
        }
        RuntimeDownloader::remove_db_engine(rt.path(), "mariadb").unwrap();
        assert!(rt.path().join("mysql-8.4.13-winx64").exists());
        assert!(!rt.path().join("mariadb-11.8.10-winx64").exists());

        std::fs::create_dir_all(rt.path().join("mariadb-11.8.10-winx64/bin")).unwrap();
        RuntimeDownloader::remove_db_engine(rt.path(), "mysql").unwrap();
        assert!(!rt.path().join("mysql-8.4.13-winx64").exists());
        assert!(rt.path().join("mariadb-11.8.10-winx64").exists());
    }

    #[test]
    fn tgz_url_is_treated_as_tar_gz() {
        // ngrok ships Linux/macOS as .tgz; it must map to tar.gz so the file is
        // saved with a .tar.gz name and the extractor's tar.gz branch handles it.
        assert_eq!(
            RuntimeDownloader::get_extension_from_url(
                "https://bin.ngrok.com/c/x/ngrok-v3-stable-linux-amd64.tgz"
            ),
            "tar.gz"
        );
        // Existing formats still resolve correctly.
        assert_eq!(
            RuntimeDownloader::get_extension_from_url("https://x/php-8.5.1.tar.gz"),
            "tar.gz"
        );
        assert_eq!(
            RuntimeDownloader::get_extension_from_url("https://x/mysql-8.4.0-winx64.zip"),
            "zip"
        );
    }
}
