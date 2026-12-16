import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ArrowRight,
  Bluetooth,
  CheckCircle2,
  HardDrive,
  Keyboard,
  Layers,
  PauseCircle,
  Play,
  Power,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sparkles,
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
import { SameOsPopup } from "./components/SameOsPopup";
import { SettingsModal } from "./components/SettingsModal";
import { SupportModal } from "./components/SupportModal";
import { TitleBar } from "./components/TitleBar";
import { TrayPopover } from "./components/TrayPopover";
import { DONATION_CONFIG } from "./config/donations";
import {
  bootFromUsbNext,
  bundleOsBridgeOnUsb,
  checkAdminStatus,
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
  inspectDiskLayout,
  inspectUsbDrives,
  installEfi,
  isTauriRuntime,
  prepareUsbInstaller,
  purgeQuarantinedOs,
  quarantineOs,
  reactivateOsBridge,
  rebootToBios,
  relaunchAsAdmin,
  restoreQuarantinedOs,
  rollbackUpdate,
  runGuardFix,
  saveBridgeConfig,
  setWifiSyncEnabled,
  stageAbUpdate,
  switchOs,
  syncBluetoothKeys,
  syncWifiProfiles,
  upsertOsEntry,
} from "./lib/tauri";
import type {
  AdminStatus,
  BluetoothSyncReport,
  BridgeConfig,
  DiskLayoutReport,
  IsoProgressEvent,
  LiveConnectivityState,
  OsEntry,
  OsManagerState,
  SwitcherOverview,
  SwitchMode,
  UpdateCheckReport,
  UsbDriveReport,
  UsbInspectionReport,
  WifiSyncReport,
} from "./types/bridge";

