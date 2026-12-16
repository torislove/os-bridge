use crate::efi::is_dry_run;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct UsbDriveReport {
    pub id: String,
    pub label: String,
    pub size_gb: f64,
    pub free_gb: f64,
    pub filesystem: String,
    pub partition_style: String,
    pub uefi_bootable: bool,
    pub detected_payload: Option<String>,
    pub ventoy_isos: Vec<String>,
    pub legacy_warning: Option<String>,
    pub os_bridge_bundled: bool,
    pub is_preview: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsbInspectionReport {
    pub dry_run: bool,
    pub drives: Vec<UsbDriveReport>,
    pub bootable_count: usize,
    pub summary: String,
}

/// Inspects all physically attached removable USB pendrives and classifies any bootable OS payload.
/// Internal NVMe/SATA drives are strictly ignored so OS/data partitions are never touched.
pub fn inspect_usb_drives() -> UsbInspectionReport {
    let dry_run = is_dry_run();
    let mut drives = scan_real_removable_usbs();

    if drives.is_empty() && dry_run {
        drives.push(UsbDriveReport {
            id: "USB-PREVIEW".into(),
            label: "Ubuntu + OS-Bridge USB (Preview)".into(),
            size_gb: 32.0,
            free_gb: 26.4,
            filesystem: "FAT32".into(),
            partition_style: "GPT".into(),
            uefi_bootable: true,
            detected_payload: Some("Ubuntu 24.04 LTS Live Installer".into()),
            ventoy_isos: vec![],
            legacy_warning: None,
            os_bridge_bundled: true,
            is_preview: true,
        });
    }

    let bootable_count = drives.iter().filter(|d| d.uefi_bootable).count();
    let summary = if drives.is_empty() {
        "Plug in any USB pendrive to auto-detect bootable Windows/Linux/Ventoy installers.".into()
    } else if bootable_count > 0 {
        format!(
            "{} bootable UEFI pendrive(s) detected and ready to launch without pressing F12.",
            bootable_count
        )
    } else {
        format!(
            "{} removable USB pendrive(s) detected (ready for Rufus or ISO copy).",
            drives.len()
        )
    };

    UsbInspectionReport {
        dry_run,
        drives,
        bootable_count,
        summary,
    }
}

/// Arms one-shot firmware `BootNext` (or previews it in dry-run) for a verified UEFI bootable USB drive.
pub fn boot_from_usb_next(usb_id: &str) -> Result<String, String> {
    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(usb_id))
        .ok_or_else(|| {
            format!(
                "Safety block: '{usb_id}' is not a verified removable USB pendrive. Internal drives are locked safe."
            )
        })?;

    if !drive.uefi_bootable {
        return Err(format!(
            "USB '{}' does not contain a 64-bit UEFI bootloader (\\EFI\\BOOT\\BOOTX64.EFI). Flash it with Rufus (GPT/UEFI mode) first.",
            drive.id
        ));
    }

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Armed one-shot UEFI BootNext for USB '{}' ({}). Next reboot skips F12/BIOS keys and launches the pendrive directly.",
            drive.id,
            drive.detected_payload
                .as_deref()
                .unwrap_or("Bootable UEFI Media")
        ));
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(guid) = find_windows_firmware_usb_guid(&drive.label) {
            let bootseq = std::process::Command::new("bcdedit")
                .args(["/set", "{fwbootmgr}", "bootsequence", &guid])
                .output()
                .map_err(|e| format!("Failed to invoke bcdedit: {e}"))?;
            if bootseq.status.success() {
                let _ = std::process::Command::new("shutdown")
                    .args(["/r", "/t", "2", "/c", "OS-Bridge: Booting USB Pendrive"])
                    .output();
                return Ok(format!(
                    "Rebooting straight into USB '{}' via UEFI BootNext ({guid})!",
                    drive.id
                ));
            }
        }
        return Err(
            "This motherboard's firmware hid the USB entry from Windows bcdedit. Restart normally — OS-Bridge's startup picker will show the Bootable USB icon automatically.".into(),
        );
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(boot_num) = find_linux_efibootmgr_usb() {
            let set_next = std::process::Command::new("efibootmgr")
                .args(["-n", &boot_num])
                .output()
                .map_err(|e| format!("Failed to invoke efibootmgr: {e}"))?;
            if set_next.status.success() {
                let _ = std::process::Command::new("systemctl")
                    .arg("reboot")
                    .output();
                return Ok(format!(
                    "Rebooting straight into USB '{}' via UEFI BootNext (Boot{boot_num})!",
                    drive.id
                ));
            }
        }
        return Err(
            "Restart normally and choose the Bootable USB icon right inside OS-Bridge's startup screen.".into(),
        );
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err("USB BootNext is supported on Windows and Linux hosts.".into())
    }
}

