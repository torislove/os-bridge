import { invoke } from "@tauri-apps/api/core";
import { UPDATE_CONFIG } from "../config/updates";
import type {
  ActionNotice,
  AdminStatus,
  AppStateSnapshot,
  BluetoothSyncReport,
  BridgeConfig,
  DiskLayoutReport,
  DistroCatalogItem,
  EfiSetupStatus,
  ExistingIsoInfo,
  GuardActionResult,
  GuardsReport,
  LiveConnectivityState,
  OsEntry,
  OsManagerState,
  PeripheralsReport,
  RufusStatus,
  ShrinkPreviewPlan,
  SwitcherOverview,
  SwitchMode,
  SwitchResult,
  UpdateCheckReport,
  UsbInspectionReport,
  UsbInstallerPlan,
  WifiSyncReport,
} from "../types/bridge";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

let browserSimulatedCurrentOs = "windows";
let browserClockFixed = false;
let browserEfiInstalled = false;
let browserPendingRollback = false;

let browserFallbackConfig: BridgeConfig = {
  schema_version: 2,
  default_os: "cachyos",
  next_boot: null,
  timeout_seconds: 5,
  silent_boot: false,
  default_switch_mode: "hibernate",
  boot_next_enabled: true,
  auto_heal_enabled: true,
  wifi_sync_enabled: false,
  deactivated: false,
  dismissed_notices: [],
  hibernated_os: [],
  pending_update: null,
  quarantined_entries: [],
  theme: {
    background_hex: "#090D16",
    accent_hex: "#38BDF8",
    scale: 1.0,
  },
  entries: [
    {
      id: "windows",
      name: "Windows 11",
      efi_path: "\\EFI\\Microsoft\\Boot\\bootmgfw.efi",
      icon: "windows",
      os_family: "windows",
      swap_uuid: null,
    },
    {
      id: "cachyos",
      name: "CachyOS Linux",
      efi_path: "\\EFI\\cachyos\\grubx64.efi",
      icon: "arch",
      os_family: "linux",
      swap_uuid: "swap-cachyos-001",
    },
    {
      id: "ubuntu",
      name: "Ubuntu 24.04 LTS",
      efi_path: "\\EFI\\ubuntu\\grubx64.efi",
      icon: "ubuntu",
      os_family: "linux",
      swap_uuid: "swap-ubuntu-002",
    },
  ],
};

function getBrowserDefaultTarget(): string {
  const other = browserFallbackConfig.entries.find(
    (e) => e.id.toLowerCase() !== browserSimulatedCurrentOs.toLowerCase()
  );
  return other ? other.id : "cachyos";
}

export async function getSwitcherOverview(): Promise<SwitcherOverview> {
  if (!isTauriRuntime()) {
    const guardsReport = await getGuardsReport();
    const efiStatus = await getEfiSetupStatus();
    const peripherals = await getPeripheralsReport();
    const currentEntry = browserFallbackConfig.entries.find(
      (e) => e.id.toLowerCase() === browserSimulatedCurrentOs.toLowerCase()
    );
    const dismissed = browserFallbackConfig.dismissed_notices ?? [];
    const notices: ActionNotice[] = [];
    for (const g of guardsReport.guards) {
      if (g.status === "action_needed" && g.can_fix && !dismissed.includes(g.id)) {
        notices.push({
          id: g.id,
          severity: "fix",
          message: g.details,
          action_label: g.fix_label,
        });
      }
    }
    if (
      browserFallbackConfig.hibernated_os.includes("windows") &&
      browserSimulatedCurrentOs !== "windows" &&
      !dismissed.includes("windows_paused_reminder")
    ) {
      notices.push({
        id: "windows_paused_reminder",
        severity: "info",
        message:
          "Windows has open apps saved — Windows drives are kept protected until you switch back.",
        action_label: null,
      });
    }

    return {
      config: browserFallbackConfig,
      dry_run: true,
      current_os: browserSimulatedCurrentOs,
      current_os_name: currentEntry?.name ?? browserSimulatedCurrentOs,
      default_target_os: getBrowserDefaultTarget(),
      can_hibernate_now: true,
      hibernate_reason:
        "Your open apps stay saved safely so you can pick up right where you left off.",
      recommended_mode: "hibernate",
      action_notices: notices,
      guards: guardsReport.guards,
      efi_status: efiStatus,
      firmware: {
        is_uefi_boot: true,
        secure_boot_enabled: true,
        uefi_ca_2023_ready: true,
        bitlocker_active: false,
        boot_next_supported: true,
        summary: "Pure 64-bit UEFI + BootNext ready for future Windows UEFI CA 2023 updates.",
      },
      peripherals,
    };
  }
  return invoke<SwitcherOverview>("get_switcher_overview");
}

