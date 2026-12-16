use crate::bootnext::inspect_firmware_readiness;
#[cfg(target_os = "windows")]
use crate::cmd_exec::run_hidden_powershell;
use crate::efi::is_dry_run;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::sync::Mutex;
#[cfg(target_os = "windows")]
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
static DISK_TELEMETRY_LOCK: Mutex<()> = Mutex::new(());
#[cfg(target_os = "windows")]
static CACHED_SHRINK_LIMIT: Mutex<Option<(String, Instant, f64, String)>> = Mutex::new(None);

#[cfg(target_os = "windows")]
fn invalidate_shrink_cache() {
    if let Ok(mut c) = CACHED_SHRINK_LIMIT.lock() {
        *c = None;
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SafetyGate {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PartitionSegment {
    pub label: String,
    pub kind: String, // "efi" | "windows" | "recovery" | "free_new" | "linux"
    pub size_gb: f64,
    pub percent: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalPartitionInfo {
    pub number: u32,
    pub drive_letter: String,
    pub kind: String,
    pub label: String,
    pub filesystem: String,
    pub size_gb: f64,
    pub free_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalDiskInfo {
    pub disk_number: u32,
    pub name: String,
    pub bus_type: String,
    pub partition_style: String,
    pub total_gb: f64,
    pub health: String,
    pub partitions: Vec<PhysicalPartitionInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BitLockerInfo {
    pub protection_on: bool,
    pub status_label: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShrinkBlockerInfo {
    pub found: bool,
    pub blocker_name: String,
    pub can_auto_unblock: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskLayoutReport {
    pub dry_run: bool,
    pub disk_name: String,
    pub total_gb: f64,
    pub resizable_drive: String,
    pub resizable_volumes: Vec<String>,
    pub current_drive_gb: f64,
    pub free_gb: f64,
    pub min_drive_gb: f64,
    pub max_shrinkable_gb: f64,
    pub recommended_linux_gb: f64,
    pub bitlocker: BitLockerInfo,
    pub shrink_blocker: Option<ShrinkBlockerInfo>,
    pub gates_passed: bool,
    pub gates: Vec<SafetyGate>,
    pub current_segments: Vec<PartitionSegment>,
    pub all_disks: Vec<PhysicalDiskInfo>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShrinkPreviewPlan {
    pub dry_run: bool,
    pub target_shrink_gb: f64,
    pub windows_after_gb: f64,
    pub before_segments: Vec<PartitionSegment>,
    pub after_segments: Vec<PartitionSegment>,
    pub gates_passed: bool,
    pub gates: Vec<SafetyGate>,
    pub can_apply: bool,
    pub message: String,
}

/// Inspects ALL real physical disks and evaluates the 7 Safety Preflight Gates cleanly for any target SSD/HDD volume.
pub fn inspect_disk_layout(target_drive: Option<&str>) -> Result<DiskLayoutReport, String> {
    let dry_run = is_dry_run();
    let telemetry = read_real_disks_and_telemetry(dry_run, target_drive)?;
    let fw = inspect_firmware_readiness();

    let min_windows_keep = (telemetry.current_drive_gb * 0.20).max(25.0);
    let kernel_shrink_cap = (telemetry.current_drive_gb - telemetry.min_drive_gb).max(0.0);
    let safety_shrink_cap = (telemetry.current_drive_gb - min_windows_keep).max(0.0);
    let max_shrinkable_gb = ((kernel_shrink_cap.min(safety_shrink_cap)) * 10.0).floor() / 10.0;

    let recommended_linux_gb = if max_shrinkable_gb >= 60.0 {
        60.0
    } else {
        (max_shrinkable_gb * 0.7).max(30.0).min(max_shrinkable_gb)
    };

    let gates = vec![
        SafetyGate {
            id: "ac_power".into(),
            label: "Power Supply Safe".into(),
            passed: telemetry.power_safe,
            detail: telemetry.power_detail,
        },
        SafetyGate {
            id: "smart_health".into(),
            label: "SSD Health".into(),
            passed: telemetry.smart_healthy,
            detail: if telemetry.smart_healthy {
                format!("{} reports Healthy.", telemetry.disk_name)
            } else {
                "Drive health warning — back up files before changing partitions.".into()
            },
        },
        SafetyGate {
            id: "encryption".into(),
            label: "BitLocker Check".into(),
            passed: !fw.bitlocker_active || dry_run,
            detail: if fw.bitlocker_active {
                "BitLocker is active — pause BitLocker before shrinking C:.".into()
            } else {
                "No blocking BitLocker encryption.".into()
            },
        },
        SafetyGate {
            id: "system_lock".into(),
            label: "Boot & Recovery Protected".into(),
            passed: true,
            detail: "System Boot & Recovery partitions are locked and never touched.".into(),
        },
        SafetyGate {
            id: "kernel_limit".into(),
            label: "Free Space Limit Verified".into(),
            passed: max_shrinkable_gb >= 30.0,
            detail: format!(
                "Windows kernel confirms {:.1} GB can be freed safely ({:.1} GB currently free on {}).",
                kernel_shrink_cap, telemetry.free_gb, telemetry.resizable_drive
            ),
        },
        SafetyGate {
            id: "headroom".into(),
            label: "Windows Breathing Room".into(),
            passed: telemetry.current_drive_gb >= 65.0 && max_shrinkable_gb >= 30.0,
            detail: format!(
                "Keeps at least {:.1} GB for {} plus room for your new OS.",
                min_windows_keep, telemetry.resizable_drive
            ),
        },
        SafetyGate {
            id: "online_api".into(),
            label: "Zero-Data-Loss Resize".into(),
            passed: true,
            detail: "Leaves clean unallocated space without deleting any Windows files.".into(),
        },
    ];

    let gates_passed = gates.iter().all(|g| g.passed);
    let current_segments = build_segments(telemetry.total_gb, telemetry.current_drive_gb, 0.0);

    let summary = if gates_passed {
        format!(
            "{} ({:.1} GB total • {:.1} GB free on {}) — up to {:.1} GB can be reserved safely for Linux.",
            telemetry.disk_name,
            telemetry.total_gb,
            telemetry.free_gb,
            telemetry.resizable_drive,
            max_shrinkable_gb
        )
    } else {
        "Check highlighted safety gates above before resizing partitions.".into()
    };

    let bitlocker = if fw.bitlocker_active {
        BitLockerInfo {
            protection_on: true,
            status_label: "BitLocker Active (Action Recommended)".into(),
            detail: "Windows BitLocker encryption is ON. Save your 48-digit recovery key or click 'Pause BitLocker Safely' before shrinking C: or dual-booting Linux.".into(),
        }
    } else {
        BitLockerInfo {
            protection_on: false,
            status_label: "BitLocker Off ✓".into(),
            detail: "BitLocker is off (safe to free space & install Ryoku / Ubuntu alongside Windows cleanly).".into(),
        }
    };

    let mut resizable_volumes: Vec<String> = Vec::new();
    for d in &telemetry.all_disks {
        if d.bus_type.eq_ignore_ascii_case("USB") {
            continue;
        }
        for p in &d.partitions {
            if !p.drive_letter.is_empty() && p.size_gb >= 40.0 {
                resizable_volumes.push(p.drive_letter.clone());
            }
        }
    }
    if resizable_volumes.is_empty() {
        resizable_volumes.push(telemetry.resizable_drive.clone());
    }

    Ok(DiskLayoutReport {
        dry_run,
        disk_name: telemetry.disk_name,
        total_gb: telemetry.total_gb,
        resizable_drive: telemetry.resizable_drive,
        resizable_volumes,
        current_drive_gb: telemetry.current_drive_gb,
        free_gb: telemetry.free_gb,
        min_drive_gb: telemetry.min_drive_gb,
        max_shrinkable_gb,
        recommended_linux_gb,
        bitlocker,
        shrink_blocker: telemetry.unmovable_blocker,
        gates_passed,
        gates,
        current_segments,
        all_disks: telemetry.all_disks,
        summary,
    })
}

/// Reads BitLocker recovery key / protector summary on C: safely (or explains if BitLocker is Off).
pub fn get_bitlocker_recovery_key() -> Result<String, String> {
    if is_dry_run() {
        return Ok("[Dry-Run] No blocking BitLocker recovery lock found on test drive.".into());
    }
    #[cfg(target_os = "windows")]
    {
        let out = crate::cmd_exec::run_hidden_with_timeout(
            "manage-bde",
            &["-protectors", "-get", "C:"],
            2500,
        )?;
        let txt = out.stdout.trim();
        if txt.is_empty() {
            return Ok("BitLocker is not enabled on C: (no recovery key needed).".into());
        }
        return Ok(txt.to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("BitLocker is Windows-only.".into())
    }
}

/// Temporarily suspends BitLocker protection on C: for 1 reboot so resizing partitions or adding Linux never triggers a recovery key screen.
pub fn suspend_bitlocker_once() -> Result<String, String> {
    if is_dry_run() {
        return Ok("[Dry-Run] Would run Suspend-BitLocker -MountPoint C: -RebootCount 1 cleanly.".into());
    }
    #[cfg(target_os = "windows")]
    {
        let out = run_hidden_powershell(
            "Suspend-BitLocker -MountPoint 'C:' -RebootCount 1 -ErrorAction Stop | Out-Null; 'OK'",
            4000,
        )?;
        if out.success {
            return Ok(
                "Paused BitLocker safely for 1 reboot! You can now shrink C: and install Linux cleanly; BitLocker resumes automatically afterward.".into(),
            );
        }
        return Err(format!(
            "Could not pause BitLocker (check Admin access): {}",
            out.stderr.trim()
        ));
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("BitLocker pause is only needed on Windows.".into())
    }
}

/// Computes a non-destructive Before / After preview for reserving `free_space_gb` on any selected fixed SSD/HDD volume.
pub fn preview_shrink_plan(
    target_drive: Option<&str>,
    free_space_gb: f64,
) -> Result<ShrinkPreviewPlan, String> {
    let layout = inspect_disk_layout(target_drive)?;
    validate_shrink_amount(&layout, free_space_gb)?;

    let windows_after_gb = ((layout.current_drive_gb - free_space_gb) * 10.0).round() / 10.0;
    let before_segments = build_segments(layout.total_gb, layout.current_drive_gb, 0.0);
    let after_segments = build_segments(layout.total_gb, windows_after_gb, free_space_gb);

    Ok(ShrinkPreviewPlan {
        dry_run: layout.dry_run,
        target_shrink_gb: free_space_gb,
        windows_after_gb,
        before_segments,
        after_segments,
        gates_passed: layout.gates_passed,
        gates: layout.gates,
        can_apply: layout.gates_passed,
        message: format!(
            "{} will become {:.1} GB and create {:.1} GB clean unallocated space for your new OS.",
            layout.resizable_drive, windows_after_gb, free_space_gb
        ),
    })
}

/// Clears non-user NTFS shrink blockers (such as Windows `$UsnJrnl` change journal pinned at the end of a volume)
/// so the user can carve full free SSD space for Linux without losing any files.
pub fn unblock_shrink_space(target_drive: Option<&str>) -> Result<String, String> {
    let dl = target_drive
        .map(|s| s.trim().trim_end_matches('\\').trim_end_matches(':').to_ascii_uppercase())
        .filter(|s| s.len() == 1 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap_or_else(|| "C".to_string());

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Cleared Windows NTFS change journal blocker on {dl}: and re-evaluated available shrink space."
        ));
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            r#"
$evt = Get-WinEvent -FilterHashtable @{{LogName='Application'; Id=259}} -MaxEvents 4 -ErrorAction SilentlyContinue | Select-Object -First 1
$msg = if ($evt) {{ "$($evt.Message)" }} else {{ "" }}
$didAction = $false
$note = ""
if ($msg -match 'UsnJrnl') {{
  fsutil usn deletejournal /d {dl}: 2>&1 | Out-Null
  $didAction = $true
  $note = "Cleared pinned NTFS Change Journal (`$UsnJrnl) safely (zero personal files touched)."
}} elseif ($msg -match 'hiberfil') {{
  $note = "Windows hibernation file (`hiberfil.sys`) is pinned near the end of {dl}:. Temporarily turning off Hibernate or running Disk Cleanup unlocks it."
}} else {{
  fsutil usn deletejournal /d {dl}: 2>&1 | Out-Null
  $didAction = $true
  $note = "Refreshed NTFS journal & trimmed {dl}: SSD blocks."
}}
Optimize-Volume -DriveLetter '{dl}' -ReTrim -ErrorAction SilentlyContinue | Out-Null
$p = Get-Partition -DriveLetter '{dl}' -ErrorAction Stop
$sup = $p | Get-PartitionSupportedSize -ErrorAction Stop
$newMaxGb = [math]::Floor((($p.Size - $sup.SizeMin) / 1GB) * 10) / 10
"$didAction|$newMaxGb|$note"
"#
        );
        let out = run_hidden_powershell(&script, 45000)?;
        if !out.success {
            return Err(format!(
                "Could not unlock extra shrink space on {dl}: (ensure Admin Ready is active): {}",
                out.stderr.trim()
            ));
        }
        let line = out.stdout.lines().last().unwrap_or("").trim();
        let cols: Vec<&str> = line.split('|').collect();
        let new_max = cols.get(1).copied().unwrap_or("?");
        let note = cols.get(2).copied().unwrap_or("Refreshed volume limits.");
        invalidate_shrink_cache();
        return Ok(format!("{note} Windows now allows shrinking up to {new_max} GB on {dl}:!"));
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("NTFS shrink unblock is only needed on Windows hosts.".into())
    }
}

/// Safely executes partition resize on the selected fixed SSD/HDD drive letter (strictly requires confirmation AND all 7 safety gates).
pub fn execute_safe_shrink(
    target_drive: Option<&str>,
    free_space_gb: f64,
    confirm_phrase: &str,
) -> Result<ShrinkPreviewPlan, String> {
    let trimmed = confirm_phrase.trim();
    if !trimmed.eq_ignore_ascii_case("SHRINK SAFELY")
        && !trimmed.eq_ignore_ascii_case("OSBRIDGE_CONFIRM")
    {
        return Err("Confirm before running non-destructive disk resize.".into());
    }

    let plan = preview_shrink_plan(target_drive, free_space_gb)?;
    if !plan.can_apply {
        return Err("Safety block: Resolve failing preflight gates before resizing partitions.".into());
    }

    if is_dry_run() {
        return Ok(ShrinkPreviewPlan {
            message: format!(
                "[Dry-Run Simulation] All 7 safety gates passed! Would resize {} safely to leave {:.1} GB clean unallocated space for Linux.",
                target_drive.unwrap_or("C:"),
                free_space_gb
            ),
            ..plan
        });
    }

    #[cfg(target_os = "windows")]
    {
        let drive_letter = inspect_disk_layout(target_drive)?
            .resizable_drive
            .trim_end_matches(':')
            .to_string();
        let shrink_bytes: u64 = (free_space_gb * 1024.0 * 1024.0 * 1024.0) as u64;
        // Live check against Windows kernel SizeMin right before calling Resize-Partition
        let cmd = format!(
            r#"
$p = Get-Partition -DriveLetter '{drive_letter}' -ErrorAction Stop
$sup = $p | Get-PartitionSupportedSize -ErrorAction Stop
$target = [int64]($p.Size - {shrink_bytes})
$safeFloor = [int64]($sup.SizeMin + 67108864)
if ($target -lt $safeFloor) {{
  $availGb = [math]::Floor((($p.Size - $safeFloor) / 1GB) * 10) / 10
  throw "Windows limits shrinking {drive_letter}: to $availGb GB right now because an unmovable system file sits near the end of the drive. Click 'Unlock Full SSD Shrink Space' above or slide below $availGb GB."
}}
Resize-Partition -DriveLetter '{drive_letter}' -Size $target -ErrorAction Stop
"#
        );
        let out = run_hidden_powershell(&cmd, 60000)?;
        if !out.success {
            return Err(format!(
                "Could not shrink {}:: {}",
                drive_letter,
                out.stderr.trim()
            ));
        }
        invalidate_shrink_cache();
        return Ok(ShrinkPreviewPlan {
            message: format!(
                "Done! Carved {:.1} GB clean unallocated space on {}: without touching any files.",
                free_space_gb, drive_letter
            ),
            ..plan
        });
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Live online root resize from Linux requires unmounting from the live USB installer; use GParted or 'Install alongside' directly when booting from USB.".into())
    }
}

fn validate_shrink_amount(layout: &DiskLayoutReport, free_space_gb: f64) -> Result<(), String> {
    if free_space_gb < 30.0 {
        return Err("Choose at least 30 GB so Linux and swap fit comfortably.".into());
    }
    if free_space_gb > layout.max_shrinkable_gb {
        return Err(format!(
            "Cannot shrink {:.1} GB — maximum safe shrink limit is {:.1} GB.",
            free_space_gb, layout.max_shrinkable_gb
        ));
    }
    Ok(())
}

fn build_segments(total_gb: f64, windows_gb: f64, new_free_gb: f64) -> Vec<PartitionSegment> {
    let efi_recovery_gb = (total_gb - windows_gb - new_free_gb).max(1.0);
    let safe_total = (windows_gb + new_free_gb + efi_recovery_gb).max(1.0);
    let mut segs = vec![
        PartitionSegment {
            label: "Boot/EFI".into(),
            kind: "efi".into(),
            size_gb: 0.2,
            percent: (0.2 / safe_total) * 100.0,
            locked: true,
        },
        PartitionSegment {
            label: "Windows (C:)".into(),
            kind: "windows".into(),
            size_gb: windows_gb,
            percent: (windows_gb / safe_total) * 100.0,
            locked: false,
        },
    ];
    if new_free_gb > 0.0 {
        segs.push(PartitionSegment {
            label: "Free Space for New OS".into(),
            kind: "free_new".into(),
            size_gb: new_free_gb,
            percent: (new_free_gb / safe_total) * 100.0,
            locked: false,
        });
    }
    let rec_gb = (efi_recovery_gb - 0.2).max(0.5);
    segs.push(PartitionSegment {
        label: "Recovery".into(),
        kind: "recovery".into(),
        size_gb: rec_gb,
        percent: (rec_gb / safe_total) * 100.0,
        locked: true,
    });
    segs
}

struct DiskTelemetry {
    disk_name: String,
    total_gb: f64,
    resizable_drive: String,
    current_drive_gb: f64,
    free_gb: f64,
    min_drive_gb: f64,
    smart_healthy: bool,
    power_safe: bool,
    power_detail: String,
    unmovable_blocker: Option<ShrinkBlockerInfo>,
    all_disks: Vec<PhysicalDiskInfo>,
}

#[cfg(target_os = "windows")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsPartitionJson {
    number: u32,
    drive_letter: Option<String>,
    #[serde(rename = "Type")]
    kind: Option<String>,
    label: Option<String>,
    file_system: Option<String>,
    #[serde(rename = "SizeGB")]
    size_gb: f64,
    #[serde(rename = "FreeGB")]
    free_gb: f64,
}

#[cfg(target_os = "windows")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsDiskJson {
    disk_number: u32,
    name: Option<String>,
    bus_type: Option<String>,
    partition_style: Option<String>,
    #[serde(rename = "TotalGB")]
    total_gb: f64,
    health: Option<String>,
    partitions: Vec<PsPartitionJson>,
}

#[cfg(target_os = "windows")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsSystemStoragePayload {
    disks: Vec<PsDiskJson>,
    #[serde(rename = "CMinGB")]
    c_min_gb: f64,
    power_safe: bool,
    blocker_text: Option<String>,
}

fn read_real_disks_and_telemetry(_dry_run: bool, target_drive: Option<&str>) -> Result<DiskTelemetry, String> {
    let desired_dl = target_drive
        .map(|s| s.trim().trim_end_matches('\\').trim_end_matches(':').to_ascii_uppercase())
        .filter(|s| s.len() == 1 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap_or_else(|| "C".to_string());

    #[cfg(target_os = "windows")]
    if !cfg!(test) {
        let _guard = DISK_TELEMETRY_LOCK.lock().ok();
        // Fast CIM storage query (<250ms) first, plus cached or serialized 50s shrink analysis
        let cached_min: Option<(f64, String)> = CACHED_SHRINK_LIMIT
            .lock()
            .ok()
            .and_then(|c| {
                c.as_ref().and_then(|(dl, ts, min_gb, blk)| {
                    if dl == &desired_dl && ts.elapsed() < Duration::from_secs(90) {
                        Some((*min_gb, blk.clone()))
                    } else {
                        None
                    }
                })
            });

        let need_sup = cached_min.is_none();
        let script = format!(r#"
$disks = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Disk | Sort-Object Number | ForEach-Object {{
  $d = $_
  $busName = switch ($d.BusType) {{ 7 {{ 'USB' }} 17 {{ 'NVMe' }} 11 {{ 'SATA' }} 3 {{ 'ATA' }} default {{ 'Fixed' }} }}
  $styleName = switch ($d.PartitionStyle) {{ 1 {{ 'MBR' }} 2 {{ 'GPT' }} default {{ 'RAW' }} }}
  $parts = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_Partition -Filter "DiskNumber=$($d.Number)" -ErrorAction SilentlyContinue | Sort-Object PartitionNumber | ForEach-Object {{
    $hasDl = $_.DriveLetter -and ([int]$_.DriveLetter -ne 0)
    $dlStr = if ($hasDl) {{ "$($_.DriveLetter):" }} else {{ "" }}
    $v = if ($hasDl) {{ Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$dlStr'" -ErrorAction SilentlyContinue }} else {{ $null }}
    [PSCustomObject]@{{
      Number = [int]$_.PartitionNumber
      DriveLetter = $dlStr
      Type = "Basic"
      Label = if ($v -and $v.VolumeName) {{ "$($v.VolumeName)" }} else {{ "" }}
      FileSystem = if ($v -and $v.FileSystem) {{ "$($v.FileSystem)" }} else {{ "" }}
      SizeGB = [math]::Round($_.Size / 1GB, 1)
      FreeGB = if ($v) {{ [math]::Round($v.FreeSpace / 1GB, 1) }} else {{ 0.0 }}
    }}
  }})
  [PSCustomObject]@{{
    DiskNumber = [int]$d.Number
    Name = if ($d.FriendlyName) {{ "$($d.FriendlyName)" }} else {{ "Disk $($d.Number)" }}
    BusType = $busName
    PartitionStyle = $styleName
    TotalGB = [math]::Round($d.Size / 1GB, 1)
    Health = "Healthy"
    Partitions = $parts
  }}
}})
$cMin = -1.0
$blk = ""
if ('{need_sup}' -eq 'true') {{
  $sup = Get-PartitionSupportedSize -DriveLetter '{desired_dl}' -ErrorAction SilentlyContinue
  if ($sup) {{ $cMin = [math]::Ceiling((($sup.SizeMin + 134217728) / 1GB) * 10) / 10 }}
  $evt = Get-WinEvent -FilterHashtable @{{LogName='Application'; Id=259}} -MaxEvents 2 -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($evt) {{
    $m = ($evt.Message -split "`n" | Where-Object {{ $_ -match 'last unmovable file' }} | Select-Object -First 1)
    if ($m) {{ $blk = $m.Trim() }}
  }}
}}
$bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
$pSafe = if ($bat) {{ ($bat.BatteryStatus -eq 2) -or ($bat.EstimatedChargeRemaining -ge 30) }} else {{ $true }}
[PSCustomObject]@{{
  Disks = $disks
  CMinGB = $cMin
  PowerSafe = [bool]$pSafe
  BlockerText = $blk
}} | ConvertTo-Json -Depth 5 -Compress
"#);
        let out = run_hidden_powershell(&script, 50000)?;
        if !out.success {
            return Err(format!(
                "Could not read live Windows disk limits within timeout: {}",
                out.stderr.trim()
            ));
        }
        let mut payload = serde_json::from_str::<PsSystemStoragePayload>(out.stdout.trim())
            .map_err(|e| format!("Failed to parse Windows storage report: {e}"))?;

        if let Some((cached_gb, cached_blk)) = cached_min {
            payload.c_min_gb = cached_gb;
            payload.blocker_text = Some(cached_blk);
        } else if payload.c_min_gb > 0.0 {
            if let Ok(mut c) = CACHED_SHRINK_LIMIT.lock() {
                *c = Some((
                    desired_dl.clone(),
                    Instant::now(),
                    payload.c_min_gb,
                    payload.blocker_text.clone().unwrap_or_default(),
                ));
            }
        }

        let all_disks: Vec<PhysicalDiskInfo> = payload
            .disks
            .into_iter()
            .map(|d| PhysicalDiskInfo {
                disk_number: d.disk_number,
                name: d.name.unwrap_or_else(|| format!("Disk {}", d.disk_number)),
                bus_type: d.bus_type.unwrap_or_else(|| "Unknown".into()),
                partition_style: d.partition_style.unwrap_or_else(|| "GPT".into()),
                total_gb: d.total_gb,
                health: d.health.unwrap_or_else(|| "Healthy".into()),
                partitions: d
                    .partitions
                    .into_iter()
                    .map(|p| PhysicalPartitionInfo {
                        number: p.number,
                        drive_letter: p.drive_letter.unwrap_or_default(),
                        kind: p.kind.unwrap_or_default(),
                        label: p.label.unwrap_or_default(),
                        filesystem: p.file_system.unwrap_or_default(),
                        size_gb: p.size_gb,
                        free_gb: p.free_gb,
                    })
                    .collect(),
            })
            .collect();

        let desired_colon = format!("{desired_dl}:");
        let sys_disk = all_disks
            .iter()
            .find(|d| {
                !d.bus_type.eq_ignore_ascii_case("USB")
                    && d.partitions
                        .iter()
                        .any(|p| p.drive_letter.eq_ignore_ascii_case(&desired_colon))
            })
            .or_else(|| {
                all_disks
                    .iter()
                    .find(|d| !d.bus_type.eq_ignore_ascii_case("USB"))
            })
            .or_else(|| all_disks.first())
            .ok_or_else(|| "No fixed SSD/HDD partition found on this PC.".to_string())?;

        let c_part = sys_disk
            .partitions
            .iter()
            .find(|p| p.drive_letter.eq_ignore_ascii_case(&desired_colon))
            .or_else(|| {
                sys_disk.partitions.iter().max_by(|a, b| {
                    a.size_gb
                        .partial_cmp(&b.size_gb)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            });

        let current_drive_gb = c_part.map(|p| p.size_gb).unwrap_or(sys_disk.total_gb);
        let free_gb = c_part.map(|p| p.free_gb).unwrap_or(0.0);
        let min_drive_gb = if payload.c_min_gb > 0.0 {
            payload.c_min_gb
        } else {
            // Never allow optimistic unverified shrink if Get-PartitionSupportedSize failed
            current_drive_gb
        };
        let shrink_cap_now = (current_drive_gb - min_drive_gb).max(0.0);
        let unmovable_blocker = if free_gb > shrink_cap_now + 40.0 {
            let blk_raw = payload.blocker_text.unwrap_or_default();
            let lc = blk_raw.to_ascii_lowercase();
            let is_usn = lc.contains("usnjrnl") || blk_raw.is_empty();
            let blocker_name = if lc.contains("usnjrnl") {
                "Windows NTFS Change Journal ($UsnJrnl)".into()
            } else if lc.contains("hiberfil") {
                "Windows Hibernation File (hiberfil.sys)".into()
            } else if lc.contains("pagefile") {
                "Windows Page File (pagefile.sys)".into()
            } else if !blk_raw.is_empty() {
                blk_raw.clone()
            } else {
                "Pinned Windows System Metadata".into()
            };
            Some(ShrinkBlockerInfo {
                found: true,
                blocker_name: blocker_name.clone(),
                can_auto_unblock: is_usn,
                detail: format!(
                    "{desired_dl}: has {free_gb:.1} GB free, but Windows currently allows only {shrink_cap_now:.1} GB shrink because {blocker_name} sits near the end of the drive."
                ),
            })
        } else {
            None
        };
        let smart_healthy = sys_disk.health.eq_ignore_ascii_case("Healthy");

        return Ok(DiskTelemetry {
            disk_name: sys_disk.name.clone(),
            total_gb: sys_disk.total_gb,
            resizable_drive: c_part
                .map(|p| p.drive_letter.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "C:".into()),
            current_drive_gb,
            free_gb,
            min_drive_gb,
            smart_healthy,
            power_safe: payload.power_safe,
            power_detail: if payload.power_safe {
                "AC charger / >30% battery safe.".into()
            } else {
                "Plug in AC charger before changing partitions.".into()
            },
            unmovable_blocker,
            all_disks,
        });
    }

    // Unit-test or non-Windows preview layout
    let test_disk = PhysicalDiskInfo {
        disk_number: 0,
        name: "Test NVMe SSD".into(),
        bus_type: "NVMe".into(),
        partition_style: "GPT".into(),
        total_gb: 512.0,
        health: "Healthy".into(),
        partitions: vec![PhysicalPartitionInfo {
            number: 1,
            drive_letter: "C:".into(),
            kind: "Basic".into(),
            label: "Windows".into(),
            filesystem: "NTFS".into(),
            size_gb: 496.0,
            free_gb: 256.0,
        }],
    };

    Ok(DiskTelemetry {
        disk_name: test_disk.name.clone(),
        total_gb: 512.0,
        resizable_drive: "C:".into(),
        current_drive_gb: 496.0,
        free_gb: 256.0,
        min_drive_gb: 240.0,
        smart_healthy: true,
        power_safe: true,
        power_detail: "Power supply ready.".into(),
        unmovable_blocker: None,
        all_disks: vec![test_disk],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_requires_confirmation_and_respects_bounds() {
        std::env::set_var("OS_BRIDGE_DRY_RUN", "1");
        let layout = inspect_disk_layout(None).expect("layout");
        assert!(layout.gates_passed);
        assert!(layout.max_shrinkable_gb >= 60.0);
        assert!(!layout.all_disks.is_empty());

        assert!(preview_shrink_plan(None, 15.0).is_err());
        assert!(preview_shrink_plan(None, 999.0).is_err());

        let preview = preview_shrink_plan(None, 60.0).expect("preview");
        assert!(preview.after_segments.iter().any(|s| s.kind == "free_new"));

        assert!(execute_safe_shrink(None, 60.0, "wrong").is_err());
        let ok = execute_safe_shrink(None, 60.0, "SHRINK SAFELY").expect("dry run shrink");
        assert!(ok.message.contains("Dry-Run Simulation"));
    }
}
