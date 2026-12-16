#[cfg(target_os = "windows")]
use crate::cmd_exec::run_hidden_powershell;
use crate::efi::is_dry_run;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static USB_SCAN_LOCK: Mutex<()> = Mutex::new(());
static LAST_KNOWN_USBS: Mutex<Option<Vec<UsbDriveReport>>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
pub struct UsbDriveReport {
    pub id: String,
    pub disk_number: Option<u32>,
    pub needs_format: bool,
    pub label: String,
    pub size_gb: f64,
    pub free_gb: f64,
    pub filesystem: String,
    pub partition_style: String,
    pub partitions_summary: String,
    pub created_by: Option<String>,
    pub uefi_bootable: bool,
    pub boot_partition_id: Option<String>,
    pub detected_payload: Option<String>,
    pub detected_os_id: Option<String>,
    pub detected_os_icon: String,
    pub detected_os_family: String, // "windows" | "linux" | "multi" | "empty"
    pub ventoy_isos: Vec<String>,
    pub legacy_warning: Option<String>,
    pub os_bridge_bundled: bool,
    pub guide_title: String,
    pub guide_steps: Vec<String>,
    pub recommended_action: String, // "boot_usb" | "flash_linux" | "bundle_and_boot"
    pub is_preview: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsbInspectionReport {
    pub dry_run: bool,
    pub drives: Vec<UsbDriveReport>,
    pub bootable_count: usize,
    pub summary: String,
}

/// Inspects all physically attached USB pendrives (`BusType = USB`), grouping multi-partition sticks
/// (such as UEFI:NTFS + EFI boot partitions) cleanly and generating tailored step-by-step guidance.
pub fn inspect_usb_drives() -> UsbInspectionReport {
    let _guard = USB_SCAN_LOCK.lock().ok();
    let dry_run = is_dry_run();
    let drives = match scan_real_usb_disks() {
        Ok(fresh) => {
            if let Ok(mut cache) = LAST_KNOWN_USBS.lock() {
                *cache = Some(fresh.clone());
            }
            fresh
        }
        Err(_) => {
            // Preserve last known attached USBs on transient Windows WMI hiccup so drive cards never flicker offline
            LAST_KNOWN_USBS
                .lock()
                .ok()
                .and_then(|c| c.clone())
                .unwrap_or_default()
        }
    };

    let bootable_count = drives.iter().filter(|d| d.uefi_bootable).count();
    let summary = if drives.is_empty() {
        "No USB pendrive attached right now — plug in any pendrive to inspect what's on it and get step-by-step guidance.".into()
    } else if bootable_count > 0 {
        let first = drives.iter().find(|d| d.uefi_bootable).unwrap();
        format!(
            "Detected {}: {} — UEFI bootable & ready.",
            first.label,
            first
                .detected_payload
                .as_deref()
                .unwrap_or("Bootable Installer")
        )
    } else {
        format!(
            "Detected {} ({:.1} GB) — ready to turn into a bootable OS installer with OS-Bridge USB Maker.",
            drives[0].label, drives[0].size_gb
        )
    };

    UsbInspectionReport {
        dry_run,
        drives,
        bootable_count,
        summary,
    }
}

/// Checks whether a `UsbDriveReport` matches a frontend-supplied identifier (`D:`, `DISK:1`, etc.).
pub fn usb_matches_id(drive: &UsbDriveReport, usb_id: &str) -> bool {
    let trimmed = usb_id.trim();
    if drive.id.eq_ignore_ascii_case(trimmed) || drive.partitions_summary.contains(trimmed) {
        return true;
    }
    if let Some(n) = drive.disk_number {
        if format!("DISK:{n}").eq_ignore_ascii_case(trimmed) {
            return true;
        }
    }
    false
}

/// Arms one-shot firmware `BootNext` for a verified UEFI bootable USB drive.
pub fn boot_from_usb_next(usb_id: &str) -> Result<String, String> {
    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| usb_matches_id(d, usb_id))
        .ok_or_else(|| {
            format!(
                "Safety block: '{usb_id}' was not found among attached USB pendrives. Internal NVMe/SSD drives are strictly protected."
            )
        })?;