export async function dismissNotice(noticeId: string): Promise<void> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = {
      ...browserFallbackConfig,
      dismissed_notices: [...(browserFallbackConfig.dismissed_notices ?? []), noticeId],
    };
    return;
  }
  return invoke("dismiss_notice_cmd", { noticeId });
}

export async function getPeripheralsReport(): Promise<PeripheralsReport> {
  if (!isTauriRuntime()) {
    return {
      dry_run: true,
      check_duration_ms: 4,
      all_ready: true,
      detected_devices: [
        {
          name: "Standard HID Keyboard",
          category: "keyboard",
          connection: "USB / Internal HID",
          status: "Ready",
        },
        {
          name: "Precision Trackpad / USB Mouse",
          category: "mouse",
          connection: "HID Pointer",
          status: "Ready",
        },
      ],
      items: [
        {
          id: "wifi",
          name: "Wi-Fi & Fast-Startup Firmware Guard",
          category: "wifi",
          status: "ready",
          summary: "Wi-Fi adapter & clean power-handoff ready across Windows and Linux.",
          detail: "Wi-Fi resets cleanly between switches.",
        },
        {
          id: "keyboard",
          name: "Keyboards (Wired, 2.4GHz USB & Laptop)",
          category: "keyboard",
          status: "ready",
          summary: "UEFI SimpleTextInput + fast 25ms polling & Ctrl+Alt+O hotkey ready.",
          detail: "Works at boot and inside desktop.",
        },
        {
          id: "mouse",
          name: "Mouse, Trackpad & Touch Pointer",
          category: "mouse",
          status: "ready",
          summary: "UEFI AbsolutePointer & SimplePointer protocols enabled.",
          detail: "Click OS squircles directly at boot.",
        },
        {
          id: "bluetooth",
          name: "Bluetooth Mice, Keyboards, Audio & Controllers",
          category: "bluetooth",
          status: "ready",
          summary: "Bluetooth pairing key sync ready.",
          detail: "Windows BTHPORT <-> Linux BlueZ supported.",
        },
        {
          id: "dock",
          name: "USB-C Docks, External Monitors & GOP Scaling",
          category: "dock",
          status: "ready",
          summary: "Native 2560x1440 UEFI GOP scaling and high-DPI display ready.",
          detail: "XHCI handoff ready.",
        },
      ],
    };
  }
  return invoke<PeripheralsReport>("get_peripherals_report_cmd");
}

export async function getAppState(): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) {
    return {
      config: browserFallbackConfig,
      config_path: "preview-sandbox/EFI/OSBridge/bridge.json",
      dry_run: true,
      current_os: browserSimulatedCurrentOs,
      default_target_os: getBrowserDefaultTarget(),
    };
  }
  return invoke<AppStateSnapshot>("get_app_state");
}

export async function saveBridgeConfig(config: BridgeConfig): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = config;
    return getAppState();
  }
  return invoke<AppStateSnapshot>("save_bridge_config", { config });
}

export async function upsertOsEntry(entry: OsEntry): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) {
    const filtered = browserFallbackConfig.entries.filter(
      (e) => e.id.toLowerCase() !== entry.id.toLowerCase()
    );
    browserFallbackConfig = {
      ...browserFallbackConfig,
      entries: [...filtered, entry],
    };
    return getAppState();
  }
  return invoke<AppStateSnapshot>("upsert_os_entry", { entry });
}

export async function simulateBootInto(osId: string): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) {
    browserSimulatedCurrentOs = osId.toLowerCase();
    if (
      browserFallbackConfig.next_boot &&
      browserFallbackConfig.next_boot.toLowerCase() === browserSimulatedCurrentOs
    ) {
      browserFallbackConfig = {
        ...browserFallbackConfig,
        next_boot: null,
      };
    }
    return getAppState();
  }
  return invoke<AppStateSnapshot>("simulate_boot_into", { osId });
}