/// Inspects a mounted USB directory (read-only) to classify EFI/Ventoy/Windows/Linux payloads.
pub fn classify_usb_root(root: &Path, partition_style: &str) -> (bool, Option<String>, Vec<String>, Option<String>, bool) {
    let efi_boot_64 = root.join("EFI").join("BOOT").join("BOOTX64.EFI");
    let efi_boot_lower = root.join("efi").join("boot").join("bootx64.efi");
    let uefi_bootable = efi_boot_64.exists() || efi_boot_lower.exists();

    let mut ventoy_isos = Vec::new();
    let is_ventoy = root.join("ventoy").exists()
        || root
            .join("EFI")
            .join("BOOT")
            .join("grubx64_real.efi")
            .exists();

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|s| s.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("iso"))
                .unwrap_or(false)
            {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    ventoy_isos.push(name.to_string());
                }
            }
        }
    }
    ventoy_isos.sort();

    let mut payload = None;
    if is_ventoy || !ventoy_isos.is_empty() {
        payload = Some(if ventoy_isos.is_empty() {
            "Ventoy Multi-ISO USB".into()
        } else {
            format!("Ventoy Multi-ISO ({} ISO ready)", ventoy_isos.len())
        });
    } else if root.join("sources").join("install.wim").exists()
        || root.join("sources").join("install.esd").exists()
    {
        payload = Some("Windows 11 / 10 Installer USB".into());
    } else if let Ok(disk_info) = fs::read_to_string(root.join(".disk").join("info")) {
        let trimmed = disk_info.trim();
        if !trimmed.is_empty() {
            let short: String = trimmed.chars().take(48).collect();
            payload = Some(format!("{short} Live USB"));
        }
    } else if root.join("casper").join("vmlinuz").exists() {
        payload = Some("Ubuntu / Mint Live Installer USB".into());
    } else if root.join("arch").join("boot").exists() {
        payload = Some("Arch / CachyOS Live Installer USB".into());
    } else if root.join("images").join("pxeboot").exists() {
        payload = Some("Fedora / RHEL Live Installer USB".into());
    } else if uefi_bootable && root.join("autorun.inf").exists() {
        payload = Some("Rufus Bootable UEFI USB".into());
    } else if uefi_bootable {
        payload = Some("UEFI Bootable Installer USB".into());
    }

    let legacy_warning = if !uefi_bootable && (partition_style.eq_ignore_ascii_case("MBR") || payload.is_some()) {
        Some("Legacy BIOS / non-UEFI format detected. Re-flash in Rufus using GPT + UEFI (non-CSM) so modern PCs boot it cleanly.".into())
    } else {
        None
    };

    let os_bridge_bundled = root.join("OSBridge").join("attach-linux.sh").exists();

    (
        uefi_bootable,
        payload,
        ventoy_isos,
        legacy_warning,
        os_bridge_bundled,
    )
}

