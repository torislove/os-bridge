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

/// Copies OS-Bridge's auto-attach helper + synced Wi-Fi/BT manifests onto a verified removable USB pendrive.
pub fn bundle_os_bridge_on_usb(usb_id: &str) -> Result<String, String> {
    let report = inspect_usb_drives();
    let drive = report
        .drives
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(usb_id))
        .ok_or_else(|| {
            "Safety block: Target must be a verified removable USB pendrive.".to_string()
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

    fs::write(
        target_dir.join("README-USB-ATTACH.txt"),
        "After installing Linux from this pendrive, run `sudo bash attach-linux.sh` (or open OS-Bridge) to connect it with Wi-Fi & Bluetooth ready.\n",
    )
    .map_err(|e| format!("Failed writing README: {e}"))?;

    // Copy Wi-Fi/BT sync bundles from ESP if present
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
        "Bundled OS-Bridge auto-attach files cleanly onto '{}' ({})! Your new Linux OS will connect with 1 command after setup.",
        drive.id,
        target_dir.display()
    ))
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