export async function clearHibernatedFlag(osId: string): Promise<AppStateSnapshot> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = {
      ...browserFallbackConfig,
      hibernated_os: browserFallbackConfig.hibernated_os.filter(
        (id) => id.toLowerCase() !== osId.toLowerCase()
      ),
    };
    return getAppState();
  }
  return invoke<AppStateSnapshot>("clear_hibernated_flag", { osId });
}

export async function switchOs(
  targetOs?: string,
  switchMode: SwitchMode = "hibernate"
): Promise<SwitchResult> {
  if (!isTauriRuntime()) {
    const target = (targetOs ?? getBrowserDefaultTarget()).toLowerCase();
    const currentEntry = browserFallbackConfig.entries.find(
      (e) => e.id.toLowerCase() === browserSimulatedCurrentOs.toLowerCase()
    );
    const targetEntry = browserFallbackConfig.entries.find(
      (e) => e.id.toLowerCase() === target
    );
    const currentName = currentEntry?.name ?? browserSimulatedCurrentOs;
    const targetName = targetEntry?.name ?? target;

    browserFallbackConfig = {
      ...browserFallbackConfig,
      next_boot: target,
      hibernated_os:
        switchMode === "hibernate"
          ? Array.from(
              new Set([...browserFallbackConfig.hibernated_os, browserSimulatedCurrentOs])
            )
          : browserFallbackConfig.hibernated_os.filter(
              (id) => id.toLowerCase() !== browserSimulatedCurrentOs.toLowerCase()
            ),
    };

    return {
      success: true,
      dry_run: true,
      mode: switchMode,
      target_os: target,
      current_os: browserSimulatedCurrentOs,
      rtc_wake_armed: switchMode === "hibernate" && browserSimulatedCurrentOs === "windows",
      actions_taken: [],
      message:
        switchMode === "hibernate"
          ? `Prepared switch to ${targetName} while keeping ${currentName} apps saved.`
          : `Prepared clean restart from ${currentName} into ${targetName} (zero paused RAM).`,
    };
  }
  return invoke<SwitchResult>("switch_os", {
    targetOs: targetOs ?? null,
    switchMode,
  });
}

export async function rebootToBios(): Promise<string> {
  if (!isTauriRuntime()) {
    return "Your PC would restart straight into BIOS/UEFI Setup.";
  }
  return invoke<string>("reboot_to_bios_cmd");
}

export async function getGuardsReport(): Promise<GuardsReport> {
  if (!isTauriRuntime()) {
    const winHibernated = browserFallbackConfig.hibernated_os.includes("windows");
    return {
      dry_run: true,
      host_os: browserSimulatedCurrentOs,
      guards: [
        {
          id: "utc_clock",
          title: "Clock & Timezone Sync",
          description: "Stops your clock from shifting between Windows and Linux.",
          status: browserClockFixed ? "ok" : "action_needed",
          details: browserClockFixed
            ? "Clock stays synced across Windows and Linux."
            : "Windows and Linux clocks are out of sync.",
          technical_details: `RealTimeIsUniversal = ${browserClockFixed ? "1" : "0"}`,
          can_fix: !browserClockFixed,
          fix_label: "Sync Clock",
        },
        {
          id: "fast_startup",
          title: "Always Show Switcher on Shutdown",
          description: "Keeps Fast Startup off so Shutdown -> Power On always shows OS-Bridge.",
          status: "ok",
          details: "Shutdown menu visibility is protected.",
          technical_details: "HiberbootEnabled = 0",
          can_fix: false,
          fix_label: "Protected",
        },
        {
          id: "boot_order",
          title: "Boot Menu Protection",
          description: "Keeps OS-Bridge first at startup after Windows Updates.",
          status: "ok",
          details: "Startup order is healthy.",
          technical_details: "UEFI BootOrder verified.",
          can_fix: false,
          fix_label: "Protected",
        },
        {
          id: "ntfs_lockout",
          title: "Shared Drive Safety",
          description: "Protects Windows drives while Windows apps are paused.",
          status: winHibernated ? "warning" : "ok",
          details: winHibernated
            ? "Windows drives are protected while Windows is paused."
            : "All drives safe.",
          technical_details: `hibernated_os contains windows: ${String(winHibernated)}`,
          can_fix: false,
          fix_label: "Protected",
        },
      ],
    };
  }
  return invoke<GuardsReport>("get_guards_report");
}

