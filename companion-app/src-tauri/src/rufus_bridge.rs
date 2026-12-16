use crate::efi::{is_dry_run, with_esp_root};
use crate::usb_detector::{inspect_usb_drives, usb_matches_id};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::Emitter;

#[derive(Debug, Clone, Serialize)]
pub struct UsbFlashProgress {
    pub step: u8,
    pub total_steps: u8,
    pub stage: String,
    pub message: String,
}

const ATTACH_SCRIPT_EMBEDDED: &str = include_str!("../../../scripts/attach-linux.sh");

#[derive(Debug, Clone, Serialize)]
pub struct RufusStatus {
    pub installed: bool,
    pub exe_path: Option<String>,
    pub platform_supported: bool,
    pub winget_available: bool,
    pub license_note: String,
    pub message: String,
}

/// Detects portable or installed `rufus.exe` cleanly on Windows (out-of-process GPLv3 bridge).
pub fn detect_rufus() -> RufusStatus {
    let platform_supported = cfg!(target_os = "windows");
    let exe_path = find_rufus_executable();
    let installed = exe_path.is_some();

    #[cfg(target_os = "windows")]
    let winget_available = std::process::Command::new("where.exe")
        .arg("winget")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    #[cfg(not(target_os = "windows"))]
    let winget_available = false;

    let message = if !platform_supported {
        "OS-Bridge USB Maker inspects & flashes GPT FAT32 UEFI pendrives.".into()
    } else if let Some(ref p) = exe_path {
        format!("OS-Bridge External >4 GB ISO Helper detected at {p}.")
    } else {
        "OS-Bridge Built-in USB Maker is ready — flash Linux ISOs (like Ryoku) directly inside Step 2.".into()
    };

    RufusStatus {
        installed,
        exe_path,
        platform_supported,
        winget_available,
        license_note: "OS-Bridge Built-in USB Maker (MIT) formats GPT FAT32 natively and bundles uefi-bridge.efi.".into(),
        message,
    }
}

/// Builds official documented Rufus CLI arguments without unsupported headless wipe flags.
pub fn build_rufus_launch_args(iso_path: Option<&str>) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(raw) = iso_path {
        let trimmed = raw.trim().trim_matches('"');
        if !trimmed.is_empty() {
            args.push("--iso".into());
            args.push(trimmed.into());
        }
    }
    args.push("--filesystem".into());
    args.push("FAT32".into());
    args.push("--gui".into());
    args
}

/// Launches optional external >4 GB USB imaging helper (or dry-run simulation).
pub fn launch_rufus(iso_path: Option<String>) -> Result<String, String> {
    let status = detect_rufus();
    if !status.platform_supported {
        return Err("External USB imaging helper can only be launched on Windows.".into());
    }

    let args = build_rufus_launch_args(iso_path.as_deref());
    if is_dry_run() {
        let cmd_preview = format!(
            "{} {}",
            status.exe_path.as_deref().unwrap_or("osbridge-usb-helper.exe"),
            args.join(" ")
        );
        return Ok(format!(
            "[Dry-Run] Would launch OS-Bridge External USB Helper with ISO: `{cmd_preview}`."
        ));
    }

    let exe = status.exe_path.ok_or_else(|| {
        "Use OS-Bridge's built-in 1-click USB Flasher right inside Step 2 (no external tool required for Linux ISOs).".to_string()
    })?;

    std::process::Command::new(&exe)
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to start USB imaging helper ({exe}): {e}"))?;

    Ok(
        "Opened external USB helper with your ISO & FAT32/UEFI settings pre-selected.".into(),
    )
}

/// Optional external >4 GB USB tool installer.
pub fn install_rufus_via_winget() -> Result<String, String> {
    if !cfg!(target_os = "windows") {
        return Err("Only supported on Windows.".into());
    }
    if is_dry_run() {
        return Ok(
            "[Dry-Run] OS-Bridge Built-in USB Flasher is already included in OS-Bridge.".into(),
        );
    }

    Ok("OS-Bridge already includes a native 1-click USB Flasher in Step 2 — no extra download needed.".into())
}

