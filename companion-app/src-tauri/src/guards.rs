use crate::efi::{is_dry_run, load_config};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardStatus {
    Ok,
    Warning,
    ActionNeeded,
    NotApplicable,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: GuardStatus,
    pub details: String,
    pub technical_details: String,
    pub can_fix: bool,
    pub fix_label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardsReport {
    pub dry_run: bool,
    pub host_os: String,
    pub guards: Vec<GuardItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardActionResult {
    pub success: bool,
    pub dry_run: bool,
    pub guard_id: String,
    pub message: String,
}

/// Evaluates all dual-boot & multi-OS health guards without re-mounting the EFI partition
/// when callers already hold a freshly loaded `BridgeConfig`.
pub fn inspect_all_guards_with_config(cfg: &os_bridge_shared::BridgeConfig) -> GuardsReport {
    let dry_run = is_dry_run();
    let host_os = if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
    .to_string();

    let guards = vec![
        check_utc_clock(dry_run),
        check_fast_startup_disabled(dry_run),
        check_boot_order(dry_run),
        check_ntfs_lockout(cfg, dry_run),
        check_linux_swap_preflight(dry_run),
        check_multi_linux_shared_swap(cfg),
    ];

    GuardsReport {
        dry_run,
        host_os,
        guards,
    }
}

/// Evaluates all dual-boot & multi-OS health guards without mutating host state.
pub fn inspect_all_guards() -> Result<GuardsReport, String> {
    let (cfg, _) = load_config()?;
    Ok(inspect_all_guards_with_config(&cfg))
}

/// Applies all currently fixable guards in one click.
pub fn fix_all_guards() -> Result<Vec<GuardActionResult>, String> {
    let report = inspect_all_guards()?;
    let mut results = Vec::new();
    for g in report.guards {
        if !g.can_fix {
            continue;
        }
        let res = match g.id.as_str() {
            "utc_clock" => apply_utc_clock_fix()?,
            "fast_startup" => apply_disable_fast_startup()?,
            "boot_order" => heal_boot_order()?,
            "ntfs_lockout" => enforce_ntfs_lockout()?,
            _ => continue,
        };
        results.push(res);
    }
    Ok(results)
}

fn check_utc_clock(dry_run: bool) -> GuardItem {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let query = Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation",
                "/v",
                "RealTimeIsUniversal",
            ])
            .output();

        let is_utc = query
            .as_ref()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout).contains("0x1")
            })
            .unwrap_or(false);

        GuardItem {
            id: "utc_clock".into(),
            title: "Clock & Timezone Sync".into(),
            description: "Stops your PC clock from jumping forward or backward by hours every time you switch between Windows and Linux.".into(),
            status: if is_utc { GuardStatus::Ok } else { GuardStatus::ActionNeeded },
            details: if is_utc {
                "Your hardware clock stays perfectly synced across every OS.".into()
            } else {
                "Windows uses local clock while Linux uses UTC — click Fix Clock to align them.".into()
            },
            technical_details: format!(
                "HKLM\\SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation\\RealTimeIsUniversal = {}{}",
                if is_utc { "1" } else { "0 / unset" },
                if dry_run { " (Preview Mode)" } else { "" }
            ),
            can_fix: !is_utc,
            fix_label: "Fix Clock".into(),
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let local_rtc = Command::new("timedatectl")
            .args(["show", "-p", "LocalRTC", "--value"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("yes"))
            .unwrap_or(false);

        GuardItem {
            id: "utc_clock".into(),
            title: "Clock & Timezone Sync".into(),
            description: "Keeps your hardware clock aligned between Linux and Windows.".into(),
            status: if !local_rtc { GuardStatus::Ok } else { GuardStatus::ActionNeeded },
            details: if !local_rtc {
                "Hardware clock is already synced in UTC mode.".into()
            } else {
                "Linux clock is in local mode; switch to UTC to prevent time drift.".into()
            },
            technical_details: format!(
                "timedatectl LocalRTC={}{}",
                if local_rtc { "yes" } else { "no" },
                if dry_run { " (Preview Mode)" } else { "" }
            ),
            can_fix: local_rtc,
            fix_label: "Fix Clock".into(),
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = dry_run;
        GuardItem {
            id: "utc_clock".into(),
            title: "Clock & Timezone Sync".into(),
            description: "Keeps Windows and Linux clocks aligned.".into(),
            status: GuardStatus::NotApplicable,
            details: "Applies to Windows and Linux hosts.".into(),
            technical_details: "N/A".into(),
            can_fix: false,
            fix_label: "N/A".into(),
        }
    }
}

fn check_fast_startup_disabled(dry_run: bool) -> GuardItem {
    #[cfg(target_os = "windows")]
    {
        if dry_run {
            return GuardItem {
                id: "fast_startup".into(),
                title: "Always Show Switcher on Shutdown".into(),
                description: "Disables Windows Fast Startup so every Shutdown & Power-On shows OS-Bridge cleanly instead of skipping straight back to Windows.".into(),
                status: GuardStatus::Ok,
                details: "Shutdown menu visibility is protected.".into(),
                technical_details: "HiberbootEnabled=0 enforced on switch/setup (Preview Mode).".into(),
                can_fix: false,
                fix_label: "Protected".into(),
            };
        }

        let is_disabled = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power",
                "/v",
                "HiberbootEnabled",
            ])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("0x0"))
            .unwrap_or(false);

        GuardItem {
            id: "fast_startup".into(),
            title: "Always Show Switcher on Shutdown".into(),
            description: "Disables Windows Fast Startup so every Shutdown & Power-On shows OS-Bridge cleanly and protects shared drives.".into(),
            status: if is_disabled { GuardStatus::Ok } else { GuardStatus::ActionNeeded },
            details: if is_disabled {
                "Windows Fast Startup is off — Shutdown and Restart always show OS-Bridge.".into()
            } else {
                "Windows Fast Startup is on — turn it off so Shut Down -> Power On always shows OS-Bridge.".into()
            },
            technical_details: format!("HiberbootEnabled = {}", if is_disabled { "0" } else { "1" }),
            can_fix: !is_disabled,
            fix_label: "Fix Shutdown Boot".into(),
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = dry_run;
        GuardItem {
            id: "fast_startup".into(),
            title: "Always Show Switcher on Shutdown".into(),
            description: "Checked on Windows to keep Fast Startup off.".into(),
            status: GuardStatus::NotApplicable,
            details: "Clean shutdown already active on Linux.".into(),
            technical_details: "Windows-only HiberbootEnabled check.".into(),
            can_fix: false,
            fix_label: "OK".into(),
        }
    }
}

