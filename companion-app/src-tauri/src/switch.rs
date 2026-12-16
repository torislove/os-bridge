use crate::bootnext::arm_firmware_boot_next;
use crate::efi::{is_dry_run, load_config, save_config};
use os_bridge_shared::BridgeConfig;
use serde::Serialize;
use std::sync::Mutex;

static SIMULATED_ACTIVE_OS: Mutex<Option<String>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
pub struct SwitchResult {
    pub success: bool,
    pub dry_run: bool,
    pub mode: String,
    pub target_os: String,
    pub current_os: String,
    pub rtc_wake_armed: bool,
    pub actions_taken: Vec<String>,
    pub message: String,
}

/// Detects the active OS ID (`"windows"`, or Linux distro ID from `/etc/os-release` matched to `bridge.json`).
pub fn current_os_id(config: Option<&BridgeConfig>) -> String {
    if is_dry_run() {
        if let Ok(guard) = SIMULATED_ACTIVE_OS.lock() {
            if let Some(sim) = guard.as_ref() {
                return sim.clone();
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(cfg) = config {
            if let Some(entry) = cfg
                .entries
                .iter()
                .find(|e| e.os_family.eq_ignore_ascii_case("windows") || e.id.contains("win"))
            {
                return entry.id.clone();
            }
        }
        "windows".to_string()
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(distro_id) = detect_linux_distro_id() {
            if let Some(cfg) = config {
                if let Some(exact) = cfg
                    .entries
                    .iter()
                    .find(|e| e.id.eq_ignore_ascii_case(&distro_id))
                {
                    return exact.id.clone();
                }
                if let Some(any_linux) = cfg
                    .entries
                    .iter()
                    .find(|e| e.os_family.eq_ignore_ascii_case("linux"))
                {
                    return any_linux.id.clone();
                }
            }
            return distro_id;
        }
        "linux".to_string()
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = config;
        "linux".to_string()
    }
}

/// Picks the best default switch target that isn't the currently running OS.
pub fn default_target_os_id(config: &BridgeConfig, current_os: &str) -> String {
    if let Some(other) = config
        .entries
        .iter()
        .find(|e| !e.id.eq_ignore_ascii_case(current_os))
    {
        return other.id.clone();
    }
    if current_os.eq_ignore_ascii_case("windows") {
        "linux".to_string()
    } else {
        "windows".to_string()
    }
}

/// In Preview/Dry-Run mode, simulates booting through UEFI into `os_id`.
pub fn simulate_boot_into(os_id: &str) -> Result<String, String> {
    if !is_dry_run() {
        return Err("Simulated OS switching is only available in Preview mode.".into());
    }
    let normalized = os_id.trim().to_ascii_lowercase();
    let (mut cfg, _) = load_config()?;
    if !cfg
        .entries
        .iter()
        .any(|e| e.id.eq_ignore_ascii_case(&normalized))
    {
        return Err(format!("OS '{normalized}' was not found."));
    }
    if cfg
        .next_boot
        .as_deref()
        .map(|n| n.eq_ignore_ascii_case(&normalized))
        .unwrap_or(false)
    {
        cfg.take_next_boot();
        save_config(&cfg)?;
    }

    if let Ok(mut guard) = SIMULATED_ACTIVE_OS.lock() {
        *guard = Some(normalized.clone());
    }
    Ok(normalized)
}

#[allow(dead_code)]
fn detect_linux_distro_id() -> Option<String> {
    let raw = std::fs::read_to_string("/etc/os-release").ok()?;
    for line in raw.lines() {
        if let Some(val) = line.strip_prefix("ID=") {
            let clean = val
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_ascii_lowercase();
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

/// Performs an OS switch in either `"hibernate"` (Keep Apps Open) or `"reboot"` (Fresh Restart) mode.
pub fn switch_to_os(
    target_os: Option<String>,
    switch_mode: Option<String>,
) -> Result<SwitchResult, String> {
    let (mut cfg, _) = load_config()?;
    let current = current_os_id(Some(&cfg));
    let target = target_os
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_target_os_id(&cfg, &current));

    let mode = switch_mode
        .map(|m| m.trim().to_ascii_lowercase())
        .filter(|m| m == "hibernate" || m == "reboot")
        .unwrap_or_else(|| cfg.default_switch_mode.clone());

    if target.eq_ignore_ascii_case(&current) {
        return Err(format!("'{target}' is already your active OS."));
    }

    let target_entry = cfg
        .entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&target))
        .cloned();

    let target_name = target_entry
        .as_ref()
        .map(|e| e.name.clone())
        .unwrap_or_else(|| target.clone());

    let current_name = cfg
        .entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&current))
        .map(|e| e.name.clone())
        .unwrap_or_else(|| current.clone());

    cfg.next_boot = Some(target.clone());
    if mode == "hibernate" {
        cfg.mark_hibernated(&current);
    } else {
        cfg.clear_hibernated(&current);
    }
    let saved_path = save_config(&cfg)?;

    let mut actions = vec![format!(
        "Scheduled next boot to {target_name} ({})",
        saved_path.display()
    )];

    if cfg.boot_next_enabled {
        if let Ok(Some(msg)) = arm_firmware_boot_next(target_entry.as_ref(), &target) {
            actions.push(msg);
        }
    }

    if mode == "hibernate" {
        actions.push(format!("Saved open-session marker for {current_name}"));
    } else {
        actions.push(format!("Cleared hibernated marker for clean restart of {current_name}"));
    }

    if is_dry_run() {
        let current_is_windows = cfg
            .entries
            .iter()
            .find(|e| e.id.eq_ignore_ascii_case(&current))
            .map(|e| e.os_family.eq_ignore_ascii_case("windows"))
            .unwrap_or_else(|| current.contains("win"));

        if mode == "reboot" {
            actions.push(format!(
                "[Preview] Would cleanly restart {current_name} and boot directly into {target_name}"
            ));
            return Ok(SwitchResult {
                success: true,
                dry_run: true,
                mode,
                target_os: target,
                current_os: current,
                rtc_wake_armed: false,
                actions_taken: actions,
                message: format!(
                    "Preview: Ready for clean restart from {current_name} into {target_name}."
                ),
            });
        }

        if current_is_windows {
            actions.push("[Preview] Verified Windows Hibernate on & Fast Startup disabled".into());
            actions.push("[Preview] Armed 3-second hardware wake timer for seamless boot".into());
            actions.push(format!(
                "[Preview] Would freeze {current_name} RAM to disk and wake into {target_name}"
            ));
        } else {
            actions.push(format!(
                "[Preview] Configured systemd HibernateMode=reboot on {current_name}"
            ));
            actions.push(format!(
                "[Preview] Would save {current_name} RAM to swap and reboot into {target_name}"
            ));
        }

        return Ok(SwitchResult {
            success: true,
            dry_run: true,
            mode,
            target_os: target,
            current_os: current,
            rtc_wake_armed: current_is_windows,
            actions_taken: actions,
            message: format!(
                "Preview: Ready to keep {current_name} apps open and switch to {target_name}."
            ),
        });
    }

    if mode == "reboot" {
        return execute_clean_reboot(&current, &target, actions);
    }

    execute_platform_hibernate(&current, &target, actions)
}