export async function runGuardFix(guardId: string): Promise<GuardActionResult> {
  if (!isTauriRuntime()) {
    if (guardId === "utc_clock") browserClockFixed = true;
    return {
      success: true,
      dry_run: true,
      guard_id: guardId,
      message: "Fixed cleanly.",
    };
  }
  switch (guardId) {
    case "utc_clock":
      return invoke<GuardActionResult>("fix_utc_clock");
    case "fast_startup":
      return invoke<GuardActionResult>("fix_fast_startup_cmd");
    case "boot_order":
      return invoke<GuardActionResult>("heal_boot_order_cmd");
    case "ntfs_lockout":
      return invoke<GuardActionResult>("enforce_ntfs_lockout_cmd");
    default:
      throw new Error(`No automated fix for guard: ${guardId}`);
  }
}

export async function getBluetoothReport(): Promise<BluetoothSyncReport> {
  if (!isTauriRuntime()) {
    return {
      dry_run: true,
      bundle_path: "preview-sandbox/EFI/OSBridge/sync/bt-keys.json",
      synced_count: 0,
      total_count: 0,
      devices: [],
      summary: "No dual-boot Bluetooth pairing keys found yet. Pair a device and run Sync.",
    };
  }
  return invoke<BluetoothSyncReport>("get_bluetooth_report");
}

export async function syncBluetoothKeys(): Promise<BluetoothSyncReport> {
  if (!isTauriRuntime()) {
    return getBluetoothReport();
  }
  return invoke<BluetoothSyncReport>("sync_bluetooth_keys_cmd");
}

export async function getWifiReport(): Promise<WifiSyncReport> {
  if (!isTauriRuntime()) {
    return {
      enabled: browserFallbackConfig.wifi_sync_enabled,
      dry_run: true,
      bundle_path: "preview-sandbox/EFI/OSBridge/sync/wifi-profiles.json",
      profiles: [],
      summary: browserFallbackConfig.wifi_sync_enabled
        ? "Wi-Fi sync enabled."
        : "Wi-Fi profile sync is off (enable below to share saved networks).",
    };
  }
  return invoke<WifiSyncReport>("get_wifi_report");
}

export async function setWifiSyncEnabled(enabled: boolean): Promise<WifiSyncReport> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = { ...browserFallbackConfig, wifi_sync_enabled: enabled };
    return getWifiReport();
  }
  return invoke<WifiSyncReport>("set_wifi_sync_enabled", { enabled });
}

export async function syncWifiProfiles(): Promise<WifiSyncReport> {
  if (!isTauriRuntime()) {
    return getWifiReport();
  }
  return invoke<WifiSyncReport>("sync_wifi_profiles_cmd");
}

export async function getEfiSetupStatus(): Promise<EfiSetupStatus> {
  if (!isTauriRuntime()) {
    const deactivated = Boolean(browserFallbackConfig.deactivated);
    return {
      dry_run: true,
      deactivated,
      esp_detected: true,
      esp_location: "EFI System Partition",
      bridge_installed: browserEfiInstalled,
      nvram_entry_active: !deactivated && browserEfiInstalled,
      secure_boot_enabled: false,
      backup_exists: browserEfiInstalled,
      backup_path: "EFI/OSBridge/backup/BOOTX64.EFI.bak",
      readiness_score: browserClockFixed ? 100 : 80,
      readiness_label: deactivated ? "Paused" : browserClockFixed ? "Ready" : "1 Quick Fix",
      issues_count: browserClockFixed ? 0 : 1,
      summary: deactivated
        ? "OS-Bridge is safely paused; all settings and OSes remain saved."
        : browserEfiInstalled
        ? "Bootloader is installed with a safe backup."
        : "Ready to stage bootloader with automatic backup.",
    };
  }
  return invoke<EfiSetupStatus>("get_efi_setup_status");
}

