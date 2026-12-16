import React, { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  ExternalLink,
  HardDrive,
  KeyRound,
  Layers,
  Lock,
  Power,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Usb,
  X,
} from "lucide-react";
import {
  bootFromUsbNext,
  bundleOsBridgeOnUsb,
  cancelIsoDownload,
  downloadDistroIso,
  executeSafeShrink,
  findExistingIso,
  flashIsoToUsb,
  formatUsbForLinux,
  getBitLockerKey,
  inspectDiskLayout,
  inspectUsbDrives,
  isTauriRuntime,
  listDistroCatalog,
  openExternalUrl,
  previewShrinkPlan,
  suspendBitLocker,
  unblockShrinkSpace,
} from "../lib/tauri";
import type {
  DiskLayoutReport,
  DistroCatalogItem,
  ExistingIsoInfo,
  IsoProgressEvent,
  PartitionSegment,
  ShrinkPreviewPlan,
  UsbFlashProgress,
  UsbInspectionReport,
} from "../types/bridge";
import { OsIcon3D } from "./OsIcon3D";

interface OsInstallerModalProps {
  open: boolean;
  initialStep?: 1 | 2 | 3 | 4;
  initialDistroId?: string;
  onClose: () => void;
}

export const OsInstallerModal: React.FC<OsInstallerModalProps> = ({
  open,
  initialStep = 1,
  initialDistroId = "ryoku",
  onClose,
}) => {
  const [step, setStep] = useState<1 | 2 | 3 | 4>(initialStep);
  const [catalog, setCatalog] = useState<DistroCatalogItem[]>([]);
  const [selectedOsId, setSelectedOsId] = useState(initialDistroId);
  const [existingIso, setExistingIso] = useState<ExistingIsoInfo | null>(null);
  const [isoPath, setIsoPath] = useState("");
  const [customIsoUrl, setCustomIsoUrl] = useState("");
  const [dlProgress, setDlProgress] = useState<IsoProgressEvent | null>(null);
  const [usbReport, setUsbReport] = useState<UsbInspectionReport | null>(null);
  const [targetDrive, setTargetDrive] = useState<string>("C:");
  const [diskLayout, setDiskLayout] = useState<DiskLayoutReport | null>(null);
  const [shrinkGb, setShrinkGb] = useState(60);
  const [shrinkPlan, setShrinkPlan] = useState<ShrinkPreviewPlan | null>(null);
  const [confirmShrinkOpen, setConfirmShrinkOpen] = useState(false);
  const [formatTargetId, setFormatTargetId] = useState<string | null>(null);
  const [flashTargetId, setFlashTargetId] = useState<string | null>(null);
  const [selectedUsbId, setSelectedUsbId] = useState<string | null>(null);
  const [confirmedUsbId, setConfirmedUsbId] = useState<string | null>(null);
  const [flashProgress, setFlashProgress] = useState<UsbFlashProgress | null>(null);
  const [bitlockerKeyText, setBitlockerKeyText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [statusNotice, setStatusNotice] = useState<{
    kind: "error" | "success" | "info";
    text: string;
  } | null>(null);
  const wasOpenRef = React.useRef(false);

  const showSuccess = (text: string) => setStatusNotice({ kind: "success", text });
  const showError = (err: unknown) => setStatusNotice({ kind: "error", text: String(err) });
  const showInfo = (text: string) => setStatusNotice({ kind: "info", text });

  const goToStep = (next: 1 | 2 | 3 | 4) => {
    setStep(next);
    setStatusNotice(null);
  };

  const loadAll = useCallback(async (driveOverride?: string) => {
    void listDistroCatalog()
      .then(setCatalog)
      .catch((err) => setStatusNotice({ kind: "error", text: String(err) }));

    void inspectUsbDrives()
      .then((usb) => {
        setUsbReport(usb);
        setSelectedUsbId((prev) => {
          if (prev && usb.drives.some((d) => d.id === prev)) return prev;
          return usb.drives[0]?.id ?? null;
        });
      })
      .catch((err) => setStatusNotice({ kind: "error", text: String(err) }));

    void inspectDiskLayout(driveOverride)
      .then((disk) => {
        setDiskLayout(disk);
        setTargetDrive(disk.resizable_drive);
        setShrinkGb((prev) =>
          prev >= 30 && prev <= disk.max_shrinkable_gb
            ? prev
            : Math.max(
                30,
                Math.min(
                  Math.floor(disk.max_shrinkable_gb),
                  Math.round(disk.recommended_linux_gb)
                )
              )
        );
      })
      .catch((err) => setStatusNotice({ kind: "error", text: String(err) }));
  }, []);

  useEffect(() => {
    if (!open) {
      wasOpenRef.current = false;
      return;
    }
    if (!wasOpenRef.current) {
      wasOpenRef.current = true;
      setStep(initialStep);
      if (initialDistroId) setSelectedOsId(initialDistroId);
      setFlashTargetId(null);
      setFormatTargetId(null);
      setConfirmShrinkOpen(false);
      setStatusNotice(null);
    }
    void loadAll();
  }, [open, initialStep, initialDistroId, loadAll]);

  useEffect(() => {
    if (!open) return;
    setExistingIso(null);
    void findExistingIso(selectedOsId)
      .then((found) => {
        if (found) {
          setExistingIso(found);
          setIsoPath(found.path);
        }
      })
      .catch(() => {});
  }, [open, selectedOsId]);

  useEffect(() => {
    if (!open || !isTauriRuntime()) return;
    const unlisten = listen<IsoProgressEvent>("iso-download-progress", (e) => {
      setDlProgress(e.payload);
      if (e.payload.file_path) {
        setIsoPath(e.payload.file_path);
        setExistingIso({
          path: e.payload.file_path,
          filename: e.payload.filename,
          size_gb: e.payload.total_gb || e.payload.downloaded_gb,
        });
      }
    });
    const unlistenFlash = listen<UsbFlashProgress>("usb-flash-progress", (e) => {
      setFlashProgress(e.payload);
    });
    return () => {
      void unlisten.then((fn) => fn());
      void unlistenFlash.then((fn) => fn());
    };
  }, [open]);

  useEffect(() => {
    if (!open || !diskLayout) return;
    const safeGb = Math.max(
      30,
      Math.min(shrinkGb || 30, Math.max(30, Math.floor(diskLayout.max_shrinkable_gb)))
    );
    void previewShrinkPlan(safeGb, targetDrive)
      .then(setShrinkPlan)
      .catch(() => {});
  }, [open, diskLayout, shrinkGb, targetDrive]);

  if (!open) return null;

  const selectedOs =
    catalog.find((o) => o.id === selectedOsId) ?? {
      id: "ryoku",
      name: "Ryoku Linux",
      tagline: "Modern Wayland desktop built on Arch / NixOS",
      icon: "ryoku",
      family: "linux",
      official_page: "https://ryoku.dev",
      direct_iso_url: "api:github:Ryoku-dev/Ryoku-on-NixOS",
      recommended_filename: "ryoku-linux-x86_64.iso",
      size_hint: "~1.9 GB ISO",
    };

  const handleDownloadIso = async () => {
    setBusy(true);
    setStatusNotice(null);
    setDlProgress({
      distro_id: selectedOs.id,
      filename: selectedOs.recommended_filename,
      downloaded_gb: 0,
      pending_gb: 0,
      total_gb: 0,
      percent: 0,
      speed_mb_s: 0,
      eta_label: "Connecting...",
      status: "resolving",
      file_path: null,
      message: `Checking exact size & mirror for ${selectedOs.name}...`,
    });
    try {
      const res = await downloadDistroIso(selectedOs.id, customIsoUrl || undefined);
      if (res.startsWith("OPEN_URL:")) {
        const url = res.replace("OPEN_URL:", "");
        await openExternalUrl(url);
        showInfo(
          `Opened official release page for ${selectedOs.name}. Once downloaded in browser, paste or pick its .iso path below.`
        );
      } else {
        setIsoPath(res);
        const info = await findExistingIso(selectedOs.id);
        if (info) setExistingIso(info);
        showSuccess(
          `Download complete! ${selectedOs.name} is saved and ready to flash onto your pendrive.`
        );
      }
    } catch (e) {
      showError(e);
    } finally {
      setBusy(false);
    }
  };

  const renderStorageBar = (segments: PartitionSegment[]) => (
    <div className="overflow-hidden rounded-2xl border border-white/15 bg-slate-950/80 p-1.5">
      <div className="flex h-8 w-full overflow-hidden rounded-xl text-[10px] font-semibold">
        {segments.map((seg) => {
          const color =
            seg.kind === "efi"
              ? "bg-slate-600 text-white"
              : seg.kind === "windows"
              ? "bg-sky-500/85 text-slate-950"
              : seg.kind === "free_new"
              ? "bg-emerald-400 text-slate-950"
              : "bg-slate-700 text-slate-200";
          const w = Math.max(seg.percent, seg.kind === "efi" ? 6 : 10);
          return (
            <div
              key={`${seg.label}-${seg.size_gb}`}
              style={{ width: `${w}%` }}
              className={`flex items-center justify-center truncate border-r border-slate-950/50 px-1.5 transition-all duration-300 last:border-r-0 ${color}`}
              title={`${seg.label}: ${seg.size_gb.toFixed(1)} GB`}
            >
              {seg.label} ({seg.size_gb.toFixed(0)}G)
            </div>
          );
        })}
      </div>
    </div>
  );

  const maxShrinkInt = Math.max(30, Math.floor(diskLayout?.max_shrinkable_gb ?? 60));

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="installer-title"
    >
      <div className="liquid-glass animate-soft-reveal flex max-h-[92vh] w-full max-w-3xl flex-col overflow-hidden rounded-[28px] border border-white/15 text-slate-100">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-white/10 px-6 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-2xl bg-emerald-500/20 text-emerald-300">
              <Usb className="h-4 w-4" />
            </div>
            <div>
              <h2 id="installer-title" className="text-base font-bold text-white">
                Download OS, Flash USB + OS-Bridge &amp; Partition Storage
              </h2>
              <p className="text-[11px] text-slate-400">
                Ryoku Linux, Ubuntu, CachyOS, Fedora, Rocky &amp; All Linux • Exact GB Tracking
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close wizard"
            className="rounded-full bg-white/[0.06] p-2 text-slate-300 hover:bg-white/15 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Stepper */}
        <div className="flex flex-wrap gap-1.5 border-b border-white/10 bg-white/[0.02] px-6 py-2.5">
          {[
            { num: 1, title: "1. Pick & Download OS" },
            { num: 2, title: "2. Format & Flash USB" },
            { num: 3, title: "3. BitLocker & Any-GB Partition" },
            { num: 4, title: "4. Boot & Choose OS" },
          ].map((s) => (
            <button
              key={s.num}
              type="button"
              onClick={() => goToStep(s.num as 1 | 2 | 3 | 4)}
              className={`rounded-full px-3.5 py-1 text-xs font-medium transition ${
                step === s.num
                  ? "bg-sky-500 text-slate-950 shadow-md shadow-sky-500/20"
                  : "bg-white/[0.05] text-slate-300 hover:bg-white/10"
              }`}
            >
              {s.title}
            </button>
          ))}
        </div>

        <div className="min-w-0 flex-1 space-y-4 overflow-y-auto overflow-x-hidden p-6">
          {statusNotice && (
            <div
              className={`flex items-start justify-between gap-2 rounded-2xl border px-4 py-2.5 text-xs break-words ${
                statusNotice.kind === "error"
                  ? "border-rose-500/45 bg-rose-500/15 text-rose-100"
                  : statusNotice.kind === "info"
                  ? "border-sky-500/40 bg-sky-500/15 text-sky-100"
                  : "border-emerald-500/35 bg-emerald-500/15 text-emerald-100"
              }`}
            >
              <span className="min-w-0 flex-1 break-words">{statusNotice.text}</span>
              <button type="button" onClick={() => setStatusNotice(null)} className="shrink-0">
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {step === 1 && (
            <div className="space-y-4">
              {/* Downloaded Ready Card (prominent at top whenever ISO already downloaded!) */}
              {existingIso && (
                <div className="animate-soft-reveal flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-emerald-400/45 bg-emerald-500/15 p-4">
                  <div className="flex min-w-0 flex-1 items-center gap-3">
                    <OsIcon3D icon={selectedOs.icon} osId={selectedOs.id} size={48} active />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2 text-xs font-bold text-white">
                        <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                        <span className="break-words">
                          Downloaded &amp; Ready: {existingIso.filename} ({existingIso.size_gb.toFixed(2)} GB)
                        </span>
                      </div>
                      <div className="mt-0.5 break-all text-[11px] text-emerald-200/90">
                        Saved in {existingIso.path} • 0.00 GB pending
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => goToStep(2)}
                    className="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-emerald-400 px-4 py-2 text-xs font-bold text-slate-950 shadow-lg shadow-emerald-500/25 hover:bg-emerald-300"
                  >
                    Next: Flash USB + OS-Bridge
                    <ArrowRight className="h-3.5 w-3.5" />
                  </button>
                </div>
              )}

              {/* Strict Determinate GB / Pending Progress Box */}
              {dlProgress && (dlProgress.status === "downloading" || dlProgress.status === "resolving") && (
                <div className="space-y-2 rounded-2xl border border-sky-400/40 bg-slate-950/80 p-4">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                    <span className="font-semibold text-white">
                      {dlProgress.status === "resolving"
                        ? dlProgress.message
                        : `Downloading ${dlProgress.filename}`}
                    </span>
                    <button
                      type="button"
                      onClick={() => void cancelIsoDownload()}
                      className="rounded-full bg-rose-500/20 px-2.5 py-0.5 text-[11px] font-semibold text-rose-300 hover:bg-rose-500/30"
                    >
                      Cancel
                    </button>
                  </div>

                  <div className="h-3 w-full overflow-hidden rounded-full bg-slate-800">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-sky-400 to-emerald-400 transition-all duration-300"
                      style={{
                        width: `${Math.max(4, Math.min(100, dlProgress.percent || 5))}%`,
                      }}
                    />
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-slate-300">
                    <span>
                      <strong className="text-emerald-300">
                        {dlProgress.downloaded_gb.toFixed(2)} GB
                      </strong>{" "}
                      downloaded •{" "}
                      <strong className="text-amber-300">
                        {dlProgress.pending_gb.toFixed(2)} GB
                      </strong>{" "}
                      pending{" "}
                      {dlProgress.total_gb > 0 &&
                        `• Total ${dlProgress.total_gb.toFixed(2)} GB (${dlProgress.percent.toFixed(1)}%)`}
                    </span>
                    <span className="text-sky-300">
                      {dlProgress.speed_mb_s > 0 && `${dlProgress.speed_mb_s.toFixed(1)} MB/s • `}
                      {dlProgress.eta_label}
                    </span>
                  </div>
                </div>
              )}

              <div className="grid gap-2.5 sm:grid-cols-3">
                {catalog.map((item) => {
                  const selected = selectedOsId === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => setSelectedOsId(item.id)}
                      className={`liquid-glass-card flex flex-col items-center rounded-2xl border p-3.5 text-center transition ${
                        selected
                          ? "border-sky-400/60 bg-sky-500/15"
                          : "border-white/10 hover:border-white/25"
                      }`}
                    >
                      <OsIcon3D icon={item.icon} osId={item.id} size={52} active={selected} />
                      <div className="mt-2 text-xs font-semibold text-white">{item.name}</div>
                      <p className="mt-0.5 text-[10px] text-slate-400">{item.tagline}</p>
                      <span className="mt-1 rounded-full bg-white/10 px-2 py-0.5 text-[9px] text-sky-300">
                        {item.size_hint}
                      </span>
                    </button>
                  );
                })}
              </div>

              {/* Download Bar */}
              <div className="rounded-2xl border border-sky-400/30 bg-sky-500/10 p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-bold text-white">
                      Download {selectedOs.name} ({selectedOs.size_hint})
                    </div>
                    <p className="text-[11px] text-slate-300">
                      Shows exact GB downloaded &amp; GB pending in real time before flashing USB.
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={handleDownloadIso}
                      className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                      <Download className="h-3.5 w-3.5" />
                      {busy
                        ? "Downloading..."
                        : existingIso
                        ? "Verify / Re-check ISO"
                        : `Download ${selectedOs.name}`}
                    </button>
                    {selectedOs.official_page && (
                      <button
                        type="button"
                        onClick={() => void openExternalUrl(selectedOs.official_page)}
                        className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/[0.06] px-3 py-1.5 text-[11px] text-white hover:bg-white/15"
                      >
                        Official Website
                        <ExternalLink className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                </div>

                <div className="grid gap-2 sm:grid-cols-2">
                  <input
                    type="text"
                    value={isoPath}
                    onChange={(e) => setIsoPath(e.target.value)}
                    placeholder="Downloaded .iso path"
                    className="rounded-xl border border-white/15 bg-slate-950/80 px-3 py-2 text-xs text-white placeholder:text-slate-500"
                  />
                  <input
                    type="text"
                    value={customIsoUrl}
                    onChange={(e) => setCustomIsoUrl(e.target.value)}
                    placeholder="Or custom https://.../*.iso link"
                    className="rounded-xl border border-white/15 bg-slate-950/80 px-3 py-2 text-xs text-white placeholder:text-slate-500"
                  />
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
              {isoPath && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-emerald-400/35 bg-emerald-500/10 px-4 py-2.5 text-xs">
                  <span className="truncate text-emerald-100">
                    <strong>ISO Ready to Flash:</strong> {isoPath}
                  </span>
                  <span className="rounded-full bg-emerald-500/20 px-2.5 py-0.5 text-[10px] font-semibold text-emerald-300">
                    Ready ✓
                  </span>
                </div>
              )}

              {flashProgress && (
                <div className="space-y-2 rounded-2xl border border-sky-400/40 bg-slate-950/85 p-4">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-bold text-white">{flashProgress.stage}</span>
                    <span className="text-emerald-300">
                      Step {flashProgress.step}/{flashProgress.total_steps}
                    </span>
                  </div>
                  <div className="h-2.5 w-full overflow-hidden rounded-full bg-slate-800">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-sky-400 to-emerald-400 transition-all duration-300"
                      style={{
                        width: `${Math.round((flashProgress.step / flashProgress.total_steps) * 100)}%`,
                      }}
                    />
                  </div>
                  <p className="text-[11px] text-slate-300">{flashProgress.message}</p>
                </div>
              )}

              <div className="rounded-2xl border border-white/10 bg-white/[0.03] p-4 space-y-3">
                <div className="flex items-center justify-between">
                  <div>
                    <h3 className="text-xs font-semibold text-white">
                      Your Attached Pendrives
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {usbReport?.summary ?? "Checking USB drives..."}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void loadAll(targetDrive)}
                    className="inline-flex items-center gap-1 rounded-full bg-white/[0.08] px-3 py-1 text-[11px] text-white hover:bg-white/15"
                  >
                    <RefreshCw className="h-3 w-3" />
                    Refresh USBs
                  </button>
                </div>

                {usbReport?.drives.length ? (
                  <div className="space-y-3">
                    {(() => {
                      const activeUsb =
                        usbReport.drives.find((x) => x.id === selectedUsbId) ??
                        usbReport.drives[0];
                      const isConfirmed = confirmedUsbId === activeUsb.id;
                      return (
                        <div
                          className={`flex flex-wrap items-center justify-between gap-2 rounded-2xl border p-3.5 text-xs ${
                            isConfirmed
                              ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-100"
                              : "border-amber-400/45 bg-amber-500/10 text-amber-100"
                          }`}
                        >
                          <div className="min-w-0 flex-1">
                            <div className="font-bold text-white">
                              {isConfirmed
                                ? `Confirmed Pendrive ✓ — ${activeUsb.label} (${activeUsb.size_gb.toFixed(1)} GB)`
                                : "Is this the pendrive you want to use?"}
                            </div>
                            <p className="mt-0.5 text-[11px] opacity-90">
                              Selected: <strong>{activeUsb.label}</strong> •{" "}
                              {activeUsb.size_gb.toFixed(1)} GB •{" "}
                              {activeUsb.disk_number ? `USB Disk ${activeUsb.disk_number}` : activeUsb.id} (
                              {activeUsb.partitions_summary})
                            </p>
                          </div>
                          {!isConfirmed ? (
                            <button
                              type="button"
                              onClick={() => setConfirmedUsbId(activeUsb.id)}
                              className="shrink-0 rounded-full bg-emerald-400 px-4 py-1.5 text-[11px] font-bold text-slate-950 hover:bg-emerald-300"
                            >
                              Yes, Use This Pendrive ✓
                            </button>
                          ) : (
                            <span className="shrink-0 rounded-full bg-emerald-500/25 px-3 py-1 text-[11px] font-semibold text-emerald-200">
                              Ready to Flash / Format ✓
                            </span>
                          )}
                        </div>
                      );
                    })()}

                    {usbReport.drives.map((d) => {
                      const isSelected = (selectedUsbId ?? usbReport.drives[0]?.id) === d.id;
                      return (
                      <div
                        key={d.id}
                        onClick={() => setSelectedUsbId(d.id)}
                        className={`cursor-pointer rounded-2xl border p-3.5 space-y-2.5 transition ${
                          isSelected
                            ? "border-sky-400/60 bg-slate-950/80 ring-1 ring-sky-400/30"
                            : "border-white/15 bg-slate-950/60 hover:border-white/30"
                        }`}
                      >
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <div className="flex items-center gap-3">
                            <OsIcon3D
                              icon={d.detected_os_icon}
                              osId={d.detected_os_id ?? d.detected_os_icon}
                              size={52}
                              active={d.uefi_bootable || isSelected}
                            />
                            <div>
                              <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-white">
                                <span>
                                  {d.label} ({d.size_gb.toFixed(1)} GB • {d.partition_style})
                                </span>
                                {isSelected && (
                                  <span className="rounded-full bg-sky-500/25 px-2 py-0.5 text-[10px] font-semibold text-sky-300">
                                    Selected
                                  </span>
                                )}
                                {d.needs_format && (
                                  <span className="rounded-full bg-amber-500/20 px-2 py-0.5 text-[10px] font-medium text-amber-300">
                                    Needs Format (RAW)
                                  </span>
                                )}
                                {d.uefi_bootable && (
                                  <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                                    Bootable Ready ✓
                                  </span>
                                )}
                              </div>
                              <div className="mt-0.5 text-[11px] text-sky-300">
                                {d.detected_payload ?? (d.needs_format ? "Empty / unformatted USB — ready for 1-click Format & Flash" : "Clean / standard USB storage")}
                                {d.os_bridge_bundled && " • OS-Bridge Inside USB ✓"}
                              </div>
                              <div className="mt-0.5 text-[10px] text-slate-400">
                                {d.partitions_summary}
                              </div>
                            </div>
                          </div>

                          <div className="flex flex-wrap gap-1.5" onClick={(e) => e.stopPropagation()}>
                            {isoPath && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={() => {
                                  setFlashTargetId(flashTargetId === d.id ? null : d.id);
                                  setFormatTargetId(null);
                                }}
                                className="inline-flex items-center gap-1 rounded-full bg-emerald-400 px-3.5 py-1.5 text-[11px] font-bold text-slate-950 shadow hover:bg-emerald-300"
                              >
                                <Sparkles className="h-3 w-3" />
                                Flash {selectedOs.name} + OS-Bridge (1 Click)
                              </button>
                            )}

                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => {
                                setFormatTargetId(formatTargetId === d.id ? null : d.id);
                                setFlashTargetId(null);
                              }}
                              className="rounded-full border border-amber-400/40 bg-amber-500/15 px-3 py-1.5 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
                            >
                              Format USB Only
                            </button>

                            {!d.needs_format && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await bundleOsBridgeOnUsb(d.id);
                                    showSuccess(msg);
                                    await loadAll(targetDrive);
                                  } catch (e) {
                                    showError(e);
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="rounded-full border border-white/15 bg-white/[0.06] px-3 py-1.5 text-[11px] font-medium text-white hover:bg-white/15"
                              >
                                Put OS-Bridge on USB
                              </button>
                            )}

                            {d.uefi_bootable && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await bootFromUsbNext(d.id);
                                    showSuccess(msg);
                                  } catch (e) {
                                    showError(e);
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="inline-flex items-center gap-1 rounded-full bg-emerald-500 px-3.5 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-emerald-400"
                              >
                                <Power className="h-3 w-3" />
                                Boot Pendrive Next
                              </button>
                            )}
                          </div>
                        </div>

                        {flashTargetId === d.id && (
                          <div className="space-y-2 rounded-xl border border-emerald-400/40 bg-emerald-500/10 p-3 text-xs">
                            <div className="text-emerald-100">
                              OS-Bridge Built-in Flasher: Will erase <strong>{d.label} ({d.id})</strong> ONLY, format GPT FAT32, write{" "}
                              <strong>{selectedOs.name}</strong> boot files, and bundle OS-Bridge EFI inside (PC SSD untouched).
                            </div>
                            <div className="flex flex-wrap items-center justify-end gap-2">
                              <button
                                type="button"
                                disabled={busy}
                                onClick={() => setFlashTargetId(null)}
                                className="rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-xs text-slate-200 hover:bg-white/15"
                              >
                                Cancel
                              </button>
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  setFlashProgress({
                                    step: 1,
                                    total_steps: 4,
                                    stage: "Starting Flash...",
                                    message: `Preparing ${d.label} (${d.id})...`,
                                  });
                                  try {
                                    const msg = await flashIsoToUsb(d.id, isoPath, "OSBRIDGE_CONFIRM");
                                    showSuccess(msg);
                                    setFlashTargetId(null);
                                    await loadAll(targetDrive);
                                  } catch (e) {
                                    showError(e);
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="rounded-full bg-emerald-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-emerald-300"
                              >
                                {busy ? "Flashing USB..." : `Yes, Erase ${d.id} & Flash ${selectedOs.name}`}
                              </button>
                            </div>
                          </div>
                        )}

                        {formatTargetId === d.id && (
                          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-amber-400/35 bg-amber-500/10 p-3 text-xs">
                            <span className="text-amber-100">
                              Erase <strong>{d.label} ({d.id})</strong> ONLY and format to clean GPT FAT32 + OS-Bridge?
                            </span>
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                disabled={busy}
                                onClick={() => setFormatTargetId(null)}
                                className="rounded-full border border-white/15 bg-white/[0.06] px-3 py-1.5 text-xs text-slate-200 hover:bg-white/15"
                              >
                                Cancel
                              </button>
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await formatUsbForLinux(d.id, "OSBRIDGE_CONFIRM");
                                    showSuccess(msg);
                                    setFormatTargetId(null);
                                    await loadAll(targetDrive);
                                  } catch (e) {
                                    showError(e);
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="rounded-full bg-amber-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-amber-300"
                              >
                                {busy ? "Formatting..." : `Yes, Format ${d.id} to GPT FAT32`}
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                      );
                    })}
                  </div>
                ) : (
                  <div className="rounded-xl border border-dashed border-white/15 p-4 text-center text-xs text-slate-400">
                    Plug in a USB pendrive (8 GB+) and click Refresh USBs.
                  </div>
                )}
              </div>

              {/* OS-Bridge Built-in USB Maker Guide */}
              <div className="rounded-2xl border border-sky-500/25 bg-sky-500/10 p-4 space-y-1.5">
                <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                  <Sparkles className="h-3.5 w-3.5 text-sky-400" />
                  OS-Bridge Built-In Bootable USB Maker (100% Native)
                </div>
                <p className="text-[11px] text-slate-300">
                  {isoPath
                    ? `ISO ready (${isoPath}). Click the green 'Flash ${selectedOs.name} + OS-Bridge (1 Click)' button on your pendrive card above to format, write bootable files, and embed uefi-bridge.efi automatically.`
                    : `Pick or download ${selectedOs.name} in Step 1 first — then click 'Flash ${selectedOs.name} + OS-Bridge (1 Click)' on your pendrive card above.`}
                </p>
              </div>
            </div>
          )}

          {step === 3 && diskLayout && (
            <div className="space-y-4">
              {/* BitLocker Card */}
              <div
                className={`rounded-2xl border p-4 space-y-2 ${
                  diskLayout.bitlocker.protection_on
                    ? "border-amber-400/45 bg-amber-500/10"
                    : "border-emerald-500/30 bg-emerald-500/10"
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-bold text-white">
                    {diskLayout.bitlocker.protection_on ? (
                      <ShieldAlert className="h-4 w-4 text-amber-300" />
                    ) : (
                      <Lock className="h-4 w-4 text-emerald-400" />
                    )}
                    <span>{diskLayout.bitlocker.status_label}</span>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          const res = await getBitLockerKey();
                          setBitlockerKeyText(res);
                        } catch (e) {
                          showError(e);
                        }
                      }}
                      className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/[0.08] px-3 py-1 text-[11px] text-white hover:bg-white/15"
                    >
                      <KeyRound className="h-3 w-3" />
                      Check Recovery Key
                    </button>
                    {diskLayout.bitlocker.protection_on && (
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            const msg = await suspendBitLocker();
                            showSuccess(msg);
                            await loadAll(targetDrive);
                          } catch (e) {
                            showError(e);
                          }
                        }}
                        className="rounded-full bg-amber-400 px-3.5 py-1 text-[11px] font-bold text-slate-950 hover:bg-amber-300"
                      >
                        Pause BitLocker Safely
                      </button>
                    )}
                  </div>
                </div>
                <p className="text-[11px] text-slate-200">{diskLayout.bitlocker.detail}</p>
                {bitlockerKeyText && (
                  <pre className="max-h-28 overflow-y-auto rounded-xl bg-black/50 p-2.5 font-mono text-[10px] text-emerald-200">
                    {bitlockerKeyText}
                  </pre>
                )}
              </div>

              {/* Multi-Disk + Any-GB Allocator */}
              <div className="rounded-2xl border border-white/10 bg-white/[0.03] p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                      <HardDrive className="h-4 w-4 text-sky-400" />
                      {diskLayout.disk_name} ({diskLayout.total_gb.toFixed(0)} GB)
                    </div>
                    <p className="text-[11px] text-slate-400">{diskLayout.summary}</p>
                  </div>

                  {/* Select Which SSD/HDD Partition to Shrink */}
                  {diskLayout.resizable_volumes.length > 0 && (
                    <label className="flex items-center gap-1.5 text-[11px] text-slate-300">
                      <span>Drive:</span>
                      <select
                        value={targetDrive}
                        onChange={(e) => {
                          const v = e.target.value;
                          setTargetDrive(v);
                          void loadAll(v);
                        }}
                        className="rounded-xl border border-white/15 bg-slate-950 px-2.5 py-1 text-xs font-semibold text-white"
                      >
                        {diskLayout.resizable_volumes.map((dl) => (
                          <option key={dl} value={dl}>
                            {dl}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                </div>

                {diskLayout.shrink_blocker?.found && (
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-400/45 bg-amber-500/10 p-3 text-xs text-amber-100">
                    <div className="min-w-0 flex-1">
                      <div className="font-bold text-amber-200">
                        Unlock Full Free Space ({diskLayout.free_gb.toFixed(0)} GB Free)
                      </div>
                      <p className="mt-0.5 text-[11px] text-amber-100/90">
                        {diskLayout.shrink_blocker.detail}
                      </p>
                    </div>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={async () => {
                        setBusy(true);
                        try {
                          const msg = await unblockShrinkSpace(targetDrive);
                          showSuccess(msg);
                          await loadAll(targetDrive);
                        } catch (e) {
                          showError(e);
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="shrink-0 rounded-full bg-amber-400 px-3.5 py-1.5 text-[11px] font-bold text-slate-950 hover:bg-amber-300 disabled:opacity-50"
                    >
                      Unlock Full SSD Space (1 Click)
                    </button>
                  </div>
                )}

                <div>
                  <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">
                    Current SSD/HDD Layout ({diskLayout.resizable_drive})
                  </div>
                  {renderStorageBar(diskLayout.current_segments)}
                </div>

                {shrinkPlan && (
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-wider text-emerald-300">
                      After Carving {shrinkGb} GB Unallocated Space
                    </div>
                    {renderStorageBar(shrinkPlan.after_segments)}
                  </div>
                )}

                {/* Any Exact Number of GB + Slider + Quick Chips */}
                <div className="space-y-2 rounded-2xl border border-white/10 bg-black/30 p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-white">
                      Allocate Space for {selectedOs.name} (Any GB)
                    </span>
                    <div className="flex items-center gap-2">
                      <input
                        type="number"
                        min={30}
                        max={maxShrinkInt}
                        step={1}
                        value={shrinkGb}
                        onChange={(e) => {
                          const val = Number.parseInt(e.target.value || "30", 10);
                          if (!Number.isNaN(val)) {
                            setShrinkGb(Math.max(30, Math.min(maxShrinkInt, val)));
                          }
                        }}
                        className="w-24 rounded-xl border border-emerald-400/50 bg-slate-950 px-2.5 py-1 text-right text-xs font-bold text-emerald-300"
                      />
                      <span className="text-xs text-slate-300">
                        GB (max {maxShrinkInt} GB)
                      </span>
                    </div>
                  </div>

                  <input
                    type="range"
                    min={30}
                    max={maxShrinkInt}
                    step={1}
                    value={Math.min(shrinkGb, maxShrinkInt)}
                    onChange={(e) => setShrinkGb(Number(e.target.value))}
                    className="w-full accent-emerald-400"
                  />

                  <div className="flex flex-wrap gap-1.5">
                    {[50, 100, 150, 250, 500]
                      .filter((g) => g <= maxShrinkInt)
                      .map((preset) => (
                        <button
                          key={preset}
                          type="button"
                          onClick={() => setShrinkGb(preset)}
                          className={`rounded-full px-2.5 py-0.5 text-[10px] font-semibold transition ${
                            shrinkGb === preset
                              ? "bg-emerald-500 text-slate-950"
                              : "bg-white/[0.07] text-slate-300 hover:bg-white/15"
                          }`}
                        >
                          {preset} GB
                        </button>
                      ))}
                  </div>
                </div>

                <div className="grid gap-1.5 sm:grid-cols-2">
                  {diskLayout.gates.map((g) => (
                    <div
                      key={g.id}
                      className={`flex items-start gap-2 rounded-xl border px-3 py-2 text-[11px] ${
                        g.passed
                          ? "border-emerald-500/25 bg-emerald-500/10 text-emerald-200"
                          : "border-amber-500/35 bg-amber-500/10 text-amber-200"
                      }`}
                    >
                      {g.passed ? (
                        <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                      ) : (
                        <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                      )}
                      <div>
                        <div className="font-semibold">{g.label}</div>
                        <div className="text-[10px] opacity-85">{g.detail}</div>
                      </div>
                    </div>
                  ))}
                </div>

                <div className="border-t border-white/10 pt-3">
                  {confirmShrinkOpen ? (
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-emerald-400/40 bg-emerald-500/10 p-3 text-xs">
                      <span className="text-emerald-100">
                        Safely shrink <strong>{targetDrive}</strong> by <strong>{shrinkGb} GB</strong> without deleting any files?
                      </span>
                      <div className="flex items-center gap-2">
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => setConfirmShrinkOpen(false)}
                          className="rounded-full border border-white/15 bg-white/[0.06] px-3 py-1.5 text-xs text-slate-200 hover:bg-white/15"
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          disabled={busy || !diskLayout.gates_passed}
                          onClick={async () => {
                            setBusy(true);
                            try {
                              const res = await executeSafeShrink(shrinkGb, "OSBRIDGE_CONFIRM", targetDrive);
                              setShrinkPlan(res);
                              showSuccess(res.message);
                              setConfirmShrinkOpen(false);
                              await loadAll(targetDrive);
                            } catch (e) {
                              showError(e);
                            } finally {
                              setBusy(false);
                            }
                          }}
                          className="rounded-full bg-emerald-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-emerald-300 disabled:opacity-50"
                        >
                          {busy ? "Resizing SSD..." : `Yes, Shrink ${targetDrive} by ${shrinkGb} GB`}
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div className="flex justify-end">
                      <button
                        type="button"
                        disabled={busy || !diskLayout.gates_passed}
                        onClick={() => setConfirmShrinkOpen(true)}
                        className="rounded-full bg-emerald-500 px-5 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                      >
                        Auto-Partition ({shrinkGb} GB) Safely
                      </button>
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {step === 4 && (
            <div className="space-y-3">
              {[
                {
                  icon: Usb,
                  title: "1. Flash USB + Put OS-Bridge Inside",
                  detail:
                    "In Step 2, click 'Flash + OS-Bridge (1 Click)' on your pendrive to write Ryoku / Ubuntu / CachyOS AND embed uefi-bridge.efi & attach-linux.sh onto your USB.",
                },
                {
                  icon: Layers,
                  title: `2. Install ${selectedOs.name} Into Your ${shrinkGb} GB Free Space`,
                  detail: `Boot your pendrive ('Boot Pendrive Next'), then select the ${shrinkGb} GB Unallocated Free Space on your SSD/HDD. Existing Windows files stay completely untouched.`,
                },
                {
                  icon: ShieldCheck,
                  title: "3. OS-Bridge Menu at Every Boot (No Default Forcing You)",
                  detail:
                    "Run 'sudo bash attach-linux.sh' from the USB right after installing Linux. OS-Bridge sits at startup calmly showing Windows 11 + Ryoku + Ubuntu/CachyOS with Always Ask active!",
                },
              ].map((s) => {
                const Icon = s.icon;
                return (
                  <div
                    key={s.title}
                    className="flex items-start gap-3 rounded-2xl border border-white/10 bg-white/[0.04] p-4"
                  >
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-2xl bg-sky-500/20 text-sky-300">
                      <Icon className="h-4 w-4" />
                    </div>
                    <div>
                      <div className="text-xs font-semibold text-white">{s.title}</div>
                      <p className="mt-1 text-[11px] leading-relaxed text-slate-300">{s.detail}</p>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-white/10 px-6 py-3.5">
          <button
            type="button"
            disabled={step === 1}
            onClick={() => goToStep((step > 1 ? step - 1 : step) as 1 | 2 | 3 | 4)}
            className="rounded-full border border-white/15 bg-white/[0.04] px-4 py-1.5 text-xs text-slate-300 hover:bg-white/10 disabled:opacity-40"
          >
            Back
          </button>
          <div className="flex gap-2">
            {step < 4 ? (
              <button
                type="button"
                onClick={() => goToStep((step < 4 ? step + 1 : step) as 1 | 2 | 3 | 4)}
                className="rounded-full bg-sky-500 px-5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
              >
                Next Step
              </button>
            ) : (
              <button
                type="button"
                onClick={onClose}
                className="rounded-full bg-emerald-500 px-5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
              >
                Done
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