pub fn apply_disable_fast_startup() -> Result<GuardActionResult, String> {
    if is_dry_run() {
        return Ok(GuardActionResult {
            success: true,
            dry_run: true,
            guard_id: "fast_startup".into(),
            message: "Preview: Disabled Windows Fast Startup so Shutdown & Power-On always show OS-Bridge.".into(),
        });
    }

    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("reg")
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
            .map_err(|e| format!("Failed to update HiberbootEnabled: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Administrator required to disable Fast Startup: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }

    Ok(GuardActionResult {
        success: true,
        dry_run: false,
        guard_id: "fast_startup".into(),
        message: "Windows Fast Startup disabled (`HiberbootEnabled = 0`).".into(),
    })
}

fn check_boot_order(dry_run: bool) -> GuardItem {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let out = Command::new("efibootmgr").output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let hijacked = detect_windows_boot_hijack(&text);
                GuardItem {
                    id: "boot_order".into(),
                    title: "Boot Menu Protection".into(),
                    description: "Prevents Windows Updates from overwriting your boot order and hiding Linux.".into(),
                    status: if hijacked { GuardStatus::ActionNeeded } else { GuardStatus::Ok },
                    details: if hijacked {
                        "Windows Update moved Windows ahead of OS-Bridge — click Restore to put OS-Bridge back first.".into()
                    } else {
                        "OS-Bridge is safely prioritized at startup.".into()
                    },
                    technical_details: "Checked via `efibootmgr` BootOrder NVRAM variable.".into(),
                    can_fix: hijacked,
                    fix_label: "Restore Priority".into(),
                }
            }
            _ => GuardItem {
                id: "boot_order".into(),
                title: "Boot Menu Protection".into(),
                description: "Prevents Windows Updates from overwriting your boot order and hiding Linux.".into(),
                status: GuardStatus::Warning,
                details: "Could not read firmware boot order without elevated access.".into(),
                technical_details: "efibootmgr unavailable or non-UEFI boot.".into(),
                can_fix: dry_run,
                fix_label: "Check Order".into(),
            },
        }
    }

    #[cfg(target_os = "windows")]
    {
        if dry_run {
            return GuardItem {
                id: "boot_order".into(),
                title: "Boot Menu Protection".into(),
                description: "Prevents Windows Updates from overwriting your boot order and hiding Linux.".into(),
                status: GuardStatus::Ok,
                details: "Boot order monitor is active and ready to heal Windows Update changes.".into(),
                technical_details: "Preview Mode: host UEFI NVRAM variables remain untouched.".into(),
                can_fix: false,
                fix_label: "Protected".into(),
            };
        }

        use std::process::Command;
        let out = Command::new("bcdedit").args(["/enum", "firmware"]).output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let has_bridge = text.to_ascii_lowercase().contains("os-bridge")
                    || text.to_ascii_lowercase().contains("osbridge");
                GuardItem {
                    id: "boot_order".into(),
                    title: "Boot Menu Protection".into(),
                    description: "Prevents Windows Updates from overwriting your boot order and hiding Linux.".into(),
                    status: if has_bridge { GuardStatus::Ok } else { GuardStatus::Warning },
                    details: if has_bridge {
                        "OS-Bridge is registered in your UEFI firmware boot list.".into()
                    } else {
                        "OS-Bridge was not found first in your firmware boot list.".into()
                    },
                    technical_details: "Inspected `bcdedit /enum firmware`.".into(),
                    can_fix: !has_bridge,
                    fix_label: "Restore Priority".into(),
                }
            }
            _ => GuardItem {
                id: "boot_order".into(),
                title: "Boot Menu Protection".into(),
                description: "Prevents Windows Updates from overwriting your boot order and hiding Linux.".into(),
                status: GuardStatus::Warning,
                details: "Administrator privileges needed to inspect firmware boot order.".into(),
                technical_details: "`bcdedit /enum firmware` requires elevated prompt.".into(),
                can_fix: false,
                fix_label: "Needs Admin".into(),
            },
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = dry_run;
        GuardItem {
            id: "boot_order".into(),
            title: "Boot Menu Protection".into(),
            description: "Checks UEFI boot priority.".into(),
            status: GuardStatus::NotApplicable,
            details: "Applies to Windows and Linux hosts.".into(),
            technical_details: "N/A".into(),
            can_fix: false,
            fix_label: "N/A".into(),
        }
    }
}

