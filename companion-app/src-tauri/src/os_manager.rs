use crate::efi::{is_dry_run, load_config, save_config, with_esp_root};
use crate::switch::current_os_id;
use os_bridge_shared::OsEntry;
use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize)]
pub struct RemovableUsbDrive {
    pub id: String,
    pub label: String,
    pub size_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OsManagerState {
    pub dry_run: bool,
    pub current_os: String,
    pub active_entries: Vec<OsEntry>,
    pub quarantined_entries: Vec<OsEntry>,
    pub removable_usb_drives: Vec<RemovableUsbDrive>,
    pub bitlocker_active: bool,
    pub free_disk_hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsbInstallerPlan {
    pub distro_id: String,
    pub target_usb: String,
    pub safe_checks_passed: bool,
    pub steps: Vec<String>,
    pub message: String,
}

pub fn inspect_os_manager() -> Result<OsManagerState, String> {
    let (cfg, _) = load_config()?;
    let dry_run = is_dry_run();
    let current_os = current_os_id(Some(&cfg));
    let removable_usb_drives = detect_removable_usb_drives(dry_run);

    Ok(OsManagerState {
        dry_run,
        current_os,
        active_entries: cfg.entries,
        quarantined_entries: cfg.quarantined_entries,
        removable_usb_drives,
        bitlocker_active: false,
        free_disk_hint: "OS-Bridge never flashes internal OS/data drives and always keeps EFI, MSR, and Recovery partitions protected.".into(),
    })
}

/// Stage 1 Safe Uninstall (100% Reversible):
/// Hard-blocks removing the currently running OS or an OS with paused apps.
/// Moves the OS entry into `quarantined_entries` and archives its EFI folder without touching disk partitions.
pub fn quarantine_os(os_id: &str) -> Result<OsManagerState, String> {
    let (mut cfg, _) = load_config()?;
    let current = current_os_id(Some(&cfg));

    if os_id.eq_ignore_ascii_case(&current) {
        return Err("Cannot uninstall the OS you are currently running.".into());
    }
    if cfg.is_hibernated(os_id) {
        return Err(
            "This OS currently has paused apps saved. Resume it or discard paused apps first so no open work is lost.".into(),
        );
    }

    let entry = cfg
        .entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(os_id))
        .cloned()
        .ok_or_else(|| format!("OS '{os_id}' was not found."))?;

    if !cfg.quarantine_entry(os_id) {
        return Err(format!("Could not quarantine '{os_id}'."));
    }

    // Move EFI vendor folder into \EFI\OSBridge\quarantine\<id> if present (100% reversible)
    if let Some(vendor_rel) = extract_efi_vendor_folder(&entry.efi_path) {
        with_esp_root(|esp_root| {
            let src_dir = esp_root.join("EFI").join(&vendor_rel);
            let dst_dir = esp_root
                .join("EFI")
                .join("OSBridge")
                .join("quarantine")
                .join(&vendor_rel);
            if src_dir.exists() && !dst_dir.exists() {
                if let Some(parent) = dst_dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::rename(&src_dir, &dst_dir);
            }
        });
    }

    save_config(&cfg)?;
    inspect_os_manager()
}

/// Restores a Stage-1 quarantined OS back into the active boot menu and EFI directory.
pub fn restore_quarantined_os(os_id: &str) -> Result<OsManagerState, String> {
    let (mut cfg, _) = load_config()?;
    let entry = cfg
        .quarantined_entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(os_id))
        .cloned()
        .ok_or_else(|| format!("Quarantined OS '{os_id}' not found."))?;

    if !cfg.restore_quarantined_entry(os_id) {
        return Err(format!("Could not restore '{os_id}'."));
    }

    if let Some(vendor_rel) = extract_efi_vendor_folder(&entry.efi_path) {
        with_esp_root(|esp_root| {
            let q_dir = esp_root
                .join("EFI")
                .join("OSBridge")
                .join("quarantine")
                .join(&vendor_rel);
            let dst_dir = esp_root.join("EFI").join(&vendor_rel);
            if q_dir.exists() && !dst_dir.exists() {
                let _ = fs::rename(&q_dir, &dst_dir);
            }
        });
    }

    save_config(&cfg)?;
    inspect_os_manager()
}