/// Copies OS-Bridge (`uefi-bridge.efi`, `attach-linux.sh`, Wi-Fi/BT configs & plain-English guide)
/// onto an attached removable USB pendrive so OS-Bridge travels with the installer.
pub fn bundle_os_bridge_on_usb(usb_id: &str) -> Result<String, String> {
    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| usb_matches_id(d, usb_id))
        .ok_or_else(|| {
            "Safety block: Target must be an attached removable USB pendrive.".to_string()
        })?;

    if drive.needs_format || drive.id.starts_with("DISK:") {
        return Err(
            "This pendrive has no formatted partition yet — click 'Format USB Only' or 'Flash + OS-Bridge' first so Windows creates a GPT FAT32 partition.".into(),
        );
    }

    let target_dir = if is_dry_run() && drive.is_preview {
        let preview_dir = std::env::temp_dir().join("os-bridge-usb-preview").join("OSBridge");
        fs::create_dir_all(&preview_dir).map_err(|e| e.to_string())?;
        preview_dir
    } else {
        let root = if cfg!(target_os = "windows") && !drive.id.ends_with('\\') {
            format!("{}\\", drive.id)
        } else {
            drive.id.clone()
        };
        let osb = PathBuf::from(root).join("OSBridge");
        fs::create_dir_all(&osb)
            .map_err(|e| format!("Could not write to USB '{}': {e}", drive.id))?;
        osb
    };

    fs::write(target_dir.join("attach-linux.sh"), ATTACH_SCRIPT_EMBEDDED)
        .map_err(|e| format!("Failed writing attach-linux.sh: {e}"))?;

    let mut copied_efi = false;
    if let Some(efi_src) = locate_uefi_bridge_binary() {
        if fs::copy(&efi_src, target_dir.join("uefi-bridge.efi")).is_ok() {
            copied_efi = true;
        }
    }

    fs::write(
        target_dir.join("HOW-TO-INSTALL-GUIDE.txt"),
        "OS-Bridge Portable Kit (Crafted by Kadiyala Manoj • Made with ❤️ from India)\n\
         ======================================================================\n\n\
         1. Boot your PC from this USB Pendrive (use 'Boot Pendrive Next' inside OS-Bridge).\n\
         2. During Linux Setup (Ubuntu / CachyOS / Fedora), choose 'Install alongside Windows Boot Manager'\n\
            or pick the free unallocated SSD space you carved in OS-Bridge.\n\
         3. Right after your new OS finishes booting, open this USB folder ('OSBridge') and run:\n\
               sudo bash attach-linux.sh\n\
            This installs uefi-bridge.efi as your PC startup menu & syncs Wi-Fi + Bluetooth automatically!\n",
    )
    .map_err(|e| format!("Failed writing HOW-TO-INSTALL-GUIDE.txt: {e}"))?;

    // Copy Wi-Fi/BT sync bundles from ESP/cache if present
    with_esp_root(|esp_root| {
        let osb_esp = esp_root.join("EFI").join("OSBridge");
        for fname in ["wifi-profiles.json", "bt-keys.json", "bridge.json"] {
            let src = osb_esp.join(fname);
            if src.exists() {
                let _ = fs::copy(&src, target_dir.join(fname));
            }
        }
    });

    Ok(format!(
        "Done! Copied OS-Bridge onto '{}' ({}) — includes attach-linux.sh, HOW-TO-INSTALL-GUIDE.txt{}.",
        drive.id,
        target_dir.display(),
        if copied_efi { ", and uefi-bridge.efi" } else { "" }
    ))
}

fn is_valid_usb_confirm(phrase: &str) -> bool {
    let trimmed = phrase.trim();
    trimmed.eq_ignore_ascii_case("FORMAT USB")
        || trimmed.eq_ignore_ascii_case("FLASH USB")
        || trimmed.eq_ignore_ascii_case("CONFIRM")
        || trimmed.eq_ignore_ascii_case("OSBRIDGE_CONFIRM")
}