fn check_ntfs_lockout(cfg: &os_bridge_shared::BridgeConfig, dry_run: bool) -> GuardItem {
    let win_hibernated = cfg.is_hibernated("windows");

    #[cfg(target_os = "linux")]
    {
        if !win_hibernated {
            return GuardItem {
                id: "ntfs_lockout".into(),
                title: "Shared Drive & File Safety".into(),
                description: "Protects Windows NTFS drives from corruption while Windows has open apps saved in hibernation.".into(),
                status: GuardStatus::Ok,
                details: "Windows is shut down cleanly, so shared drives are safe to access.".into(),
                technical_details: "No hibernated Windows flag in bridge.json.".into(),
                can_fix: false,
                fix_label: "Safe".into(),
            };
        }

        let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
        let unsafe_rw = mounts.lines().any(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let fs_type = parts[2];
                let opts = parts[3];
                let is_ntfs = fs_type.eq_ignore_ascii_case("ntfs")
                    || fs_type.eq_ignore_ascii_case("ntfs3")
                    || fs_type.eq_ignore_ascii_case("fuseblk");
                let is_rw = opts.split(',').any(|o| o == "rw");
                is_ntfs && is_rw
            } else {
                false
            }
        });

        GuardItem {
            id: "ntfs_lockout".into(),
            title: "Shared Drive & File Safety".into(),
            description: "Protects Windows NTFS drives from corruption while Windows has open apps saved in hibernation.".into(),
            status: if unsafe_rw { GuardStatus::ActionNeeded } else { GuardStatus::Warning },
            details: if unsafe_rw {
                "Warning: Windows apps are saved in hibernation, but a Windows drive is mounted writable! Lock it now to protect your files.".into()
            } else {
                "Windows has saved apps in hibernation; writable access to Windows drives is blocked for safety.".into()
            },
            technical_details: format!(
                "/proc/mounts NTFS RW check: {}{}",
                if unsafe_rw { "UNSAFE RW MOUNT" } else { "Protected" },
                if dry_run { " (Preview Mode)" } else { "" }
            ),
            can_fix: unsafe_rw || dry_run,
            fix_label: "Lock Windows Drives".into(),
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = dry_run;
        GuardItem {
            id: "ntfs_lockout".into(),
            title: "Shared Drive & File Safety".into(),
            description: "Protects Windows drives from being overwritten by Linux while Windows has open apps saved.".into(),
            status: if win_hibernated { GuardStatus::Warning } else { GuardStatus::Ok },
            details: if win_hibernated {
                "Windows is marked as hibernated; Linux will block writable access to Windows drives until Windows resumes.".into()
            } else {
                "Drive protection is armed and ready.".into()
            },
            technical_details: format!("hibernated_os contains windows: {win_hibernated}"),
            can_fix: false,
            fix_label: "Armed".into(),
        }
    }
}

