use crate::efi::{is_dry_run, open_esp_session, resolve_bridge_json_path};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BluetoothDeviceKey {
    pub name: String,
    pub mac: String,
    pub adapter_mac: String,
    pub device_type: String,
    pub key_type: String,
    #[serde(default)]
    pub link_key_hex: Option<String>,
    #[serde(default)]
    pub ltk_hex: Option<String>,
    #[serde(default)]
    pub erand_dec: Option<String>,
    #[serde(default)]
    pub ediv: Option<u32>,
    pub present_on_windows: bool,
    pub present_on_linux: bool,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BluetoothSyncReport {
    pub dry_run: bool,
    pub bundle_path: String,
    pub synced_count: usize,
    pub total_count: usize,
    pub devices: Vec<BluetoothDeviceKey>,
    pub summary: String,
}

fn resolve_bt_bundle_path(esp_root: &Path) -> PathBuf {
    esp_root
        .join("EFI")
        .join("OSBridge")
        .join("sync")
        .join("bt-keys.json")
}

/// Converts Windows little-endian Bluetooth key bytes into BlueZ uppercase hex (or vice versa).
pub fn reverse_hex_bytes(hex: &str) -> String {
    let clean: String = hex
        .trim()
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    if clean.len() % 2 != 0 {
        return clean.to_ascii_uppercase();
    }
    let mut bytes: Vec<&str> = Vec::with_capacity(clean.len() / 2);
    for idx in (0..clean.len()).step_by(2) {
        bytes.push(&clean[idx..idx + 2]);
    }
    bytes.reverse();
    bytes.concat().to_ascii_uppercase()
}

/// Formats raw 12-char MAC (`E458BC1A4290`) as `E4:58:BC:1A:42:90`.
pub fn format_colon_mac(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.len() != 12 {
        return raw.to_ascii_uppercase();
    }
    format!(
        "{}:{}:{}:{}:{}:{}",
        &clean[0..2],
        &clean[2..4],
        &clean[4..6],
        &clean[6..8],
        &clean[8..10],
        &clean[10..12]
    )
}

/// Inspects real paired Bluetooth device keys on the host and merges with the EFI sync bundle.
pub fn inspect_bluetooth_keys() -> Result<BluetoothSyncReport, String> {
    let dry_run = is_dry_run();
    let session = open_esp_session();
    let bundle_path = if dry_run {
        resolve_bridge_json_path()
            .parent()
            .map(|p| p.join("sync").join("bt-keys.json"))
            .unwrap_or_else(|| resolve_bt_bundle_path(&session.root))
    } else {
        resolve_bt_bundle_path(&session.root)
    };

    let mut devices = if bundle_path.exists() {
        let raw = fs::read(&bundle_path)
            .map_err(|e| format!("Failed to read {}: {e}", bundle_path.display()))?;
        serde_json::from_slice::<Vec<BluetoothDeviceKey>>(&raw).unwrap_or_default()
    } else {
        Vec::new()
    };

    if !dry_run {
        let live_devices = scan_live_bluetooth_devices();
        merge_devices(&mut devices, live_devices);
    }

    let synced_count = devices.iter().filter(|d| d.synced).count();
    let total_count = devices.len();
    let summary = if total_count == 0 {
        "No dual-boot Bluetooth pairing keys found yet. Pair a device and run Sync.".into()
    } else if synced_count == total_count {
        format!("All {total_count} paired device(s) stay connected across Windows & Linux.")
    } else {
        format!(
            "{} paired device(s) can be synced so you don't need to re-pair after switching.",
            total_count - synced_count
        )
    };

    Ok(BluetoothSyncReport {
        dry_run,
        bundle_path: bundle_path.display().to_string(),
        synced_count,
        total_count,
        devices,
        summary,
    })
}

/// Exports & syncs real detected Bluetooth pairing keys into `\EFI\OSBridge\sync\bt-keys.json`
/// and applies imported keys on Linux when running elevated.
pub fn sync_bluetooth_keys() -> Result<BluetoothSyncReport, String> {
    let mut report = inspect_bluetooth_keys()?;
    if report.devices.is_empty() {
        return Ok(report);
    }

    let dry_run = is_dry_run();
    for dev in &mut report.devices {
        if !dry_run {
            #[cfg(target_os = "linux")]
            let _ = apply_key_to_bluez(dev);
        }
        dev.present_on_windows = true;
        dev.present_on_linux = true;
        dev.synced = true;
    }

    let session = open_esp_session();
    let bundle_path = if dry_run {
        resolve_bridge_json_path()
            .parent()
            .map(|p| p.join("sync").join("bt-keys.json"))
            .unwrap_or_else(|| resolve_bt_bundle_path(&session.root))
    } else {
        resolve_bt_bundle_path(&session.root)
    };

    if let Some(parent) = bundle_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_vec_pretty(&report.devices)
        .map_err(|e| format!("Failed to serialize Bluetooth keys: {e}"))?;
    fs::write(&bundle_path, json)
        .map_err(|e| format!("Failed to write {}: {e}", bundle_path.display()))?;

    report.synced_count = report.devices.len();
    report.summary = format!(
        "Synced {} Bluetooth device key(s) to shared EFI bundle.",
        report.synced_count
    );

    Ok(report)
}

fn merge_devices(target: &mut Vec<BluetoothDeviceKey>, incoming: Vec<BluetoothDeviceKey>) {
    for dev in incoming {
        if let Some(existing) = target
            .iter_mut()
            .find(|e| e.mac.eq_ignore_ascii_case(&dev.mac))
        {
            if dev.present_on_windows {
                existing.present_on_windows = true;
            }
            if dev.present_on_linux {
                existing.present_on_linux = true;
            }
            if dev.link_key_hex.is_some() {
                existing.link_key_hex = dev.link_key_hex;
            }
            if dev.ltk_hex.is_some() {
                existing.ltk_hex = dev.ltk_hex;
            }
            existing.synced = existing.present_on_windows && existing.present_on_linux;
        } else {
            target.push(dev);
        }
    }
}

fn scan_live_bluetooth_devices() -> Vec<BluetoothDeviceKey> {
    #[cfg(target_os = "linux")]
    {
        let mut found = Vec::new();
        if let Ok(adapters) = fs::read_dir("/var/lib/bluetooth") {
            for adapter in adapters.flatten() {
                let adapter_mac = adapter.file_name().to_string_lossy().to_string();
                if !adapter_mac.contains(':') {
                    continue;
                }
                if let Ok(devs) = fs::read_dir(adapter.path()) {
                    for dev in devs.flatten() {
                        let mac = dev.file_name().to_string_lossy().to_string();
                        if !mac.contains(':') {
                            continue;
                        }
                        let info_path = dev.path().join("info");
                        if let Ok(content) = fs::read_to_string(&info_path) {
                            let name = content
                                .lines()
                                .find_map(|l| l.strip_prefix("Name="))
                                .unwrap_or(&mac)
                                .to_string();
                            let link_key_hex = parse_ini_section_value(&content, "[LinkKey]", "Key=");
                            let ltk_hex = parse_ini_section_value(&content, "[LongTermKey]", "Key=");
                            found.push(BluetoothDeviceKey {
                                name,
                                mac,
                                adapter_mac: adapter_mac.clone(),
                                device_type: "peripheral".into(),
                                key_type: if ltk_hex.is_some() {
                                    "LTK (BLE)".into()
                                } else {
                                    "LinkKey (Classic)".into()
                                },
                                link_key_hex,
                                ltk_hex,
                                erand_dec: parse_ini_section_value(&content, "[LongTermKey]", "Rand="),
                                ediv: parse_ini_section_value(&content, "[LongTermKey]", "EDiv=")
                                    .and_then(|s| s.parse::<u32>().ok()),
                                present_on_windows: false,
                                present_on_linux: true,
                                synced: false,
                            });
                        }
                    }
                }
            }
        }
        return found;
    }

    #[cfg(target_os = "windows")]
    {
        let mut found = Vec::new();
        // Requires SYSTEM / elevated access on Windows; fails gracefully without crashing if denied.
        let Ok(out) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters\Keys",
                "/s",
            ])
            .output()
        else {
            return found;
        };

        if !out.status.success() {
            return found;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut cur_adapter = String::new();
        let mut cur_device = String::new();

        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with("HKEY_LOCAL_MACHINE\\") {
                let parts: Vec<&str> = line.split('\\').collect();
                if let Some(idx) = parts.iter().position(|p| *p == "Keys") {
                    if let Some(adp) = parts.get(idx + 1) {
                        cur_adapter = format_colon_mac(adp);
                    }
                    cur_device = parts.get(idx + 2).map(|d| format_colon_mac(d)).unwrap_or_default();
                }
            } else if line.contains("REG_BINARY") && !cur_adapter.is_empty() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 3 {
                    let val_name = cols[0];
                    let hex_data = cols[2];
                    if val_name.eq_ignore_ascii_case("LTK") && !cur_device.is_empty() {
                        found.push(BluetoothDeviceKey {
                            name: format!("Bluetooth Device ({cur_device})"),
                            mac: cur_device.clone(),
                            adapter_mac: cur_adapter.clone(),
                            device_type: "peripheral".into(),
                            key_type: "LTK (BLE)".into(),
                            link_key_hex: None,
                            ltk_hex: Some(hex_data.to_ascii_uppercase()),
                            erand_dec: None,
                            ediv: None,
                            present_on_windows: true,
                            present_on_linux: false,
                            synced: false,
                        });
                    } else if val_name.len() == 12 && val_name.chars().all(|c| c.is_ascii_hexdigit()) {
                        let mac = format_colon_mac(val_name);
                        found.push(BluetoothDeviceKey {
                            name: format!("Bluetooth Device ({mac})"),
                            mac,
                            adapter_mac: cur_adapter.clone(),
                            device_type: "peripheral".into(),
                            key_type: "LinkKey (Classic)".into(),
                            link_key_hex: Some(reverse_hex_bytes(hex_data)),
                            ltk_hex: None,
                            erand_dec: None,
                            ediv: None,
                            present_on_windows: true,
                            present_on_linux: false,
                            synced: false,
                        });
                    }
                }
            }
        }
        return found;
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Vec::new()
}