#[cfg(target_os = "windows")]
fn format_usb_via_diskpart(
    dl_or_disk: &str,
    disk_num_hint: Option<u32>,
    volume_label: &str,
) -> Result<String, String> {
    // Step 1: Fast CIM hardware safety guard BEFORE generating diskpart script (works even with 0 partitions!)
    let hint_num = disk_num_hint
        .or_else(|| {
            dl_or_disk
                .trim()
                .strip_prefix("DISK:")
                .or_else(|| dl_or_disk.trim().strip_prefix("disk:"))
                .and_then(|s| s.parse::<u32>().ok())
        })
        .unwrap_or(0);
    let resolve_ps = format!(
        r#"
$disk = $null
if ({hint_num} -gt 0) {{
  $disk = Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Disk | Where-Object {{ $_.Number -eq {hint_num} }} | Select-Object -First 1
}}
if (-not $disk -and '{dl_or_disk}' -match '^[A-Za-z]$') {{
  $part = Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Partition | Where-Object {{ $_.DriveLetter -eq '{dl_or_disk}' }} | Select-Object -First 1
  if ($part) {{
    $disk = Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Disk | Where-Object {{ $_.Number -eq $part.DiskNumber }} | Select-Object -First 1
  }}
}}
if (-not $disk) {{
  $disk = Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Disk | Where-Object {{ $_.BusType -eq 7 }} | Select-Object -First 1
}}
if (-not $disk) {{ throw "Could not locate attached USB pendrive ({dl_or_disk})." }}
$isUsbBus = ($disk.BusType -eq 7) -or ($disk.FriendlyName -match 'USB|Flash|SanDisk|Kingston|Cruzer|PNY|Lexar')
if (-not $isUsbBus -or $disk.Number -le 0 -or $disk.IsBoot -or $disk.IsSystem) {{
  throw "Safety Refusal: Disk $($disk.Number) ($($disk.FriendlyName)) is NOT a safe removable USB pendrive!"
}}
$sizeMb = if ($disk.Size -gt ([int64]31 * 1GB)) {{ 30720 }} else {{ 0 }}
"$($disk.Number)|$sizeMb|$($disk.FriendlyName)"
"#
    );
    let resolved = crate::cmd_exec::run_hidden_powershell(&resolve_ps, 25000)?;
    if !resolved.success {
        return Err(format!(
            "Could not verify USB disk for {dl_or_disk}: {}",
            resolved.stderr.trim()
        ));
    }
    let line = resolved.stdout.lines().last().unwrap_or("").trim();
    let cols: Vec<&str> = line.split('|').collect();
    let disk_num: u32 = cols
        .first()
        .and_then(|s| s.trim().parse().ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("Safety refusal: invalid USB disk number parsed from '{line}'."))?;

    // Enforce valid 11-char FAT32 label
    let safe_label: String = volume_label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(11)
        .collect::<String>()
        .to_ascii_uppercase();
    let safe_label = if safe_label.is_empty() {
        "OSBRIDGEUSB".to_string()
    } else {
        safe_label
    };

    // Step 2: Unmount existing drive letters on THIS verified USB disk only, then format UNMOUNTED
    // via PowerShell ByPartition so Explorer NEVER sees a RAW drive letter or pops "Windows can't format E".
    let format_ps = format!(
        r#"
$ErrorActionPreference = 'Stop'
$disk = Get-Disk -Number {disk_num}
if ($disk.BusType -ne 'USB' -or $disk.Number -le 0 -or $disk.IsBoot -or $disk.IsSystem) {{
  throw "Safety Refusal: Disk $($disk.Number) is NOT a safe USB pendrive!"
}}
Get-Partition -DiskNumber {disk_num} -ErrorAction SilentlyContinue | Where-Object {{ $_.DriveLetter }} | ForEach-Object {{
  mountvol "$($_.DriveLetter):" /D 2>$null
}}
Set-Disk -Number {disk_num} -IsReadOnly $false -ErrorAction SilentlyContinue
if ($disk.IsReadOnly) {{
  throw "This USB pendrive is hardware write-protected / read-only."
}}

function Invoke-CleanUsbFormat([string]$style) {{
  $dpTxt = [System.IO.Path]::Combine([System.IO.Path]::GetTempPath(), "osb_clean_$PID.txt")
  @(
    "select disk {disk_num}",
    "attributes disk clear readonly",
    "clean",
    "exit"
  ) | Set-Content -Path $dpTxt -Encoding ASCII
  $null = & diskpart /s $dpTxt 2>&1
  Remove-Item $dpTxt -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 1100
  Update-Disk -Number {disk_num} -ErrorAction SilentlyContinue
  $dNow = Get-Disk -Number {disk_num}
  if ($dNow.PartitionStyle -eq 'RAW') {{
    Initialize-Disk -Number {disk_num} -PartitionStyle $style -ErrorAction Stop
    Start-Sleep -Milliseconds 500
    $dNow = Get-Disk -Number {disk_num}
  }} elseif ("$($dNow.PartitionStyle)" -ne $style) {{
    Clear-Disk -Number {disk_num} -RemoveData -RemoveOEM -Confirm:$false -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 900
    $dNow = Get-Disk -Number {disk_num}
    if ($dNow.PartitionStyle -eq 'RAW') {{
      Initialize-Disk -Number {disk_num} -PartitionStyle $style -ErrorAction Stop
      Start-Sleep -Milliseconds 500
    }}
  }}
  # Ensure zero leftover partitions on THIS USB disk before New-Partition
  Get-Partition -DiskNumber {disk_num} -ErrorAction SilentlyContinue | Where-Object {{ $_.Type -ne 'Reserved' }} | Remove-Partition -Confirm:$false -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 400
  $maxFatBytes = [int64]31 * 1GB
  $dNow = Get-Disk -Number {disk_num}
  if ($style -eq 'MBR') {{
    if ($dNow.Size -gt $maxFatBytes) {{
      $part = New-Partition -DiskNumber {disk_num} -Size $maxFatBytes -MbrType FAT32 -ErrorAction Stop
    }} else {{
      $part = New-Partition -DiskNumber {disk_num} -UseMaximumSize -MbrType FAT32 -ErrorAction Stop
    }}
  }} else {{
    if ($dNow.Size -gt $maxFatBytes) {{
      $part = New-Partition -DiskNumber {disk_num} -Size $maxFatBytes -ErrorAction Stop
    }} else {{
      $part = New-Partition -DiskNumber {disk_num} -UseMaximumSize -ErrorAction Stop
    }}
  }}
  Start-Sleep -Milliseconds 400
  # Format while NO drive letter is assigned so Explorer never pops "You need to format E:"!
  Format-Volume -Partition $part -FileSystem FAT32 -NewFileSystemLabel '{safe_label}' -Confirm:$false -ErrorAction Stop | Out-Null
  Start-Sleep -Milliseconds 400
  $part | Add-PartitionAccessPath -AssignDriveLetter -ErrorAction Stop
  Start-Sleep -Milliseconds 700
  $finalPart = Get-Partition -DiskNumber {disk_num} -PartitionNumber $part.PartitionNumber -ErrorAction Stop
  if (-not $finalPart.DriveLetter) {{ throw "Partition formatted but Windows did not assign a drive letter." }}
  return "$($finalPart.DriveLetter):"
}}

try {{
  Invoke-CleanUsbFormat 'GPT'
}} catch {{
  $err1 = $_.Exception.Message
  try {{
    Invoke-CleanUsbFormat 'MBR'
  }} catch {{
    $err2 = $_.Exception.Message
    throw "GPT failed ($err1); MBR failed ($err2)"
  }}
}}
"#
    );

    let fmt_out = crate::cmd_exec::run_hidden_powershell(&format_ps, 90000)?;
    if !fmt_out.success {
        // Check if Windows System Log recorded VDS 1B1 hardware I/O error on this USB flash drive
        let hw_check = crate::cmd_exec::run_hidden_powershell(
            "Get-WinEvent -FilterHashtable @{LogName='System'; StartTime=(Get-Date).AddMinutes(-2)} -MaxEvents 8 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match '1B1|hardware error|write protected' } | Select-Object -First 1 -ExpandProperty Message",
            4000,
        );
        if let Ok(hw) = hw_check {
            if !hw.stdout.trim().is_empty() {
                return Err(format!(
                    "Windows reported a USB hardware I/O error (`{}`) while writing to Disk {}. Try plugging this pendrive into another USB port directly on your PC (avoid hubs), or try a different pendrive.",
                    hw.stdout.trim(),
                    disk_num
                ));
            }
        }
        return Err(format!(
            "USB format failed cleanly without altering your PC SSD ({} {}).",
            fmt_out.stderr.trim(),
            fmt_out.stdout.trim()
        ));
    }

    let new_letter = fmt_out
        .stdout
        .lines()
        .last()
        .map(str::trim)
        .filter(|s| s.len() == 2 && s.ends_with(':'))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}:", dl_or_disk.trim_end_matches(':')));

    Ok(new_letter)
}

