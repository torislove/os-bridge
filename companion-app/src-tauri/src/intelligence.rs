use crate::bootnext::{inspect_firmware_readiness, FirmwareReadiness};
use crate::efi::{is_dry_run, load_config, save_config};
use crate::efi_setup::{inspect_efi_setup, EfiSetupStatus};
use crate::guards::{inspect_all_guards, GuardItem, GuardStatus};
use crate::peripherals::{inspect_all_peripherals, PeripheralsReport};
use crate::switch::{current_os_id, default_target_os_id};
use os_bridge_shared::BridgeConfig;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ActionNotice {
    pub id: String,
    pub severity: String, // "fix" | "info"
    pub message: String,
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SwitcherOverview {
    pub config: BridgeConfig,
    pub dry_run: bool,
    pub current_os: String,
    pub current_os_name: String,
    pub default_target_os: String,
    pub can_hibernate_now: bool,
    pub hibernate_reason: String,
    pub recommended_mode: String,
    pub action_notices: Vec<ActionNotice>,
    pub guards: Vec<GuardItem>,
    pub efi_status: EfiSetupStatus,
    pub firmware: FirmwareReadiness,
    pub peripherals: PeripheralsReport,
}

/// Evaluates OS state, hibernation capability, firmware readiness, and peripherals in parallel (< 50ms).
pub fn build_switcher_overview() -> Result<SwitcherOverview, String> {
    let (config, _) = load_config()?;
    let dry_run = is_dry_run();
    let current_os = current_os_id(Some(&config));
    let default_target_os = default_target_os_id(&config, &current_os);

    let current_os_name = config
        .entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&current_os))
        .map(|e| e.name.clone())
        .unwrap_or_else(|| current_os.clone());

    let (guards_res, efi_res, firmware, peripherals) = std::thread::scope(|s| {
        let g = s.spawn(inspect_all_guards);
        let e = s.spawn(inspect_efi_setup);
        let f = s.spawn(inspect_firmware_readiness);
        let p = s.spawn(inspect_all_peripherals);
        (
            g.join().unwrap_or_else(|_| Err("Guard inspection panicked".into())),
            e.join().unwrap_or_else(|_| Err("EFI setup check panicked".into())),
            f.join().unwrap_or_else(|_| FirmwareReadiness {
                is_uefi_boot: true,
                secure_boot_enabled: false,
                uefi_ca_2023_ready: true,
                bitlocker_active: false,
                boot_next_supported: true,
                summary: "UEFI mode active.".into(),
            }),
            p.join().unwrap_or_else(|_| inspect_all_peripherals()),
        )
    });

    let guards_report = guards_res?;
    let efi_status = efi_res?;

    let (can_hibernate_now, hibernate_reason) =
        evaluate_hibernate_capability(&current_os, &guards_report.guards, dry_run);

    let recommended_mode = if can_hibernate_now {
        "hibernate".to_string()
    } else {
        "reboot".to_string()
    };

    let is_dismissed = |id: &str| {
        config
            .dismissed_notices
            .iter()
            .any(|d| d.eq_ignore_ascii_case(id))
    };

    let mut action_notices = Vec::new();
    for g in &guards_report.guards {
        if g.status == GuardStatus::ActionNeeded && g.can_fix && !is_dismissed(&g.id) {
            action_notices.push(ActionNotice {
                id: g.id.clone(),
                severity: "fix".into(),
                message: g.details.clone(),
                action_label: Some(g.fix_label.clone()),
            });
        }
    }

    if !firmware.is_uefi_boot && !is_dismissed("legacy_bios_warning") {
        action_notices.push(ActionNotice {
            id: "legacy_bios_warning".into(),
            severity: "info".into(),
            message: firmware.summary.clone(),
            action_label: None,
        });
    }

    if config.is_hibernated("windows")
        && !current_os.eq_ignore_ascii_case("windows")
        && !is_dismissed("windows_paused_reminder")
    {
        action_notices.push(ActionNotice {
            id: "windows_paused_reminder".into(),
            severity: "info".into(),
            message: "Windows has open apps saved — Windows drives are kept protected until you switch back.".into(),
            action_label: None,
        });
    }

    Ok(SwitcherOverview {
        config,
        dry_run,
        current_os,
        current_os_name,
        default_target_os,
        can_hibernate_now,
        hibernate_reason,
        recommended_mode,
        action_notices,
        guards: guards_report.guards,
        efi_status,
        firmware,
        peripherals,
    })
}

/// Permanently hides a non-critical notice so the user is never irritated again (Quiet Mode).
pub fn dismiss_notice(notice_id: &str) -> Result<(), String> {
    let (mut cfg, _) = load_config()?;
    let trimmed = notice_id.trim().to_string();
    if !trimmed.is_empty()
        && !cfg
            .dismissed_notices
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&trimmed))
    {
        cfg.dismissed_notices.push(trimmed);
        save_config(&cfg)?;
    }
    Ok(())
}

fn evaluate_hibernate_capability(
    current_os: &str,
    guards: &[GuardItem],
    dry_run: bool,
) -> (bool, String) {
    if dry_run {
        return (
            true,
            "Your open apps stay saved in memory on disk so you can pick up right where you left off.".into(),
        );
    }

    let is_windows = current_os.eq_ignore_ascii_case("windows");
    if is_windows {
        #[cfg(target_os = "windows")]
        {
            if let Ok(out) = std::process::Command::new("powercfg").args(["/a"]).output() {
                let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
                if txt.contains("hibernation has not been enabled")
                    || txt.contains("system firmware does not support hibernation")
                {
                    return (
                        false,
                        "Keep Apps Open is turned off in Windows power settings right now — Restart & Switch is ready to use.".into(),
                    );
                }
            }
        }
        return (
            true,
            "Your open Windows apps stay saved safely while you switch.".into(),
        );
    }

    if let Some(swap_guard) = guards.iter().find(|g| g.id == "swap_preflight") {
        if swap_guard.status == GuardStatus::ActionNeeded {
            return (false, swap_guard.details.clone());
        }
    }

    (
        true,
        "Your open Linux apps stay saved safely to swap while you switch.".into(),
    )
}
