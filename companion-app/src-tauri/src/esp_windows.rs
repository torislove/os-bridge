use crate::cmd_exec::run_hidden_with_timeout;
use os_bridge_shared::{BridgeConfig, OsEntry, WINDOWS_EFI_PATH};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

static ESP_OP_LOCK: Mutex<()> = Mutex::new(());

/// RAII handle to an EFI System Partition directory.
/// Serializes Windows `mountvol` access with `ESP_OP_LOCK` so concurrent background calls
/// never churn drive letters or trigger PnP flicker.
pub struct EspSession {
    pub root: PathBuf,
    temp_drive: Option<String>,
    _lock: Option<MutexGuard<'static, ()>>,
}

impl EspSession {
    pub fn open_readwrite(dry_run: bool, fallback_root: PathBuf) -> Self {
        Self::open(dry_run, fallback_root)
    }

    fn open(dry_run: bool, fallback_root: PathBuf) -> Self {
        let lock = ESP_OP_LOCK.lock().ok();
        if dry_run {
            return Self {
                root: fallback_root,
                temp_drive: None,
                _lock: lock,
            };
        }

        #[cfg(target_os = "windows")]
        {
            // Check ALL already-mounted letters (e.g. N:, S:, Z:) for the real Windows EFI Boot Manager first
            for ch in 'A'..='Z' {
                if ch == 'C' {
                    continue;
                }
                let root = PathBuf::from(format!("{ch}:\\"));
                if root.join("EFI").join("Microsoft").join("Boot").join("bootmgfw.efi").exists()
                    || root.join("EFI").join("OSBridge").exists()
                {
                    return Self {
                        root,
                        temp_drive: None,
                        _lock: lock,
                    };
                }
            }

            // Pick a free drive letter from Z: down to M: and mount ESP temporarily via mountvol
            for ch in ('M'..='Z').rev() {
                let drive = format!("{ch}:");
                let root = PathBuf::from(format!("{drive}\\"));
                if root.exists() {
                    continue;
                }
                if let Ok(out) = run_hidden_with_timeout("mountvol", &[&drive, "/S"], 1200) {
                    if out.success && root.join("EFI").exists() {
                        return Self {
                            root,
                            temp_drive: Some(drive),
                            _lock: lock,
                        };
                    }
                }
            }
        }

        Self {
            root: fallback_root,
            temp_drive: None,
            _lock: lock,
        }
    }
}

impl Drop for EspSession {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if let Some(drive) = self.temp_drive.take() {
            let _ = run_hidden_with_timeout("mountvol", &[&drive, "/D"], 1200);
        }
    }
}

/// Scans `<esp_root>\EFI\*` on the host (Windows or Linux) for real installed OS bootloaders.
pub fn scan_esp_for_os_entries(esp_root: &Path) -> Vec<OsEntry> {
    let efi_dir = esp_root.join("EFI");
    if !efi_dir.exists() {
        return Vec::new();
    }

    let mut discovered: Vec<OsEntry> = Vec::new();

    // 1. Check Windows Boot Manager explicitly
    let win_rel = WINDOWS_EFI_PATH.trim_start_matches('\\');
    if esp_root.join(win_rel.replace('\\', std::path::MAIN_SEPARATOR_STR)).exists() {
        let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(WINDOWS_EFI_PATH);
        discovered.push(OsEntry {
            id,
            name,
            efi_path: WINDOWS_EFI_PATH.to_string(),
            icon,
            os_family,
            swap_uuid: None,
            uefi_boot_id: None,
        });
    }

    // 2. Scan all vendor/distro directories under EFI/
    let Ok(subdirs) = fs::read_dir(&efi_dir) else {
        return discovered;
    };

    for dir_entry in subdirs.flatten() {
        let path = dir_entry.path();
        if !path.is_dir() {
            continue;
        }
        let dir_name = dir_entry.file_name().to_string_lossy().to_string();
        let lower = dir_name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "boot" | "osbridge" | "microsoft" | "tools" | "dell" | "hp" | "lenovo" | "asus"
        ) {
            continue;
        }

        let Ok(files) = fs::read_dir(&path) else {
            continue;
        };

        let mut candidates: Vec<String> = files
            .flatten()
            .filter(|f| f.path().is_file())
            .map(|f| f.file_name().to_string_lossy().to_string())
            .filter(|name| {
                let l = name.to_ascii_lowercase();
                l.ends_with(".efi")
                    && !matches!(
                        l.as_str(),
                        "fwupdx64.efi" | "mmx64.efi" | "mokmanager.efi" | "fbx64.efi"
                    )
            })
            .collect();

        if candidates.is_empty() {
            continue;
        }
        candidates.sort();

        if lower == "linux" {
            for uki in candidates {
                let rel = format!(r"\EFI\{dir_name}\{uki}");
                let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(&rel);
                push_unique_entry(
                    &mut discovered,
                    OsEntry {
                        id,
                        name,
                        efi_path: rel,
                        icon,
                        os_family,
                        swap_uuid: None,
                        uefi_boot_id: None,
                    },
                );
            }
        } else {
            let chosen = pick_best_binary(&candidates);
            let rel = format!(r"\EFI\{dir_name}\{chosen}");
            let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(&rel);
            push_unique_entry(
                &mut discovered,
                OsEntry {
                    id,
                    name,
                    efi_path: rel,
                    icon,
                    os_family,
                    swap_uuid: None,
                    uefi_boot_id: None,
                },
            );
        }
    }

    discovered
}

fn pick_best_binary(files: &[String]) -> &str {
    for pref in [
        "shimx64.efi",
        "grubx64.efi",
        "systemd-bootx64.efi",
        "refind_x64.efi",
        "bootx64.efi",
    ] {
        if let Some(found) = files.iter().find(|f| f.eq_ignore_ascii_case(pref)) {
            return found.as_str();
        }
    }
    files.first().map(|s| s.as_str()).unwrap_or("grubx64.efi")
}

fn push_unique_entry(list: &mut Vec<OsEntry>, candidate: OsEntry) {
    if !list.iter().any(|e| {
        e.id.eq_ignore_ascii_case(&candidate.id)
            || e.efi_path.eq_ignore_ascii_case(&candidate.efi_path)
    }) {
        list.push(candidate);
    }
}
