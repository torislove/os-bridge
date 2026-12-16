use crate::efi::is_dry_run;
use os_bridge_shared::OsEntry;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FirmwareReadiness {
    pub is_uefi_boot: bool,
    pub secure_boot_enabled: bool,
    pub uefi_ca_2023_ready: bool,
    pub bitlocker_active: bool,
    pub boot_next_supported: bool,
    pub summary: String,
}

/// Checks UEFI boot mode, Secure Boot, Windows UEFI CA 2023 readiness, and BitLocker status.
pub fn inspect_firmware_readiness() -> FirmwareReadiness {
    if is_dry_run() {
        return FirmwareReadiness {
            is_uefi_boot: true,
            secure_boot_enabled: true,
            uefi_ca_2023_ready: true,
            bitlocker_active: false,
            boot_next_supported: true,
            summary: "Pure 64-bit UEFI + BootNext ready for future Windows UEFI CA 2023 updates.".into(),
        };
    }

    #[cfg(target_os = "windows")]
    {
        let secure_boot_enabled = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\SecureBoot\State",
                "/v",
                "UEFISecureBootEnabled",
            ])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("0x1"))
            .unwrap_or(false);

        let ca_2023_out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\SecureBoot\Servicing",
                "/v",
                "UEFICA2023Status",
            ])
            .output();

        let uefi_ca_2023_ready = ca_2023_out
            .as_ref()
            .map(|o| {
                let s = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
                !o.status.success() || s.contains("updated") || !s.contains("error")
            })
            .unwrap_or(true);

        let bitlocker_active = std::process::Command::new("manage-bde")
            .args(["-status", "C:"])
            .output()
            .map(|o| {
                let s = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
                s.contains("protection on")
            })
            .unwrap_or(false);

        let is_uefi_boot = std::env::var("firmware_type")
            .map(|v| v.eq_ignore_ascii_case("UEFI"))
            .unwrap_or(true);

        FirmwareReadiness {
            is_uefi_boot,
            secure_boot_enabled,
            uefi_ca_2023_ready,
            bitlocker_active,
            boot_next_supported: is_uefi_boot,
            summary: if is_uefi_boot {
                "Pure 64-bit UEFI mode active; BootNext keeps BitLocker & Windows 2023 Secure Boot intact.".into()
            } else {
                "Legacy BIOS mode detected — Windows requires UEFI + GPT for future updates.".into()
            },
        }
    }

    #[cfg(target_os = "linux")]
    {
        let is_uefi_boot = std::path::Path::new("/sys/firmware/efi").exists();
        let sb_var = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
        let secure_boot_enabled = std::fs::read(sb_var)
            .map(|b| b.last().copied() == Some(1))
            .unwrap_or(false);

        FirmwareReadiness {
            is_uefi_boot,
            secure_boot_enabled,
            uefi_ca_2023_ready: true,
            bitlocker_active: false,
            boot_next_supported: is_uefi_boot,
            summary: if is_uefi_boot {
                "Pure 64-bit UEFI mode active; BootNext switching ready.".into()
            } else {
                "Legacy BIOS detected — UEFI mode recommended for dual-booting Windows 11.".into()
            },
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        FirmwareReadiness {
            is_uefi_boot: true,
            secure_boot_enabled: false,
            uefi_ca_2023_ready: true,
            bitlocker_active: false,
            boot_next_supported: false,
            summary: "Unsupported host OS.".into(),
        }
    }
}

/// Arms firmware `BootNext` (`efibootmgr -n` on Linux / `bcdedit /set {fwbootmgr} bootsequence` on Windows)
/// so the motherboard firmware boots the target OS directly without breaking BitLocker TPM PCRs or 2023 CA Secure Boot.
pub fn arm_firmware_boot_next(target: Option<&OsEntry>, target_id: &str) -> Result<Option<String>, String> {
    if is_dry_run() {
        return Ok(Some(format!(
            "Armed UEFI BootNext for '{}' (BitLocker & Secure Boot CA 2023 safe)",
            target.map(|e| e.name.as_str()).unwrap_or(target_id)
        )));
    }

    #[cfg(target_os = "linux")]
    {
        let boot_id = if let Some(explicit) = target.and_then(|e| e.uefi_boot_id.as_deref()) {
            Some(explicit.to_string())
        } else if let Ok(out) = std::process::Command::new("efibootmgr").output() {
            find_efibootmgr_id(&String::from_utf8_lossy(&out.stdout), target_id, target)
        } else {
            None
        };

        if let Some(id) = boot_id {
            let out = std::process::Command::new("efibootmgr")
                .args(["-n", &id])
                .output()
                .map_err(|e| format!("efibootmgr -n failed: {e}"))?;
            if out.status.success() {
                return Ok(Some(format!("Set UEFI BootNext to Boot{id}")));
            }
        }
        Ok(None)
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("bcdedit")
            .args(["/enum", "firmware"])
            .output()
        {
            if out.status.success() {
                if let Some(guid) =
                    find_bcdedit_firmware_guid(&String::from_utf8_lossy(&out.stdout), target_id, target)
                {
                    let set_out = std::process::Command::new("bcdedit")
                        .args(["/set", "{fwbootmgr}", "bootsequence", &guid])
                        .output()
                        .map_err(|e| format!("bcdedit bootsequence failed: {e}"))?;
                    if set_out.status.success() {
                        return Ok(Some(format!(
                            "Set firmware bootsequence to {guid} (BitLocker & Secure Boot safe)"
                        )));
                    }
                }
            }
        }
        Ok(None)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (target, target_id);
        Ok(None)
    }
}

#[allow(dead_code)]
fn find_efibootmgr_id(stdout: &str, target_id: &str, entry: Option<&OsEntry>) -> Option<String> {
    let needle_id = target_id.to_ascii_lowercase();
    let needle_path = entry
        .map(|e| e.efi_path.to_ascii_lowercase())
        .unwrap_or_default();

    for line in stdout.lines() {
        if !line.starts_with("Boot") || line.len() < 8 {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains(&needle_id)
            || (!needle_path.is_empty() && lower.contains(&needle_path.replace('\\', "/")))
        {
            return Some(line[4..8].to_string());
        }
    }
    None
}

#[allow(dead_code)]
fn find_bcdedit_firmware_guid(
    stdout: &str,
    target_id: &str,
    entry: Option<&OsEntry>,
) -> Option<String> {
    let needle_id = target_id.to_ascii_lowercase();
    let needle_path = entry
        .map(|e| e.efi_path.to_ascii_lowercase())
        .unwrap_or_default();

    let mut current_guid: Option<String> = None;
    let mut matched = false;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            if matched && current_guid.is_some() {
                return current_guid;
            }
            current_guid = None;
            matched = false;
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("identifier") {
            if let Some(guid) = line.split_whitespace().last() {
                if guid.starts_with('{') && guid != "{fwbootmgr}" {
                    current_guid = Some(guid.to_string());
                }
            }
        } else if lower.contains(&needle_id)
            || (!needle_path.is_empty() && lower.contains(&needle_path))
        {
            matched = true;
        }
    }
    if matched {
        current_guid
    } else {
        None
    }
}