fn scan_real_removable_usbs() -> Vec<UsbDriveReport> {
    let mut out = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let script = r#"
Get-Volume | Where-Object { $_.DriveType -eq 'Removable' -and $_.DriveLetter } | ForEach-Object {
  $dl = $_.DriveLetter
  $part = Get-Partition -DriveLetter $dl -ErrorAction SilentlyContinue | Select-Object -First 1
  $style = if ($part) { (Get-Disk -Number $part.DiskNumber -ErrorAction SilentlyContinue).PartitionStyle } else { 'Unknown' }
  "$($dl):|$($_.FileSystemLabel)|$([math]::Round($_.Size / 1GB, 1))|$([math]::Round($_.SizeRemaining / 1GB, 1))|$($_.FileSystemType)|$style"
}
"#;
        if let Ok(res) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
        {
            if res.status.success() {
                for line in String::from_utf8_lossy(&res.stdout).lines() {
                    let parts: Vec<&str> = line.trim().split('|').collect();
                    if parts.len() == 6 {
                        let id = parts[0].to_string();
                        let label = if parts[1].is_empty() {
                            "USB Pendrive".into()
                        } else {
                            parts[1].to_string()
                        };
                        let size_gb = parts[2].parse::<f64>().unwrap_or(0.0);
                        let free_gb = parts[3].parse::<f64>().unwrap_or(0.0);
                        let filesystem = if parts[4].is_empty() {
                            "FAT32".into()
                        } else {
                            parts[4].to_string()
                        };
                        let partition_style = parts[5].to_string();
                        let root_path = PathBuf::from(format!("{id}\\"));
                        let (
                            uefi_bootable,
                            detected_payload,
                            ventoy_isos,
                            legacy_warning,
                            os_bridge_bundled,
                        ) = classify_usb_root(&root_path, &partition_style);

                        out.push(UsbDriveReport {
                            id,
                            label,
                            size_gb,
                            free_gb,
                            filesystem,
                            partition_style,
                            uefi_bootable,
                            detected_payload,
                            ventoy_isos,
                            legacy_warning,
                            os_bridge_bundled,
                            is_preview: false,
                        });
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(res) = std::process::Command::new("lsblk")
            .args(["-nrpo", "NAME,TRAN,RM,MOUNTPOINT,LABEL,FSTYPE,PTTYPE,SIZE"])
            .output()
        {
            if res.status.success() {
                for line in String::from_utf8_lossy(&res.stdout).lines() {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 4 && cols[2] == "1" {
                        let mount = cols[3];
                        if !mount.is_empty() && mount != "/" {
                            let root = PathBuf::from(mount);
                            let style = cols.get(6).copied().unwrap_or("gpt").to_ascii_uppercase();
                            let (
                                uefi_bootable,
                                detected_payload,
                                ventoy_isos,
                                legacy_warning,
                                os_bridge_bundled,
                            ) = classify_usb_root(&root, &style);

                            out.push(UsbDriveReport {
                                id: cols[0].to_string(),
                                label: cols.get(4).copied().unwrap_or("USB Pendrive").to_string(),
                                size_gb: 0.0,
                                free_gb: 0.0,
                                filesystem: cols.get(5).copied().unwrap_or("vfat").to_string(),
                                partition_style: style,
                                uefi_bootable,
                                detected_payload,
                                ventoy_isos,
                                legacy_warning,
                                os_bridge_bundled,
                                is_preview: false,
                            });
                        }
                    }
                }
            }
        }
    }

    out
}

#[cfg(target_os = "windows")]
fn find_windows_firmware_usb_guid(usb_label: &str) -> Option<String> {
    let out = std::process::Command::new("bcdedit")
        .args(["/enum", "firmware"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut current_id: Option<String> = None;
    let label_lc = usb_label.to_ascii_lowercase();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.to_ascii_lowercase().starts_with("identifier") {
            current_id = trimmed.split_whitespace().last().map(|s| s.to_string());
        } else if trimmed.to_ascii_lowercase().starts_with("description") {
            let desc_lc = trimmed.to_ascii_lowercase();
            if desc_lc.contains("usb") || (!label_lc.is_empty() && desc_lc.contains(&label_lc)) {
                return current_id;
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn find_linux_efibootmgr_usb() -> Option<String> {
    let out = std::process::Command::new("efibootmgr").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("boot0") && lower.contains("usb") {
            if let Some(num) = line.strip_prefix("Boot").and_then(|s| s.get(..4)) {
                return Some(num.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_ubuntu_and_ventoy_usb_roots_safely() {
        let tmp = std::env::temp_dir().join("os-bridge-usb-test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("EFI").join("BOOT")).unwrap();
        fs::write(tmp.join("EFI").join("BOOT").join("BOOTX64.EFI"), b"efi").unwrap();
        fs::create_dir_all(tmp.join(".disk")).unwrap();
        fs::write(tmp.join(".disk").join("info"), b"Ubuntu 24.04.1 LTS").unwrap();

        let (uefi, payload, _isos, warn, bundled) = classify_usb_root(&tmp, "GPT");
        assert!(uefi);
        assert!(payload.unwrap().contains("Ubuntu 24.04.1 LTS"));
        assert!(warn.is_none());
        assert!(!bundled);

        // Add Ventoy ISO + OS-Bridge attach bundle
        fs::write(tmp.join("cachyos.iso"), b"iso").unwrap();
        fs::create_dir_all(tmp.join("OSBridge")).unwrap();
        fs::write(tmp.join("OSBridge").join("attach-linux.sh"), b"#!/bin/sh\n").unwrap();

        let (uefi2, payload2, isos2, _, bundled2) = classify_usb_root(&tmp, "GPT");
        assert!(uefi2);
        assert!(payload2.unwrap().contains("Ventoy Multi-ISO"));
        assert_eq!(isos2, vec!["cachyos.iso"]);
        assert!(bundled2);

        let _ = fs::remove_dir_all(&tmp);
    }
}