export async function installEfi(): Promise<EfiSetupStatus> {
  if (!isTauriRuntime()) {
    browserEfiInstalled = true;
    browserFallbackConfig = { ...browserFallbackConfig, deactivated: false };
    return getEfiSetupStatus();
  }
  return invoke<EfiSetupStatus>("install_efi_cmd");
}

export async function deactivateOsBridge(): Promise<EfiSetupStatus> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = { ...browserFallbackConfig, deactivated: true };
    return getEfiSetupStatus();
  }
  return invoke<EfiSetupStatus>("deactivate_os_bridge_cmd");
}

export async function reactivateOsBridge(): Promise<EfiSetupStatus> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = { ...browserFallbackConfig, deactivated: false };
    return getEfiSetupStatus();
  }
  return invoke<EfiSetupStatus>("reactivate_os_bridge_cmd");
}

export async function restoreEfiBackup(): Promise<EfiSetupStatus> {
  return deactivateOsBridge();
}

export async function getLinuxAttachCommand(): Promise<string> {
  if (!isTauriRuntime()) {
    return "sudo bash /path/to/os-bridge/scripts/attach-linux.sh";
  }
  return invoke<string>("get_linux_attach_command");
}

export async function checkUpdates(channel: "github" | "usb"): Promise<UpdateCheckReport> {
  if (!isTauriRuntime()) {
    return {
      current_version: "0.3.0",
      latest_version: "0.3.0",
      update_available: false,
      source: channel,
      usb_bundle_path: null,
      release_notes:
        channel === "usb"
          ? "Insert a USB pendrive containing \\OSBridgeUpdate\\manifest.json to update offline."
          : `Connected to GitHub Releases (${UPDATE_CONFIG.githubRepoSlug}). A/B rollback protection ready.`,
      sha256: null,
      pending_rollback_ready: browserPendingRollback,
      backup_exists: true,
      dry_run: true,
      message: "Up to date (zero config/data loss A/B updater ready).",
    };
  }
  return invoke<UpdateCheckReport>("check_updates_cmd", {
    channel,
    repoSlug: UPDATE_CONFIG.githubRepoSlug,
  });
}

export async function stageAbUpdate(
  source: string,
  version: string,
  expectedSha256?: string | null
): Promise<UpdateCheckReport> {
  if (!isTauriRuntime()) {
    browserPendingRollback = true;
    return {
      current_version: "0.3.0",
      latest_version: version,
      update_available: false,
      source,
      usb_bundle_path: null,
      release_notes: "Staged in A/B verification slot; auto-rollback ready.",
      sha256: "verified",
      pending_rollback_ready: true,
      backup_exists: true,
      dry_run: true,
      message: `Staged v${version} safely with automatic A/B rollback protection.`,
    };
  }
  return invoke<UpdateCheckReport>("stage_ab_update_cmd", {
    source,
    version,
    expectedSha256: expectedSha256 ?? null,
  });
}

export async function rollbackUpdate(): Promise<UpdateCheckReport> {
  if (!isTauriRuntime()) {
    browserPendingRollback = false;
    return checkUpdates("github");
  }
  return invoke<UpdateCheckReport>("rollback_update_cmd");
}

export async function getOsManagerState(): Promise<OsManagerState> {
  if (!isTauriRuntime()) {
    return {
      dry_run: true,
      current_os: browserSimulatedCurrentOs,
      active_entries: browserFallbackConfig.entries,
      quarantined_entries: browserFallbackConfig.quarantined_entries ?? [],
      removable_usb_drives: [
        { id: "USB-PREVIEW", label: "Removable USB Pendrive (Preview)", size_gb: 32.0 },
      ],
      bitlocker_active: false,
      free_disk_hint:
        "OS-Bridge never flashes internal drives and keeps EFI, MSR, and Recovery partitions protected.",
    };
  }
  return invoke<OsManagerState>("get_os_manager_state");
}

export async function quarantineOs(osId: string): Promise<OsManagerState> {
  if (!isTauriRuntime()) {
    const found = browserFallbackConfig.entries.find(
      (e) => e.id.toLowerCase() === osId.toLowerCase()
    );
    if (found) {
      browserFallbackConfig = {
        ...browserFallbackConfig,
        entries: browserFallbackConfig.entries.filter((e) => e.id !== found.id),
        quarantined_entries: [...(browserFallbackConfig.quarantined_entries ?? []), found],
      };
    }
    return getOsManagerState();
  }
  return invoke<OsManagerState>("quarantine_os_cmd", { osId });
}

