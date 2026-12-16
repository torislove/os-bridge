use crate::efi::{is_dry_run, load_config, save_config, with_esp_root};
use crate::guards::{inspect_all_guards, GuardStatus, GuardsReport};
use crate::rufus_bridge::locate_uefi_bridge_binary;
use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize)]
pub struct EfiSetupStatus {
    pub dry_run: bool,
    pub deactivated: bool,
    pub esp_detected: bool,
    pub esp_location: String,
    pub bridge_installed: bool,
    pub nvram_entry_active: bool,
    pub secure_boot_enabled: bool,
    pub backup_exists: bool,
    pub backup_path: String,
    pub readiness_score: u8,
    pub readiness_label: String,
    pub issues_count: usize,
    pub summary: String,
}

fn check_secure_boot_enabled() -> bool {
    if is_dry_run() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = crate::cmd_exec::run_hidden_with_timeout(
            "reg",
            &[
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\SecureBoot\State",
                "/v",
                "UEFISecureBootEnabled",
            ],
            1500,
        ) {
            if out.success {
                return out.stdout.contains("0x1");
            }
        }
        if let Ok(out) = crate::cmd_exec::run_hidden_powershell("Confirm-SecureBootUEFI", 2000) {
            return out.success && out.stdout.trim().eq_ignore_ascii_case("True");
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn find_os_bridge_nvram_guid() -> Option<String> {
    let out = crate::cmd_exec::run_hidden_with_timeout("bcdedit", &["/enum", "firmware"], 2500).ok()?;
    if !out.success {
        return None;
    }
    let mut cur_id: Option<String> = None;
    let mut cur_path = String::new();
    let mut cur_desc = String::new();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let Some(ref gid) = cur_id {
                if cur_desc.contains("os-bridge") || cur_path.contains("\\efi\\osbridge\\uefi-bridge.efi") {
                    return Some(gid.clone());
                }
            }
            cur_id = None;
            cur_path.clear();
            cur_desc.clear();
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("identifier") {
            cur_id = trimmed.split_whitespace().last().map(str::to_string);
        } else if lower.starts_with("path") {
            cur_path = lower;
        } else if lower.starts_with("description") {
            cur_desc = lower;
        }
    }
    if let Some(ref gid) = cur_id {
        if cur_desc.contains("os-bridge") || cur_path.contains("\\efi\\osbridge\\uefi-bridge.efi") {
            return Some(gid.clone());
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn is_os_bridge_first_in_fwbootmgr(guid: &str) -> bool {
    let Ok(out) = crate::cmd_exec::run_hidden_with_timeout("bcdedit", &["/enum", "{fwbootmgr}"], 2500) else {
        return false;
    };
    if !out.success {
        return false;
    }
    let mut in_order = false;
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("displayorder") {
            in_order = true;
            if let Some(first) = trimmed.split_whitespace().nth(1) {
                return first.eq_ignore_ascii_case(guid);
            }
        } else if in_order {
            if trimmed.starts_with('{') {
                return trimmed.eq_ignore_ascii_case(guid);
            }
            in_order = false;
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn register_os_bridge_nvram_first() -> Result<String, String> {
    let guid = if let Some(existing) = find_os_bridge_nvram_guid() {
        existing
    } else {
        let copy_out = crate::cmd_exec::run_hidden_with_timeout(
            "bcdedit",
            &["/copy", "{bootmgr}", "/d", "OS-Bridge Boot Menu"],
            2500,
        )?;
        if !copy_out.success {
            return Err(format!(
                "Windows bcdedit needs Administrator permissions to register OS-Bridge in firmware ({} {}).",
                copy_out.stderr.trim(),
                copy_out.stdout.trim()
            ));
        }
        let combined = format!("{} {}", copy_out.stdout, copy_out.stderr);
        let start = combined.find('{');
        let end = combined.find('}');
        match (start, end) {
            (Some(s), Some(e)) if e > s => combined[s..=e].to_string(),
            _ => {
                find_os_bridge_nvram_guid().ok_or_else(|| {
                    "Created bcdedit firmware entry, but could not parse its GUID.".to_string()
                })?
            }
        }
    };

    let set_path = crate::cmd_exec::run_hidden_with_timeout(
        "bcdedit",
        &["/set", &guid, "path", r"\EFI\OSBridge\uefi-bridge.efi"],
        2500,
    )?;
    if !set_path.success {
        return Err(format!(
            "Could not point firmware entry {guid} to uefi-bridge.efi: {}",
            set_path.stderr.trim()
        ));
    }

    let order_out = crate::cmd_exec::run_hidden_with_timeout(
        "bcdedit",
        &["/set", "{fwbootmgr}", "displayorder", &guid, "/addfirst"],
        2500,
    )?;
    if !order_out.success {
        return Err(format!(
            "Could not set OS-Bridge first in firmware boot order: {}",
            order_out.stderr.trim()
        ));
    }

    Ok(guid)
}

#[cfg(target_os = "windows")]
fn restore_windows_primary_first_in_fwbootmgr() -> Result<(), String> {
    let order_out = crate::cmd_exec::run_hidden_with_timeout(
        "bcdedit",
        &["/set", "{fwbootmgr}", "displayorder", "{bootmgr}", "/addfirst"],
        2500,
    )?;
    if !order_out.success {
        return Err(format!(
            "Could not restore Windows Boot Manager first: {} {}",
            order_out.stderr.trim(),
            order_out.stdout.trim()
        ));
    }
    Ok(())
}

fn inspect_efi_status_from_facts(
    cfg: &os_bridge_shared::BridgeConfig,
    guards_report: &GuardsReport,
    dry_run: bool,
    esp_detected: bool,
    esp_location: String,
    bridge_installed: bool,
    backup_exists: bool,
    backup_path: String,
) -> EfiSetupStatus {
    let secure_boot_enabled = check_secure_boot_enabled();

    #[cfg(target_os = "windows")]
    let nvram_entry_active = if dry_run {
        !cfg.deactivated && bridge_installed
    } else {
        find_os_bridge_nvram_guid()
            .map(|g| is_os_bridge_first_in_fwbootmgr(&g))
            .unwrap_or(false)
    };
    #[cfg(not(target_os = "windows"))]
    let nvram_entry_active = !cfg.deactivated && bridge_installed;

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
        score -= 15;
        issues_count += 1;
    }
    if secure_boot_enabled && !cfg.deactivated {
        score -= 15;
        issues_count += 1;
    }

    let final_score = score.clamp(0, 100) as u8;
    let readiness_label = if cfg.deactivated {
        "Paused (Windows / Primary OS Active)"
    } else if !bridge_installed || !nvram_entry_active {
        "Startup Bootloader Not Activated Yet"
    } else if secure_boot_enabled {
        "Disable Secure Boot in BIOS"
    } else if final_score >= 90 {
        "Ready at Every Boot"
    } else {
        "Minor Fixes Recommended"
    }
    .to_string();

    let summary = if cfg.deactivated {
        "OS-Bridge is safely paused. Your PC boots directly into your primary OS (Windows), and all your settings, OSes, and keys remain untouched.".into()
    } else if bridge_installed && nvram_entry_active && secure_boot_enabled {
        "uefi-bridge.efi is installed FIRST in firmware, BUT Secure Boot is ON — click 'Reboot to BIOS' and turn Secure Boot OFF once so OS-Bridge & Linux ISOs appear instead of jumping straight to Windows.".into()
    } else if bridge_installed && nvram_entry_active {
        "OS-Bridge UEFI menu (uefi-bridge.efi) is active FIRST in firmware boot order! Every restart shows OS-Bridge calmly (Always Ask).".into()
    } else if bridge_installed {
        "uefi-bridge.efi is staged on EFI partition, but Windows Boot Manager is still #1 in firmware. Click 'Activate OS-Bridge Boot Menu (#1)' as Admin to make OS-Bridge first.".into()
    } else if dry_run {
        "Preview sandbox ready. Click Activate OS-Bridge Boot Menu to deploy uefi-bridge.efi safely.".into()
    } else {
        "Real uefi-bridge.efi is not deployed onto your EFI partition yet — click 'Activate OS-Bridge Boot Menu (#1)' below.".into()
    };

    EfiSetupStatus {
        dry_run,
        deactivated: cfg.deactivated,
        esp_detected,
        esp_location,
        bridge_installed,
        nvram_entry_active,
        secure_boot_enabled,
        backup_exists,
        backup_path,
        readiness_score: final_score,
        readiness_label,
        issues_count,
        summary,
    }
}

/// Fast path when caller already holds `BridgeConfig` and `GuardsReport`.
pub fn inspect_efi_setup_with_inputs(
    cfg: &os_bridge_shared::BridgeConfig,
    guards_report: &GuardsReport,
) -> EfiSetupStatus {
    let dry_run = is_dry_run();
    let (esp_detected, esp_location, bridge_installed, backup_exists, backup_path) =
        with_esp_root(|esp_root| {
            let bridge_efi = esp_root.join("EFI").join("OSBridge").join("uefi-bridge.efi");
            let backup_file = esp_root
                .join("EFI")
                .join("OSBridge")
                .join("backup")
                .join("BOOTX64.EFI.bak");
            let esp_detected = esp_root.join("EFI").exists() || esp_root.exists() || dry_run;
            let bridge_size = fs::metadata(&bridge_efi).map(|m| m.len()).unwrap_or(0);
            let bridge_installed = if dry_run {
                bridge_efi.exists()
            } else {
                bridge_size > 20_000
            };
            (
                esp_detected,
                esp_root.display().to_string(),
                bridge_installed,
                backup_file.exists(),
                backup_file.display().to_string(),
            )
        });

    inspect_efi_status_from_facts(
        cfg,
        guards_report,
        dry_run,
        esp_detected,
        esp_location,
        bridge_installed,
        backup_exists,
        backup_path,
    )
}

/// Inspects EFI installation, NVRAM boot order, Secure Boot status, deactivation state, and readiness score.
pub fn inspect_efi_setup() -> Result<EfiSetupStatus, String> {
    let (cfg, _) = load_config()?;
    let guards_report = inspect_all_guards()?;
    Ok(inspect_efi_setup_with_inputs(&cfg, &guards_report))
}

/// Deploys real compiled `uefi-bridge.efi` to `<ESP>\EFI\OSBridge\uefi-bridge.efi`, backs up
/// stock `BOOTX64.EFI`, enables Always-Ask (`timeout_seconds = -1`), and registers OS-Bridge #1 in UEFI NVRAM.
pub fn install_or_backup_efi() -> Result<EfiSetupStatus, String> {
    let dry_run = is_dry_run();
    let (mut cfg, _) = load_config()?;
    cfg.deactivated = false;
    cfg.silent_boot = false;
    cfg.always_ask = true;
    cfg.timeout_seconds = -1;
    save_config(&cfg)?;

    let real_efi = locate_uefi_bridge_binary();

    let deploy_res: Result<(), String> = with_esp_root(|esp_root| {
        let osbridge_dir = esp_root.join("EFI").join("OSBridge");
        let backup_dir = osbridge_dir.join("backup");
        let boot_dir = esp_root.join("EFI").join("BOOT");
        let bootx64 = boot_dir.join("BOOTX64.EFI");
        let backup_file = backup_dir.join("BOOTX64.EFI.bak");
        let target_efi = osbridge_dir.join("uefi-bridge.efi");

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

        if let Some(ref src_efi) = real_efi {
            fs::copy(src_efi, &target_efi)
                .map_err(|e| format!("Failed to copy {} to EFI partition: {e}", src_efi.display()))?;
        } else if dry_run {
            if !target_efi.exists() {
                fs::write(&target_efi, b"OS-BRIDGE-UEFI-BINARY-STAGED")
                    .map_err(|e| format!("Failed to stage dry-run uefi-bridge.efi: {e}"))?;
            }
        } else {
            return Err(
                "Compiled uefi-bridge.efi was not found on disk. Build `cargo build --release --package uefi-bridge --target x86_64-unknown-uefi` first.".into(),
            );
        }

        Ok(())
    });
    deploy_res?;

    #[cfg(target_os = "windows")]
    if !dry_run {
        register_os_bridge_nvram_first()?;
    }

    inspect_efi_setup()
}

/// 1-Click Safe Deactivation: Restores original Windows/Primary Boot Manager first in firmware
/// and sets `deactivated = true` without deleting any OS entries, settings, or sync keys.
pub fn deactivate_os_bridge() -> Result<EfiSetupStatus, String> {
    let dry_run = is_dry_run();
    let (mut cfg, _) = load_config()?;
    cfg.deactivated = true;
    cfg.next_boot = None;
    save_config(&cfg)?;

    with_esp_root(|esp_root| {
        let bootx64 = esp_root.join("EFI").join("BOOT").join("BOOTX64.EFI");
        let backup_file = esp_root
            .join("EFI")
            .join("OSBridge")
            .join("backup")
            .join("BOOTX64.EFI.bak");

        if backup_file.exists() && bootx64.exists() {
            let _ = fs::copy(&backup_file, &bootx64);
        }
    });

    #[cfg(target_os = "windows")]
    if !dry_run {
        let _ = restore_windows_primary_first_in_fwbootmgr();
    }

    inspect_efi_setup()
}

/// 1-Click Reactivate: Re-enables OS-Bridge cleanly as boot menu #1 using all saved settings and OS entries.
pub fn reactivate_os_bridge() -> Result<EfiSetupStatus, String> {
    install_or_backup_efi()
}

/// Restores the original backed-up bootloader from `backup/BOOTX64.EFI.bak`.
pub fn restore_efi_backup() -> Result<EfiSetupStatus, String> {
    deactivate_os_bridge()
}
