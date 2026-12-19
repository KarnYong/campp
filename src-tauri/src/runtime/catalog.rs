//! Online runtime catalog (spec 007).
//!
//! The canonical `runtime-config.json` lives in the campp-runtime-binaries repo with a
//! detached minisign signature. At startup the app prefers a verified cached copy over
//! the bundled one, then fetches the latest pair in the background. Nothing here is
//! ever fatal: any failure keeps the catalog already in use.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use minisign_verify::{PublicKey, Signature};

use super::packages::{self, RuntimeConfig};

/// Format v1. A breaking format change is published under a new file name
/// (`runtime-config-v2.json`), so this app keeps reading v1.
pub const CATALOG_URL: &str =
    "https://raw.githubusercontent.com/KarnYong/campp-runtime-binaries/main/runtime-config.json";
pub const SIGNATURE_URL: &str =
    "https://raw.githubusercontent.com/KarnYong/campp-runtime-binaries/main/runtime-config.json.minisig";

/// Maintainer's catalog key (minisign public key line). Rotating it needs a CAMPP release.
pub const PUBLIC_KEY: &str = "RWQUzswnWpROjwZb9KtKTeGjcJ9/GfMW2OrN8Z+xC9UPKfx5NIKIVlir";

const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
const CATALOG_FILE: &str = "runtime-config.json";
const SIGNATURE_FILE: &str = "runtime-config.json.minisig";

/// Verify a prehashed minisign `sig_text` over the exact `bytes` with `public_key`.
/// Rejects legacy (non-prehashed) signatures and other keys. Shared with agent_prompts.
pub(crate) fn verify_signature(bytes: &[u8], sig_text: &str, public_key: &str) -> Result<(), String> {
    let pk = PublicKey::from_base64(public_key).map_err(|e| format!("public key: {e}"))?;
    let sig = Signature::decode(sig_text).map_err(|e| format!("signature: {e}"))?;
    pk.verify(bytes, &sig, false).map_err(|e| format!("signature: {e}"))
}

/// Verify `sig_text` over the exact `bytes` with `public_key`, then parse.
/// Rejects legacy (non-prehashed) signatures, other keys, and non-catalog JSON.
pub fn verify_and_parse_with(bytes: &[u8], sig_text: &str, public_key: &str) -> Result<RuntimeConfig, String> {
    verify_signature(bytes, sig_text, public_key)?;
    serde_json::from_slice::<RuntimeConfig>(bytes).map_err(|e| format!("catalog does not parse: {e}"))
}

/// `app >= min`, comparing dotted numbers; `-pre`/`+build` suffixes are ignored and
/// missing parts count as 0. An unparseable `min` is never satisfied (hide the entry).
pub fn version_at_least(app: &str, min: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let core = v.trim().split(['-', '+']).next()?;
        core.split('.').map(|p| p.parse::<u64>().ok()).collect()
    }
    let (Some(mut a), Some(mut m)) = (parts(app), parts(min)) else { return false };
    let n = a.len().max(m.len());
    a.resize(n, 0);
    m.resize(n, 0);
    a >= m
}

/// Hide entries that need a newer app; a component left without a default gets its
/// first remaining entry as default (FR-011, FR-012).
pub fn apply_compat(cfg: &mut RuntimeConfig, app_version: &str) {
    let ok = |min: &Option<String>| min.as_deref().is_none_or(|m| version_at_least(app_version, m));
    let b = &mut cfg.binaries;
    for bc in [Some(&mut b.caddy), Some(&mut b.php), Some(&mut b.mysql), b.mariadb.as_mut(),
               b.postgresql.as_mut(), b.ngrok.as_mut(), b.php_cli.as_mut(), b.node.as_mut()].into_iter().flatten() {
        bc.versions.retain(|v| ok(&v.min_app_version));
        if !bc.versions.iter().any(|v| v.selected) {
            if let Some(first) = bc.versions.first_mut() { first.selected = true; }
        }
    }
    for sc in [Some(&mut b.phpmyadmin), b.adminer.as_mut(), b.composer.as_mut()].into_iter().flatten() {
        sc.versions.retain(|v| ok(&v.min_app_version));
        if !sc.versions.iter().any(|v| v.selected) {
            if let Some(first) = sc.versions.first_mut() { first.selected = true; }
        }
    }
}