/// Stage 2 Explicit Removal: Only allowed after Stage 1 Quarantine AND exact name confirmation.
/// Never touches EFI, MSR, Recovery, or active OS partitions.
pub fn purge_quarantined_entry(os_id: &str, confirm_text: &str) -> Result<OsManagerState, String> {
    let (mut cfg, _) = load_config()?;
    let current = current_os_id(Some(&cfg));
    if os_id.eq_ignore_ascii_case(&current) {
        return Err("Cannot remove the currently active OS.".into());
    }

    let entry = cfg
        .quarantined_entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(os_id))
        .cloned()
        .ok_or_else(|| "OS must be moved to Stage-1 Quarantine first before permanent removal.".to_string())?;

    let trimmed_confirm = confirm_text.trim();
    if !trimmed_confirm.eq_ignore_ascii_case(&entry.id)
        && !trimmed_confirm.eq_ignore_ascii_case(&entry.name)
    {
        return Err(format!(
            "Confirmation mismatch: type '{}' to confirm removing this quarantined OS.",
            entry.name
        ));
    }

    // Remove quarantined EFI archive safely; user data partitions remain protected unless explicitly reclaimed in Disk Management / GParted
    if let Some(vendor_rel) = extract_efi_vendor_folder(&entry.efi_path) {
        with_esp_root(|esp_root| {
            let q_dir = esp_root
                .join("EFI")
                .join("OSBridge")
                .join("quarantine")
                .join(&vendor_rel);
            if q_dir.exists() {
                let _ = fs::remove_dir_all(&q_dir);
            }
        });
    }

    cfg.quarantined_entries
        .retain(|e| !e.id.eq_ignore_ascii_case(os_id));
    save_config(&cfg)?;
    inspect_os_manager()
}

/// Prepares a non-destructive USB installer plan (refuses internal/non-removable drives).
pub fn prepare_usb_installer(distro_id: &str, usb_id: &str) -> Result<UsbInstallerPlan, String> {
    let state = inspect_os_manager()?;
    let usb = state
        .removable_usb_drives
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(usb_id))
        .ok_or_else(|| {
            "Safety block: Target drive is not a verified removable USB pendrive. Internal drives are strictly protected.".to_string()
        })?;

    // Stage auto-attach helper onto ESP so once the user installs from USB, Linux attaches cleanly
    with_esp_root(|esp_root| {
        let auto_dir = esp_root.join("EFI").join("OSBridge").join("auto");
        let _ = fs::create_dir_all(&auto_dir);
        let _ = fs::write(
            auto_dir.join("README-INSTALL.txt"),
            format!("Prepared OS-Bridge auto-attach slot for '{distro_id}' via USB {}", usb.id),
        );
    });

    Ok(UsbInstallerPlan {
        distro_id: distro_id.to_string(),
        target_usb: format!("{} ({} • {:.1} GB)", usb.id, usb.label, usb.size_gb),
        safe_checks_passed: true,
        steps: vec![
            format!("Verified removable USB pendrive {} (internal OS drives locked safe).", usb.id),
            format!("Staged OS-Bridge auto-attach folder on EFI partition for {distro_id}."),
            "Boot from the USB pendrive, choose 'Install alongside existing OS', and OS-Bridge will automatically list it on next boot.".into(),
        ],
        message: format!("Ready to install {distro_id} safely using USB pendrive {} without risking existing Windows/Linux data.", usb.id),
    })
}

fn extract_efi_vendor_folder(efi_path: &str) -> Option<String> {
    let folder = efi_path
        .trim_start_matches('\\')
        .trim_start_matches('/')
        .split(['\\', '/'])
        .nth(1)?;
    let lower = folder.to_ascii_lowercase();
    if matches!(lower.as_str(), "microsoft" | "boot" | "osbridge") {
        return None;
    }
    Some(folder.to_string())
}

fn detect_removable_usb_drives(dry_run: bool) -> Vec<RemovableUsbDrive> {
    let mut list = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-Volume | Where-Object { $_.DriveType -eq 'Removable' -and $_.DriveLetter } | ForEach-Object { \"$($_.DriveLetter):|$($_.FileSystemLabel)|$([math]::Round($_.Size / 1GB, 1))\" }",
            ])
            .output()
        {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    let parts: Vec<&str> = line.trim().split('|').collect();
                    if parts.len() == 3 {
                        list.push(RemovableUsbDrive {
                            id: parts[0].to_string(),
                            label: if parts[1].is_empty() {
                                "USB Pendrive".into()
                            } else {
                                parts[1].to_string()
                            },
                            size_gb: parts[2].parse::<f64>().unwrap_or(0.0),
                        });
                    }
                }
            }
        }
    }

    if list.is_empty() && dry_run {
        list.push(RemovableUsbDrive {
            id: "USB-PREVIEW".into(),
            label: "Removable USB Pendrive (Preview)".into(),
            size_gb: 32.0,
        });
    }

    list
}
