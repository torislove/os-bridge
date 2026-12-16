use crate::efi::{is_dry_run, with_esp_root};
use crate::usb_detector::inspect_usb_drives;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;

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
        "Rufus is a Windows utility. On Linux, OS-Bridge reads your existing bootable USBs directly and guides ISO creation.".into()
    } else if let Some(ref p) = exe_path {
        format!("Rufus detected at {p}. Ready to pre-fill your ISO in 1 click.")
    } else if winget_available {
        "Rufus not found yet — install official signed Rufus in 1 click via winget, or download portable rufus.exe.".into()
    } else {
        "Rufus not found on this PC. Place rufus.exe in Downloads or install from rufus.ie.".into()
    };

    RufusStatus {
        installed,
        exe_path,
        platform_supported,
        winget_available,
        license_note: "Rufus (GPLv3) runs as a standalone external app to preserve both GPLv3 & MIT licenses and Rufus's drive-wipe safety confirmation.".into(),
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

/// Launches Rufus pre-loaded with the user's ISO (or dry-run simulation).
pub fn launch_rufus(iso_path: Option<String>) -> Result<String, String> {
    let status = detect_rufus();
    if !status.platform_supported {
        return Err("Rufus can only be launched on Windows.".into());
    }

    let args = build_rufus_launch_args(iso_path.as_deref());
    if is_dry_run() {
        let cmd_preview = format!(
            "{} {}",
            status.exe_path.as_deref().unwrap_or("rufus.exe"),
            args.join(" ")
        );
        return Ok(format!(
            "[Dry-Run] Would launch Rufus pre-loaded with your ISO: `{cmd_preview}`. Verify your pendrive name in Rufus and click START."
        ));
    }

    let exe = status.exe_path.ok_or_else(|| {
        "Rufus executable was not found. Click 'Install Official Rufus' first or download rufus.exe from rufus.ie.".to_string()
    })?;

    std::process::Command::new(&exe)
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to start Rufus ({exe}): {e}"))?;

    Ok(
        "Opened Rufus with your ISO & FAT32/UEFI settings pre-selected. Confirm your USB Pendrive in Rufus, click START, then click 'Refresh USBs' here.".into(),
    )
}

/// Installs the official signed Rufus package via Windows `winget`.
pub fn install_rufus_via_winget() -> Result<String, String> {
    if !cfg!(target_os = "windows") {
        return Err("Official winget Rufus installation is only supported on Windows.".into());
    }
    if is_dry_run() {
        return Ok(
            "[Dry-Run] Would run `winget install -e --id Rufus.Rufus --accept-package-agreements --accept-source-agreements`.".into(),
        );
    }

    let out = std::process::Command::new("winget")
        .args([
            "install",
            "-e",
            "--id",
            "Rufus.Rufus",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .output()
        .map_err(|e| format!("Failed to run winget: {e}"))?;

    if out.status.success() {
        Ok("Official Rufus installed successfully! You can now launch it with 1 click.".into())
    } else {
        Err(format!(
            "winget returned status {}. You can download portable rufus.exe from https://rufus.ie.",
            out.status
        ))
    }
}

/// Copies OS-Bridge (`uefi-bridge.efi`, `attach-linux.sh`, Wi-Fi/BT configs & plain-English guide)
/// onto an attached removable USB pendrive so OS-Bridge travels with the installer.
pub fn bundle_os_bridge_on_usb(usb_id: &str) -> Result<String, String> {
    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(usb_id) || d.partitions_summary.contains(usb_id))
        .ok_or_else(|| {
            "Safety block: Target must be an attached removable USB pendrive.".to_string()
        })?;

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

/// Safely wipes & formats ONLY a verified physical USB pendrive (`BusType == "USB"`) into a clean
/// GPT + FAT32 UEFI-ready Linux drive (`<= 31 GB` partition so Windows FAT32 format always works),
/// then bundles OS-Bridge (`uefi-bridge.efi`, `attach-linux.sh`, guide) onto it.
pub fn format_usb_for_linux(usb_id: &str, confirm_phrase: &str) -> Result<String, String> {
    if !confirm_phrase.trim().eq_ignore_ascii_case("FORMAT USB") {
        return Err(
            "Type 'FORMAT USB' to confirm formatting this removable USB pendrive (all existing files on this pendrive will be erased).".into(),
        );
    }

    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(usb_id) || d.partitions_summary.contains(usb_id))
        .ok_or_else(|| {
            "Safety block: Target drive is not an attached removable USB pendrive. Internal SSDs are locked safe.".to_string()
        })?;

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Validated USB-only guard for '{}' ({}). Would format to clean GPT + FAT32 ('OSBRIDGE_USB') and copy OS-Bridge installer kit onto it.",
            drive.label, drive.id
        ));
    }

    #[cfg(target_os = "windows")]
    {
        let dl_clean = drive.id.trim_end_matches('\\').trim_end_matches(':');
        // Double-safety check inside PowerShell: locate physical disk ONLY if BusType -eq 'USB'
        let ps = format!(
            r#"
$part = Get-Partition -DriveLetter '{dl_clean}' -ErrorAction Stop | Select-Object -First 1
$disk = Get-Disk -Number $part.DiskNumber -ErrorAction Stop
if ($disk.BusType -ne 'USB') {{ throw "Safety Refusal: Disk $($disk.Number) ($($disk.FriendlyName)) is NOT a USB bus device!" }}
Clear-Disk -Number $disk.Number -RemoveData -RemoveOEM -Confirm:$false
Initialize-Disk -Number $disk.Number -PartitionStyle GPT
$maxFatBytes = [int64]31 * 1GB
if ($disk.Size -gt $maxFatBytes) {{
  $newPart = New-Partition -DiskNumber $disk.Number -Size $maxFatBytes -AssignDriveLetter
}} else {{
  $newPart = New-Partition -DiskNumber $disk.Number -UseMaximumSize -AssignDriveLetter
}}
Format-Volume -Partition $newPart -FileSystem FAT32 -NewFileSystemLabel 'OSBRIDGE_USB' -Confirm:$false | Out-Null
"$($newPart.DriveLetter):"
"#
        );
        let out = crate::cmd_exec::run_hidden_powershell(&ps, 30000)?;
        if !out.success {
            return Err(format!(
                "Could not format USB '{}': {}. Check Admin permissions or close Explorer windows using that USB.",
                drive.label,
                out.stderr.trim()
            ));
        }

        let new_letter = out.stdout.lines().last().map(str::trim).unwrap_or(&drive.id).to_string();
        let bundle_msg = bundle_os_bridge_on_usb(&new_letter)
            .unwrap_or_else(|e| format!("Formatted OK (bundle note: {e})"));

        return Ok(format!(
            "Formatted '{}' cleanly to GPT + FAT32 on {new_letter}! {bundle_msg} Now launch Rufus with your Ryoku/Ubuntu ISO to make it bootable.",
            drive.label
        ));
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Interactive USB wipe/format is currently implemented for Windows hosts; use Rufus / GParted / Disks on Linux.".into())
    }
}

fn locate_uefi_bridge_binary() -> Option<PathBuf> {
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
    }
}
