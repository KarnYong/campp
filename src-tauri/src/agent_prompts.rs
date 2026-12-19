//! Prompt templates for AI coding agents (Sites > Prompt for AI agent).
//!
//! Same trust model as the runtime catalog (spec 007): `agent-prompts.json` lives in the
//! campp-runtime-binaries repo with a minisign signature by the catalog key. These prompts
//! get pasted into agents that run commands, so an unverified list is never used. Load
//! order: verified cache in the config dir, else the copy built into the app. "Reload list"
//! fetches, verifies and caches the latest; a failure keeps the current list.

use std::path::Path;

use serde_json::Value;

use crate::runtime::catalog::{self, PUBLIC_KEY};

/// Format v1. A breaking change is published under a new name (`agent-prompts-v2.json`).
const URL: &str = "https://raw.githubusercontent.com/KarnYong/campp-runtime-binaries/main/agent-prompts.json";
const SIG_URL: &str = "https://raw.githubusercontent.com/KarnYong/campp-runtime-binaries/main/agent-prompts.json.minisig";
const FILE: &str = "agent-prompts.json";
const SIG_FILE: &str = "agent-prompts.json.minisig";

/// Built-in copy (`update_runtimes.py --sync-bundle --config agent-prompts.json`).
const BUNDLED: &[u8] = include_bytes!("../agent-prompts.json");

/// A v1 list: `{"version": 1, "prompts": [{id, group, label, requires, task}]}`.
fn parse(bytes: &[u8]) -> Result<Value, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("prompt list does not parse: {e}"))?;
    let ok = v["version"] == 1
        && v["prompts"].as_array().is_some_and(|ps| {
            ps.iter().all(|p| p["id"].is_string() && p["label"].is_string() && p["task"].is_array())
        });
    if !ok {
        return Err("prompt list is not a v1 list".to_string());
    }
    Ok(v)
}

fn load_cached_from(dir: &Path, public_key: &str) -> Option<Value> {
    let bytes = std::fs::read(dir.join(FILE)).ok()?;
    let sig = std::fs::read_to_string(dir.join(SIG_FILE)).ok()?;
    match catalog::verify_signature(&bytes, &sig, public_key).and_then(|_| parse(&bytes)) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("agent prompt cache rejected: {e}");
            None
        }
    }
}

async fn refresh_into(dir: Option<&Path>, url: &str, sig_url: &str, public_key: &str) -> Result<Value, String> {
    let (bytes, sig) = catalog::fetch_signed(url, sig_url, public_key).await?;
    let v = parse(&bytes)?;
    if let Some(dir) = dir {
        if let Err(e) = catalog::save_signed(dir, FILE, SIG_FILE, &bytes, &sig) {
            tracing::warn!("agent prompt cache not saved ({}): {e}", dir.display());
        }
    }
    Ok(v)
}

/// The current list: the verified cached copy, else the built-in one.
#[tauri::command]
pub fn get_agent_prompts() -> Value {
    catalog::cache_dir()
        .and_then(|d| load_cached_from(&d, PUBLIC_KEY))
        .unwrap_or_else(|| parse(BUNDLED).expect("built-in agent-prompts.json is a v1 list"))
}

/// Fetch, verify and cache the latest list. On any failure nothing changes.
#[tauri::command]
pub async fn reload_agent_prompts() -> Result<Value, String> {
    refresh_into(catalog::cache_dir().as_deref(), URL, SIG_URL, PUBLIC_KEY)
        .await
        .map_err(|e| format!("Couldn't update the prompt list: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Throwaway test key (not the release key); fixture signed with update_runtimes.py's signer.
    const TEST_KEY: &str = include_str!("runtime/testdata/prompts-test-key.pub");
    const FIXTURE: &[u8] = include_bytes!("runtime/testdata/agent-prompts.json");
    const FIXTURE_SIG: &str = include_str!("runtime/testdata/agent-prompts.json.minisig");

    fn key() -> &'static str { TEST_KEY.trim() }

    #[test]
    fn built_in_list_is_valid() {
        let v = parse(BUNDLED).unwrap();
        assert!(v["prompts"].as_array().unwrap().len() >= 10);
    }

    #[test]
    fn only_verified_lists_are_cached_and_loaded() {
        let dir = tempfile::tempdir().unwrap();
        catalog::save_signed(dir.path(), FILE, SIG_FILE, FIXTURE, FIXTURE_SIG).unwrap();
        assert!(load_cached_from(dir.path(), key()).is_some());
        // Another key (the release key didn't sign the fixture) or a changed byte: rejected.
        assert!(load_cached_from(dir.path(), PUBLIC_KEY).is_none());
        let mut bad = FIXTURE.to_vec();
        bad.push(b' ');
        std::fs::write(dir.path().join(FILE), bad).unwrap();
        assert!(load_cached_from(dir.path(), key()).is_none());
    }

    #[test]
    fn not_a_prompt_list_is_rejected() {
        assert!(parse(br#"{"version":1,"prompts":[{"id":"x"}]}"#).is_err());
        assert!(parse(br#"{"version":2,"prompts":[]}"#).is_err());
        assert!(parse(b"404: Not Found").is_err());
    }

    #[test]
    fn unreachable_reload_fails_and_caches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let r = tauri::async_runtime::block_on(refresh_into(
            Some(dir.path()), "http://127.0.0.1:9/p.json", "http://127.0.0.1:9/p.minisig", key()));
        assert!(r.is_err());
        assert!(!dir.path().join(FILE).exists());
    }
}