/// Safely wipes & formats ONLY a verified physical USB pendrive (`BusType == "USB"`) into a clean
/// GPT + FAT32 UEFI-ready Linux drive (`<= 31 GB` partition so Windows FAT32 format always works),
/// then bundles OS-Bridge (`uefi-bridge.efi`, `attach-linux.sh`, guide) onto it.
pub fn format_usb_for_linux(usb_id: &str, confirm_phrase: &str) -> Result<String, String> {
    if !is_valid_usb_confirm(confirm_phrase) {
        return Err(
            "Confirmation required before formatting this removable USB pendrive (all files on the pendrive will be erased).".into(),
        );
    }

    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| usb_matches_id(d, usb_id))
        .ok_or_else(|| {
            "Safety block: Target drive is not an attached removable USB pendrive. Internal SSDs are locked safe.".to_string()
        })?;

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Validated USB-only guard for '{}' ({}). Would format to clean GPT + FAT32 ('OSBRIDGEUSB') and copy OS-Bridge installer kit onto it.",
            drive.label, drive.id
        ));
    }

    #[cfg(target_os = "windows")]
    {
        let dl_clean = drive.id.trim_end_matches('\\').trim_end_matches(':');
        let new_letter = format_usb_via_diskpart(dl_clean, drive.disk_number, "OSBRIDGEUSB")
            .map_err(|e| format!("Could not format USB '{}': {e}", drive.label))?;
        let bundle_msg = bundle_os_bridge_on_usb(&new_letter)
            .unwrap_or_else(|e| format!("Formatted OK (bundle note: {e})"));

        return Ok(format!(
            "Formatted '{}' cleanly to GPT + FAT32 on {new_letter}! {bundle_msg} Ready to flash your Linux ISO in Step 2.",
            drive.label
        ));
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Interactive USB wipe/format is currently implemented for Windows hosts; use OS-Bridge on Windows or Disks/GParted on Linux.".into())
    }
}