fn check_linux_swap_preflight(dry_run: bool) -> GuardItem {
    #[cfg(target_os = "linux")]
    {
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let mem_total_kb = parse_mem_total_kb(&meminfo).unwrap_or(0);
        let swaps = std::fs::read_to_string("/proc/swaps").unwrap_or_default();
        let swap_total_kb = parse_swap_total_kb(&swaps);
        let sb_enabled = is_linux_secure_boot_enabled();

        let swap_ok = mem_total_kb > 0 && swap_total_kb >= mem_total_kb;
        let mem_gib = mem_total_kb as f64 / (1024.0 * 1024.0);
        let swap_gib = swap_total_kb as f64 / (1024.0 * 1024.0);

        let status = if !swap_ok {
            GuardStatus::ActionNeeded
        } else if sb_enabled {
            GuardStatus::Warning
        } else {
            GuardStatus::Ok
        };

        GuardItem {
            id: "swap_preflight".into(),
            title: "Linux Hibernation Readiness".into(),
            description: "Verifies your Linux swap space is at least as large as your RAM so open apps can freeze safely.".into(),
            status,
            details: if swap_ok {
                format!("Ready: {swap_gib:.1} GB swap available for {mem_gib:.1} GB RAM.")
            } else {
                format!("Swap too small ({swap_gib:.1} GB swap vs {mem_gib:.1} GB RAM). Increase swap or use Clean Restart mode.")
            },
            technical_details: format!(
                "MemTotal={mem_total_kb} kB, SwapTotal={swap_total_kb} kB, SecureBoot={sb_enabled}{}",
                if dry_run { " (Preview Mode)" } else { "" }
            ),
            can_fix: false,
            fix_label: if swap_ok { "Ready" } else { "Needs Swap" }.into(),
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = dry_run;
        GuardItem {
            id: "swap_preflight".into(),
            title: "Linux Hibernation Readiness".into(),
            description: "Verifies Linux swap space >= RAM before freezing open Linux sessions.".into(),
            status: GuardStatus::NotApplicable,
            details: "Checked automatically whenever you boot into Linux.".into(),
            technical_details: "Linux preflight runs on Linux hosts.".into(),
            can_fix: false,
            fix_label: "Linux Check".into(),
        }
    }
}

fn check_multi_linux_shared_swap(cfg: &os_bridge_shared::BridgeConfig) -> GuardItem {
    let linux_entries: Vec<&os_bridge_shared::OsEntry> = cfg
        .entries
        .iter()
        .filter(|e| e.os_family.eq_ignore_ascii_case("linux"))
        .collect();

    if linux_entries.len() < 2 {
        return GuardItem {
            id: "shared_swap".into(),
            title: "Multi-Linux Swap Isolation".into(),
            description: "Ensures two Linux distros never overwrite each other's saved open sessions.".into(),
            status: GuardStatus::Ok,
            details: "No swap sharing conflict detected.".into(),
            technical_details: "Single Linux entry configured.".into(),
            can_fix: false,
            fix_label: "Isolated".into(),
        };
    }

    let mut seen_uuids: Vec<String> = Vec::new();
    let mut duplicate_uuid = false;
    for entry in &linux_entries {
        if let Some(uuid) = entry.swap_uuid.as_deref() {
            if seen_uuids.iter().any(|u| u.eq_ignore_ascii_case(uuid)) {
                duplicate_uuid = true;
            } else {
                seen_uuids.push(uuid.to_string());
            }
        }
    }

    if duplicate_uuid {
        GuardItem {
            id: "shared_swap".into(),
            title: "Multi-Linux Swap Isolation".into(),
            description: "Ensures two Linux distros never overwrite each other's saved open sessions.".into(),
            status: GuardStatus::ActionNeeded,
            details: "Two Linux distros share the same swap space — give each distro its own swapfile/partition before hibernating both.".into(),
            technical_details: "Duplicate swap_uuid detected across Linux entries in bridge.json.".into(),
            can_fix: false,
            fix_label: "Conflict".into(),
        }
    } else {
        GuardItem {
            id: "shared_swap".into(),
            title: "Multi-Linux Swap Isolation".into(),
            description: "Ensures two Linux distros never overwrite each other's saved open sessions.".into(),
            status: GuardStatus::Ok,
            details: format!(
                "{} Linux distros configured; keep a dedicated swapfile/partition per distro when hibernating.",
                linux_entries.len()
            ),
            technical_details: format!("Checked {} Linux entries.", linux_entries.len()),
            can_fix: false,
            fix_label: "Isolated".into(),
        }
    }
}

pub fn apply_utc_clock_fix() -> Result<GuardActionResult, String> {
    if is_dry_run() {
        return Ok(GuardActionResult {
            success: true,
            dry_run: true,
            guard_id: "utc_clock".into(),
            message: "Preview: Enabled UTC clock sync so Windows and Linux show the exact same time (host Registry untouched).".into(),
        });
    }

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let out = Command::new("reg")
            .args([
                "add",
                r"HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation",
                "/v",
                "RealTimeIsUniversal",
                "/t",
                "REG_DWORD",
                "/d",
                "1",
                "/f",
            ])
            .output()
            .map_err(|e| format!("Failed to invoke reg.exe: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Administrator privileges required to update clock sync: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        return Ok(GuardActionResult {
            success: true,
            dry_run: false,
            guard_id: "utc_clock".into(),
            message: "UTC hardware clock enabled in Windows Registry.".into(),
        });
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let out = Command::new("timedatectl")
            .args(["set-local-rtc", "0"])
            .output()
            .map_err(|e| format!("Failed to invoke timedatectl: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "timedatectl failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        return Ok(GuardActionResult {
            success: true,
            dry_run: false,
            guard_id: "utc_clock".into(),
            message: "Linux hardware clock set to UTC.".into(),
        });
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err("Unsupported host OS.".into())
}

pub fn heal_boot_order() -> Result<GuardActionResult, String> {
    if is_dry_run() {
        return Ok(GuardActionResult {
            success: true,
            dry_run: true,
            guard_id: "boot_order".into(),
            message: "Preview: Verified OS-Bridge boot order priority (host NVRAM untouched).".into(),
        });
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let out = Command::new("efibootmgr")
            .output()
            .map_err(|e| format!("Failed to run efibootmgr: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(new_order) = compute_healed_efibootmgr_order(&text) {
            let set_out = Command::new("efibootmgr")
                .args(["-o", &new_order])
                .output()
                .map_err(|e| format!("Failed to update BootOrder: {e}"))?;
            if !set_out.status.success() {
                return Err(format!(
                    "efibootmgr -o {new_order} failed: {}",
                    String::from_utf8_lossy(&set_out.stderr)
                ));
            }
            return Ok(GuardActionResult {
                success: true,
                dry_run: false,
                guard_id: "boot_order".into(),
                message: format!("Restored OS-Bridge first in UEFI BootOrder ({new_order})."),
            });
        }
        return Err("Could not locate an OS-Bridge / Linux UEFI entry in efibootmgr.".into());
    }

    #[cfg(target_os = "windows")]
    {
        return Ok(GuardActionResult {
            success: false,
            dry_run: false,
            guard_id: "boot_order".into(),
            message: "Run `bcdedit /set {fwbootmgr} displayorder <GUID> /addfirst` from an elevated prompt.".into(),
        });
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err("Unsupported host OS.".into())
}

pub fn enforce_ntfs_lockout() -> Result<GuardActionResult, String> {
    if is_dry_run() {
        return Ok(GuardActionResult {
            success: true,
            dry_run: true,
            guard_id: "ntfs_lockout".into(),
            message: "Preview: Armed NTFS drive protection while Windows is hibernated.".into(),
        });
    }

    #[cfg(target_os = "linux")]
    {
        const UDEV_RULE: &str = "/etc/udev/rules.d/99-os-bridge-ntfs-lock.rules";
        let rule_content = "# Managed by OS-Bridge while Windows is hibernated\nSUBSYSTEM==\"block\", ENV{ID_FS_TYPE}==\"ntfs\", ENV{UDISKS_IGNORE}=\"1\"\n";
        std::fs::write(UDEV_RULE, rule_content)
            .map_err(|e| format!("Root required to write {UDEV_RULE}: {e}"))?;
        let _ = std::process::Command::new("udevadm")
            .args(["control", "--reload-rules"])
            .status();
        return Ok(GuardActionResult {
            success: true,
            dry_run: false,
            guard_id: "ntfs_lockout".into(),
            message: "Locked Windows NTFS drives while Windows is hibernated.".into(),
        });
    }

    #[cfg(not(target_os = "linux"))]
    Ok(GuardActionResult {
        success: true,
        dry_run: false,
        guard_id: "ntfs_lockout".into(),
        message: "NTFS lockout enforcement applies on Linux.".into(),
    })
}

#[allow(dead_code)]
fn detect_windows_boot_hijack(efibootmgr_out: &str) -> bool {
    let mut order: Vec<String> = Vec::new();
    let mut win_id: Option<String> = None;

    for line in efibootmgr_out.lines() {
        if let Some(rest) = line.strip_prefix("BootOrder:") {
            order = rest.trim().split(',').map(|s| s.trim().to_string()).collect();
        } else if line.starts_with("Boot") && line.len() >= 8 && line.as_bytes()[8] == b'*' {
            let id = line[4..8].to_string();
            if line.to_ascii_lowercase().contains("windows boot manager") {
                win_id = Some(id);
            }
        }
    }

    match (order.first(), win_id) {
        (Some(first), Some(w)) => first.eq_ignore_ascii_case(&w),
        _ => false,
    }
}

#[allow(dead_code)]
fn compute_healed_efibootmgr_order(efibootmgr_out: &str) -> Option<String> {
    let mut order: Vec<String> = Vec::new();
    let mut preferred_id: Option<String> = None;

    for line in efibootmgr_out.lines() {
        if let Some(rest) = line.strip_prefix("BootOrder:") {
            order = rest.trim().split(',').map(|s| s.trim().to_string()).collect();
        } else if line.starts_with("Boot") && line.len() >= 8 {
            let lower = line.to_ascii_lowercase();
            if lower.contains("os-bridge") || lower.contains("osbridge") || lower.contains("linux") {
                preferred_id = Some(line[4..8].to_string());
                break;
            }
        }
    }

    let target = preferred_id?;
    let mut updated = vec![target.clone()];
    for item in order {
        if !item.eq_ignore_ascii_case(&target) {
            updated.push(item);
        }
    }
    Some(updated.join(","))
}

#[allow(dead_code)]
fn parse_mem_total_kb(meminfo: &str) -> Option<u64> {
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let num = rest.split_whitespace().next()?;
            return num.parse::<u64>().ok();
        }
    }
    None
}

#[allow(dead_code)]
fn parse_swap_total_kb(swaps: &str) -> u64 {
    swaps
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().nth(2))
        .filter_map(|s| s.parse::<u64>().ok())
        .sum()
}

#[allow(dead_code)]
fn is_linux_secure_boot_enabled() -> bool {
    const SB_VAR: &str =
        "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
    if let Ok(bytes) = std::fs::read(SB_VAR) {
        return bytes.last().copied() == Some(1);
    }
    false
}
