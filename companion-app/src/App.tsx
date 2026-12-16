import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ArrowRight,
  Bluetooth,
  CheckCircle2,
  Keyboard,
  Layers,
  PauseCircle,
  Play,
  Power,
  RotateCcw,
  Usb,
  Wifi,
  Wrench,
  X,
} from "lucide-react";
import {
  ControlCenterDrawer,
  type ControlCenterTab,
} from "./components/ControlCenterDrawer";
import { ExplainerModal } from "./components/ExplainerModal";
import { OsIcon3D } from "./components/OsIcon3D";
import { OsInstallerModal } from "./components/OsInstallerModal";
import { SettingsModal } from "./components/SettingsModal";
import { SupportModal } from "./components/SupportModal";
import { TitleBar } from "./components/TitleBar";
import { TrayPopover } from "./components/TrayPopover";
import { DONATION_CONFIG } from "./config/donations";
import {
  bootFromUsbNext,
  checkUpdates,
  clearHibernatedFlag,
  deactivateOsBridge,
  dismissNotice,
  getBluetoothReport,
  getConnectivityState,
  getLinuxAttachCommand,
  getOsManagerState,
  getSwitcherOverview,
  getWifiReport,
  inspectUsbDrives,
  installEfi,
  isTauriRuntime,
  prepareUsbInstaller,
  purgeQuarantinedOs,
  quarantineOs,
  reactivateOsBridge,
  rebootToBios,
  restoreQuarantinedOs,
  rollbackUpdate,
  runGuardFix,
  saveBridgeConfig,
  setWifiSyncEnabled,
  simulateBootInto,
  stageAbUpdate,
  switchOs,
  syncBluetoothKeys,
  syncWifiProfiles,
  upsertOsEntry,
} from "./lib/tauri";
import type {
  BluetoothSyncReport,
  BridgeConfig,
  LiveConnectivityState,
  OsEntry,
  OsManagerState,
  SwitcherOverview,
  SwitchMode,
  UpdateCheckReport,
  UsbInspectionReport,
  WifiSyncReport,
} from "./types/bridge";

export function App() {
  const isTrayPopover =
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("view") === "tray";

  if (isTrayPopover) {
    return <TrayPopover />;
  }

  return <MacOsStyleSwitcher />;
}

