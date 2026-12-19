# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

CAMPP is a cross-platform desktop application (similar to XAMPP) providing a complete local web development stack. It bundles Caddy (web server), PHP-FPM 8.3 (PHP runtime), MariaDB (database), and phpMyAdmin with no external dependencies after installation.

**Key Differentiators**: No admin permissions required (uses non-default ports), self-contained with bundled binaries, cross-platform (Windows/macOS/Linux).

## Development Commands

### Frontend (React + Vite)
```bash
# Install dependencies
npm install

# Start dev server (runs on http://localhost:1420)
npm run dev

# Build for production
npm run build

# Preview production build
npm run preview
```

### Tauri (Desktop App)
```bash
# Run Tauri dev mode (starts both Vite and Tauri)
npm run tauri dev

# Build desktop application
npm run tauri build

# Tauri CLI commands (via package.json script)
npm run tauri <command>
```

### Rust (src-tauri/)
```bash
# From src-tauri directory
cargo build                    # Build Rust backend
cargo test                     # Run Rust tests
cargo clippy                   # Lint Rust code
```

## Architecture

### Frontend Structure (React + TypeScript)
- **Entry Point**: `src/main.tsx` → `src/App.tsx`
- **Components**: `src/components/` (Dashboard, ServiceCard, FirstRunWizard, SettingsPanel)
- **State Management**: Custom hooks in `src/hooks/` (useServices.ts, useConfig.ts)
- **Types**: TypeScript interfaces in `src/types/services.ts`

Frontend communicates with Rust backend via Tauri IPC using `invoke()` from `@tauri-apps/api/core`.

### Backend Structure (Rust + Tauri)

The codebase uses a modular structure under `src-tauri/src/`:

```
src-tauri/src/
├── main.rs           # Binary entry point
├── lib.rs            # Library entry, Tauri commands, invoke_handler
├── process/          # Process spawn/control (manager.rs)
├── config/           # Config generation (generator.rs, ports.rs, settings.rs)
├── database/         # MariaDB initialization (mariadb.rs)
├── runtime/          # Binary download (downloader.rs) and locator (locator.rs)
└── commands.rs       # Tauri IPC command handlers
```

### Key Design Patterns

**Tauri Commands**: Defined in `lib.rs` or `commands.rs` with `#[tauri::command]` macro, exposed to frontend via `invoke_handler()`.

**Service Management**: The `ProcessManager` in `process/manager.rs` manages three core services:
- Caddy (web server) - port 8080
- PHP-FPM - port 9000 (internal)
- MySQL/MariaDB - port 3307

**Database engine**: one MySQL-compatible engine fills the database slot. Linux = MariaDB, macOS = MySQL, Windows = the user's choice (`PackageSelection.db_engine`, default `mysql`). Always branch on `runtime::packages::active_db_engine()`, never on `cfg(target_os = "linux")`, for engine behaviour (binary, init, start flags, user SQL, labels). Frontend: `dbKeyFor()` / `getDatabaseDisplayName()` in `src/types/services.ts`.

**Open terminal** (`src-tauri/src/terminal.rs`): writes `php`/`composer` launchers into `<base>/bin` (paths relative to the launcher, always `-c <php.ini>`) and opens the OS terminal in the projects folder with `<base>/bin` first on PATH for that window only. Windows CLI = `php.exe` next to `php-cgi.exe`; Linux/macOS CLI = `<runtime>/php`, from the `php_cli` config section (ids match `php`, installed automatically with PHP, same version as php-fpm). Composer is a single-file component (`binaries.composer`, `<runtime>/composer/composer.phar`). Node.js (`binaries.node`, LTS lines) is opt-in and switchable: each version extracts to its own `<runtime>/node-v<ver>-<os>-<arch>/` and stays; `PackageSelection.node` picks the active one (`switch_node`, matched by major), whose folder (Windows) or `bin/` goes on the terminal's PATH. `<base>/node` is a junction (Windows) / symlink to that folder, re-pointed on switch, at startup and when launchers are written (`link_active_node`); it is never created over a real folder. **Open in VS Code** (Sites page and Terminal & tools, `open_in_vscode` via `src/utils/vscode.ts`; empty site = whole projects folder) sets `terminal.integrated.env.<os>.PATH` = `<base>/bin;<base>/node;${env:PATH}` in the project's `.vscode/settings.json` (merges plain JSON; a file with comments is left alone and the snippet is shown instead), then runs `code` (Windows falls back to `%LOCALAPPDATA%\Programs\Microsoft VS Code`; macOS uses `open -a`). The **Terminal & tools** page (`RuntimesPage.tsx`, view key `runtimes`, `get_cli_paths`; also has Open terminal) lists PHP/Composer (`<base>/bin`) and every installed Node.js folder with a "Copy" PATH command for the user's own shell (PowerShell/cmd/bash, `pathCommand`) and "Make active" (`switch_node`). Only a targeted install (non-empty skip list without `node`) downloads it; first run never does. `ensure_php_ini_extensions` adds zip/fileinfo/pdo_sqlite/sqlite3 to older php.ini files.