/// Built-in 1-Click Format & Flash Linux ISO + OS-Bridge directly onto an attached USB pendrive
/// (works natively inside OS-Bridge on Windows without requiring external flashing tools).
pub fn flash_iso_to_usb(
    app: Option<&tauri::AppHandle>,
    usb_id: &str,
    iso_path: &str,
    confirm_phrase: &str,
) -> Result<String, String> {
    if !is_valid_usb_confirm(confirm_phrase) {
        return Err(
            "Confirmation required before erasing and flashing this removable pendrive.".into(),
        );
    }

    let iso_trimmed = iso_path.trim().trim_matches('"');
    let iso_p = PathBuf::from(iso_trimmed);
    if !iso_p.exists() || !iso_trimmed.to_ascii_lowercase().ends_with(".iso") {
        return Err(format!(
            "ISO file not found or invalid: '{}'. Download Ryoku or pick a valid .iso file first.",
            iso_trimmed
        ));
    }

    let emit_step = |step: u8, stage: &str, msg: &str| {
        if let Some(a) = app {
            let _ = a.emit(
                "usb-flash-progress",
                UsbFlashProgress {
                    step,
                    total_steps: 4,
                    stage: stage.to_string(),
                    message: msg.to_string(),
                },
            );
        }
    };

    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| usb_matches_id(d, usb_id))
        .ok_or_else(|| {
            "Safety block: Target drive is not an attached removable USB pendrive. Internal SSDs are protected.".to_string()
        })?;

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Verified USB '{}' and ISO '{}'. Would mount ISO, format GPT FAT32, copy boot files + OSBridge kit cleanly.",
            drive.label, iso_trimmed
        ));
    }

    #[cfg(target_os = "windows")]
    {
        emit_step(
            1,
            "Mounting ISO & checking sizes...",
            "Step 1/4: Checking ISO boot files & FAT32 size compatibility...",
        );

        let iso_esc = iso_trimmed.replace('\'', "''");
        let inspect_iso_ps = format!(
            r#"
$img = Mount-DiskImage -ImagePath '{iso_esc}' -PassThru -ErrorAction Stop
$vol = $img | Get-Volume -ErrorAction Stop
if (-not $vol.DriveLetter) {{ Start-Sleep -Milliseconds 600; $vol = $img | Get-Volume }}
$dl = "$($vol.DriveLetter):"
$lbl = if ($vol.FileSystemLabel) {{ "$($vol.FileSystemLabel)" }} else {{ "OSBRIDGE_USB" }}
$maxFile = Get-ChildItem "$dl\" -Recurse -File -ErrorAction SilentlyContinue | Sort-Object Length -Descending | Select-Object -First 1
$maxBytes = if ($maxFile) {{ [int64]$maxFile.Length }} else {{ 0 }}
$maxName = if ($maxFile) {{ $maxFile.Name }} else {{ "" }}
"$dl|$lbl|$maxBytes|$maxName"
"#
        );
        let iso_out = crate::cmd_exec::run_hidden_powershell(&inspect_iso_ps, 15000)?;
        if !iso_out.success {
            return Err(format!("Could not mount ISO: {}", iso_out.stderr.trim()));
        }
        let iso_line = iso_out.stdout.lines().last().unwrap_or("").trim().to_string();
        let cols: Vec<&str> = iso_line.split('|').collect();
        if cols.len() < 4 {
            let _ = crate::cmd_exec::run_hidden_powershell(
                &format!("Dismount-DiskImage -ImagePath '{iso_esc}' -ErrorAction SilentlyContinue"),
                5000,
            );
            return Err("Could not read mounted ISO drive letter.".into());
        }
        let iso_drive = cols[0].trim();
        let raw_label = cols[1].trim();
        let max_bytes: u64 = cols[2].trim().parse().unwrap_or(0);
        let max_name = cols[3].trim();

        if max_bytes >= 4_294_967_295 {
            let _ = crate::cmd_exec::run_hidden_powershell(
                &format!("Dismount-DiskImage -ImagePath '{iso_esc}' -ErrorAction SilentlyContinue"),
                5000,
            );
            return Err(format!(
                "'{max_name}' inside this ISO exceeds FAT32's 4 GB single-file limit. Use OS-Bridge's UEFI:NTFS dual-partition splitter or choose a standard Linux Live ISO."
            ));
        }

        // FAT32 labels allow max 11 uppercase chars (alphanumeric + underscore/dash)
        let fat_label: String = raw_label
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(11)
            .collect::<String>()
            .to_ascii_uppercase();
        let clean_label = if fat_label.is_empty() {
            "OSBRIDGEUSB".to_string()
        } else {
            fat_label
        };

        emit_step(
            2,
            "Formatting USB to GPT FAT32...",
            &format!("Step 2/4: Formatting {} ({}) cleanly to GPT FAT32...", drive.label, drive.id),
        );

        let dl_clean = drive.id.trim_end_matches('\\').trim_end_matches(':');
        let new_usb_dl = match format_usb_via_diskpart(dl_clean, drive.disk_number, &clean_label) {
            Ok(letter) => letter,
            Err(err) => {
                let _ = crate::cmd_exec::run_hidden_powershell(
                    &format!("Dismount-DiskImage -ImagePath '{iso_esc}' -ErrorAction SilentlyContinue"),
                    5000,
                );
                return Err(format!("Could not format USB '{}': {err}", drive.label));
            }
        };

        emit_step(
            3,
            "Copying OS files onto USB...",
            &format!("Step 3/4: Copying bootable OS files from {iso_drive} onto {new_usb_dl} (please wait ~1 min)..."),
        );

        let src_dir = format!("{iso_drive}\\");
        let dst_dir = format!("{new_usb_dl}\\");
        let robo = crate::cmd_exec::run_hidden_powershell(
            &format!("robocopy '{src_dir}' '{dst_dir}' /E /R:1 /W:1 /NFL /NDL /NP; exit $LASTEXITCODE"),
            180_000,
        );
        // Always dismount ISO after copy
        let _ = crate::cmd_exec::run_hidden_powershell(
            &format!("Dismount-DiskImage -ImagePath '{iso_esc}' -ErrorAction SilentlyContinue"),
            5000,
        );

        match robo {
            Ok(r) => {
                // robocopy exit codes 0..7 are clean success
                if !r.success {
                    // Check stdout for actual failure or verify EFI\BOOT\BOOTX64.EFI landed
                    let landed = PathBuf::from(format!("{new_usb_dl}\\EFI\\BOOT\\BOOTX64.EFI")).exists()
                        || PathBuf::from(format!("{new_usb_dl}\\efi\\boot\\bootx64.efi")).exists();
                    if !landed {
                        return Err(format!(
                            "Copy incomplete ({}). Try closing antivirus/Explorer locks on the USB.",
                            r.stderr.trim()
                        ));
                    }
                }
            }
            Err(e) => return Err(format!("Copy failed: {e}")),
        }

        emit_step(
            4,
            "Adding OS-Bridge onto USB...",
            "Step 4/4: Copying uefi-bridge.efi & attach-linux.sh onto pendrive...",
        );

        let bundle_note = bundle_os_bridge_on_usb(&new_usb_dl).unwrap_or_else(|e| e);
        emit_step(
            4,
            "Done",
            &format!("Bootable Linux USB ready on {new_usb_dl}!"),
        );

        return Ok(format!(
            "Done! Flashed '{}' onto '{}' ({new_usb_dl}, label '{clean_label}') AND bundled OS-Bridge inside! Click 'Boot Pendrive Next' whenever you're ready.",
            iso_p.file_name().and_then(|s| s.to_str()).unwrap_or("Linux ISO"),
            drive.label
        ) + &format!(" ({bundle_note})"));
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Built-in ISO-to-USB flashing is currently implemented on Windows hosts.".into())
    }
}