export async function restoreQuarantinedOs(osId: string): Promise<OsManagerState> {
  if (!isTauriRuntime()) {
    const found = (browserFallbackConfig.quarantined_entries ?? []).find(
      (e) => e.id.toLowerCase() === osId.toLowerCase()
    );
    if (found) {
      browserFallbackConfig = {
        ...browserFallbackConfig,
        quarantined_entries: (browserFallbackConfig.quarantined_entries ?? []).filter(
          (e) => e.id !== found.id
        ),
        entries: [...browserFallbackConfig.entries, found],
      };
    }
    return getOsManagerState();
  }
  return invoke<OsManagerState>("restore_quarantined_os_cmd", { osId });
}

export async function purgeQuarantinedOs(
  osId: string,
  confirmText: string
): Promise<OsManagerState> {
  if (!isTauriRuntime()) {
    browserFallbackConfig = {
      ...browserFallbackConfig,
      quarantined_entries: (browserFallbackConfig.quarantined_entries ?? []).filter(
        (e) => e.id.toLowerCase() !== osId.toLowerCase()
      ),
    };
    return getOsManagerState();
  }
  return invoke<OsManagerState>("purge_quarantined_os_cmd", { osId, confirmText });
}

export async function prepareUsbInstaller(
  distroId: string,
  usbId: string
): Promise<UsbInstallerPlan> {
  if (!isTauriRuntime()) {
    return {
      distro_id: distroId,
      target_usb: usbId,
      safe_checks_passed: true,
      steps: [
        `Verified removable USB pendrive ${usbId}.`,
        `Staged auto-attach helper for ${distroId}.`,
        "Boot from USB -> Install alongside existing OS -> OS-Bridge adds it automatically.",
      ],
      message: `Ready to install ${distroId} safely using USB ${usbId}.`,
    };
  }
  return invoke<UsbInstallerPlan>("prepare_usb_installer_cmd", { distroId, usbId });
}

export async function openMainFromTray(): Promise<void> {
  if (isTauriRuntime()) {
    return invoke("open_main_from_tray");
  }
}

export async function hideTrayPopover(): Promise<void> {
  if (isTauriRuntime()) {
    return invoke("hide_tray_popover");
  }
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  return invoke("open_external_url", { url });
}

export async function inspectUsbDrives(): Promise<UsbInspectionReport> {
  if (!isTauriRuntime()) {
    return {
      dry_run: false,
      bootable_count: 0,
      summary: "No USB pendrive attached.",
      drives: [],
    };
  }
  return invoke<UsbInspectionReport>("inspect_usb_drives_cmd");
}

export async function bootFromUsbNext(usbId: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] Armed UEFI BootNext for USB '${usbId}'. Next reboot launches straight into the pendrive installer.`;
  }
  return invoke<string>("boot_from_usb_cmd", { usbId });
}

export async function detectRufus(): Promise<RufusStatus> {
  if (!isTauriRuntime()) {
    return {
      installed: false,
      exe_path: null,
      platform_supported: true,
      winget_available: true,
      license_note:
        "OS-Bridge Built-In USB Maker handles FAT32 GPT flashing natively under MIT.",
      message:
        "Use OS-Bridge's built-in 1-click USB Flasher right inside Step 2.",
    };
  }
  return invoke<RufusStatus>("detect_rufus_cmd");
}

export async function launchRufus(isoPath?: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] OS-Bridge USB Maker ready with ${isoPath || "selected ISO"} (GPT FAT32 UEFI).`;
  }
  return invoke<string>("launch_rufus_cmd", { isoPath: isoPath || null });
}

export async function installRufusViaWinget(): Promise<string> {
  if (!isTauriRuntime()) {
    return "[Preview] OS-Bridge USB Maker helper ready.";
  }
  return invoke<string>("install_rufus_winget_cmd");
}