**Sidebar** (spec 008, `src/components/nav.ts`): three groups — Run (Services, Sites), Develop (Terminal & tools, AI prompt dialog), Manage (Install & update = `ComponentsPage.tsx`, Backup, Settings); footer: Troubleshoot (`DebugPage.tsx`), User manual, theme, language. Internal view keys are unchanged; only labels changed. `nav.test.ts` pins the order and unique icons.

**Local sites** (spec 005): the generated Caddyfile has a second site, `http://*.localhost:<web port>`, that maps `{labels.1}` (blog.localhost → `projects/blog`) per request. There's no per-folder config and no reload. Folders with `public/index.php` and no top-level `index.php` are served from `public/` with Caddy's default front-controller fallback (Laravel). `src-tauri/src/sites.rs` (`list_sites`) feeds the Sites page with the same name rules.

**AI agent prompts** (`src-tauri/src/agent_prompts.rs`, `src/lib/agentPrompt.ts`, `AgentPromptDialog.tsx`): the sidebar's **AI prompt** (and Sites > Generate AI prompt) builds an editable starter prompt (CAMPP's real paths/versions/ports + a task template, Category > Project pickers, MySQL/MariaDB or PostgreSQL when installed) for the user to copy into Claude Code. Templates come from the signed `campp-runtime-binaries/agent-prompts.json` (same key and verify/fetch/cache code as the runtime catalog); "Reload list" fetches it, otherwise the verified cache or the built-in `src-tauri/agent-prompts.json` is used. The real DB root passwords from settings are filled in (the dialog says so; the user can delete them before copying). Editing the list: see `campp-runtime-binaries/CLAUDE.md`.

**UI language** (`src/i18n/`): English + Thai. Wrap every user-visible string in `t("English text", {vars})` (`import { t } from "../i18n"`); add the Thai to `src/i18n/th/<Component>.json` (same English key = same Thai everywhere; `src/i18n/i18n.test.ts` checks placeholders and clashes). Missing Thai falls back to English. The EN/ไทย sidebar switch (`LanguageSwitch.tsx`) saves to localStorage and reloads the window; `isSwitchingLang()` keeps App's unload handler from stopping services, and `set_ui_language` relabels the tray. Backend (Rust) error text stays English.

**Config Generation**: Mustache templates in `templates/` are rendered by `config/generator.rs` to produce service configs.

**Runtime catalog** (spec 007, `src-tauri/src/runtime/catalog.rs`): the list of downloadable runtimes comes from the signed `campp-runtime-binaries/runtime-config.json`. Load order: verified cache in the config dir → bundled `src-tauri/runtime-config.json` → built-in defaults; the GUI then fetches the catalog + `.minisig` in the background (10 s timeout) and swaps `RUNTIME_CONFIG` on a valid signature. Entries with `min_app_version` above this build are hidden (`apply_compat`). Never edit the bundled copy by hand: `update_runtimes.py --sync-bundle`.

**Runtime Binaries**: Downloaded on first run into `<base>/runtime/`. The base folder (`runtime::locator::base_dir()`) is the install folder (next to `CAMPP.exe`) on Windows, and `<data_local_dir>/campp` on macOS (`~/Library/Application Support/campp`) and Linux (`~/.local/share/campp`). Settings live in `<data_local_dir>/campp/config/settings.json` on every OS.

**`CAMPP_HOME`** (dev/testing only, constitution §I): an absolute path that roots everything (settings, runtime, data, logs, projects, bin) in one folder and turns off the single-instance lock, so a source build can run beside an installed CAMPP. Unset = normal behaviour.