/// Hide entries with no download for this platform (`key` = `windowsX64` etc.), so a
/// Windows-only entry never shows on Linux/macOS. A component that would be left empty is
/// kept as is (e.g. MySQL on Linux): callers `unwrap()` its first entry.
pub fn apply_platform(cfg: &mut RuntimeConfig, key: &str) {
    let has = |u: &packages::Urls| {
        let url = match key {
            "windowsX64" => &u.windows_x64,
            "windowsArm64" => &u.windows_arm64,
            "linuxX64" => &u.linux_x64,
            "linuxArm64" => &u.linux_arm64,
            "macOSX64" => &u.macos_x64,
            "macOSArm64" => &u.macos_arm64,
            _ => return true,
        };
        url.as_deref().is_some_and(|s| !s.is_empty())
    };
    let b = &mut cfg.binaries;
    for bc in [Some(&mut b.caddy), Some(&mut b.php), Some(&mut b.mysql), b.mariadb.as_mut(),
               b.postgresql.as_mut(), b.ngrok.as_mut(), b.php_cli.as_mut(), b.node.as_mut()].into_iter().flatten() {
        if !bc.versions.iter().any(|v| has(&v.urls)) { continue; }
        bc.versions.retain(|v| has(&v.urls));
        if !bc.versions.iter().any(|v| v.selected) {
            if let Some(first) = bc.versions.first_mut() { first.selected = true; }
        }
    }
}

/// Compat filter for this build.
pub fn compat(mut cfg: RuntimeConfig) -> RuntimeConfig {
    apply_compat(&mut cfg, env!("CARGO_PKG_VERSION"));
    apply_platform(&mut cfg, &super::downloader::Platform::current().url_key());
    cfg
}

pub(crate) fn cache_dir() -> Option<PathBuf> {
    crate::config::AppSettings::config_dir()
}

fn load_cached_from(dir: &Path, public_key: &str) -> Option<RuntimeConfig> {
    let bytes = std::fs::read(dir.join(CATALOG_FILE)).ok()?;
    let sig = std::fs::read_to_string(dir.join(SIGNATURE_FILE)).ok()?;
    match verify_and_parse_with(&bytes, &sig, public_key) {
        Ok(cfg) => Some(compat(cfg)),
        Err(e) => {
            tracing::warn!("catalog cache rejected: {e}");
            None
        }
    }
}

/// The cached online catalog, if it still verifies and parses (FR-002, FR-008).
pub fn load_cached() -> Option<RuntimeConfig> {
    let cfg = load_cached_from(&cache_dir()?, PUBLIC_KEY)?;
    tracing::info!("Loaded runtime configuration from the cached online catalog");
    Some(cfg)
}

/// Atomic per file; signature first, catalog last, so a torn write fails verification
/// instead of pairing a new catalog with an old signature. Only called after a
/// successful `verify_and_parse_with` (FR-007).
fn save_cache(dir: &Path, bytes: &[u8], sig: &str) -> std::io::Result<()> {
    save_signed(dir, CATALOG_FILE, SIGNATURE_FILE, bytes, sig)
}

/// Write a verified file + signature pair into `dir` (signature first, file last).
pub(crate) fn save_signed(dir: &Path, file: &str, sig_file: &str, bytes: &[u8], sig: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, data) in [(sig_file, sig.as_bytes()), (file, bytes)] {
        let tmp = dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, dir.join(name))?;
    }
    Ok(())
}