function MacOsStyleSwitcher() {
  const [overview, setOverview] = useState<SwitcherOverview | null>(null);
  const [btReport, setBtReport] = useState<BluetoothSyncReport | null>(null);
  const [wifiReport, setWifiReport] = useState<WifiSyncReport | null>(null);
  const [updateReport, setUpdateReport] = useState<UpdateCheckReport | null>(null);
  const [osManager, setOsManager] = useState<OsManagerState | null>(null);
  const [usbReport, setUsbReport] = useState<UsbInspectionReport | null>(null);
  const [connectivity, setConnectivity] = useState<LiveConnectivityState | null>(null);
  const [linuxAttachCmd, setLinuxAttachCmd] = useState<string>("");
  const [selectedId, setSelectedId] = useState<string>("");
  const [busy, setBusy] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [explainerOpen, setExplainerOpen] = useState(false);
  const [installerOpen, setInstallerOpen] = useState(false);
  const [installerInitialStep, setInstallerInitialStep] = useState<1 | 2 | 3 | 4>(1);
  const [ccOpen, setCcOpen] = useState(false);
  const [ccTab, setCcTab] = useState<ControlCenterTab>("wifi");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [supportOpen, setSupportOpen] = useState(false);
  const [feedback, setFeedback] = useState<{
    message: string;
    targetOs?: string;
  } | null>(null);

  const refreshAll = useCallback(async () => {
    try {
      // Phase 1: Immediately load core OS list without waiting on wireless/USB scans
      const ov = await getSwitcherOverview();
      setOverview(ov);
      setSelectedId((prev) => {
        const stillValid = ov.config.entries.some(
          (e) =>
            e.id.toLowerCase() === prev.toLowerCase() &&
            e.id.toLowerCase() !== ov.current_os.toLowerCase()
        );
        return stillValid ? prev : ov.default_target_os;
      });

      // Phase 2: Stream wireless, Bluetooth, USB, and update status asynchronously
      void Promise.allSettled([
        getBluetoothReport().then(setBtReport),
        getWifiReport().then(setWifiReport),
        getLinuxAttachCommand().then(setLinuxAttachCmd),
        checkUpdates("github").then(setUpdateReport),
        getOsManagerState().then(setOsManager),
        inspectUsbDrives().then(setUsbReport),
        getConnectivityState().then(setConnectivity),
      ]);
    } catch (err) {
      setFeedback({ message: `Could not load system info: ${String(err)}` });
    }
  }, []);

  useEffect(() => {
    void refreshAll();
    const usbPoll = setInterval(() => {
      void inspectUsbDrives()
        .then(setUsbReport)
        .catch(() => {});
    }, 4500);
    return () => clearInterval(usbPoll);
  }, [refreshAll]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlistenSupport = listen("open-support-modal", () => setSupportOpen(true));
    const unlistenTab = listen("navigate-tab", () => setSettingsOpen(true));
    const unlistenRefresh = listen("os-bridge-refresh", () => void refreshAll());
    return () => {
      void unlistenSupport.then((fn) => fn());
      void unlistenTab.then((fn) => fn());
      void unlistenRefresh.then((fn) => fn());
    };
  }, [refreshAll]);

  const toggleFullscreen = useCallback(async () => {
    if (isTauriRuntime()) {
      const win = getCurrentWindow();
      const current = await win.isFullscreen();
      await win.setFullscreen(!current);
      setIsFullscreen(!current);
    } else {
      setIsFullscreen((prev) => !prev);
    }
  }, []);

  const otherEntries =
    overview?.config.entries.filter(
      (e) => e.id.toLowerCase() !== overview.current_os.toLowerCase()
    ) ?? [];

  const activeEntry = overview?.config.entries.find(
    (e) => e.id.toLowerCase() === overview.current_os.toLowerCase()
  );

  const selectedEntry =
    otherEntries.find(
      (e) => e.id.toLowerCase() === selectedId.toLowerCase()
    ) ?? otherEntries[0];

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "F11") {
      e.preventDefault();
      void toggleFullscreen();
      return;
    }
    if (settingsOpen || supportOpen || explainerOpen || otherEntries.length === 0) {
      return;
    }
    const idx = otherEntries.findIndex(
      (entry) => entry.id.toLowerCase() === (selectedEntry?.id ?? "").toLowerCase()
    );
    if (e.key === "ArrowRight" || e.key === "ArrowDown") {
      e.preventDefault();
      const next = otherEntries[(idx + 1) % otherEntries.length];
      if (next) setSelectedId(next.id);
    } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
      e.preventDefault();
      const prev =
        otherEntries[(idx - 1 + otherEntries.length) % otherEntries.length];
      if (prev) setSelectedId(prev.id);
    } else if (e.key === "Enter" && selectedEntry && overview) {
      e.preventDefault();
      void handleSwitch(selectedEntry.id, overview.recommended_mode);
    }
  };

  const handleSwitch = async (targetOs: string, mode: SwitchMode) => {
    setBusy(true);
    try {
      const res = await switchOs(targetOs, mode);
      await refreshAll();
      setFeedback({ message: res.message, targetOs: res.target_os });
    } catch (err) {
      setFeedback({ message: String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handlePreviewBoot = async (osId: string) => {
    await simulateBootInto(osId);
    setFeedback(null);
    await refreshAll();
  };

  const handleFixNotice = async (guardId: string) => {
    const res = await runGuardFix(guardId);
    await refreshAll();
    setFeedback({ message: res.message });
  };

  const handleDismissNotice = async (noticeId: string) => {
    await dismissNotice(noticeId);
    await refreshAll();
  };

  const handleSaveConfig = async (cfg: BridgeConfig) => {
    await saveBridgeConfig(cfg);
    await refreshAll();
    setFeedback({ message: "Startup settings saved." });
  };

  const handleUpsertEntry = async (entry: OsEntry) => {
    await upsertOsEntry(entry);
    await refreshAll();
    setFeedback({ message: `Added ${entry.name}.` });
  };

  const handleSyncBt = async () => {
    const next = await syncBluetoothKeys();
    setBtReport(next);
    setFeedback({ message: next.summary });
  };

  const handleToggleWifiSync = async (enabled: boolean) => {
    const next = await setWifiSyncEnabled(enabled);
    setWifiReport(next);
    await refreshAll();
  };

  const handleSyncWifi = async () => {
    const next = await syncWifiProfiles();
    setWifiReport(next);
    setFeedback({ message: next.summary });
  };

  const handleInstallEfi = async () => {
    await installEfi();
    await refreshAll();
    setFeedback({ message: "Bootloader verified and backup saved." });
  };

  const handleDeactivate = async () => {
    await deactivateOsBridge();
    await refreshAll();
    setFeedback({
      message: "OS-Bridge paused cleanly. Original startup restored with zero data loss.",
    });
  };

  const handleReactivate = async () => {
    await reactivateOsBridge();
    await refreshAll();
    setFeedback({ message: "OS-Bridge reactivated with all your saved OSes & settings." });
  };

  const handleRebootBios = async () => {
    const msg = await rebootToBios();
    setFeedback({ message: msg });
  };

  const handleCheckUpdates = async (channel: "github" | "usb") => {
    const res = await checkUpdates(channel);
    setUpdateReport(res);
  };

  const handleStageUpdate = async (
    source: string,
    version: string,
    sha?: string | null
  ) => {
    const res = await stageAbUpdate(source, version, sha);
    setUpdateReport(res);
    await refreshAll();
    setFeedback({ message: res.message });
  };

  const handleRollbackUpdate = async () => {
    const res = await rollbackUpdate();
    setUpdateReport(res);
    await refreshAll();
    setFeedback({ message: res.message });
  };

  const handleQuarantineOs = async (osId: string) => {
    try {
      await quarantineOs(osId);
      await refreshAll();
      setFeedback({ message: `Moved '${osId}' to safe quarantine (1-click undo available).` });
    } catch (err) {
      setFeedback({ message: String(err) });
    }
  };

  const handleRestoreQuarantinedOs = async (osId: string) => {
    await restoreQuarantinedOs(osId);
    await refreshAll();
    setFeedback({ message: `Restored '${osId}' cleanly.` });
  };

  const handlePurgeQuarantinedOs = async (osId: string, confirmText: string) => {
    try {
      await purgeQuarantinedOs(osId, confirmText);
      await refreshAll();
      setFeedback({ message: `Removed '${osId}' from EFI boot list.` });
    } catch (err) {
      setFeedback({ message: String(err) });
    }
  };

  const fixCount =
    overview?.action_notices.filter((n) => n.severity === "fix").length ?? 0;

  return (
    <div
      tabIndex={0}
      onKeyDown={handleKeyDown}
      className="macos-wallpaper relative flex h-screen flex-col overflow-hidden text-slate-100 outline-none"
    >
      {/* macOS Mesh Ambient Wallpaper Glow */}
      <div
        aria-hidden="true"
        className="animate-ambient-drift pointer-events-none absolute -top-36 left-1/4 h-[440px] w-[440px] rounded-full bg-sky-500/20 blur-[125px]"
      />
      <div
        aria-hidden="true"
        className="animate-ambient-drift pointer-events-none absolute -bottom-36 right-1/4 h-[400px] w-[400px] rounded-full bg-violet-500/16 blur-[125px]"
      />

      <TitleBar
        issueCount={fixCount}
        deactivated={Boolean(overview?.efi_status.deactivated)}
        isFullscreen={isFullscreen}
        onToggleFullscreen={() => void toggleFullscreen()}
        onOpenExplainer={() => setExplainerOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenSupport={() => setSupportOpen(true)}
      />

      <main
        className={`relative z-10 mx-auto flex w-full flex-1 flex-col justify-center overflow-y-auto px-6 py-5 transition-all duration-300 ${
          isFullscreen ? "max-w-4xl" : "max-w-2xl"
        }`}
      >
        {!overview ? (
          <div className="my-auto text-center text-sm text-slate-400">
            Checking your operating systems...
          </div>
        ) : (
          <div className="space-y-5">
            {/* Paused Banner (if user deactivated OS-Bridge) */}
            {overview.efi_status.deactivated && (
              <div className="animate-soft-reveal flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-200 backdrop-blur-xl">
                <span>
                  OS-Bridge is paused (your original startup bootloader is active, and all your OSes and settings are preserved).
                </span>
                <button
                  type="button"
                  onClick={handleReactivate}
                  className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500 px-3.5 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-emerald-400"
                >
                  <Play className="h-3 w-3" />
                  Reactivate
                </button>
              </div>
            )}

            {/* Active OS Header with macOS Squircle */}
            <section className="animate-soft-reveal flex items-center gap-4">
              <OsIcon3D
                icon={activeEntry?.icon ?? "linux"}
                osId={overview.current_os}
                size={isFullscreen ? 76 : 64}
                active
              />
              <div>
                <div className="text-[11px] font-medium uppercase tracking-wider text-sky-400">
                  Running Now
                </div>
                <h1 className="text-xl font-bold tracking-tight text-white sm:text-2xl">
                  {overview.current_os_name}
                </h1>
                <p className="text-xs text-slate-400">
                  Select an OS squircle below to switch—or boot straight into Linux at power-on with zero Windows RAM.
                </p>
              </div>
            </section>

            {/* macOS Apple-Boot-Picker Squircle OS Cards */}
            {otherEntries.length > 0 ? (
              <section
                aria-label="Available operating systems to switch to"
                className={`grid gap-3.5 ${
                  isFullscreen ? "sm:grid-cols-3" : "sm:grid-cols-2"
                }`}
              >
                {otherEntries.map((entry, idx) => {
                const isSelected = selectedEntry?.id === entry.id;
                const isHibernated = overview.config.hibernated_os.some(
                  (h) => h.toLowerCase() === entry.id.toLowerCase()
                );
                const isNextBoot =
                  overview.config.next_boot?.toLowerCase() ===
                  entry.id.toLowerCase();

                return (
                  <button
                    key={entry.id}
                    type="button"
                    aria-pressed={isSelected}
                    aria-label={`Select ${entry.name}`}
                    onClick={() => setSelectedId(entry.id)}
                    style={{ animationDelay: `${idx * 45}ms` }}
                    className={`liquid-glass-card animate-soft-reveal group flex flex-col items-center justify-center rounded-3xl border p-5 text-center transition-all duration-300 ease-out focus:outline-none focus:ring-2 focus:ring-sky-400 ${
                      isSelected
                        ? "-translate-y-1 border-white/30 bg-white/[0.11] shadow-2xl shadow-sky-500/20"
                        : "border-white/[0.12] hover:-translate-y-0.5 hover:border-white/25"
                    }`}
                  >
                    <OsIcon3D
                      icon={entry.icon}
                      osId={entry.id}
                      size={isFullscreen ? 104 : 88}
                      active={isSelected}
                    />

                    <div className="mt-3.5 text-sm font-semibold tracking-tight text-white">
                      {entry.name}
                    </div>

                    <div className="mt-1 flex items-center gap-1.5">
                      {isHibernated ? (
                        <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/20 px-2.5 py-0.5 text-[10px] font-medium text-amber-300">
                          <PauseCircle className="h-3 w-3" />
                          Apps Paused
                        </span>
                      ) : isNextBoot ? (
                        <span className="rounded-full bg-emerald-500/20 px-2.5 py-0.5 text-[10px] font-medium text-emerald-300">
                          Starting Next
                        </span>
                      ) : (
                        <span className="text-[11px] text-slate-400">
                          Ready to boot
                        </span>
                      )}
                    </div>
                  </button>
                );
              })}
              </section>
            ) : (
              <section className="liquid-glass-card animate-soft-reveal rounded-3xl border border-white/15 p-5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      Ready to Add Ubuntu, CachyOS, or Fedora Alongside {overview.current_os_name}
                    </div>
                    <p className="mt-1 text-xs text-slate-300">
                      Only {overview.current_os_name} is installed right now. Once you install a second OS, its big squircle icon appears right here for 1-click switching!
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      setInstallerInitialStep(3);
                      setInstallerOpen(true);
                    }}
                    className="rounded-full bg-sky-500 px-4 py-2 text-xs font-semibold text-slate-950 shadow-lg shadow-sky-500/20 hover:bg-sky-400"
                  >
                    Start Guided Install &amp; Partition
                  </button>
                </div>
              </section>
            )}

            {/* macOS Liquid Glass Action Pill Bar */}
            {selectedEntry && (
              <section className="liquid-glass animate-soft-reveal rounded-3xl border border-white/[0.14] p-4">
                <div className="space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="text-sm font-semibold text-white">
                      Switch to {selectedEntry.name}
                    </div>
                    {overview.config.hibernated_os.some(
                      (h) => h.toLowerCase() === selectedEntry.id.toLowerCase()
                    ) && (
                      <button
                        type="button"
                        onClick={async () => {
                          await clearHibernatedFlag(selectedEntry.id);
                          await refreshAll();
                        }}
                        className="text-[11px] text-slate-400 underline hover:text-amber-300"
                      >
                        Discard paused apps
                      </button>
                    )}
                  </div>

                  <p className="text-xs leading-relaxed text-slate-300">
                    {overview.can_hibernate_now
                      ? `Keep Apps Open saves ${overview.current_os_name} and wakes into ${selectedEntry.name}—or Restart & Switch closes everything cleanly (0 MB RAM left open).`
                      : overview.hibernate_reason}
                  </p>

                  <div className="flex flex-wrap items-center gap-2.5">
                    {overview.can_hibernate_now ? (
                      <>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() =>
                            handleSwitch(selectedEntry.id, "hibernate")
                          }
                          className="inline-flex flex-1 items-center justify-center gap-2 rounded-full bg-sky-500 px-5 py-2.5 text-sm font-semibold text-slate-950 shadow-lg shadow-sky-500/25 transition-all duration-200 hover:bg-sky-400 active:scale-[0.98] disabled:opacity-60"
                        >
                          <Layers className="h-4 w-4" />
                          Switch &amp; Keep Apps Open
                          <ArrowRight className="h-4 w-4" />
                        </button>

                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => handleSwitch(selectedEntry.id, "reboot")}
                          className="inline-flex items-center justify-center gap-1.5 rounded-full border border-white/15 bg-white/[0.05] px-4 py-2.5 text-xs font-medium text-white transition hover:bg-white/[0.1] disabled:opacity-60"
                        >
                          <Power className="h-3.5 w-3.5 text-emerald-400" />
                          Restart (Zero RAM)
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => handleSwitch(selectedEntry.id, "reboot")}
                        className="inline-flex flex-1 items-center justify-center gap-2 rounded-full bg-sky-500 px-5 py-2.5 text-sm font-semibold text-slate-950 shadow-lg shadow-sky-500/25 transition-all duration-200 hover:bg-sky-400 active:scale-[0.98] disabled:opacity-60"
                      >
                        <RotateCcw className="h-4 w-4" />
                        Restart &amp; Switch to {selectedEntry.name}
                        <ArrowRight className="h-4 w-4" />
                      </button>
                    )}
                  </div>
                </div>
              </section>
            )}

            {/* Live Wi-Fi, Bluetooth, Peripherals & USB Liquid Glass Strip */}
            <section
              aria-label="Hardware and USB readiness"
              className="grid grid-cols-2 gap-2.5 sm:grid-cols-4"
            >
              <button
                type="button"
                onClick={() => {
                  setCcTab("wifi");
                  setCcOpen(true);
                }}
                title="Connect Wi-Fi or sync saved networks across Windows & Linux"
                className="liquid-glass-pill group flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-sky-400/50"
              >
                <div className="relative flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-sky-500/20 text-sky-300">
                  <Wifi className="h-3.5 w-3.5" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-semibold text-white">Wi-Fi</div>
                  <div className="truncate text-[10px] text-slate-300">
                    {connectivity?.connected_ssid
                      ? connectivity.connected_ssid
                      : wifiReport
                      ? `${wifiReport.profiles.length} Sync`
                      : "Scan & Connect"}
                  </div>
                </div>
              </button>

              <button
                type="button"
                onClick={() => {
                  setCcTab("bluetooth");
                  setCcOpen(true);
                }}
                title="Connect Bluetooth devices & sync keys across OSes"
                className="liquid-glass-pill group flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-indigo-400/50"
              >
                <div className="relative flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-indigo-500/20 text-indigo-300">
                  <Bluetooth className="h-3.5 w-3.5" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-semibold text-white">Bluetooth</div>
                  <div className="truncate text-[10px] text-slate-300">
                    {connectivity
                      ? `${connectivity.bluetooth_devices.length} Devices`
                      : btReport
                      ? `${btReport.synced_count}/${btReport.total_count} Paired`
                      : "Detecting..."}
                  </div>
                </div>
              </button>

              <button
                type="button"
                onClick={() => {
                  setCcTab("hardware");
                  setCcOpen(true);
                }}
                title="View auto-detected keyboards, mice, trackpads & docks"
                className="liquid-glass-pill group flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-emerald-400/50"
              >
                <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-emerald-500/20 text-emerald-300">
                  <Keyboard className="h-3.5 w-3.5" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-semibold text-white">Keys &amp; Mouse</div>
                  <div className="truncate text-[10px] text-emerald-300">
                    {(overview.peripherals.detected_devices?.length ?? 0) > 0
                      ? `${overview.peripherals.detected_devices?.length} Auto-Detected`
                      : overview.peripherals.all_ready
                      ? "25ms Ready"
                      : "Check Needed"}
                  </div>
                </div>
              </button>

              <button
                type="button"
                onClick={() => {
                  setInstallerInitialStep((usbReport?.drives.length ?? 0) > 0 ? 2 : 1);
                  setInstallerOpen(true);
                }}
                title="Detect bootable USB pendrives, open Rufus, or safely partition disk"
                className={`liquid-glass-pill group flex items-center gap-2.5 rounded-2xl border px-3 py-2 text-left transition ${
                  (usbReport?.bootable_count ?? 0) > 0
                    ? "border-emerald-400/40 hover:border-emerald-300"
                    : "border-white/15 hover:border-sky-400/50"
                }`}
              >
                <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-amber-500/20 text-amber-300">
                  <Usb className="h-3.5 w-3.5" />
                </div>
                <div className="min-w-0">
                  <div className="text-[11px] font-semibold text-white">USB / Install</div>
                  <div className="truncate text-[10px] text-slate-300">
                    {(usbReport?.bootable_count ?? 0) > 0
                      ? `${usbReport?.bootable_count} USB Ready`
                      : "Rufus & Partition"}
                  </div>
                </div>
              </button>
            </section>

            {/* Attached USB Pendrive Inspector & Guided Next Steps */}
            {usbReport && usbReport.drives.length > 0 && (
              <section className="space-y-2.5">
                {usbReport.drives.map((usb) => (
                  <div
                    key={usb.id}
                    className="liquid-glass animate-soft-reveal rounded-3xl border border-emerald-400/35 p-4 space-y-2.5"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div>
                        <div className="flex flex-wrap items-center gap-2 text-xs font-bold text-white">
                          <Usb className="h-4 w-4 text-emerald-400" />
                          <span>{usb.guide_title}</span>
                          {usb.uefi_bootable && (
                            <span className="rounded-full bg-emerald-500/20 px-2.5 py-0.5 text-[10px] font-semibold text-emerald-300">
                              UEFI Bootable Ready ✓
                            </span>
                          )}
                        </div>
                        <div className="mt-1 text-[11px] text-sky-300">
                          {usb.size_gb.toFixed(1)} GB • {usb.partition_style} • {usb.partitions_summary}
                        </div>
                      </div>
                    </div>

                    <ul className="space-y-1 text-xs text-slate-200">
                      {usb.guide_steps.map((stepText) => (
                        <li key={stepText} className="leading-relaxed">
                          {stepText}
                        </li>
                      ))}
                    </ul>

                    {usb.legacy_warning && (
                      <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                        {usb.legacy_warning}
                      </div>
                    )}

                    <div className="flex flex-wrap gap-2 pt-1">
                      {usb.uefi_bootable && (
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              const msg = await bootFromUsbNext(usb.id);
                              setFeedback({ message: msg });
                            } catch (e) {
                              setFeedback({ message: String(e) });
                            }
                          }}
                          className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
                        >
                          <Power className="h-3.5 w-3.5" />
                          Boot Pendrive Next
                        </button>
                      )}

                      <button
                        type="button"
                        onClick={() => {
                          setInstallerInitialStep(2);
                          setInstallerOpen(true);
                        }}
                        className="rounded-full bg-sky-500/20 px-3.5 py-1.5 text-xs font-semibold text-sky-200 ring-1 ring-sky-400/35 hover:bg-sky-500/30"
                      >
                        Open Rufus &amp; USB Tools
                      </button>

                      <button
                        type="button"
                        onClick={() => {
                          setInstallerInitialStep(3);
                          setInstallerOpen(true);
                        }}
                        className="rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-white/15"
                      >
                        Auto-Partition Disk Space
                      </button>
                    </div>
                  </div>
                ))}
              </section>
            )}

            {/* Quiet Feedback & Dismissible Alerts */}
            {(feedback || overview.action_notices.length > 0) && (
              <div className="space-y-2">
                {feedback && (
                  <div className="animate-soft-reveal flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-200">
                    <span className="flex items-center gap-2">
                      <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                      {feedback.message}
                    </span>
                    <div className="flex items-center gap-2">
                      {overview.dry_run && feedback.targetOs && (
                        <button
                          type="button"
                          onClick={() => handlePreviewBoot(feedback.targetOs!)}
                          className="inline-flex items-center gap-1 rounded-full bg-emerald-500/20 px-3 py-1 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/30"
                        >
                          <Play className="h-3 w-3" />
                          Preview in {feedback.targetOs}
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setFeedback(null)}
                        aria-label="Dismiss message"
                        className="rounded-full p-0.5 text-emerald-300/70 hover:text-white"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                )}

                {overview.action_notices.map((notice) => (
                  <div
                    key={notice.id}
                    className={`animate-soft-reveal flex items-center justify-between gap-3 rounded-2xl border px-4 py-2.5 text-xs ${
                      notice.severity === "fix"
                        ? "border-amber-500/35 bg-amber-500/10 text-amber-200"
                        : "border-white/10 bg-white/[0.03] text-slate-300"
                    }`}
                  >
                    <span>{notice.message}</span>
                    <div className="flex shrink-0 items-center gap-1.5">
                      {notice.action_label && (
                        <button
                          type="button"
                          onClick={() => handleFixNotice(notice.id)}
                          className="inline-flex items-center gap-1 rounded-full bg-amber-400 px-3 py-1 text-[11px] font-semibold text-slate-950 hover:bg-amber-300"
                        >
                          <Wrench className="h-3 w-3" />
                          {notice.action_label}
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => handleDismissNotice(notice.id)}
                        title="Don't show again"
                        aria-label="Dismiss notice"
                        className="rounded-full p-1 text-slate-400 hover:bg-white/10 hover:text-white"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* Quiet Minimalist Attribution Strip */}
            <div className="pt-1 text-center text-[11px] text-slate-500">
              {DONATION_CONFIG.originBadge} •{" "}
              <button
                type="button"
                onClick={() => setSupportOpen(true)}
                className="text-slate-400 hover:text-white"
              >
                {DONATION_CONFIG.developerName}
              </button>
            </div>
          </div>
        )}
      </main>

      <ExplainerModal
        open={explainerOpen}
        onClose={() => setExplainerOpen(false)}
        onOpenInstaller={() => {
          setInstallerInitialStep(1);
          setInstallerOpen(true);
        }}
      />

      <ControlCenterDrawer
        open={ccOpen}
        initialTab={ccTab}
        onClose={() => setCcOpen(false)}
        connectivity={connectivity}
        peripherals={overview?.peripherals ?? null}
        onRefresh={refreshAll}
        onSyncWifi={handleSyncWifi}
        onSyncBluetooth={handleSyncBt}
      />

      <OsInstallerModal
        open={installerOpen}
        initialStep={installerInitialStep}
        onClose={() => {
          setInstallerOpen(false);
          void refreshAll();
        }}
      />

      {overview && (
        <SettingsModal
          open={settingsOpen}
          onClose={() => setSettingsOpen(false)}
          config={overview.config}
          guards={overview.guards}
          btReport={btReport}
          wifiReport={wifiReport}
          efiStatus={overview.efi_status}
          firmware={overview.firmware}
          peripherals={overview.peripherals}
          linuxAttachCmd={linuxAttachCmd}
          currentOs={overview.current_os}
          updateReport={updateReport}
          osManager={osManager}
          onOpenInstaller={() => {
            setSettingsOpen(false);
            setInstallerOpen(true);
          }}
          onSaveConfig={handleSaveConfig}
          onUpsertEntry={handleUpsertEntry}
          onFixGuard={handleFixNotice}
          onSyncBluetooth={handleSyncBt}
          onToggleWifiSync={handleToggleWifiSync}
          onSyncWifi={handleSyncWifi}
          onInstallEfi={handleInstallEfi}
          onDeactivate={handleDeactivate}
          onReactivate={handleReactivate}
          onRebootBios={handleRebootBios}
          onCheckUpdates={handleCheckUpdates}
          onStageUpdate={handleStageUpdate}
          onRollbackUpdate={handleRollbackUpdate}
          onQuarantineOs={handleQuarantineOs}
          onRestoreQuarantinedOs={handleRestoreQuarantinedOs}
          onPurgeQuarantinedOs={handlePurgeQuarantinedOs}
          onPrepareUsbInstall={prepareUsbInstaller}
          onOpenSupport={() => {
            setSettingsOpen(false);
            setSupportOpen(true);
          }}
        />
      )}

      <SupportModal open={supportOpen} onClose={() => setSupportOpen(false)} />
    </div>
  );
}

export default App;