### Testing without touching an installed CAMPP
- Never start services from a source build without `CAMPP_HOME` under `.e2e/` (git-ignored) and ports other than 8080/9000/3307/2019 (use 18080/19000/13307).
- `CAMPP --prepare-runtime [--include composer]`: headless runtime download into the base folder.
- `CAMPP --serve`: headless PHP + DB + Caddy; prints `CAMPP_READY {json}`, stops on stdin close/Ctrl+C (`CAMPP_STOPPED`).
- `npm run e2e:laravel`: builds a Laravel "tasks" app on an isolated instance (`scripts/e2e-laravel.mjs`; run `cargo build` in `src-tauri/` first). Checks the installed CAMPP's settings by mtime/size only.
- The `#[ignore]`d integration tests in `process/manager.rs` run `taskkill /IM caddy.exe` etc. They kill *every* CAMPP's services, so don't run `cargo test -- --ignored` while an installed CAMPP is in use.

### App Data Directory Structure
```
<base>/
├── config/           # Generated configs (Caddyfile, php-fpm.conf, etc.)
├── mysql/data/       # MySQL datadir (Windows/macOS) or MariaDB datadir (Linux)
├── mariadb/data/     # Windows only: MariaDB datadir when MariaDB is the chosen engine
├── logs/             # Service logs
├── projects/         # User projects
└── runtime/          # Downloaded binaries
```

## Default Configuration

Ports are chosen to avoid conflicts with system services:
- Web Server: 8080
- PHP-FPM: 9000
- MariaDB: 3307
- phpMyAdmin: 8080/phpmyadmin

## Implementation Phases (from DEVELOPMENT_PLAN.md)

The project follows an 8-phase implementation plan:

1. **Project Foundation** - Tauri + React setup (complete)
2. **Runtime Download System** - First-run binary download wizard
3. **Process Manager** - Core process spawning and control
4. **Configuration Generation** - Dynamic config file generation
5. **MariaDB Initialization** - Database setup and credential management
6. **Dashboard UI** - Service control interface
7. **Basic Settings** - Port configuration, project folder selection
8. **MVP Release** - Cross-platform installers

## Important Files

| File | Purpose |
|------|---------|
| `src-tauri/tauri.conf.json` | Tauri app configuration (window, build settings) |
| `src-tauri/src/lib.rs` | Tauri commands and invoke_handler |
| `src-tauri/Cargo.toml` | Rust dependencies |
| `vite.config.ts` | Frontend dev server (port 1420) |
| `DEVELOPMENT_PLAN.md` | Full implementation plan and architecture details |

## Release Workflow

The GitHub Actions workflow (`.github/workflows/build.yml`) builds and releases for all platforms.

**Trigger**: Push a `v*` tag (e.g. `v0.3.4`). Version is read from `package.json`.

```bash
# After bumping version and committing:
git tag v0.3.4
git push origin v0.3.4
```

**Jobs**:
- `build-macOS` — Builds ARM64 + x64 DMGs, creates universal binary, signs and notarizes (requires Apple secrets)
- `build-windows` — Builds MSI and NSIS installer
- `build-linux` — Builds .deb, .AppImage, .rpm
- `create-release` — Collects all artifacts, creates a draft GitHub Release with auto-generated notes

**Required Secrets** (for macOS signing/notarization):
`APPLE_CERTIFICATE_BASE64`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_APP_PASSWORD`, `APPLE_TEAM_ID`

**Windows signing (SignPath Foundation)**: on when repo variable `SIGNPATH_ORGANIZATION_ID` + secret `SIGNPATH_API_TOKEN` are set (optional vars: `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`, `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG`). Signs installers + portable `CAMPP.exe` per `.signpath/artifact-configuration.xml`; each request waits (≤60 min) for manual approval in SignPath. The offline zip is built from the signed portable zip.

**Scoop manifest** (`bucket/campp.json`, installs the x64 portable zip): after publishing a release, run `~\scoop\apps\scoop\current\bin\checkver.ps1 -App campp -Dir bucket -Update` (takes the hash from `SHA256SUMS.txt`) and commit.

**Can also be triggered manually** via `workflow_dispatch` with a `create_release` toggle.

## Platform-Specific Notes

- **Windows**: WebView2 runtime required, builds use `windows_subsystem = "windows"` to prevent extra console
- **macOS**: Code signing and notarization required for distribution
- **Linux**: AppImage target for universal distribution