/// Reboots straight into the PC's UEFI / BIOS setup screen.
pub fn reboot_to_bios() -> Result<String, String> {
    if is_dry_run() {
        return Ok(
            "Preview: Would reboot straight into your motherboard UEFI/BIOS Setup screen.".into(),
        );
    }

    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("shutdown")
            .args(["/r", "/fw", "/t", "0"])
            .output()
            .map_err(|e| format!("Failed to trigger firmware reboot: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Firmware reboot failed (Administrator required): {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        return Ok("Rebooting into UEFI/BIOS Setup...".into());
    }

    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("systemctl")
            .args(["reboot", "--firmware-setup"])
            .output()
            .map_err(|e| format!("Failed to trigger firmware reboot: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Firmware reboot failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        return Ok("Rebooting into UEFI/BIOS Setup...".into());
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err("Unsupported host OS.".into())
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn execute_clean_reboot(
    current: &str,
    target: &str,
    mut actions: Vec<String>,
) -> Result<SwitchResult, String> {
    #[cfg(target_os = "windows")]
    let out = std::process::Command::new("shutdown")
        .args(["/r", "/t", "0"])
        .output()
        .map_err(|e| format!("Failed to restart Windows: {e}"))?;

    #[cfg(target_os = "linux")]
    let out = std::process::Command::new("systemctl")
        .arg("reboot")
        .output()
        .map_err(|e| format!("Failed to restart Linux: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "Restart command failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    actions.push("Initiated clean OS restart".into());
    Ok(SwitchResult {
        success: true,
        dry_run: false,
        mode: "reboot".into(),
        target_os: target.to_string(),
        current_os: current.to_string(),
        rtc_wake_armed: false,
        actions_taken: actions,
        message: format!("Restarting cleanly into '{target}'."),
    })
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn execute_clean_reboot(
    current: &str,
    target: &str,
    actions: Vec<String>,
) -> Result<SwitchResult, String> {
    Ok(SwitchResult {
        success: false,
        dry_run: true,
        mode: "reboot".into(),
        target_os: target.to_string(),
        current_os: current.to_string(),
        rtc_wake_armed: false,
        actions_taken: actions,
        message: "Unsupported host OS.".into(),
    })
}

#[cfg(target_os = "linux")]
fn execute_platform_hibernate(
    current: &str,
    target: &str,
    mut actions: Vec<String>,
) -> Result<SwitchResult, String> {
    use std::fs;
    use std::process::Command;

    const SLEEP_DROPIN: &str = "/etc/systemd/sleep.conf.d/os-bridge.conf";
    let desired = "[Sleep]\nHibernateMode=reboot\n";
    if let Some(parent) = std::path::Path::new(SLEEP_DROPIN).parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::write(SLEEP_DROPIN, desired) {
        Ok(_) => actions.push(format!("Configured HibernateMode=reboot in {SLEEP_DROPIN}")),
        Err(e) => actions.push(format!(
            "Warning: could not write {SLEEP_DROPIN} ({e}); relying on existing systemd sleep config"
        )),
    }

    let status = Command::new("systemctl")
        .arg("hibernate")
        .status()
        .map_err(|e| format!("Failed to launch `systemctl hibernate`: {e}"))?;

    if !status.success() {
        return Err(format!("`systemctl hibernate` exited with status {status}"));
    }

    actions.push("Executed `systemctl hibernate` with HibernateMode=reboot".into());
    Ok(SwitchResult {
        success: true,
        dry_run: false,
        mode: "hibernate".into(),
        target_os: target.to_string(),
        current_os: current.to_string(),
        rtc_wake_armed: false,
        actions_taken: actions,
        message: format!("Hibernating '{current}' and rebooting into '{target}'."),
    })
}

#[cfg(target_os = "windows")]
fn execute_platform_hibernate(
    current: &str,
    target: &str,
    mut actions: Vec<String>,
) -> Result<SwitchResult, String> {
    use std::process::Command;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Power::SetSuspendState;
    use windows_sys::Win32::System::Threading::{CreateWaitableTimerExW, SetWaitableTimer};

    let h_out = Command::new("powercfg")
        .args(["/h", "on"])
        .output()
        .map_err(|e| format!("Failed to run `powercfg /h on`: {e}"))?;
    if !h_out.status.success() {
        return Err(format!(
            "`powercfg /h on` failed: {}",
            String::from_utf8_lossy(&h_out.stderr)
        ));
    }
    actions.push("Verified Windows Hibernate enabled".into());

    let reg_out = Command::new("reg")
        .args([
            "add",
            r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power",
            "/v",
            "HiberbootEnabled",
            "/t",
            "REG_DWORD",
            "/d",
            "0",
            "/f",
        ])
        .output()
        .map_err(|e| format!("Failed to disable Fast Startup: {e}"))?;
    if !reg_out.status.success() {
        return Err(format!(
            "Failed to set HiberbootEnabled=0: {}",
            String::from_utf8_lossy(&reg_out.stderr)
        ));
    }
    actions.push("Disabled Windows Fast Startup".into());

    let rtc_wake_armed = unsafe {
        const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
        let timer = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 0, TIMER_ALL_ACCESS);
        if timer.is_null() {
            false
        } else {
            let due_time: i64 = -30_000_000;
            let ok = SetWaitableTimer(timer, &due_time, 0, None, std::ptr::null(), 1) != 0;
            if !ok {
                CloseHandle(timer);
            }
            ok
        }
    };

    if rtc_wake_armed {
        actions.push("Armed 3-second ACPI RTC wake timer".into());
    } else {
        actions.push("RTC wake timer unavailable; press power button after hibernation".into());
    }

    let suspended = unsafe { SetSuspendState(1, 0, 0) != 0 };
    if !suspended {
        return Err("Windows `SetSuspendState` failed to initiate hibernation.".into());
    }
    actions.push("Initiated Windows hibernation".into());

    Ok(SwitchResult {
        success: true,
        dry_run: false,
        mode: "hibernate".into(),
        target_os: target.to_string(),
        current_os: current.to_string(),
        rtc_wake_armed,
        actions_taken: actions,
        message: if rtc_wake_armed {
            format!("Windows hibernated; waking into '{target}' in 3 seconds.")
        } else {
            format!("Windows hibernated; press power button to boot '{target}'.")
        },
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn execute_platform_hibernate(
    current: &str,
    target: &str,
    actions: Vec<String>,
) -> Result<SwitchResult, String> {
    Ok(SwitchResult {
        success: false,
        dry_run: true,
        mode: "hibernate".into(),
        target_os: target.to_string(),
        current_os: current.to_string(),
        rtc_wake_armed: false,
        actions_taken: actions,
        message: "Unsupported host OS for live hibernation.".into(),
    })
}
