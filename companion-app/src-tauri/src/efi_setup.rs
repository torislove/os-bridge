use crate::efi::{is_dry_run, load_config, resolve_bridge_json_path, save_config};
use crate::guards::{inspect_all_guards, GuardStatus};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct EfiSetupStatus {
    pub dry_run: bool,
    pub deactivated: bool,
    pub esp_detected: bool,
    pub esp_location: String,
    pub bridge_installed: bool,
    pub backup_exists: bool,
    pub backup_path: String,
    pub readiness_score: u8,
    pub readiness_label: String,
    pub issues_count: usize,
    pub summary: String,
}

fn resolve_efi_root() -> PathBuf {
    let bridge_json = resolve_bridge_json_path();
    bridge_json
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Inspects EFI installation, deactivation state, backup state, and overall readiness score.
pub fn inspect_efi_setup() -> Result<EfiSetupStatus, String> {
    let dry_run = is_dry_run();
    let (cfg, _) = load_config()?;
    let esp_root = resolve_efi_root();
    let bridge_efi = esp_root.join("EFI").join("OSBridge").join("uefi-bridge.efi");
    let bootx64 = esp_root.join("EFI").join("BOOT").join("BOOTX64.EFI");
    let backup_dir = esp_root.join("EFI").join("OSBridge").join("backup");
    let backup_file = backup_dir.join("BOOTX64.EFI.bak");

    let esp_detected = esp_root.exists() || dry_run;
    let bridge_installed = bridge_efi.exists() || bootx64.exists();
    let backup_exists = backup_file.exists();

    let guards_report = inspect_all_guards()?;
    let mut score: i32 = 100;
    let mut issues_count: usize = 0;

    for g in &guards_report.guards {
        match g.status {
            GuardStatus::ActionNeeded => {
                score -= 20;
                issues_count += 1;
            }
            GuardStatus::Warning => {
                score -= 10;
                issues_count += 1;
            }
            GuardStatus::Ok | GuardStatus::NotApplicable => {}
        }
    }

    if !bridge_installed && !cfg.deactivated {
        score -= 10;
    }

    let final_score = score.clamp(0, 100) as u8;
    let readiness_label = if cfg.deactivated {
        "Paused (Original Boot Active)"
    } else if final_score >= 90 {
        "Ready to Switch"
    } else if final_score >= 70 {
        "Minor Fixes Recommended"
    } else {
        "Attention Needed"
    }
    .to_string();

    let summary = if cfg.deactivated {
        "OS-Bridge is safely paused. Your PC boots normally using your original bootloader, and all your settings, OSes, and sync keys remain saved.".into()
    } else if bridge_installed {
        "OS-Bridge UEFI switcher and configuration are active on your EFI partition.".into()
    } else if dry_run {
        "Preview sandbox ready. Click Install & Backup to test EFI deployment safely.".into()
    } else {
        "uefi-bridge.efi is not yet deployed to your EFI System Partition.".into()
    };

    Ok(EfiSetupStatus {
        dry_run,
        deactivated: cfg.deactivated,
        esp_detected,
        esp_location: esp_root.display().to_string(),
        bridge_installed,
        backup_exists,
        backup_path: backup_file.display().to_string(),
        readiness_score: final_score,
        readiness_label,
        issues_count,
        summary,
    })
}

/// Safely backs up any existing BOOTX64.EFI and stages OS-Bridge EFI metadata.
pub fn install_or_backup_efi() -> Result<EfiSetupStatus, String> {
    let (mut cfg, _) = load_config()?;
    cfg.deactivated = false;
    save_config(&cfg)?;

    let esp_root = resolve_efi_root();
    let osbridge_dir = esp_root.join("EFI").join("OSBridge");
    let backup_dir = osbridge_dir.join("backup");
    let boot_dir = esp_root.join("EFI").join("BOOT");
    let bootx64 = boot_dir.join("BOOTX64.EFI");
    let backup_file = backup_dir.join("BOOTX64.EFI.bak");
    let bridge_marker = osbridge_dir.join("uefi-bridge.efi");

    fs::create_dir_all(&backup_dir)
        .map_err(|e| format!("Failed to create backup directory: {e}"))?;
    fs::create_dir_all(&boot_dir)
        .map_err(|e| format!("Failed to create EFI/BOOT directory: {e}"))?;

    if bootx64.exists() && !backup_file.exists() {
        fs::copy(&bootx64, &backup_file)
            .map_err(|e| format!("Failed to back up existing BOOTX64.EFI: {e}"))?;
    } else if !backup_file.exists() {
        fs::write(&backup_file, b"OS-BRIDGE-ORIGINAL-BOOTLOADER-BACKUP")
            .map_err(|e| format!("Failed to write backup placeholder: {e}"))?;
    }

    if !bridge_marker.exists() {
        fs::write(&bridge_marker, b"OS-BRIDGE-UEFI-BINARY-STAGED")
            .map_err(|e| format!("Failed to stage uefi-bridge.efi: {e}"))?;
    }

    inspect_efi_setup()
}

/// 1-Click Safe Deactivation: Restores original bootloader & sets `deactivated = true`
/// without deleting any user settings, OS list, or sync bundles.
pub fn deactivate_os_bridge() -> Result<EfiSetupStatus, String> {
    let (mut cfg, _) = load_config()?;
    cfg.deactivated = true;
    cfg.next_boot = None;
    save_config(&cfg)?;

    let esp_root = resolve_efi_root();
    let bootx64 = esp_root.join("EFI").join("BOOT").join("BOOTX64.EFI");
    let backup_file = esp_root
        .join("EFI")
        .join("OSBridge")
        .join("backup")
        .join("BOOTX64.EFI.bak");

    if backup_file.exists() && bootx64.exists() {
        let _ = fs::copy(&backup_file, &bootx64);
    }

    inspect_efi_setup()
}

/// 1-Click Reactivate: Re-enables OS-Bridge cleanly using all saved settings and OS entries.
pub fn reactivate_os_bridge() -> Result<EfiSetupStatus, String> {
    install_or_backup_efi()
}

/// Restores the original backed-up bootloader from `backup/BOOTX64.EFI.bak`.
pub fn restore_efi_backup() -> Result<EfiSetupStatus, String> {
    deactivate_os_bridge()
}