export async function bundleOsBridgeOnUsb(usbId: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] Copied OS-Bridge auto-attach bundle (attach-linux.sh + Wi-Fi/BT keys) onto ${usbId}.`;
  }
  return invoke<string>("bundle_os_bridge_on_usb_cmd", { usbId });
}

export async function inspectDiskLayout(targetDrive?: string): Promise<DiskLayoutReport> {
  if (!isTauriRuntime()) {
    return {
      dry_run: false,
      disk_name: "System NVMe SSD",
      total_gb: 512,
      resizable_drive: targetDrive || "C:",
      resizable_volumes: ["C:"],
      current_drive_gb: 496,
      free_gb: 256,
      min_drive_gb: 240,
      max_shrinkable_gb: 256,
      recommended_linux_gb: 60,
      bitlocker: {
        protection_on: false,
        status_label: "BitLocker Off",
        detail: "Open in desktop app to inspect live BitLocker status.",
      },
      shrink_blocker: null,
      gates_passed: true,
      gates: [],
      current_segments: [],
      all_disks: [],
      summary: "Open in desktop app to inspect real physical disks.",
    };
  }
  return invoke<DiskLayoutReport>("inspect_disk_layout_cmd", {
    targetDrive: targetDrive || null,
  });
}

export async function checkAdminStatus(): Promise<AdminStatus> {
  if (!isTauriRuntime()) {
    return {
      is_admin: false,
      dry_run: false,
      message: "Run desktop app as Administrator for startup and disk actions.",
    };
  }
  return invoke<AdminStatus>("check_admin_cmd");
}

export async function relaunchAsAdmin(): Promise<string> {
  if (!isTauriRuntime()) {
    return "Open Windows app to elevate.";
  }
  return invoke<string>("relaunch_as_admin_cmd");
}

export async function unblockShrinkSpace(targetDrive?: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] Cleared NTFS journal blocker on ${targetDrive || "C:"}; full free SSD space is now available to shrink.`;
  }
  return invoke<string>("unblock_shrink_space_cmd", {
    targetDrive: targetDrive || null,
  });
}

export async function formatUsbForLinux(
  usbId: string,
  confirmPhrase: string
): Promise<string> {
  if (!isTauriRuntime()) {
    return `Formatted ${usbId} to FAT32 Linux USB cleanly.`;
  }
  return invoke<string>("format_usb_for_linux_cmd", { usbId, confirmPhrase });
}

export async function flashIsoToUsb(
  usbId: string,
  isoPath: string,
  confirmPhrase: string
): Promise<string> {
  if (!isTauriRuntime()) {
    return `Flashed ${isoPath} onto ${usbId} with OS-Bridge inside.`;
  }
  return invoke<string>("flash_iso_to_usb_cmd", { usbId, isoPath, confirmPhrase });
}

export async function getBitLockerKey(): Promise<string> {
  if (!isTauriRuntime()) {
    return "Run desktop app to check live BitLocker recovery key.";
  }
  return invoke<string>("get_bitlocker_key_cmd");
}

export async function suspendBitLocker(): Promise<string> {
  if (!isTauriRuntime()) {
    return "Run desktop app to pause BitLocker safely.";
  }
  return invoke<string>("suspend_bitlocker_cmd");
}

export async function listDistroCatalog(): Promise<DistroCatalogItem[]> {
  if (!isTauriRuntime()) {
    return [
      {
        id: "ryoku",
        name: "Ryoku Linux",
        tagline: "Modern Wayland desktop built on Arch / NixOS",
        icon: "ryoku",
        family: "linux",
        official_page: "https://ryoku.dev",
        direct_iso_url: "api:github:Ryoku-dev/Ryoku-on-NixOS",
        recommended_filename: "ryoku-linux-x86_64.iso",
        size_hint: "~2.8 GB ISO",
      },
    ];
  }
  return invoke<DistroCatalogItem[]>("list_distro_catalog_cmd");
}

export async function findExistingIso(distroId: string): Promise<ExistingIsoInfo | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ExistingIsoInfo | null>("find_existing_iso_cmd", { distroId });
}

export async function downloadDistroIso(
  distroId: string,
  customUrl?: string
): Promise<string> {
  if (!isTauriRuntime()) {
    return `Started ISO download for ${distroId}`;
  }
  return invoke<string>("download_distro_iso_cmd", {
    distroId,
    customUrl: customUrl || null,
  });
}