type MainTab = "switch" | "pendrive" | "startup";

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
  const [mainTab, setMainTab] = useState<MainTab>("switch");
  const [overview, setOverview] = useState<SwitcherOverview | null>(null);
  const [adminStatus, setAdminStatus] = useState<AdminStatus | null>(null);
  const [diskLayout, setDiskLayout] = useState<DiskLayoutReport | null>(null);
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
  const [installerInitialDistro, setInstallerInitialDistro] = useState("ryoku");
  const [sameOsPopupUsb, setSameOsPopupUsb] = useState<string | null>(null);
  const [sameOsUsbSnapshot, setSameOsUsbSnapshot] = useState<UsbDriveReport | null>(null);
  const [selectedTabUsbId, setSelectedTabUsbId] = useState<string | null>(null);
  const [confirmedTabUsbId, setConfirmedTabUsbId] = useState<string | null>(null);
  const [dismissedSameOsIds, setDismissedSameOsIds] = useState<string[]>([]);
  const [ccOpen, setCcOpen] = useState(false);
  const [ccTab, setCcTab] = useState<ControlCenterTab>("wifi");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [supportOpen, setSupportOpen] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const refreshAll = useCallback(async () => {
    void checkAdminStatus().then(setAdminStatus).catch(() => {});
    void inspectUsbDrives().then(setUsbReport).catch(() => {});
    try {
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

      void Promise.allSettled([
        inspectDiskLayout().then(setDiskLayout),
        getConnectivityState().then(setConnectivity),
        getBluetoothReport().then(setBtReport),
        getWifiReport().then(setWifiReport),
        getLinuxAttachCommand().then(setLinuxAttachCmd),
        checkUpdates("github").then(setUpdateReport),
        getOsManagerState().then(setOsManager),
      ]);
    } catch (err) {
      setFeedback(`Could not load system info: ${String(err)}`);
    }
  }, []);

  useEffect(() => {
    void refreshAll();
    const usbPoll = setInterval(() => {
      if (installerOpen || settingsOpen || ccOpen || Boolean(sameOsPopupUsb)) return;
      void inspectUsbDrives()
        .then(setUsbReport)
        .catch(() => {});
    }, 10000);
    return () => clearInterval(usbPoll);
  }, [refreshAll, installerOpen, settingsOpen, ccOpen, sameOsPopupUsb]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlistenIso = listen<IsoProgressEvent>("iso-download-progress", (e) => {
      if (e.payload.status === "done" && e.payload.file_path) {
        setFeedback(
          `ISO Ready (${e.payload.total_gb.toFixed(2)} GB): ${e.payload.filename} — Open 'Pendrive & Install OS' to flash your USB!`
        );
      }
    });
    return () => {
      void unlistenIso.then((fn) => fn());
    };
  }, []);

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

  // Auto-open iOS/macOS Same-OS Popup when pendrive matches running PC OS (unless dismissed or modal open)
  useEffect(() => {
    if (!overview || !usbReport || installerOpen || settingsOpen || explainerOpen || Boolean(sameOsPopupUsb)) return;
    const pcFamily = overview.current_os.toLowerCase().includes("win") ? "windows" : "linux";
    const matching = usbReport.drives.find(
      (u) =>
        !u.is_preview &&
        u.detected_os_family === pcFamily &&
        !dismissedSameOsIds.includes(u.id)
    );
    if (matching) {
      setSameOsPopupUsb(matching.id);
      setSameOsUsbSnapshot(matching);
    }
  }, [overview, usbReport, installerOpen, settingsOpen, explainerOpen, dismissedSameOsIds, sameOsPopupUsb]);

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
    if (
      mainTab !== "switch" ||
      settingsOpen ||
      supportOpen ||
      explainerOpen ||
      installerOpen ||
      ccOpen ||
      otherEntries.length === 0
    ) {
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
      setFeedback(res.message);
    } catch (err) {
      setFeedback(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleEnableAdmin = async () => {
    try {
      const msg = await relaunchAsAdmin();
      setFeedback(msg);
      await refreshAll();
    } catch (err) {
      setFeedback(String(err));
    }
  };

  const handleFixNotice = async (guardId: string) => {
    const res = await runGuardFix(guardId);
    await refreshAll();
    setFeedback(res.message);
  };

  const handleDismissNotice = async (noticeId: string) => {
    await dismissNotice(noticeId);
    await refreshAll();
  };

  const handleSaveConfig = async (cfg: BridgeConfig) => {
    await saveBridgeConfig(cfg);
    await refreshAll();
    setFeedback("Startup settings saved.");
  };

  const handleUpsertEntry = async (entry: OsEntry) => {
    await upsertOsEntry(entry);
    await refreshAll();
  };

  const handleSyncBt = async () => {
    const rep = await syncBluetoothKeys();
    setBtReport(rep);
    await refreshAll();
    setFeedback(rep.summary);
  };

  const handleToggleWifiSync = async (enabled: boolean) => {
    const rep = await setWifiSyncEnabled(enabled);
    setWifiReport(rep);
    await refreshAll();
  };

  const handleSyncWifi = async () => {
    const rep = await syncWifiProfiles();
    setWifiReport(rep);
    await refreshAll();
    setFeedback(rep.summary);
  };

  const handleInstallEfi = async () => {
    const st = await installEfi();
    await refreshAll();
    setFeedback(st.summary);
  };

  const handleDeactivate = async () => {
    const st = await deactivateOsBridge();
    await refreshAll();
    setFeedback(st.summary);
  };

  const handleReactivate = async () => {
    const st = await reactivateOsBridge();
    await refreshAll();
    setFeedback(st.summary);
  };

  const handleRebootBios = async () => {
    try {
      const msg = await rebootToBios();
      setFeedback(msg);
    } catch (err) {
      setFeedback(String(err));
    }
  };

  const handleCheckUpdates = async (channel: "github" | "usb") => {
    const rep = await checkUpdates(channel);
    setUpdateReport(rep);
    setFeedback(rep.message);
  };

  const handleStageUpdate = async (
    source: string,
    version: string,
    sha?: string | null
  ) => {
    const res = await stageAbUpdate(source, version, sha);
    setUpdateReport(res);
    await refreshAll();
    setFeedback(res.message);
  };

  const handleRollbackUpdate = async () => {
    const res = await rollbackUpdate();
    setUpdateReport(res);
    await refreshAll();
    setFeedback(res.message);
  };

  const handleQuarantineOs = async (osId: string) => {
    try {
      await quarantineOs(osId);
      await refreshAll();
      setFeedback(`Moved '${osId}' to reversible quarantine.`);
    } catch (err) {
      setFeedback(String(err));
    }
  };

  const handleRestoreQuarantinedOs = async (osId: string) => {
    await restoreQuarantinedOs(osId);
    await refreshAll();
    setFeedback(`Restored '${osId}' cleanly.`);
  };

  const handlePurgeQuarantinedOs = async (osId: string, confirmText: string) => {
    try {
      await purgeQuarantinedOs(osId, confirmText);
      await refreshAll();
      setFeedback(`Removed '${osId}' from boot list.`);
    } catch (err) {
      setFeedback(String(err));
    }
  };

  const handleCloseSameOs = useCallback(() => {
    if (sameOsPopupUsb) {
      setDismissedSameOsIds((prev) =>
        prev.includes(sameOsPopupUsb) ? prev : [...prev, sameOsPopupUsb]
      );
    }
    setSameOsPopupUsb(null);
    setSameOsUsbSnapshot(null);
  }, [sameOsPopupUsb]);

  const handleChooseLinuxSameOs = useCallback(
    (distroId: string) => {
      if (sameOsPopupUsb) {
        setDismissedSameOsIds((prev) =>
          prev.includes(sameOsPopupUsb) ? prev : [...prev, sameOsPopupUsb]
        );
      }
      setSameOsPopupUsb(null);
      setSameOsUsbSnapshot(null);
      setInstallerInitialDistro(distroId);
      setInstallerInitialStep(1);
      setInstallerOpen(true);
    },
    [sameOsPopupUsb]
  );

  const handleBootAnywaySameOs = useCallback(async (usbId: string) => {
    setSameOsPopupUsb(null);
    setSameOsUsbSnapshot(null);
    try {
      const msg = await bootFromUsbNext(usbId);
      setFeedback(msg);
    } catch (e) {
      setFeedback(String(e));
    }
  }, []);

  const handleFormattedSameOs = useCallback(
    (msg: string) => {
      setFeedback(msg);
      void refreshAll();
    },
    [refreshAll]
  );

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
        isAdmin={Boolean(adminStatus?.is_admin)}
        isFullscreen={isFullscreen}
        onEnableAdmin={() => void handleEnableAdmin()}
        onToggleFullscreen={() => void toggleFullscreen()}
        onOpenExplainer={() => setExplainerOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenSupport={() => setSupportOpen(true)}
      />

      {/* Simple 3-Tab macOS Liquid Glass Bar */}
      <div className="relative z-10 flex justify-center border-b border-white/[0.08] bg-white/[0.02] px-4 py-2.5 backdrop-blur-xl">
        <div className="liquid-glass-pill inline-flex flex-wrap items-center gap-1 rounded-full border border-white/15 p-1">
          <button
            type="button"
            onClick={() => setMainTab("switch")}
            className={`inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold transition ${
              mainTab === "switch"
                ? "bg-sky-500 text-slate-950 shadow"
                : "text-slate-300 hover:text-white"
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            1. Switch OS
          </button>

          <button
            type="button"
            onClick={() => setMainTab("pendrive")}
            className={`inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold transition ${
              mainTab === "pendrive"
                ? "bg-sky-500 text-slate-950 shadow"
                : "text-slate-300 hover:text-white"
            }`}
          >
            <Usb className="h-3.5 w-3.5" />
            2. Pendrive &amp; Install OS
            {(usbReport?.drives.length ?? 0) > 0 && (
              <span className="rounded-full bg-emerald-400 px-1.5 py-0.2 text-[10px] font-bold text-slate-950">
                {usbReport?.drives.length} USB
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => setMainTab("startup")}
            className={`inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold transition ${
              mainTab === "startup"
                ? "bg-sky-500 text-slate-950 shadow"
                : "text-slate-300 hover:text-white"
            }`}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            3. Startup &amp; Fixes
          </button>
        </div>
      </div>

      <main
        className={`relative z-10 mx-auto flex w-full flex-1 flex-col overflow-y-auto px-6 py-5 transition-all duration-300 ${
          isFullscreen ? "max-w-4xl" : "max-w-3xl"
        }`}
      >
        {!overview ? (
          <div className="my-auto space-y-3 text-center text-sm text-slate-300">
            <div>Checking your PC, SSDs &amp; pendrives...</div>
            {feedback && (
              <div className="mx-auto max-w-md rounded-2xl border border-rose-500/35 bg-rose-500/10 p-3 text-xs text-rose-200">
                {feedback}
              </div>
            )}
            <button
              type="button"
              onClick={() => void refreshAll()}
              className="rounded-full bg-white/10 px-4 py-1.5 text-xs font-medium text-white hover:bg-white/20"
            >
              Retry Check
            </button>
          </div>
        ) : (
          <div className="my-auto space-y-4">
            {/* Simple Non-Admin Notice if not elevated */}
            {adminStatus && !adminStatus.is_admin && (
              <div className="liquid-glass flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-400/35 px-4 py-2.5 text-xs text-amber-200">
                <span>
                  Standard Mode: You can view SSDs, USBs, Wi-Fi &amp; Bluetooth safely. Click{" "}
                  <strong>Enable Admin</strong> when you want to install startup menu or change disk space.
                </span>
                <button
                  type="button"
                  onClick={() => void handleEnableAdmin()}
                  className="rounded-full bg-amber-400 px-3.5 py-1 text-[11px] font-bold text-slate-950 hover:bg-amber-300"
                >
                  Enable Admin (1 Click)
                </button>
              </div>
            )}

            {/* Status / Action Feedback Banner */}
            {feedback && (
              <div className="animate-soft-reveal flex items-center justify-between gap-2 rounded-2xl border border-emerald-500/30 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-100">
                <span className="flex items-center gap-2">
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                  {feedback}
                </span>
                <button
                  type="button"
                  onClick={() => setFeedback(null)}
                  className="rounded-full p-1 text-emerald-200 hover:bg-white/10"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            )}

            {/* ===================== TAB 1: SWITCH OS ===================== */}
            {mainTab === "switch" && (
              <div className="space-y-4">
                {overview.efi_status.deactivated && (
                  <div className="liquid-glass flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-500/35 px-4 py-3 text-xs text-amber-200">
                    <span>OS-Bridge startup menu is currently paused (Windows normal boot is active).</span>
                    <button
                      type="button"
                      onClick={handleReactivate}
                      className="inline-flex items-center gap-1 rounded-full bg-emerald-500 px-3.5 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-emerald-400"
                    >
                      <Play className="h-3 w-3" />
                      Turn Back On
                    </button>
                  </div>
                )}

                {/* Running OS + Real Primary SSD */}
                <section className="liquid-glass flex flex-wrap items-center justify-between gap-4 rounded-3xl border border-white/15 p-4">
                  <div className="flex items-center gap-4">
                    <OsIcon3D
                      icon={activeEntry?.icon ?? "windows"}
                      osId={overview.current_os}
                      size={60}
                      active
                    />
                    <div>
                      <div className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
                        Running Now
                      </div>
                      <h1 className="text-xl font-bold text-white">
                        {overview.current_os_name}
                      </h1>
                      <p className="text-xs text-slate-300">
                        {diskLayout
                          ? `${diskLayout.disk_name} • ${diskLayout.total_gb.toFixed(0)} GB SSD (${diskLayout.free_gb.toFixed(1)} GB free on ${diskLayout.resizable_drive})`
                          : "Checking SSD details..."}
                      </p>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      setInstallerInitialDistro("ryoku");
                      setInstallerInitialStep(1);
                      setInstallerOpen(true);
                    }}
                    className="rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-white/15"
                  >
                    + Add 2nd / 3rd OS
                  </button>
                </section>

                {/* Other Installed OS Cards (or Clean Dual-Boot Starter Card) */}
                {otherEntries.length > 0 ? (
                  <>
                    <section
                      aria-label="Other operating systems installed"
                      className={`grid gap-3.5 ${
                        isFullscreen ? "sm:grid-cols-3" : "sm:grid-cols-2"
                      }`}
                    >
                      {otherEntries.map((entry) => {
                        const isSelected = selectedEntry?.id === entry.id;
                        const isHibernated = overview.config.hibernated_os.some(
                          (h) => h.toLowerCase() === entry.id.toLowerCase()
                        );
                        return (
                          <button
                            key={entry.id}
                            type="button"
                            onClick={() => setSelectedId(entry.id)}
                            className={`liquid-glass-card group flex flex-col items-center justify-center rounded-3xl border p-5 text-center transition ${
                              isSelected
                                ? "-translate-y-1 border-white/30 bg-white/[0.11] shadow-2xl shadow-sky-500/20"
                                : "border-white/[0.12] hover:border-white/25"
                            }`}
                          >
                            <OsIcon3D
                              icon={entry.icon}
                              osId={entry.id}
                              size={isFullscreen ? 100 : 84}
                              active={isSelected}
                            />
                            <div className="mt-3 text-sm font-semibold text-white">
                              {entry.name}
                            </div>
                            <div className="mt-1 text-[11px] text-slate-300">
                              {isHibernated ? (
                                <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/20 px-2.5 py-0.5 text-[10px] font-medium text-amber-300">
                                  <PauseCircle className="h-3 w-3" />
                                  Open Apps Saved
                                </span>
                              ) : (
                                "Click to select"
                              )}
                            </div>
                          </button>
                        );
                      })}
                    </section>

                    {selectedEntry && (
                      <section className="liquid-glass rounded-3xl border border-white/15 p-4 space-y-3">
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
                              Discard saved apps
                            </button>
                          )}
                        </div>
                        <div className="flex flex-wrap gap-2.5">
                          {overview.can_hibernate_now && (
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => handleSwitch(selectedEntry.id, "hibernate")}
                              className="inline-flex flex-1 items-center justify-center gap-2 rounded-full bg-sky-500 px-5 py-2.5 text-sm font-semibold text-slate-950 hover:bg-sky-400"
                            >
                              <Layers className="h-4 w-4" />
                              Switch &amp; Keep Apps Open
                              <ArrowRight className="h-4 w-4" />
                            </button>
                          )}
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => handleSwitch(selectedEntry.id, "reboot")}
                            className="inline-flex flex-1 items-center justify-center gap-2 rounded-full border border-white/15 bg-white/[0.06] px-5 py-2.5 text-sm font-semibold text-white hover:bg-white/[0.12]"
                          >
                            <Power className="h-4 w-4 text-emerald-400" />
                            Restart into {selectedEntry.name}
                          </button>
                        </div>
                      </section>
                    )}
                  </>
                ) : (
                  <section className="liquid-glass-card rounded-3xl border border-white/15 p-5 space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h2 className="text-sm font-bold text-white">
                          Only {overview.current_os_name} Is Installed Right Now
                        </h2>
                        <p className="mt-1 text-xs text-slate-300">
                          {(usbReport?.drives.length ?? 0) > 0
                            ? `We see your ${usbReport?.drives[0].label} (${usbReport?.drives[0].size_gb.toFixed(1)} GB) plugged in! Go to Tab 2 (Pendrive & Install OS) to use it or set up Ubuntu / Linux alongside Windows.`
                            : "Plug in a USB pendrive or open Tab 2 (Pendrive & Install OS) to install Ubuntu, CachyOS, or Fedora alongside Windows."}
                        </p>
                      </div>
                      <button
                        type="button"
                        onClick={() => setMainTab("pendrive")}
                        className="inline-flex items-center gap-1.5 rounded-full bg-sky-500 px-4 py-2 text-xs font-semibold text-slate-950 shadow-lg shadow-sky-500/20 hover:bg-sky-400"
                      >
                        <Usb className="h-3.5 w-3.5" />
                        Open Pendrive &amp; Install OS
                        <ArrowRight className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </section>
                )}

                {/* Quick Hardware Strip */}
                <section className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                  <button
                    type="button"
                    onClick={() => {
                      setCcTab("wifi");
                      setCcOpen(true);
                    }}
                    className="liquid-glass-pill flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-sky-400/50"
                  >
                    <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-sky-500/20 text-sky-300">
                      <Wifi className="h-3.5 w-3.5" />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[11px] font-semibold text-white">Wi-Fi</div>
                      <div className="truncate text-[10px] text-slate-300">
                        {connectivity?.connected_ssid ?? "Connect"}
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      setCcTab("bluetooth");
                      setCcOpen(true);
                    }}
                    className="liquid-glass-pill flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-indigo-400/50"
                  >
                    <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-indigo-500/20 text-indigo-300">
                      <Bluetooth className="h-3.5 w-3.5" />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[11px] font-semibold text-white">Bluetooth</div>
                      <div className="truncate text-[10px] text-slate-300">
                        {connectivity
                          ? `${connectivity.bluetooth_devices.length} Found`
                          : "Scanning..."}
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      setCcTab("hardware");
                      setCcOpen(true);
                    }}
                    className="liquid-glass-pill flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-emerald-400/50"
                  >
                    <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-emerald-500/20 text-emerald-300">
                      <Keyboard className="h-3.5 w-3.5" />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[11px] font-semibold text-white">Keys &amp; Mouse</div>
                      <div className="truncate text-[10px] text-emerald-300">
                        {(overview.peripherals.detected_devices?.length ?? 0) > 0
                          ? `${overview.peripherals.detected_devices?.length} Ready`
                          : "Ready"}
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    onClick={() => setMainTab("pendrive")}
                    className="liquid-glass-pill flex items-center gap-2.5 rounded-2xl border border-white/15 px-3 py-2 text-left transition hover:border-amber-400/50"
                  >
                    <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-amber-500/20 text-amber-300">
                      <Usb className="h-3.5 w-3.5" />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[11px] font-semibold text-white">Pendrive</div>
                      <div className="truncate text-[10px] text-slate-300">
                        {(usbReport?.drives.length ?? 0) > 0
                          ? usbReport?.drives[0].label
                          : "Plug In USB"}
                      </div>
                    </div>
                  </button>
                </section>
              </div>
            )}

            {/* ===================== TAB 2: PENDRIVE & INSTALL OS ===================== */}
            {mainTab === "pendrive" && (
              <div className="space-y-4">
                {/* Part A: Real Attached USB Pendrives */}
                <section className="liquid-glass rounded-3xl border border-white/15 p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <Usb className="h-4 w-4 text-emerald-400" />
                      <h2 className="text-sm font-bold text-white">
                        Attached USB Pendrives
                      </h2>
                    </div>
                    <button
                      type="button"
                      onClick={() => void refreshAll()}
                      className="inline-flex items-center gap-1 rounded-full bg-white/[0.08] px-3 py-1 text-[11px] font-medium text-white hover:bg-white/15"
                    >
                      <RefreshCw className="h-3 w-3" />
                      Refresh
                    </button>
                  </div>

                  {usbReport && usbReport.drives.length > 0 ? (
                    <div className="space-y-3">
                      {(() => {
                        const activeTabUsb =
                          usbReport.drives.find((x) => x.id === selectedTabUsbId) ??
                          usbReport.drives[0];
                        const confirmed = confirmedTabUsbId === activeTabUsb.id;
                        return (
                          <div
                            className={`flex flex-wrap items-center justify-between gap-2 rounded-2xl border p-3.5 text-xs ${
                              confirmed
                                ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-100"
                                : "border-amber-400/45 bg-amber-500/10 text-amber-100"
                            }`}
                          >
                            <div className="min-w-0 flex-1">
                              <div className="font-bold text-white">
                                {confirmed
                                  ? `Using Pendrive ✓ — ${activeTabUsb.label} (${activeTabUsb.size_gb.toFixed(1)} GB)`
                                  : "Is this the pendrive you want to use?"}
                              </div>
                              <p className="mt-0.5 text-[11px] opacity-90">
                                <strong>{activeTabUsb.label}</strong> •{" "}
                                {activeTabUsb.size_gb.toFixed(1)} GB •{" "}
                                {activeTabUsb.disk_number
                                  ? `USB Disk ${activeTabUsb.disk_number}`
                                  : activeTabUsb.id}{" "}
                                ({activeTabUsb.partitions_summary})
                              </p>
                            </div>
                            {!confirmed ? (
                              <button
                                type="button"
                                onClick={() => setConfirmedTabUsbId(activeTabUsb.id)}
                                className="shrink-0 rounded-full bg-emerald-400 px-4 py-1.5 text-[11px] font-bold text-slate-950 hover:bg-emerald-300"
                              >
                                Yes, Use This Pendrive ✓
                              </button>
                            ) : (
                              <span className="shrink-0 rounded-full bg-emerald-500/25 px-3 py-1 text-[11px] font-semibold text-emerald-200">
                                Active Target ✓
                              </span>
                            )}
                          </div>
                        );
                      })()}

                      {usbReport.drives.map((usb) => {
                        const isPicked = (selectedTabUsbId ?? usbReport.drives[0]?.id) === usb.id;
                        return (
                        <div
                          key={usb.id}
                          onClick={() => setSelectedTabUsbId(usb.id)}
                          className={`cursor-pointer rounded-2xl border p-4 space-y-2.5 transition ${
                            isPicked
                              ? "border-emerald-400/55 bg-slate-950/75 ring-1 ring-emerald-400/25"
                              : "border-white/15 bg-slate-950/55 hover:border-white/30"
                          }`}
                        >
                          <div className="flex flex-wrap items-center justify-between gap-3">
                            <div className="flex items-center gap-3.5">
                              <OsIcon3D
                                icon={usb.detected_os_icon}
                                osId={usb.detected_os_id ?? usb.detected_os_icon}
                                size={64}
                                active={usb.uefi_bootable || isPicked}
                              />
                              <div>
                                <div className="flex flex-wrap items-center gap-2 text-xs font-bold text-white">
                                  <span>{usb.guide_title}</span>
                                  {isPicked && (
                                    <span className="rounded-full bg-sky-500/20 px-2.5 py-0.5 text-[10px] text-sky-300">
                                      Selected
                                    </span>
                                  )}
                                  {usb.needs_format && (
                                    <span className="rounded-full bg-amber-500/20 px-2.5 py-0.5 text-[10px] text-amber-300">
                                      Needs Format
                                    </span>
                                  )}
                                  {usb.uefi_bootable && (
                                    <span className="rounded-full bg-emerald-500/20 px-2.5 py-0.5 text-[10px] text-emerald-300">
                                      Bootable Ready ✓
                                    </span>
                                  )}
                                  {usb.os_bridge_bundled && (
                                    <span className="rounded-full bg-sky-500/20 px-2.5 py-0.5 text-[10px] text-sky-300">
                                      OS-Bridge Inside USB ✓
                                    </span>
                                  )}
                                </div>
                                <div className="mt-1 text-[11px] text-sky-300">
                                  {usb.size_gb.toFixed(1)} GB • {usb.partition_style} • {usb.partitions_summary}
                                </div>
                              </div>
                            </div>
                          </div>

                          <ul className="space-y-1 text-xs text-slate-200">
                            {usb.guide_steps.map((s) => (
                              <li key={s}>{s}</li>
                            ))}
                          </ul>

                          <div className="flex flex-wrap gap-2 pt-1" onClick={(e) => e.stopPropagation()}>
                            {!usb.needs_format && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await bundleOsBridgeOnUsb(usb.id);
                                    setFeedback(msg);
                                    await refreshAll();
                                  } catch (e) {
                                    setFeedback(String(e));
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="inline-flex items-center gap-1.5 rounded-full bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
                              >
                                <Sparkles className="h-3.5 w-3.5" />
                                {usb.os_bridge_bundled
                                  ? "Update OS-Bridge Inside Pendrive"
                                  : "Put OS-Bridge on This Pendrive"}
                              </button>
                            )}

                            {usb.uefi_bootable && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await bootFromUsbNext(usb.id);
                                    setFeedback(msg);
                                  } catch (e) {
                                    setFeedback(String(e));
                                  } finally {
                                    setBusy(false);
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
                                setInstallerInitialDistro("ryoku");
                                setInstallerInitialStep(2);
                                setInstallerOpen(true);
                              }}
                              className="rounded-full bg-emerald-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-emerald-300"
                            >
                              Format &amp; Flash Ryoku / Linux
                            </button>

                            {usb.detected_os_family ===
                              (overview.current_os.toLowerCase().includes("win")
                                ? "windows"
                                : "linux") && (
                              <button
                                type="button"
                                onClick={() => {
                                  setSameOsPopupUsb(usb.id);
                                  setSameOsUsbSnapshot(usb);
                                }}
                                className="rounded-full border border-amber-400/40 bg-amber-500/15 px-3.5 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
                              >
                                Format to Other OS
                              </button>
                            )}
                          </div>
                        </div>
                        );
                      })}
                    </div>
                  ) : (
                    <div className="rounded-2xl border border-dashed border-white/15 p-5 text-center text-xs text-slate-400">
                      No USB pendrive detected right now. Plug in a pendrive (8 GB+) to inspect what&apos;s inside it and copy OS-Bridge onto it.
                    </div>
                  )}
                </section>

                {/* Part B: ALL Real Physical SSDs & Partitions + BitLocker Guard */}
                <section className="liquid-glass rounded-3xl border border-white/15 p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <HardDrive className="h-4 w-4 text-sky-400" />
                      <h2 className="text-sm font-bold text-white">
                        Your Real PC SSDs &amp; Storage
                      </h2>
                      {diskLayout && (
                        <span
                          className={`rounded-full px-2.5 py-0.5 text-[10px] font-semibold ${
                            diskLayout.bitlocker.protection_on
                              ? "bg-amber-500/20 text-amber-300"
                              : "bg-emerald-500/20 text-emerald-300"
                          }`}
                        >
                          {diskLayout.bitlocker.status_label}
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setInstallerInitialStep(3);
                        setInstallerOpen(true);
                      }}
                      className="rounded-full bg-emerald-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
                    >
                      BitLocker &amp; Make Free Space
                    </button>
                  </div>

                  {diskLayout?.all_disks && diskLayout.all_disks.length > 0 ? (
                    <div className="space-y-2.5">
                      {diskLayout.all_disks.map((disk) => (
                        <div
                          key={disk.disk_number}
                          className="rounded-2xl border border-white/10 bg-slate-950/55 p-3.5 space-y-2"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="text-xs font-bold text-white">
                              Disk {disk.disk_number}: {disk.name}
                            </div>
                            <span className="rounded-full bg-white/10 px-2.5 py-0.5 text-[10px] font-medium text-sky-300">
                              {disk.total_gb.toFixed(1)} GB • {disk.bus_type} • {disk.partition_style} • {disk.health}
                            </span>
                          </div>

                          <div className="flex flex-wrap gap-1.5">
                            {disk.partitions.map((p) => (
                              <div
                                key={p.number}
                                className="rounded-xl border border-white/10 bg-white/[0.04] px-2.5 py-1 text-[11px] text-slate-200"
                              >
                                <span className="font-semibold text-white">
                                  {p.drive_letter || p.kind || `Part ${p.number}`}
                                </span>{" "}
                                {p.label && `(${p.label}) `}
                                • {p.size_gb.toFixed(1)} GB
                                {p.free_gb > 0 && (
                                  <span className="text-emerald-300">
                                    {" "}
                                    ({p.free_gb.toFixed(1)} GB free)
                                  </span>
                                )}
                              </div>
                            ))}
                          </div>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="text-xs text-slate-400">Loading real disk inventory...</div>
                  )}
                </section>

                {/* Part C: Simple 1-2-3 Visual How-To */}
                <section className="liquid-glass rounded-3xl border border-white/10 p-4">
                  <div className="text-xs font-bold text-white mb-2">
                    How Dual-Boot Installation Works (3 Easy Steps)
                  </div>
                  <div className="grid gap-2.5 sm:grid-cols-3 text-[11px] text-slate-300">
                    <div className="rounded-2xl bg-white/[0.04] p-3">
                      <div className="font-semibold text-sky-300">Step 1: Flash USB + OS-Bridge</div>
                      Download Ryoku / Ubuntu ISO inside OS-Bridge, then click{" "}
                      <strong>Flash + OS-Bridge (1 Click)</strong> using OS-Bridge&apos;s built-in USB flasher.
                    </div>
                    <div className="rounded-2xl bg-white/[0.04] p-3">
                      <div className="font-semibold text-emerald-300">Step 2: Carve Space</div>
                      Click <strong>Make Free Space for Linux</strong> to safely free ~60 GB on your SSD without touching files.
                    </div>
                    <div className="rounded-2xl bg-white/[0.04] p-3">
                      <div className="font-semibold text-violet-300">Step 3: Install &amp; Attach</div>
                      Boot from pendrive → install Linux onto the Free Space → run{" "}
                      <code className="text-emerald-300">sudo bash attach-linux.sh</code> from USB!
                    </div>
                  </div>
                </section>
              </div>
            )}

            {/* ===================== TAB 3: STARTUP & FIXES ===================== */}
            {mainTab === "startup" && (
              <div className="space-y-4">
                <section className="liquid-glass rounded-3xl border border-white/15 p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h2 className="text-sm font-bold text-white">
                        OS-Bridge Startup Boot Screen
                      </h2>
                      <p className="text-xs text-slate-300">
                        {overview.efi_status.summary}
                      </p>
                    </div>
                    <div className="flex flex-wrap gap-2">
                      <button
                        type="button"
                        onClick={handleInstallEfi}
                        className="rounded-full bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
                      >
                        {overview.efi_status.bridge_installed && overview.efi_status.nvram_entry_active
                          ? "Re-Verify OS-Bridge Boot Menu (#1)"
                          : "Activate OS-Bridge Boot Menu (#1)"}
                      </button>
                      {overview.efi_status.deactivated ? (
                        <button
                          type="button"
                          onClick={handleReactivate}
                          className="rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
                        >
                          Switch Back to OS-Bridge Menu
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={handleDeactivate}
                          className="rounded-full border border-amber-500/40 bg-amber-500/15 px-4 py-1.5 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
                        >
                          Return to Windows Primary (Keep Data)
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={handleRebootBios}
                        className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-xs text-white hover:bg-white/15"
                      >
                        <RotateCcw className="h-3 w-3" />
                        Reboot to BIOS
                      </button>
                    </div>
                  </div>

                  {/* Honest Firmware / Secure Boot / NVRAM Pills */}
                  <div className="flex flex-wrap gap-2 text-[11px]">
                    <span
                      className={`rounded-full px-2.5 py-1 font-semibold ${
                        overview.efi_status.bridge_installed
                          ? "bg-emerald-500/20 text-emerald-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      UEFI Binary: {overview.efi_status.bridge_installed ? "Deployed ✓" : "Missing"}
                    </span>
                    <span
                      className={`rounded-full px-2.5 py-1 font-semibold ${
                        overview.efi_status.nvram_entry_active
                          ? "bg-emerald-500/20 text-emerald-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      Firmware #1: {overview.efi_status.nvram_entry_active ? "OS-Bridge Active ✓" : "Windows Boot Manager"}
                    </span>
                    <span
                      className={`rounded-full px-2.5 py-1 font-semibold ${
                        overview.efi_status.secure_boot_enabled
                          ? "bg-amber-500/25 text-amber-200"
                          : "bg-emerald-500/20 text-emerald-300"
                      }`}
                    >
                      Secure Boot: {overview.efi_status.secure_boot_enabled ? "ON (Blocks OS-Bridge / Ryoku)" : "OFF ✓"}
                    </span>
                  </div>

                  {overview.efi_status.secure_boot_enabled && !overview.efi_status.deactivated && (
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-400/40 bg-amber-500/10 p-3 text-xs text-amber-100">
                      <span>
                        <strong>Why Windows booted directly:</strong> Secure Boot is currently <strong>ON</strong> on this PC, which blocks unsigned UEFI switchers and Linux ISOs like Ryoku. Click <strong>Reboot to BIOS</strong>, set <strong>Secure Boot → Disabled</strong> once, and Save &amp; Exit.
                      </span>
                    </div>
                  )}
                </section>

                {/* Clear Bootloader & Admin Explanation */}
                <section className="liquid-glass rounded-3xl border border-white/10 p-5 space-y-2">
                  <div className="text-sm font-bold text-white">
                    How OS-Bridge Works at Bootloader &amp; Administrator Setup
                  </div>
                  <ul className="space-y-1.5 text-xs text-slate-300">
                    <li>
                      • <strong className="text-emerald-300">Admin Permission:</strong> Look at the top bar — when it shows green{" "}
                      <strong>Admin Ready</strong>, you already have full Administrator privileges. (If it ever shows amber <em>Enable Admin</em>, click it once or right-click OS-Bridge → <em>Run as administrator</em>.)
                    </li>
                    <li>
                      • <strong className="text-sky-300">Bootloader Install:</strong> Clicking <strong>Install to Startup Menu</strong> places{" "}
                      <code>uefi-bridge.efi</code> onto your real EFI boot partition (backing up your stock bootloader safely) and puts OS-Bridge first in firmware boot order.
                    </li>
                    <li>
                      • <strong className="text-violet-300">Always Ask (Zero Forced Default):</strong> At power-on or restart, OS-Bridge greets you full-screen with Windows 11, Ryoku/Ubuntu/CachyOS, and any plugged-in Bootable USB—with no countdown timer rushing you.
                    </li>
                  </ul>
                </section>

                <section className="liquid-glass rounded-3xl border border-white/15 p-5 space-y-2.5">
                  <div className="text-sm font-bold text-white">
                    Simple 1-Click Dual-Boot Fixes
                  </div>
                  <div className="grid gap-2.5 sm:grid-cols-2">
                    {overview.guards.map((g) => (
                      <div
                        key={g.id}
                        className="flex flex-col justify-between gap-2 rounded-2xl border border-white/10 bg-slate-950/55 p-3.5"
                      >
                        <div>
                          <div className="flex items-center justify-between gap-2 text-xs font-semibold text-white">
                            <span>{g.title}</span>
                            <span
                              className={`rounded-full px-2 py-0.5 text-[10px] ${
                                g.status === "ok"
                                  ? "bg-emerald-500/20 text-emerald-300"
                                  : "bg-amber-500/20 text-amber-300"
                              }`}
                            >
                              {g.status === "ok" ? "Good ✓" : "Fix Available"}
                            </span>
                          </div>
                          <p className="mt-1 text-[11px] text-slate-300">{g.details}</p>
                        </div>
                        {g.can_fix && (
                          <button
                            type="button"
                            onClick={() => handleFixNotice(g.id)}
                            className="inline-flex w-fit items-center gap-1 rounded-full bg-amber-400 px-3 py-1 text-[11px] font-semibold text-slate-950 hover:bg-amber-300"
                          >
                            <Wrench className="h-3 w-3" />
                            {g.fix_label}
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </section>

                {overview.action_notices.length > 0 && (
                  <div className="space-y-2">
                    {overview.action_notices.map((n) => (
                      <div
                        key={n.id}
                        className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-2 text-xs text-slate-300"
                      >
                        <span>{n.message}</span>
                        <button
                          type="button"
                          onClick={() => handleDismissNotice(n.id)}
                          className="text-slate-400 hover:text-white"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}

            {/* Quiet Minimalist Attribution Strip */}
            <div className="pt-1 text-center text-[11px] text-slate-400">
              {DONATION_CONFIG.originBadge} •{" "}
              <button
                type="button"
                onClick={() => setSupportOpen(true)}
                className="font-medium text-slate-300 hover:text-white"
              >
                {DONATION_CONFIG.developerName} ({DONATION_CONFIG.developerPhone})
              </button>
            </div>
          </div>
        )}
      </main>

      <ExplainerModal
        open={explainerOpen}
        onClose={() => setExplainerOpen(false)}
        onOpenInstaller={() => {
          setInstallerInitialStep(2);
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

      <SameOsPopup
        open={Boolean(sameOsPopupUsb)}
        currentOsName={overview?.current_os_name ?? "Windows 11"}
        currentOsIcon={activeEntry?.icon ?? "windows"}
        usb={
          sameOsPopupUsb
            ? usbReport?.drives.find((d) => d.id === sameOsPopupUsb) ?? sameOsUsbSnapshot
            : null
        }
        onClose={handleCloseSameOs}
        onChooseLinuxAndFlash={handleChooseLinuxSameOs}
        onBootAnyway={handleBootAnywaySameOs}
        onFormatted={handleFormattedSameOs}
      />

      <OsInstallerModal
        open={installerOpen}
        initialStep={installerInitialStep}
        initialDistroId={installerInitialDistro}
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
            setInstallerInitialStep(2);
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