/// One GET with whatever is left of the shared deadline (the request timeout covers the body).
async fn get(client: &reqwest::Client, url: &str, deadline: Instant) -> Result<Vec<u8>, String> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err("timed out".to_string());
    }
    let resp = client.get(url).timeout(left).send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("{url}: HTTP {status}"));
    }
    Ok(resp.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

/// Fetch + verify + parse a catalog pair, both requests within one FETCH_TIMEOUT (FR-003).
async fn fetch(catalog_url: &str, sig_url: &str, public_key: &str) -> Result<(Vec<u8>, String, RuntimeConfig), String> {
    let (bytes, sig) = fetch_signed(catalog_url, sig_url, public_key).await?;
    let cfg = serde_json::from_slice::<RuntimeConfig>(&bytes).map_err(|e| format!("catalog does not parse: {e}"))?;
    Ok((bytes, sig, cfg))
}

/// Fetch a file + its minisign signature within one FETCH_TIMEOUT and verify them.
/// Returns the exact verified bytes. Shared with agent_prompts.
pub(crate) async fn fetch_signed(url: &str, sig_url: &str, public_key: &str) -> Result<(Vec<u8>, String), String> {
    let deadline = Instant::now() + FETCH_TIMEOUT;
    let client = reqwest::Client::builder()
        .connect_timeout(FETCH_TIMEOUT)
        .user_agent(concat!("CAMPP/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let bytes = get(&client, url, deadline).await?;
    let sig = String::from_utf8(get(&client, sig_url, deadline).await?).map_err(|_| "signature is not text".to_string())?;
    verify_signature(&bytes, &sig, public_key)?;
    Ok((bytes, sig))
}

/// Fetch a verified pair and, only then, cache it in `dir`. A cache write failure is
/// logged and the catalog is still returned for this session. Anything rejected
/// never reaches `save_cache` (FR-007).
async fn refresh_into(dir: Option<&Path>, catalog_url: &str, sig_url: &str, public_key: &str) -> Result<RuntimeConfig, String> {
    let (bytes, sig, cfg) = fetch(catalog_url, sig_url, public_key).await?;
    match dir {
        Some(dir) => {
            if let Err(e) = save_cache(dir, &bytes, &sig) {
                tracing::warn!("catalog cache not saved ({}): {e}", dir.display());
            }
        }
        None => tracing::warn!("catalog cache not saved: no config folder"),
    }
    Ok(compat(cfg))
}

/// Fetch, verify and cache the latest catalog, then use it. On any failure nothing changes.
async fn refresh() -> Result<(), String> {
    let cfg = refresh_into(cache_dir().as_deref(), CATALOG_URL, SIGNATURE_URL, PUBLIC_KEY).await?;
    packages::set_runtime_config(cfg);
    Ok(())
}

/// Background refresh, once per GUI start (FR-003..FR-005). Never blocks, never fatal.
pub fn spawn_refresh() {
    tauri::async_runtime::spawn(async {
        match refresh().await {
            Ok(()) => tracing::info!("catalog refreshed"),
            Err(e) => tracing::warn!("catalog refresh failed: {e}"),
        }
    });
}

/// "Check for updates" on the Components page: the same refresh, on demand.
#[tauri::command]
pub async fn check_runtime_updates() -> Result<(), String> {
    refresh().await.map_err(|e| format!("Couldn't update the runtime list: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fixtures: a throwaway test key (not the release key), generated with
    // campp-runtime-binaries/scripts/update_runtimes.py.
    const TEST_KEY: &str = include_str!("testdata/test-key.pub");
    const CATALOG: &[u8] = include_bytes!("testdata/catalog.json");
    const CATALOG_SIG: &str = include_str!("testdata/catalog.json.minisig");
    const NOT_CATALOG: &[u8] = include_bytes!("testdata/not-catalog.json");
    const NOT_CATALOG_SIG: &str = include_str!("testdata/not-catalog.json.minisig");

    fn key() -> &'static str { TEST_KEY.trim() }

    #[test]
    fn valid_pair_is_accepted() {
        let cfg = verify_and_parse_with(CATALOG, CATALOG_SIG, key()).expect("valid");
        assert!(!cfg.binaries.php.versions.is_empty());
    }

    #[test]
    fn modified_byte_is_rejected() {
        let mut bad = CATALOG.to_vec();
        let i = bad.iter().position(|&b| b == b'8').unwrap();
        bad[i] = b'9';
        assert!(verify_and_parse_with(&bad, CATALOG_SIG, key()).is_err());
    }

    #[test]
    fn missing_or_garbage_signature_is_rejected() {
        assert!(verify_and_parse_with(CATALOG, "", key()).is_err());
        assert!(verify_and_parse_with(CATALOG, "404: Not Found", key()).is_err());
    }

    #[test]
    fn other_key_is_rejected() {
        // The release key did not sign the test fixture.
        assert!(verify_and_parse_with(CATALOG, CATALOG_SIG, PUBLIC_KEY).is_err());
    }

    #[test]
    fn signed_non_catalog_is_rejected() {
        let err = verify_and_parse_with(NOT_CATALOG, NOT_CATALOG_SIG, key()).unwrap_err();
        assert!(err.contains("does not parse"), "{err}");
    }

    #[test]
    fn cache_round_trip_and_tamper() {
        let dir = tempfile::tempdir().unwrap();
        save_cache(dir.path(), CATALOG, CATALOG_SIG).unwrap();
        assert!(load_cached_from(dir.path(), key()).is_some());
        let mut bad = CATALOG.to_vec();
        bad.push(b' ');
        std::fs::write(dir.path().join(CATALOG_FILE), bad).unwrap();
        assert!(load_cached_from(dir.path(), key()).is_none());
        assert!(load_cached_from(&dir.path().join("missing"), key()).is_none());
    }

    #[test]
    fn unreachable_host_fails_fast_without_panicking() {
        let start = std::time::Instant::now();
        let r = tauri::async_runtime::block_on(fetch("http://127.0.0.1:9/c.json", "http://127.0.0.1:9/c.minisig", key()));
        assert!(r.is_err());
        assert!(start.elapsed() <= FETCH_TIMEOUT + Duration::from_secs(2));
    }

    /// Serves `routes` (path -> body) over plain HTTP on 127.0.0.1, one connection each.
    fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(routes.len()) {
                let mut s = stream.unwrap();
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                let body = routes.iter().find(|(p, _)| *p == path).map(|(_, b)| b.clone());
                let (status, body) = match body { Some(b) => ("200 OK", b), None => ("404 Not Found", Vec::new()) };
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        format!("http://{addr}")
    }

    fn is_empty_dir(p: &Path) -> bool {
        std::fs::read_dir(p).map(|mut d| d.next().is_none()).unwrap_or(true)
    }

    #[test]
    fn rejected_fetch_writes_nothing_to_the_cache() {
        let mut tampered = CATALOG.to_vec();
        tampered.push(b' ');
        let base = serve(vec![("/c.json", tampered), ("/c.json.minisig", CATALOG_SIG.as_bytes().to_vec())]);
        let dir = tempfile::tempdir().unwrap();
        let r = tauri::async_runtime::block_on(refresh_into(
            Some(dir.path()), &format!("{base}/c.json"), &format!("{base}/c.json.minisig"), key()));
        assert!(r.is_err());
        assert!(is_empty_dir(dir.path()));

        // Missing signature (404) and an unreachable host: also nothing cached.
        let base = serve(vec![("/c.json", CATALOG.to_vec())]);
        let r = tauri::async_runtime::block_on(refresh_into(
            Some(dir.path()), &format!("{base}/c.json"), &format!("{base}/c.json.minisig"), key()));
        assert!(r.is_err());
        let r = tauri::async_runtime::block_on(refresh_into(
            Some(dir.path()), "http://127.0.0.1:9/c.json", "http://127.0.0.1:9/c.minisig", key()));
        assert!(r.is_err());
        assert!(is_empty_dir(dir.path()));
    }

    #[test]
    fn verified_fetch_is_cached_and_reloads() {
        let base = serve(vec![("/c.json", CATALOG.to_vec()), ("/c.json.minisig", CATALOG_SIG.as_bytes().to_vec())]);
        let dir = tempfile::tempdir().unwrap();
        let r = tauri::async_runtime::block_on(refresh_into(
            Some(dir.path()), &format!("{base}/c.json"), &format!("{base}/c.json.minisig"), key()));
        assert!(r.is_ok(), "{:?}", r.err());
        assert_eq!(std::fs::read(dir.path().join(CATALOG_FILE)).unwrap(), CATALOG);
        assert!(load_cached_from(dir.path(), key()).is_some());
    }

    #[test]
    fn version_compare() {
        assert!(version_at_least("0.5.0", "0.5.0"));
        assert!(version_at_least("0.5.1", "0.5"));
        assert!(version_at_least("1.0.0", "0.9.9"));
        assert!(!version_at_least("0.5.0", "0.6.0"));
        assert!(!version_at_least("0.5.0", "0.5.0.1"));
        assert!(version_at_least("0.6.0-beta.1", "0.6.0"));
        assert!(!version_at_least("0.6.0", "garbage"));
    }

    #[test]
    fn compat_hides_too_new_and_promotes_default() {
        let mut cfg = verify_and_parse_with(CATALOG, CATALOG_SIG, key()).unwrap();
        let php = &mut cfg.binaries.php.versions;
        let total = php.len();
        assert!(total >= 2);
        for v in php.iter_mut() { v.selected = false; }
        php[0].selected = true;
        php[0].min_app_version = Some("99.0.0".into());
        apply_compat(&mut cfg, "0.5.0");
        let php = &cfg.binaries.php.versions;
        assert_eq!(php.len(), total - 1);
        assert_eq!(php.iter().filter(|v| v.selected).count(), 1);
        assert!(php[0].selected);
    }

    #[test]
    fn platform_hides_entries_without_a_url() {
        let mut cfg = verify_and_parse_with(CATALOG, CATALOG_SIG, key()).unwrap();
        let php = &mut cfg.binaries.php.versions;
        let total = php.len();
        php[0].urls.linux_x64 = None; // php[0] is the default
        apply_platform(&mut cfg, "linuxX64");
        let php = &cfg.binaries.php.versions;
        assert!(php.iter().all(|v| v.urls.linux_x64.is_some()));
        assert!(php.len() < total);
        assert_eq!(php.iter().filter(|v| v.selected).count(), 1);
        // MySQL ships no Linux build: left untouched instead of emptied.
        let mysql = cfg.binaries.mysql.versions.len();
        apply_platform(&mut cfg, "linuxX64");
        assert_eq!(cfg.binaries.mysql.versions.len(), mysql);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let mut v: serde_json::Value = serde_json::from_slice(CATALOG).unwrap();
        v["future_field"] = serde_json::json!({"x": 1});
        v["binaries"]["php"]["versions"][0]["another"] = serde_json::json!(true);
        let cfg: RuntimeConfig = serde_json::from_value(v).unwrap();
        assert!(!cfg.binaries.php.versions.is_empty());
    }
}