export async function cancelIsoDownload(): Promise<void> {
  if (isTauriRuntime()) {
    return invoke("cancel_iso_download_cmd");
  }
}

export async function previewShrinkPlan(
  freeSpaceGb: number,
  targetDrive?: string
): Promise<ShrinkPreviewPlan> {
  if (!isTauriRuntime()) {
    const layout = await inspectDiskLayout(targetDrive);
    const afterWin = Math.round((layout.current_drive_gb - freeSpaceGb) * 10) / 10;
    return {
      dry_run: false,
      target_shrink_gb: freeSpaceGb,
      windows_after_gb: afterWin,
      before_segments: layout.current_segments,
      after_segments: [
        { label: "EFI System", kind: "efi", size_gb: 0.5, percent: 0.1, locked: true },
        { label: `Current OS (${targetDrive || "C:"})`, kind: "windows", size_gb: afterWin, percent: (afterWin / 512) * 100, locked: false },
        { label: "Free Space for New OS", kind: "free_new", size_gb: freeSpaceGb, percent: (freeSpaceGb / 512) * 100, locked: false },
        { label: "Recovery", kind: "recovery", size_gb: 15.5, percent: 3.0, locked: true },
      ],
      gates_passed: true,
      gates: layout.gates,
      can_apply: true,
      message: `${targetDrive || "C:"} becomes ${afterWin} GB and reserves ${freeSpaceGb} GB unallocated space.`,
    };
  }
  return invoke<ShrinkPreviewPlan>("preview_shrink_cmd", {
    targetDrive: targetDrive || null,
    freeSpaceGb,
  });
}

export async function executeSafeShrink(
  freeSpaceGb: number,
  confirmPhrase: string,
  targetDrive?: string
): Promise<ShrinkPreviewPlan> {
  if (!isTauriRuntime()) {
    const plan = await previewShrinkPlan(freeSpaceGb, targetDrive);
    return {
      ...plan,
      message: `Validated 7 gates cleanly! Simulated reserving ${freeSpaceGb} GB.`,
    };
  }
  return invoke<ShrinkPreviewPlan>("execute_safe_shrink_cmd", {
    targetDrive: targetDrive || null,
    freeSpaceGb,
    confirmPhrase,
  });
}

export async function getConnectivityState(): Promise<LiveConnectivityState> {
  if (!isTauriRuntime()) {
    return {
      dry_run: true,
      scan_duration_ms: 6,
      wifi_adapter_name: "Intel Wi-Fi 6E AX211 (Preview)",
      wifi_enabled: true,
      connected_ssid: "Home-5G",
      wifi_networks: [
        {
          ssid: "Home-5G",
          signal_percent: 94,
          security: "WPA2-Personal",
          connected: true,
          saved: true,
          band: "5 GHz",
        },
        {
          ssid: "Studio-Mesh",
          signal_percent: 78,
          security: "WPA3-Personal",
          connected: false,
          saved: true,
          band: "5 GHz",
        },
      ],
      bluetooth_enabled: true,
      bluetooth_devices: [
        {
          name: "Logitech MX Master 3S",
          address_or_id: "aa:bb:cc:dd:ee:01",
          kind: "mouse",
          status: "Ready / Active",
          connected: true,
          synced_cross_os: true,
        },
        {
          name: "Sony WH-1000XM5",
          address_or_id: "aa:bb:cc:dd:ee:02",
          kind: "audio",
          status: "Paired",
          connected: false,
          synced_cross_os: false,
        },
      ],
      summary: "Wi-Fi: Home-5G • 2 network(s) nearby • Bluetooth: 1/2 connected",
    };
  }
  return invoke<LiveConnectivityState>("get_connectivity_state_cmd");
}

export async function connectWifi(ssid: string, password?: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] Connected to Wi-Fi '${ssid}' and queued profile sync.`;
  }
  return invoke<string>("connect_wifi_cmd", { ssid, password: password || null });
}

export async function connectBluetooth(nameOrId: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `[Preview] Connected Bluetooth device '${nameOrId}' cleanly.`;
  }
  return invoke<string>("connect_bluetooth_cmd", { nameOrId });
}
