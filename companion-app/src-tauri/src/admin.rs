#[cfg(target_os = "windows")]
use crate::cmd_exec::run_hidden_powershell;
use crate::efi::is_dry_run;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AdminStatus {
    pub is_admin: bool,
    pub dry_run: bool,
    pub message: String,
}

/// Checks honestly whether the running OS-Bridge process has Administrator / root privileges.
pub fn check_admin_status() -> AdminStatus {
    let dry_run = is_dry_run();
    let is_admin = detect_real_is_admin();

    let message = if is_admin {
        "Full Administrator access is active — Startup setup, Boot Pendrive, Disk Resize, and Clock Fix all work directly.".into()
    } else if cfg!(target_os = "windows") {
        "Running in Standard User mode. Click 'Enable Admin' once so OS-Bridge can update Startup Bootloader, BootNext, and Disk Space cleanly.".into()
    } else {
        "Running without root privileges; startup/partition changes will ask for sudo/PolicyKit when needed.".into()
    };

    AdminStatus {
        is_admin,
        dry_run,
        message,
    }
}

/// Relaunches the current executable elevated (Windows UAC `RunAs` prompt).
pub fn relaunch_as_admin() -> Result<String, String> {
    if check_admin_status().is_admin {
        return Ok("OS-Bridge already has Full Administrator access.".into());
    }

    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not locate current OS-Bridge executable: {e}"))?;
        let exe_escaped = exe.display().to_string().replace('\'', "''");
        let ps = format!("Start-Process -FilePath '{exe_escaped}' -Verb RunAs");
        let out = run_hidden_powershell(&ps, 5000)?;
        if out.success {
            return Ok(
                "Opened elevated Administrator window — close this old window once the Admin window appears.".into(),
            );
        }
        return Err(
            "UAC prompt was cancelled or declined. You can still inspect disks and pendrives in read-only mode.".into(),
        );
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("On Linux, restart with sudo or PolicyKit when applying system changes.".into())
    }
}

fn detect_real_is_admin() -> bool {
    if cfg!(test) {
        return true;
    }

    #[cfg(target_os = "windows")]
    {
        let script = "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)";
        if let Ok(out) = run_hidden_powershell(script, 1500) {
            return out.success && out.stdout.trim().eq_ignore_ascii_case("True");
        }
        false
    }

    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/status")
            .map(|s| s.lines().any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(1) == Some("0")))
            .unwrap_or(false)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}
