# CAMPP

A cross-platform local web development stack desktop application. CAMPP bundles Caddy (web server), PHP-FPM (PHP runtime), MySQL/MariaDB and PostgreSQL (databases), plus phpMyAdmin and Adminer, with no admin rights and no external dependencies after installation. Composer and Node.js are built in for modern PHP and JavaScript projects.

**Latest version: [v0.7.1](https://github.com/KarnYong/campp/releases/latest)** · Website and user manual: [campp.melivecode.com](https://campp.melivecode.com)

<p align="center">
  <img src="docs/screenshots/v0.7.1/dash.webp" alt="CAMPP Services page: Caddy, PHP-FPM, MySQL and PostgreSQL running" width="720">
</p>

<p align="center"><sub>Screenshots show the Thai UI; CAMPP's interface is available in English and Thai.</sub></p>

## Installation

Download the latest release from [GitHub Releases](https://github.com/KarnYong/campp/releases/latest).

### Windows

| File | What it is |
|------|------------|
| `CAMPP-<version>-x64.exe` | NSIS installer (recommended) |
| `CAMPP-<version>-x64.msi` | MSI installer |
| `CAMPP-<version>-x64-portable.zip` | Portable, no install, downloads runtimes on first run |
| `CAMPP-<version>-x64-portable-offline.zip` | Portable with runtimes bundled, works fully offline |

1. Run the installer. No admin permissions are required.
2. If SmartScreen warns, click **More info → Run anyway**. See [Code signing](#code-signing).
3. Launch CAMPP from the Start Menu or desktop shortcut.

For the portable zips, extract anywhere you can write to and run `CAMPP.exe`.

#### Scoop (Windows)

```powershell
scoop bucket add campp https://github.com/KarnYong/campp
scoop install campp/campp
```

Runtimes, databases, projects and settings are kept across `scoop update campp`. Projects are in `~\scoop\persist\campp\projects`.

### Linux (Ubuntu/Debian/Fedora)

**DEB package (recommended)**
```bash
sudo apt install ./CAMPP-<version>-amd64.deb
```

**RPM package**
```bash
sudo dnf install ./CAMPP-<version>-amd64.rpm
```

**AppImage**
```bash
chmod +x CAMPP-<version>-amd64.AppImage
./CAMPP-<version>-amd64.AppImage
```

**Portable tarball**
```bash
tar -xzf CAMPP-<version>-amd64-portable.tar.gz
./CAMPP/CAMPP
```

**To uninstall (DEB):**
```bash
sudo apt remove campp
rm -rf ~/.local/share/campp
```

### macOS

1. Download `CAMPP-<version>-universal.dmg` (Apple Silicon and Intel)
   - Or `CAMPP-<version>-arm64.dmg` (Apple Silicon) / `CAMPP-<version>-x64.dmg` (Intel)
   - Or `CAMPP-<version>-universal-portable.zip` (no DMG)
2. Open the DMG and drag CAMPP to Applications.
3. Launch CAMPP. macOS builds are signed and notarized. If Gatekeeper still complains, right-click the app and choose **Open**.

## Features

- **Zero configuration**: works out of the box with sensible defaults
- **No admin required**: uses non-default ports to avoid conflicts with system services
- **Self-contained**: every binary lives in CAMPP's own folder, with no separate installations
- **Version choice**: choose PHP, database, and tool versions in the setup wizard
- **Install & update**: install only what you need (MySQL/MariaDB, PostgreSQL, phpMyAdmin, Adminer, Composer, ngrok), then add, reinstall, update or remove components later. **Check for updates** fetches the latest signed runtime list, so new versions arrive without reinstalling CAMPP.
- **Node.js (several versions side by side)**: install the LTS lines you need (26, 24, 22) and pick the active one; `node`, `npm` and `npx` are ready in CAMPP's terminal and VS Code
- **Local site addresses**: every project folder gets its own address, like http://blog.localhost:8080, with no hosts file and no admin rights. The **Sites** page lists them with **Open** and **Open in VS Code**.
- **Laravel and Symfony ready**: folders with `public/index.php` are served from `public/` automatically; PHP includes intl, gd and sodium; the database card has **Copy .env settings** for Laravel's `DB_*` lines
- **Terminal & tools**: **Open terminal** opens a terminal in your projects folder with CAMPP's `php`, `composer` and `node` on PATH. **Open in VS Code** sets up the same PATH in VS Code's terminal, and each runtime has a **Copy** button with the PATH command for your own shell (PowerShell, cmd or bash).
- **AI prompt**: builds a ready-to-paste starter prompt for Claude Code or another AI agent, with CAMPP's real paths, versions, ports and database settings plus a project template (30+: Laravel, Symfony, WordPress, Next.js, Nuxt, Express and more)
- **English and Thai UI**: switch language from the sidebar
- **Service management**: start, stop, and restart services individually, or all at once
- **Port configuration**: change each service's port in Settings
- **LAN mode**: make services reachable from other devices on your network
- **Public tunnels (ngrok)**: share your local site at a public URL, handy for webhooks and demos (**Windows only**)
- **Database root passwords**: set during setup for MySQL/MariaDB and PostgreSQL. You can change them later in **Settings → Database passwords**.
- **Backup & restore**: projects and all database data in one zip, restorable from the Backup page
- **Adminer launcher**: opens the login for your local MySQL or PostgreSQL with server and user filled in
- **Quick open**: website, phpMyAdmin, Adminer, and projects folder are one click away
- **Themes**: System, Light, and Dark
- **Troubleshoot page**: paths, port checks, copyable diagnostics, and a full reset

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/v0.7.1/setup.webp" alt="Setup wizard: choose components, versions and database passwords"><br><b>Setup wizard</b>: pick components and versions, set database passwords</td>
    <td width="50%"><img src="docs/screenshots/v0.7.1/install.webp" alt="Install & update page with several Node.js versions"><br><b>Install & update</b>: versions, updates, several Node.js versions</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/v0.7.1/sites.webp" alt="Sites page listing projects with their .localhost addresses"><br><b>Sites</b>: every project folder at its own <code>.localhost</code> address</td>
    <td><img src="docs/screenshots/v0.7.1/terminal.webp" alt="Terminal & tools page with PATH copy buttons"><br><b>Terminal & tools</b>: open a terminal or VS Code with CAMPP's runtimes</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/v0.7.1/ai.webp" alt="AI prompt dialog with a Laravel + React starter prompt"><br><b>AI prompt</b>: a starter prompt for your AI coding agent</td>
    <td><img src="docs/screenshots/v0.7.1/backup.webp" alt="Backup page"><br><b>Backup</b>: projects and databases in one zip</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/v0.7.1/settings.webp" alt="Settings page: network, ports and database passwords"><br><b>Settings</b>: LAN mode, ports, database passwords</td>
    <td></td>
  </tr>
</table>

## Included Components

The default (recommended) version is listed first. Other versions can be picked during setup or reinstall.

| Component | Versions | Platforms |
|-----------|----------|-----------|
| Caddy | **2.11.9**, 2.11.7, 2.11.4 | All |
| PHP-FPM | **8.5.14**, 8.4.29, 8.3.38, 8.2.37 | All |
| PHP (preview) | 8.6.1 | Windows only |
| PHP (legacy) | 7.4.33 | Windows only |
| MySQL | **8.4.13 LTS**, 8.0.46 | Windows, macOS |
| MariaDB | **12.3.4 LTS**, 11.8.10, 11.4.14, 10.11.20 | Linux (x64), Windows |
| PostgreSQL | **18.7.0**, 17.12.0, 16.16.0, 15.20.0 | All (optional) |
| phpMyAdmin | **5.2.3** | All (optional) |
| Adminer | **5.5.1**, 6.3.3 | All (optional) |
| Composer | **2.11.4** | All (optional) |
| Node.js | **26.15.1 LTS**, 24.24.0 LTS, 22.24.0 LTS | All (optional, several at once) |
| ngrok | **3.39.17** | Windows (optional) |

The PHP numbers above are for Windows. Linux and macOS use static builds from static-php-cli, which are released later (currently 8.5.8, 8.4.23, 8.3.32 and 8.2.32). PostgreSQL on Linux is one minor release behind, to keep working on Ubuntu 22.04.

### Runtime Sources

| Component | Source |
|-----------|--------|
| Caddy | [caddyserver/caddy releases](https://github.com/caddyserver/caddy/releases/) |
| PHP | [campp-runtime-binaries](https://github.com/KarnYong/campp-runtime-binaries) (built from [PHP for Windows](https://downloads.php.net/~windows/releases/) and [static-php-cli](https://dl.static-php.dev/static-php-cli/bulk/)) |
| MySQL | [campp-runtime-binaries](https://github.com/KarnYong/campp-runtime-binaries) (from [MySQL Downloads](https://dev.mysql.com/downloads/mysql/)) |
| MariaDB | [MariaDB Archive](https://archive.mariadb.org/) |
| PostgreSQL | [theseus-rs/postgresql-binaries](https://github.com/theseus-rs/postgresql-binaries) |
| phpMyAdmin | [campp-runtime-binaries](https://github.com/KarnYong/campp-runtime-binaries) (from [phpMyAdmin](https://www.phpmyadmin.net/)) |
| Adminer | [vrana/adminer](https://github.com/vrana/adminer) |
| Composer | [getcomposer.org](https://getcomposer.org/) |
| Node.js | [nodejs.org](https://nodejs.org/dist/) |
| ngrok | [ngrok.com](https://ngrok.com/) |

Versions and download URLs come from the signed runtime list in [campp-runtime-binaries](https://github.com/KarnYong/campp-runtime-binaries) (`runtime-config.json`), which CAMPP checks at startup. `src-tauri/runtime-config.json` is the copy built into the app, used when offline.

## Default Configuration

| Service | Port | Access |
|---------|------|--------|
| Web server (Caddy) | 8080 | http://localhost:8080 |
| PHP-FPM | 9000 | Internal (FastCGI) |
| MySQL / MariaDB | 3307 | 127.0.0.1:3307 |
| PostgreSQL | 5433 | 127.0.0.1:5433 |
| phpMyAdmin | 8080 | http://localhost:8080/phpmyadmin |
| Adminer | 8080 | http://localhost:8080/adminer/ |

**Database credentials**: user `root`, with the password you set in the setup wizard. The same applies to MySQL/MariaDB and PostgreSQL.

**Changing ports**: stop all services first, then edit ports in **Settings**. Changes take effect the next time services start.

## Getting Started

1. **Install** CAMPP from the release that matches your platform.
2. **First run**: the setup wizard lets you choose components and versions and set database root passwords. It then downloads the runtimes (several hundred MB). The offline portable zip skips the download.
3. **Start services**: click **Start all** on the dashboard, or start services one at a time.
4. **Build sites**: put your files in the projects folder (**Quick open → Projects folder**), then open the **Sites** page. A folder named `blog` is at http://blog.localhost:8080 (or http://localhost:8080/blog/).
5. **Manage databases**: use phpMyAdmin or Adminer from **Quick open**.
6. **Write code**: use **Terminal & tools** to open a terminal or VS Code with `php`, `composer` and `node` ready, or **AI prompt** to start a project with an AI coding agent.

The full user manual is at [campp.melivecode.com/manual](https://campp.melivecode.com/manual) (in 17 languages). **User manual** in the sidebar opens it.

## Development

```bash
npm install          # Install dependencies
npm run tauri dev    # Run the app in development mode
npm run tauri build  # Build installers
npm test             # Frontend tests (vitest)
```

### Rust Backend (src-tauri/)

```bash
cd src-tauri
cargo build    # Build Rust backend
cargo test     # Run Rust tests
cargo clippy   # Lint Rust code
cargo clean    # Remove build output (target/ grows to several GB)
```

### Releasing

Run `npm run bump -- X.Y.Z` (updates `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `Cargo.lock`), commit, then push a `vX.Y.Z` tag. GitHub Actions runs the tests on Windows, macOS and Linux, then builds the installers and portable packages into a draft release. See `github-workflow-guide.md`.

## Project Structure

```
campp/
├── src/                    # React + TypeScript frontend
│   ├── components/         # UI components (Dashboard, Sites, Terminal & tools, Install & update, Settings, wizard)
│   ├── i18n/               # English/Thai UI text (th/*.json)
│   ├── lib/                # AI prompt builder, helpers
│   ├── assets/logos/       # Component logos
│   ├── hooks/              # Custom React hooks
│   └── types/              # TypeScript definitions
├── src-tauri/              # Rust backend
│   ├── src/
│   │   ├── process/        # Process management + welcome page
│   │   ├── config/         # Config generation (Caddyfile, php.ini, my.ini, Adminer)
│   │   ├── runtime/        # Package list, download & locate binaries
│   │   ├── database/       # MySQL/MariaDB & PostgreSQL init
│   │   ├── terminal.rs     # Open terminal / VS Code, php/composer launchers, Node.js
│   │   ├── sites.rs        # Sites page (project folders)
│   │   └── commands.rs     # Tauri IPC commands
│   ├── runtime-config.json # Built-in copy of the signed runtime list
│   ├── agent-prompts.json  # Built-in copy of the signed AI prompt list
│   └── MANUAL.html         # Offline user manual (bundled resource)
├── docs/screenshots/       # README screenshots (one folder per version)
└── .github/workflows/      # CI/CD (build & release)
```

## System Requirements

- **Windows**: Windows 10/11 (x64, or ARM64 via x64 emulation), with the WebView2 runtime (usually pre-installed)
- **Linux**: Ubuntu 22.04+ or a similar distribution with webkit2gtk
- **macOS**: macOS 13 (Ventura) or later, on Apple Silicon or Intel

## Code signing

macOS builds are signed and notarized. Windows release files are **not code-signed yet**, so SmartScreen may warn on first run (**More info → Run anyway**). Installing with [Scoop](#scoop-windows) avoids the warning.

Every release file is built from this repository by GitHub Actions (`.github/workflows/build.yml`), and each release includes `SHA256SUMS.txt`. To check a download:

```powershell
Get-FileHash .\CAMPP-<version>-x64.exe -Algorithm SHA256
```

### Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. CAMPP connects to the internet only to download the components you choose to install (from the URLs in `src-tauri/runtime-config.json`) and, if you start it, to run an ngrok tunnel.

## License

MIT

## Contributing

Contributions are welcome!