pub(crate) fn locate_uefi_bridge_binary() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("uefi-bridge.efi"));
            candidates.push(dir.join("resources").join("uefi-bridge.efi"));
        }
    }
    if let Some(repo_root) = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
    {
        candidates.push(
            repo_root
                .join("target")
                .join("x86_64-unknown-uefi")
                .join("release")
                .join("uefi-bridge.efi"),
        );
        candidates.push(
            repo_root
                .join("target")
                .join("x86_64-unknown-uefi")
                .join("debug")
                .join("uefi-bridge.efi"),
        );
    }
    candidates.into_iter().find(|p| p.exists())
}

fn find_rufus_executable() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(where_out) = std::process::Command::new("where.exe").arg("rufus").output() {
            if where_out.status.success() {
                if let Some(first) = String::from_utf8_lossy(&where_out.stdout).lines().next() {
                    let trimmed = first.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }

        let mut candidate_dirs: Vec<PathBuf> = Vec::new();
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidate_dirs.push(PathBuf::from(&local).join("OS-Bridge").join("tools"));
            candidate_dirs.push(PathBuf::from(&local).join("Programs").join("Rufus"));
        }
        if let Ok(prof) = std::env::var("USERPROFILE") {
            candidate_dirs.push(PathBuf::from(&prof).join("Downloads"));
            candidate_dirs.push(PathBuf::from(&prof).join("Desktop"));
        }
        candidate_dirs.push(PathBuf::from(r"C:\Program Files\Rufus"));

        for dir in candidate_dirs {
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                        let lc = name.to_ascii_lowercase();
                        if lc.starts_with("rufus") && lc.ends_with(".exe") {
                            return Some(p.display().to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rufus_args_never_use_silent_wipe_and_preselect_iso() {
        let args = build_rufus_launch_args(Some("C:\\ISOs\\ubuntu.iso"));
        assert_eq!(
            args,
            vec!["--iso", "C:\\ISOs\\ubuntu.iso", "--filesystem", "FAT32", "--gui"]
        );
        assert!(flash_iso_to_usb(None, "D:", "missing.iso", "wrong").is_err());
        assert!(flash_iso_to_usb(None, "D:", "missing.iso", "FLASH USB").is_err());
    }
}