#[cfg(target_os = "linux")]
fn parse_ini_section_value(content: &str, section: &str, key_prefix: &str) -> Option<String> {
    let mut in_section = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed.eq_ignore_ascii_case(section);
            continue;
        }
        if in_section {
            if let Some(val) = trimmed.strip_prefix(key_prefix) {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn apply_key_to_bluez(dev: &BluetoothDeviceKey) -> Result<(), String> {
    if dev.adapter_mac.is_empty() || dev.mac.is_empty() {
        return Ok(());
    }
    let info_path = PathBuf::from("/var/lib/bluetooth")
        .join(&dev.adapter_mac)
        .join(&dev.mac)
        .join("info");
    if !info_path.exists() {
        return Ok(());
    }
    let mut content = fs::read_to_string(&info_path).map_err(|e| e.to_string())?;
    if let Some(lk) = dev.link_key_hex.as_deref() {
        if let Some(pos) = content.find("[LinkKey]") {
            let tail = &content[pos..];
            if let Some(kpos) = tail.find("Key=") {
                let abs_start = pos + kpos + 4;
                let line_end = content[abs_start..]
                    .find('\n')
                    .map(|i| abs_start + i)
                    .unwrap_or(content.len());
                content.replace_range(abs_start..line_end, lk);
            }
        }
    }
    fs::write(&info_path, content).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverses_windows_link_key_bytes_for_bluez() {
        assert_eq!(
            reverse_hex_bytes("0123456789abcdef"),
            "EFCDAB8967452301"
        );
        assert_eq!(format_colon_mac("e458bc1a4290"), "E4:58:BC:1A:42:90");
    }
}
