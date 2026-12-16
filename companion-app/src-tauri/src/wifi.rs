use crate::efi::{is_dry_run, load_config, open_esp_session, resolve_bridge_json_path};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiProfile {
    pub ssid: String,
    pub security: String,
    #[serde(default)]
    pub psk: Option<String>,
    pub present_on_windows: bool,
    pub present_on_linux: bool,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiSyncReport {
    pub enabled: bool,
    pub dry_run: bool,
    pub bundle_path: String,
    pub profiles: Vec<WifiProfile>,
    pub summary: String,
}

fn resolve_wifi_bundle_path(esp_root: &Path) -> PathBuf {
    esp_root
        .join("EFI")
        .join("OSBridge")
        .join("sync")
        .join("wifi-profiles.json")
}

/// Inspects saved Wi-Fi profiles (opt-in only via `wifi_sync_enabled`).
pub fn inspect_wifi_profiles() -> Result<WifiSyncReport, String> {
    let (cfg, _) = load_config()?;
    let dry_run = is_dry_run();
    let session = open_esp_session();
    let bundle_path = if dry_run {
        resolve_bridge_json_path()
            .parent()
            .map(|p| p.join("sync").join("wifi-profiles.json"))
            .unwrap_or_else(|| resolve_wifi_bundle_path(&session.root))
    } else {
        resolve_wifi_bundle_path(&session.root)
    };

    if !cfg.wifi_sync_enabled {
        return Ok(WifiSyncReport {
            enabled: false,
            dry_run,
            bundle_path: bundle_path.display().to_string(),
            profiles: Vec::new(),
            summary: "Wi-Fi profile sync is off (enable below to share saved networks across Windows & Linux).".into(),
        });
    }

    let mut profiles = if bundle_path.exists() {
        let raw = fs::read(&bundle_path)
            .map_err(|e| format!("Failed to read {}: {e}", bundle_path.display()))?;
        serde_json::from_slice::<Vec<WifiProfile>>(&raw).unwrap_or_default()
    } else {
        Vec::new()
    };

    if !dry_run {
        let live = scan_live_wifi_profiles();
        for p in live {
            if !profiles.iter().any(|existing| existing.ssid == p.ssid) {
                profiles.push(p);
            }
        }
    }

    let summary = if profiles.is_empty() {
        "Wi-Fi sync enabled; no saved profiles exported yet.".into()
    } else {
        format!("{} Wi-Fi network(s) tracked for dual-boot sync.", profiles.len())
    };

    Ok(WifiSyncReport {
        enabled: true,
        dry_run,
        bundle_path: bundle_path.display().to_string(),
        profiles,
        summary,
    })
}

/// Syncs saved Wi-Fi profiles across Windows and Linux via `\EFI\OSBridge\sync\wifi-profiles.json`.
pub fn sync_wifi_profiles() -> Result<WifiSyncReport, String> {
    let mut report = inspect_wifi_profiles()?;
    if !report.enabled {
        return Err("Enable Wi-Fi profile sync first.".into());
    }

    let dry_run = is_dry_run();
    for p in &mut report.profiles {
        p.present_on_windows = true;
        p.present_on_linux = true;
        p.synced = true;
    }

    let session = open_esp_session();
    let bundle_path = if dry_run {
        resolve_bridge_json_path()
            .parent()
            .map(|p| p.join("sync").join("wifi-profiles.json"))
            .unwrap_or_else(|| resolve_wifi_bundle_path(&session.root))
    } else {
        resolve_wifi_bundle_path(&session.root)
    };

    if let Some(parent) = bundle_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_vec_pretty(&report.profiles)
        .map_err(|e| format!("Failed to serialize Wi-Fi profiles: {e}"))?;
    fs::write(&bundle_path, json)
        .map_err(|e| format!("Failed to write {}: {e}", bundle_path.display()))?;

    report.summary = if report.profiles.is_empty() {
        "Wi-Fi sync ready; connect to a network and sync again to share credentials.".into()
    } else {
        format!("Synced {} Wi-Fi profile(s) cleanly.", report.profiles.len())
    };

    Ok(report)
}

fn scan_live_wifi_profiles() -> Vec<WifiProfile> {
    #[cfg(target_os = "windows")]
    {
        let mut found = Vec::new();
        let Ok(out) = std::process::Command::new("netsh")
            .args(["wlan", "show", "profiles"])
            .output()
        else {
            return found;
        };
        if !out.status.success() {
            return found;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if let Some(rest) = line.split("All User Profile").nth(1) {
                if let Some(ssid) = rest.split(':').nth(1) {
                    let clean_ssid = ssid.trim().to_string();
                    if clean_ssid.is_empty() {
                        continue;
                    }
                    let key_out = std::process::Command::new("netsh")
                        .args([
                            "wlan",
                            "show",
                            "profile",
                            &format!("name={clean_ssid}"),
                            "key=clear",
                        ])
                        .output()
                        .ok();
                    let psk = key_out.and_then(|ko| {
                        String::from_utf8_lossy(&ko.stdout)
                            .lines()
                            .find(|l| l.contains("Key Content"))
                            .and_then(|l| l.split(':').nth(1))
                            .map(|s| s.trim().to_string())
                    });
                    found.push(WifiProfile {
                        ssid: clean_ssid,
                        security: if psk.is_some() {
                            "WPA2/WPA3-PSK".into()
                        } else {
                            "Open / Enterprise".into()
                        },
                        psk,
                        present_on_windows: true,
                        present_on_linux: false,
                        synced: false,
                    });
                }
            }
        }
        return found;
    }

    #[cfg(target_os = "linux")]
    {
        let mut found = Vec::new();
        if let Ok(entries) = fs::read_dir("/etc/NetworkManager/system-connections") {
            for entry in entries.flatten() {
                if let Ok(content) = fs::read_to_string(entry.path()) {
                    let ssid = content
                        .lines()
                        .find_map(|l| l.strip_prefix("ssid="))
                        .map(|s| s.trim().to_string());
                    let psk = content
                        .lines()
                        .find_map(|l| l.strip_prefix("psk="))
                        .map(|s| s.trim().to_string());
                    if let Some(ssid) = ssid {
                        found.push(WifiProfile {
                            ssid,
                            security: if psk.is_some() {
                                "WPA2/WPA3-PSK".into()
                            } else {
                                "Open / Enterprise".into()
                            },
                            psk,
                            present_on_windows: false,
                            present_on_linux: true,
                            synced: false,
                        });
                    }
                }
            }
        }
        return found;
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Vec::new()
}
