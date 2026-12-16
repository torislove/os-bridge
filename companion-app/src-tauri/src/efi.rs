use crate::esp_windows::{scan_esp_for_os_entries, EspSession};
use os_bridge_shared::BridgeConfig;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Resolves whether host mutations are simulated (true ONLY inside unit tests or when `OS_BRIDGE_DRY_RUN=1`).
pub fn is_dry_run() -> bool {
    if let Ok(val) = env::var("OS_BRIDGE_DRY_RUN") {
        if val == "1" || val.eq_ignore_ascii_case("true") {
            return true;
        }
        if val == "0" || val.eq_ignore_ascii_case("false") {
            return false;
        }
    }

    cfg!(test)
}

fn sandbox_esp_root() -> PathBuf {
    if let Ok(custom_dir) = env::var("OS_BRIDGE_EFI_DIR") {
        return PathBuf::from(custom_dir);
    }
    env::temp_dir().join("os-bridge-sandbox")
}

/// Opens a live or sandbox ESP session depending on `is_dry_run()`.
pub fn open_esp_session() -> EspSession {
    let fallback = live_or_sandbox_esp_root();
    EspSession::open_readwrite(is_dry_run(), fallback)
}

/// Executes `f` while holding an active ESP mount session so temporary Windows mounts
/// remain available for the entire operation and unmount cleanly afterward.
pub fn with_esp_root<F, R>(f: F) -> R
where
    F: FnOnce(&Path) -> R,
{
    if is_dry_run() {
        let root = resolve_bridge_json_path()
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(sandbox_esp_root);
        return f(&root);
    }
    let session = open_esp_session();
    f(&session.root)
}

fn live_or_sandbox_esp_root() -> PathBuf {
    if is_dry_run() {
        return sandbox_esp_root();
    }

    #[cfg(target_os = "linux")]
    {
        for candidate in ["/boot/efi", "/efi", "/boot"] {
            let p = PathBuf::from(candidate);
            if p.join("EFI").exists() {
                return p;
            }
        }
        return PathBuf::from("/boot/efi");
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data).join("OS-Bridge").join("esp-cache");
        }
        sandbox_esp_root()
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        sandbox_esp_root()
    }
}

/// Returns the expected path to `bridge.json` (preferring an active ESP session in live mode).
pub fn resolve_bridge_json_path() -> PathBuf {
    if let Ok(custom_dir) = env::var("OS_BRIDGE_EFI_DIR") {
        return PathBuf::from(custom_dir)
            .join("EFI")
            .join("OSBridge")
            .join("bridge.json");
    }

    let root = live_or_sandbox_esp_root();
    root.join("EFI").join("OSBridge").join("bridge.json")
}

/// Loads `bridge.json` (auto-mounting Windows ESP temporarily in live mode if needed)
/// and merges any newly detected real OS bootloaders from `\EFI\*`.
pub fn load_config() -> Result<(BridgeConfig, PathBuf), String> {
    let dry_run = is_dry_run();
    if !dry_run {
        let session = open_esp_session();
        let cfg_path = session.root.join("EFI").join("OSBridge").join("bridge.json");
        let mut cfg = if cfg_path.exists() {
            let bytes = fs::read(&cfg_path)
                .map_err(|e| format!("Failed to read {}: {e}", cfg_path.display()))?;
            BridgeConfig::from_json_bytes(&bytes)
                .map_err(|e| format!("Failed to parse {}: {e}", cfg_path.display()))?
        } else {
            let mut base = BridgeConfig::default();
            // On live host without an existing bridge.json, only keep actually present OSes (plus scanned ESP entries below)
            if cfg!(target_os = "windows") {
                base.entries.retain(|e| e.id.eq_ignore_ascii_case("windows"));
                base.default_os = "windows".into();
            } else if cfg!(target_os = "linux") {
                base.entries.clear();
            }
            base
        };

        let scanned = scan_esp_for_os_entries(&session.root);
        if !scanned.is_empty() {
            for detected in scanned {
                if !cfg.entries.iter().any(|e| {
                    e.id.eq_ignore_ascii_case(&detected.id)
                        || e.efi_path.eq_ignore_ascii_case(&detected.efi_path)
                }) {
                    cfg.entries.push(detected);
                }
            }
            cfg.sanitize();
        }
        return Ok((cfg, cfg_path));
    }

    let path = resolve_bridge_json_path();
    if !path.exists() {
        let cfg = BridgeConfig::default();
        save_config_to(&path, &cfg)?;
        return Ok((cfg, path));
    }

    let bytes = fs::read(&path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let cfg = BridgeConfig::from_json_bytes(&bytes)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
    Ok((cfg, path))
}

/// Persists `BridgeConfig` to `bridge.json` (mounting Windows ESP temporarily if in live mode).
pub fn save_config(cfg: &BridgeConfig) -> Result<PathBuf, String> {
    let mut sanitized = cfg.clone();
    sanitized.sanitize();

    if !is_dry_run() {
        let session = open_esp_session();
        let cfg_path = session.root.join("EFI").join("OSBridge").join("bridge.json");
        save_config_to(&cfg_path, &sanitized)?;
        return Ok(cfg_path);
    }

    let path = resolve_bridge_json_path();
    save_config_to(&path, &sanitized)?;
    Ok(path)
}

fn save_config_to(path: &Path, cfg: &BridgeConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let bytes = cfg
        .to_json_vec()
        .map_err(|e| format!("Failed to serialize bridge.json: {e}"))?;
    fs::write(path, bytes)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(())
}