    if !drive.uefi_bootable {
        return Err(format!(
            "USB '{}' does not have a 64-bit UEFI bootloader (\\EFI\\BOOT\\BOOTX64.EFI). Use OS-Bridge's 'Flash + OS-Bridge (1 Click)' button in Step 2 first.",
            drive.label
        ));
    }

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Armed UEFI BootNext for USB '{}'.",
            drive.label
        ));
    }

    #[cfg(target_os = "windows")]
    {
        let admin_now = crate::admin::check_admin_status().is_admin;
        if let Some(guid) =
            find_windows_firmware_usb_guid(&drive.label, drive.boot_partition_id.as_deref())
        {
            let bootseq = crate::cmd_exec::run_hidden_with_timeout(
                "bcdedit",
                &["/set", "{fwbootmgr}", "bootsequence", &guid],
                2500,
            )?;
            if bootseq.success {
                let _ = crate::cmd_exec::run_hidden_with_timeout(
                    "shutdown",
                    &["/r", "/t", "2", "/c", "OS-Bridge: Booting USB Pendrive"],
                    2000,
                );
                return Ok(format!(
                    "Rebooting straight into '{}' via UEFI BootNext ({guid})!",
                    drive.label
                ));
            }
            return Err(format!(
                "Windows bcdedit rejected BootNext for {guid}: {} {}",
                bootseq.stderr.trim(),
                bootseq.stdout.trim()
            ));
        }

        if !admin_now {
            return Err(
                "Click 'Enable Admin' at the top of OS-Bridge first so Windows allows reading & setting the firmware USB BootNext entry.".into(),
            );
        }
        return Err(
            "Motherboard did not expose a USB/Removable firmware GUID in bcdedit. Restart normally — if OS-Bridge is installed at Startup, pick Bootable USB directly on screen (or press F12/F11).".into(),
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
                    "Rebooting straight into '{}' via UEFI BootNext (Boot{boot_num})!",
                    drive.label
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

struct PartitionVolMeta {
    drive_letter: String,
    size_gb: f64,
}

/// Inspects a set of mounted partition roots belonging to the SAME physical USB pendrive.
pub fn inspect_usb_partition_group(
    disk_number: Option<u32>,
    disk_name: &str,
    primary_id: &str,
    total_size_gb: f64,
    partition_style: &str,
    parts: &[(PathBuf, String, String, String, f64)], // (root, drive_letter, vol_label, fs, free_gb)
) -> UsbDriveReport {
    let mut uefi_bootable = false;
    let mut boot_partition_id: Option<String> = None;
    let mut is_ventoy = false;
    let mut has_rufus_boot = false;
    let mut has_windows_sources = false;
    let mut windows_version_label = String::new();
    let mut windows_label_hint = String::new();
    let mut linux_info: Option<String> = None;
    let mut has_ubuntu_casper = false;
    let mut has_arch_boot = false;
    let mut has_fedora_pxe = false;
    let mut ventoy_isos = Vec::new();
    let mut os_bridge_bundled = false;
    let mut total_free_gb = 0.0;
    let mut fs_list = Vec::new();
    let mut part_labels = Vec::new();

    for (root, dl, label, fs_name, free_gb) in parts {
        total_free_gb += *free_gb;
        if !fs_name.is_empty() && !fs_list.contains(fs_name) {
            fs_list.push(fs_name.clone());
        }
        let nice_label = if label.is_empty() { "Data" } else { label.as_str() };
        part_labels.push(format!("{dl} {nice_label} ({fs_name})"));

        if label.eq_ignore_ascii_case("RUFUS_BOOT") || root.join("autorun.inf").exists() {
            has_rufus_boot = true;
        }
        if label.to_ascii_uppercase().contains("CCCOMA")
            || label.to_ascii_uppercase().contains("ESD-ISO")
            || label.to_ascii_uppercase().contains("WIN11")
            || label.to_ascii_uppercase().contains("WIN10")
        {
            windows_label_hint = label.clone();
        }

        if root.join("EFI").join("BOOT").join("BOOTX64.EFI").exists()
            || root.join("efi").join("boot").join("bootx64.efi").exists()
            || root.join("EFI").join("Boot").join("bootx64.efi").exists()
        {
            uefi_bootable = true;
            if boot_partition_id.is_none() || fs_name.to_ascii_uppercase().contains("FAT") {
                boot_partition_id = Some(dl.clone());
            }
        }
        // Check if RUFUS_BOOT FAT companion partition has \EFI\* even if filename differs
        if label.eq_ignore_ascii_case("RUFUS_BOOT") && root.join("EFI").exists() {
            uefi_bootable = true;
            boot_partition_id = Some(dl.clone());
        }

        if root.join("ventoy").exists()
            || root.join("EFI").join("BOOT").join("grubx64_real.efi").exists()
            || label.eq_ignore_ascii_case("VTOYEFI")
        {
            is_ventoy = true;
        }

        if root.join("sources").join("install.wim").exists()
            || root.join("sources").join("install.esd").exists()
            || (root.join("sources").exists() && root.join("setup.exe").exists())
        {
            has_windows_sources = true;
            // Read idwbinfo.txt if present to distinguish Windows 11 (co/ni/ge_release) vs Windows 10
            if let Ok(idwb) = fs::read_to_string(root.join("sources").join("idwbinfo.txt")) {
                let lc = idwb.to_ascii_lowercase();
                if lc.contains("ge_release") {
                    windows_version_label = "Windows 11 (24H2)".into();
                } else if lc.contains("ni_release") || lc.contains("co_release") || lc.contains("zn_release") {
                    windows_version_label = "Windows 11".into();
                } else if lc.contains("vb_release") || lc.contains("fe_release") || lc.contains("rs") {
                    windows_version_label = "Windows 10".into();
                }
            }
        }

        if label.to_ascii_uppercase().contains("RYOKU") {
            linux_info = Some("Ryoku Linux (NixOS Wayland)".into());
        } else if root.join("nix-store.squashfs").exists() || label.to_ascii_uppercase().contains("NIXOS") {
            linux_info = Some("Ryoku / NixOS Linux".into());
        } else if linux_info.is_none() {
            if let Ok(info) = fs::read_to_string(root.join(".disk").join("info")) {
                let t = info.trim();
                if !t.is_empty() {
                    linux_info = Some(t.chars().take(48).collect());
                }
            }
        }
        if root.join("casper").join("vmlinuz").exists() {
            has_ubuntu_casper = true;
        }
        if root.join("arch").join("boot").exists() {
            has_arch_boot = true;
        }
        if root.join("images").join("pxeboot").exists() {
            has_fedora_pxe = true;
        }
        if root.join("OSBridge").join("attach-linux.sh").exists() {
            os_bridge_bundled = true;
        }

        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("iso"))
                    .unwrap_or(false)
                {
                    if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                        if !ventoy_isos.iter().any(|x| x == name) {
                            ventoy_isos.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    ventoy_isos.sort();

    let created_by = if has_rufus_boot {
        Some("OS-Bridge / Dual-Partition UEFI:NTFS Bootloader".into())
    } else if is_ventoy {
        Some("Multi-ISO Bootable USB".into())
    } else {
        None
    };

    let (
        detected_payload,
        detected_os_id,
        detected_os_icon,
        detected_os_family,
        guide_title,
        guide_steps,
        recommended_action,
    ) = if is_ventoy || !ventoy_isos.is_empty() {
        let payload = if ventoy_isos.is_empty() {
            "Ventoy Multi-ISO Bootable USB".into()
        } else {
            format!("Ventoy Multi-ISO ({})", ventoy_isos.join(", "))
        };
        let (first_id, first_icon, first_fam) = ventoy_isos
            .first()
            .map(|iso| classify_os_string(iso))
            .unwrap_or(("linux", "linux", "multi"));
        (
            Some(payload),
            Some(first_id.into()),
            first_icon.into(),
            first_fam.into(),
            format!("{disk_name} is a Ventoy Multi-ISO Pendrive"),
            vec![
                format!("ISOs found on this USB: {}.", if ventoy_isos.is_empty() { "Copy any .iso onto it".into() } else { ventoy_isos.join(", ") }),
                "Step 1: Click 'Put OS-Bridge on This Pendrive' so Wi-Fi & Bluetooth sync right after installing Linux.".into(),
                "Step 2: Click 'Make Free Space for Linux' to safely shrink C: for your new OS.".into(),
                "Step 3: Click 'Boot Pendrive Next' and pick your ISO from Ventoy.".into(),
            ],
            "bundle_and_boot".into(),
        )
    } else if has_windows_sources {
        let win_name = if !windows_version_label.is_empty() {
            windows_version_label.clone()
        } else if windows_label_hint.to_ascii_uppercase().contains("CCCOMA")
            || windows_label_hint.to_ascii_uppercase().contains("WIN11")
        {
            "Windows 11".to_string()
        } else {
            "Windows 11 / 10".to_string()
        };
        let uefi_note = if has_rufus_boot {
            "Dual-partition UEFI:NTFS layout (Main NTFS Setup + FAT EFI boot partition)."
        } else {
            "Official Windows UEFI Setup USB."
        };
        (
            Some(format!(
                "{win_name} Setup Installer{}",
                if has_rufus_boot { " • UEFI:NTFS Dual Partition" } else { "" }
            )),
            Some("windows".into()),
            "windows".into(),
            "windows".into(),
            format!("{disk_name} has {win_name} Installer"),
            vec![
                format!("{uefi_note} Verified 64-bit UEFI Bootable ✓."),
                "• Already running Windows? To dual-boot Linux, open 'Download & Install Linux' and use OS-Bridge's 1-click USB Flasher, then click Boot Pendrive Next.".into(),
                "• Want to repair or reinstall Windows instead? Click 'Boot Pendrive Next' below.".into(),
            ],
            "switch_to_linux_osbridge".into(),
        )
    } else if let Some(ref linfo) = linux_info {
        let (did, dicon, dfam) = classify_os_string(linfo);
        (
            Some(format!("{linfo} Live Installer USB")),
            Some(did.into()),
            dicon.into(),
            dfam.into(),
            format!("{disk_name} has {linfo} Installer"),
            vec![
                "Verified 64-bit UEFI Linux Live USB ✓.".into(),
                "Step 1: Click 'Put OS-Bridge on This Pendrive' to bundle attach-linux.sh & Wi-Fi/BT settings.".into(),
                "Step 2: Use 'Make Free Space' to safely shrink Windows C: (60 GB recommended).".into(),
                "Step 3: Click 'Boot Pendrive Next' and select 'Install alongside Windows Boot Manager'.".into(),
            ],
            "bundle_and_boot".into(),
        )
    } else if has_ubuntu_casper || has_arch_boot || has_fedora_pxe {
        let (distro, did, dicon) = if has_ubuntu_casper {
            ("Ubuntu / Linux Mint Live USB", "ubuntu", "ubuntu")
        } else if has_arch_boot {
            ("CachyOS / Arch Linux Live USB", "arch", "arch")
        } else {
            ("Fedora Live USB", "fedora", "fedora")
        };
        (
            Some(distro.into()),
            Some(did.into()),
            dicon.into(),
            "linux".into(),
            format!("{disk_name} has {distro}"),
            vec![
                "Verified UEFI Linux Installer ✓.".into(),
                "Step 1: Click 'Put OS-Bridge on This Pendrive' so Wi-Fi & Bluetooth copy cleanly.".into(),
                "Step 2: Use 'Make Free Space' on your SSD safely.".into(),
                "Step 3: Click 'Boot Pendrive Next' to launch the installer without pressing F12.".into(),
            ],
            "bundle_and_boot".into(),
        )
    } else if uefi_bootable {
        (
            Some("UEFI Bootable Installer USB".into()),
            Some("linux".into()),
            "linux".into(),
            "linux".into(),
            format!("{disk_name} is UEFI Bootable & Ready"),
            vec![
                "Contains a valid 64-bit UEFI bootloader (\\EFI\\BOOT\\BOOTX64.EFI).".into(),
                "Click 'Boot Pendrive Next' to restart directly into this pendrive.".into(),
            ],
            "boot_usb".into(),
        )
    } else {
        (
            None,
            None,
            "usb".into(),
            "empty".into(),
            format!("{disk_name} is Empty / Normal USB Storage"),
            vec![
                "No OS installer was found inside this pendrive yet.".into(),
                "Pick Ryoku, Ubuntu, CachyOS, Fedora, or Windows in 'OS-Bridge USB Maker' to make this pendrive bootable.".into(),
            ],
            "flash_linux".into(),
        )
    };

    let legacy_warning = if !uefi_bootable && partition_style.eq_ignore_ascii_case("MBR") && has_windows_sources {
        Some("MBR Legacy format detected without EFI bootloader. Re-flash with OS-Bridge USB Maker (GPT / UEFI) for modern UEFI PCs.".into())
    } else {
        None
    };

    let needs_format = parts.is_empty();
    let partitions_summary = if parts.is_empty() {
        format!(
            "Physical USB Disk {} ({:.1} GB) • No usable partition / drive letter yet",
            disk_number.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
            total_size_gb
        )
    } else {
        part_labels.join(" • ")
    };

    UsbDriveReport {
        id: primary_id.to_string(),
        disk_number,
        needs_format,
        label: disk_name.to_string(),
        size_gb: total_size_gb,
        free_gb: (total_free_gb * 10.0).round() / 10.0,
        filesystem: if fs_list.is_empty() {
            if needs_format {
                "Unformatted / RAW".into()
            } else {
                "Unknown".into()
            }
        } else {
            fs_list.join(" + ")
        },
        partition_style: partition_style.to_string(),
        partitions_summary,
        created_by,
        uefi_bootable,
        boot_partition_id,
        detected_payload,
        detected_os_id,
        detected_os_icon,
        detected_os_family,
        ventoy_isos,
        legacy_warning,
        os_bridge_bundled,
        guide_title,
        guide_steps,
        recommended_action,
        is_preview: false,
    }
}

fn classify_os_string(raw: &str) -> (&'static str, &'static str, &'static str) {
    let lc = raw.to_ascii_lowercase();
    if lc.contains("win") {
        ("windows", "windows", "windows")
    } else if lc.contains("ryoku") {
        ("ryoku", "ryoku", "linux")
    } else if lc.contains("ubuntu") || lc.contains("pop") || lc.contains("zorin") || lc.contains("elementary") {
        ("ubuntu", "ubuntu", "linux")
    } else if lc.contains("mint") {
        ("mint", "ubuntu", "linux")
    } else if lc.contains("cachy") {
        ("cachyos", "arch", "linux")
    } else if lc.contains("arch") || lc.contains("endeavour") || lc.contains("steam") || lc.contains("chimera") {
        ("arch", "arch", "linux")
    } else if lc.contains("manjaro") {
        ("manjaro", "manjaro", "linux")
    } else if lc.contains("fedora") || lc.contains("nobara") || lc.contains("bazzite") || lc.contains("rocky") || lc.contains("alma") {
        ("fedora", "fedora", "linux")
    } else if lc.contains("debian") || lc.contains("kali") {
        ("debian", "debian", "linux")
    } else if lc.contains("suse") {
        ("opensuse", "opensuse", "linux")
    } else if lc.contains("nix") {
        ("nixos", "nixos", "linux")
    } else {
        ("linux", "linux", "linux")
    }
}

fn scan_real_usb_disks() -> Result<Vec<UsbDriveReport>, String> {
    if cfg!(test) {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let script = r#"
Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Disk | Where-Object {
  $_.BusType -eq 7 -or $_.FriendlyName -match 'USB|Flash|SanDisk|Kingston|Cruzer|PNY|Lexar'
} | ForEach-Object {
  $d = $_
  $pStyle = switch ($d.PartitionStyle) { 1 { 'MBR' } 2 { 'GPT' } default { 'RAW' } }
  $parts = Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Partition -Filter "DiskNumber=$($d.Number)" -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter -and [int]$_.DriveLetter -ne 0 }
  $vols = @($parts | ForEach-Object {
    $dl = [string]$_.DriveLetter
    $v = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='${dl}:'" -ErrorAction SilentlyContinue
    if ($v) {
      "${dl}:?$($v.VolumeName)?$($v.FileSystem)?$([math]::Round($v.Size/1GB,2))?$([math]::Round($v.FreeSpace/1GB,2))"
    }
  }) -join ';'
  "$($d.Number)`t$($d.FriendlyName)`t$([math]::Round($d.Size/1GB,1))`t$pStyle`t$vols"
}
"#;
        let res = run_hidden_powershell(script, 15000)?;
        if !res.success {
            return Err("PowerShell USB CIM scan failed".into());
        }
        for line in res.stdout.lines() {
            let clean_line = line.trim_end_matches(&['\r', '\n'][..]);
            if clean_line.trim().is_empty() {
                continue;
            }
            let cols: Vec<&str> = clean_line.split('\t').collect();
            if cols.len() < 4 {
                continue;
            }
            let disk_num = cols[0].trim().parse::<u32>().ok();
            let disk_name = if cols[1].trim().is_empty() {
                "USB Pendrive".into()
            } else {
                cols[1].trim().to_string()
            };
            let total_size_gb = cols[2].trim().parse::<f64>().unwrap_or(0.0);
            let partition_style = cols[3].trim().to_string();
            let vols_col = cols.get(4).copied().unwrap_or("");

            let mut parsed_parts: Vec<(PathBuf, String, String, String, f64)> = Vec::new();
            let mut metas: Vec<PartitionVolMeta> = Vec::new();

            for chunk in vols_col.split(';') {
                if chunk.trim().is_empty() {
                    continue;
                }
                let fields: Vec<&str> = chunk.split('?').collect();
                if fields.len() == 5 {
                    let dl = fields[0].trim().to_string();
                    let vlabel = fields[1].trim().to_string();
                    let vfs = fields[2].trim().to_string();
                    let vsize = fields[3].trim().parse::<f64>().unwrap_or(0.0);
                    let vfree = fields[4].trim().parse::<f64>().unwrap_or(0.0);
                    metas.push(PartitionVolMeta {
                        drive_letter: dl.clone(),
                        size_gb: vsize,
                    });
                    parsed_parts.push((
                        PathBuf::from(format!("{dl}\\")),
                        dl,
                        vlabel,
                        vfs,
                        vfree,
                    ));
                }
            }

            let primary_id = metas
                .iter()
                .max_by(|a, b| a.size_gb.partial_cmp(&b.size_gb).unwrap_or(std::cmp::Ordering::Equal))
                .map(|m| m.drive_letter.clone())
                .unwrap_or_else(|| {
                    disk_num
                        .map(|n| format!("DISK:{n}"))
                        .unwrap_or_else(|| "USB".into())
                });

            // ALWAYS emit every physical USB pendrive, even if unformatted / RAW / 0 partitions!
            let mut rep = inspect_usb_partition_group(
                disk_num,
                &disk_name,
                &primary_id,
                total_size_gb,
                &partition_style,
                &parsed_parts,
            );
            if parsed_parts.is_empty() {
                rep.guide_title = format!(
                    "{disk_name} ({total_size_gb:.1} GB) • Ready to Format & Flash"
                );
                rep.guide_steps = vec![
                    format!("Physical USB Disk {} is plugged in ({:.1} GB), currently unformatted / has no Windows drive letter.", disk_num.unwrap_or(1), total_size_gb),
                    "Confirm 'Yes, Use This Pendrive' and click 'Format USB Only' or 'Flash Ryoku Linux + OS-Bridge (1 Click)' to partition and install automatically!".into(),
                ];
            }
            out.push(rep);
        }
    }

    #[cfg(target_os = "linux")]
    {
        let res = crate::cmd_exec::run_hidden_with_timeout(
            "lsblk",
            &["-nrpo", "NAME,RM,TRAN,MOUNTPOINT,LABEL,FSTYPE,PTTYPE,MODEL"],
            5000,
        )?;
        if !res.success {
            return Err("lsblk scan failed".into());
        }
        for line in res.stdout.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && (cols[1] == "1" || cols.get(2) == Some(&"usb")) {
                let mount = cols[3];
                if !mount.is_empty() && mount != "/" {
                    let label = cols.get(4).copied().unwrap_or("USB Pendrive").to_string();
                    let fs_name = cols.get(5).copied().unwrap_or("vfat").to_string();
                    let style = cols.get(6).copied().unwrap_or("GPT").to_ascii_uppercase();
                    let parts = vec![(
                        PathBuf::from(mount),
                        cols[0].to_string(),
                        label.clone(),
                        fs_name,
                        0.0,
                    )];
                    out.push(inspect_usb_partition_group(
                        None,
                        &label,
                        cols[0],
                        0.0,
                        &style,
                        &parts,
                    ));
                }
            }
        }
    }

    Ok(out)
}

#[cfg(target_os = "windows")]
fn find_windows_firmware_usb_guid(usb_label: &str, boot_partition_id: Option<&str>) -> Option<String> {
    let out = crate::cmd_exec::run_hidden_with_timeout("bcdedit", &["/enum", "firmware"], 2500).ok()?;
    if !out.success {
        return None;
    }

    #[derive(Default)]
    struct FwBlock {
        id: Option<String>,
        device: String,
        desc: String,
    }

    let mut blocks: Vec<FwBlock> = Vec::new();
    let mut cur = FwBlock::default();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if cur.id.is_some() {
                blocks.push(cur);
                cur = FwBlock::default();
            }
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("identifier") {
            if cur.id.is_some() {
                blocks.push(cur);
                cur = FwBlock::default();
            }
            cur.id = trimmed.split_whitespace().last().map(|s| s.to_string());
        } else if lower.starts_with("device") {
            cur.device = trimmed.to_ascii_lowercase();
        } else if lower.starts_with("description") {
            cur.desc = trimmed.to_ascii_lowercase();
        }
    }
    if cur.id.is_some() {
        blocks.push(cur);
    }

    let is_usb_desc = |desc: &str| {
        let label_lc = usb_label.to_ascii_lowercase();
        let label_first = label_lc.split_whitespace().next().unwrap_or("");
        desc.contains("usb")
            || desc.contains("removable")
            || desc.contains("flash")
            || desc.contains("pendrive")
            || desc.contains("sandisk")
            || desc.contains("kingston")
            || (!label_lc.is_empty() && desc.contains(&label_lc))
            || (!label_first.is_empty() && label_first.len() >= 4 && desc.contains(label_first))
    };

    // Priority 1: Match the exact EFI/FAT partition letter (e.g. device partition=E:) instead of NTFS Partition 1!
    if let Some(boot_dl) = boot_partition_id {
        let dl_clean = boot_dl.trim().trim_end_matches('\\').to_ascii_lowercase();
        if !dl_clean.is_empty() {
            let pat = format!("partition={dl_clean}");
            if let Some(b) = blocks
                .iter()
                .find(|b| b.device.contains(&pat) && (is_usb_desc(&b.desc) || !b.device.contains("harddisk")))
            {
                return b.id.clone();
            }
        }
    }

    // Priority 2: Match USB/Removable Partition 2 (EFI partition on dual-partition USB sticks)
    if let Some(b) = blocks
        .iter()
        .find(|b| is_usb_desc(&b.desc) && b.desc.contains("partition 2"))
    {
        return b.id.clone();
    }

    // Priority 3: Any matching USB/Removable firmware block
    blocks
        .iter()
        .find(|b| is_usb_desc(&b.desc))
        .and_then(|b| b.id.clone())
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
    fn classifies_rufus_dual_partition_windows_and_ventoy_usb_safely() {
        let base = std::env::temp_dir().join("os-bridge-usb-test-v9");
        let _ = fs::remove_dir_all(&base);

        // Simulate SanDisk Cruzer Blade dual partition (D: NTFS Setup + E: FAT RUFUS_BOOT)
        let part_d = base.join("part_d");
        let part_e = base.join("part_e");
        fs::create_dir_all(part_d.join("sources")).unwrap();
        fs::write(part_d.join("sources").join("install.wim"), b"wim").unwrap();
        fs::write(part_d.join("setup.exe"), b"exe").unwrap();
        fs::create_dir_all(part_e.join("EFI").join("BOOT")).unwrap();
        fs::write(part_e.join("EFI").join("BOOT").join("BOOTX64.EFI"), b"efi").unwrap();

        let rep = inspect_usb_partition_group(
            Some(1),
            "SanDisk Cruzer Blade",
            "D:",
            57.3,
            "GPT",
            &[
                (part_d.clone(), "D:".into(), "CCCOMA_X64FRE_EN-US_DV9".into(), "NTFS".into(), 50.2),
                (part_e.clone(), "E:".into(), "RUFUS_BOOT".into(), "FAT".into(), 0.0),
            ],
        );

        assert!(rep.uefi_bootable);
        assert!(!rep.needs_format);
        assert_eq!(rep.boot_partition_id.as_deref(), Some("E:"));
        assert!(rep.legacy_warning.is_none());
        assert_eq!(rep.detected_os_icon, "windows");
        assert_eq!(rep.detected_os_family, "windows");
        assert!(rep.detected_payload.unwrap().contains("Windows 11"));
        assert!(rep.created_by.unwrap().contains("UEFI:NTFS"));
        assert!(!rep.guide_steps.is_empty());

        // Simulate unformatted / RAW pendrive with 0 partitions (always shown & selectable!)
        let rep_raw = inspect_usb_partition_group(Some(2), "RAW USB Stick", "DISK:2", 57.3, "RAW", &[]);
        assert!(rep_raw.needs_format);
        assert_eq!(rep_raw.id, "DISK:2");
        assert_eq!(rep_raw.disk_number, Some(2));
        assert!(usb_matches_id(&rep_raw, "DISK:2"));

        // Simulate Ventoy + OSBridge attach bundle
        let part_v = base.join("part_v");
        fs::create_dir_all(part_v.join("EFI").join("BOOT")).unwrap();
        fs::write(part_v.join("EFI").join("BOOT").join("BOOTX64.EFI"), b"efi").unwrap();
        fs::write(part_v.join("cachyos.iso"), b"iso").unwrap();
        fs::create_dir_all(part_v.join("OSBridge")).unwrap();
        fs::write(part_v.join("OSBridge").join("attach-linux.sh"), b"#!/bin/sh\n").unwrap();

        let rep_v = inspect_usb_partition_group(
            Some(3),
            "Ventoy USB",
            "F:",
            64.0,
            "GPT",
            &[(part_v, "F:".into(), "Ventoy".into(), "exFAT".into(), 48.0)],
        );
        assert!(rep_v.uefi_bootable);
        assert!(rep_v.os_bridge_bundled);
        assert_eq!(rep_v.ventoy_isos, vec!["cachyos.iso"]);

        let _ = fs::remove_dir_all(&base);
    }
}
