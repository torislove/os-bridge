import React, { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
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
  Wrench,
  X,
} from "lucide-react";
import {
  bootFromUsbNext,
  bundleOsBridgeOnUsb,
  cancelIsoDownload,
  detectRufus,
  downloadDistroIso,
  executeSafeShrink,
  findExistingIso,
  formatUsbForLinux,
  getBitLockerKey,
  inspectDiskLayout,
  inspectUsbDrives,
  installRufusViaWinget,
  isTauriRuntime,
  launchRufus,
  listDistroCatalog,
  openExternalUrl,
  previewShrinkPlan,
  suspendBitLocker,
} from "../lib/tauri";
import type {
  DiskLayoutReport,
  DistroCatalogItem,
  IsoProgressEvent,
  PartitionSegment,
  RufusStatus,
  ShrinkPreviewPlan,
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
  const [isoPath, setIsoPath] = useState("");
  const [customIsoUrl, setCustomIsoUrl] = useState("");
  const [dlProgress, setDlProgress] = useState<IsoProgressEvent | null>(null);
  const [usbReport, setUsbReport] = useState<UsbInspectionReport | null>(null);
  const [rufus, setRufus] = useState<RufusStatus | null>(null);
  const [diskLayout, setDiskLayout] = useState<DiskLayoutReport | null>(null);
  const [shrinkGb, setShrinkGb] = useState(60);
  const [shrinkPlan, setShrinkPlan] = useState<ShrinkPreviewPlan | null>(null);
  const [confirmShrinkText, setConfirmShrinkText] = useState("");
  const [formatTargetId, setFormatTargetId] = useState<string | null>(null);
  const [formatConfirmText, setFormatConfirmText] = useState("");
  const [bitlockerKeyText, setBitlockerKeyText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    try {
      const [cat, usb, rf, disk] = await Promise.all([
        listDistroCatalog(),
        inspectUsbDrives(),
        detectRufus(),
        inspectDiskLayout(),
      ]);
      setCatalog(cat);
      setUsbReport(usb);
      setRufus(rf);
      setDiskLayout(disk);
      setShrinkGb(Math.max(30, Math.round(disk.recommended_linux_gb)));
    } catch (err) {
      setStatusMsg(String(err));
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    setStep(initialStep);
    if (initialDistroId) setSelectedOsId(initialDistroId);
    void loadAll();
  }, [open, initialStep, initialDistroId, loadAll]);

  useEffect(() => {
    if (!open) return;
    void findExistingIso(selectedOsId)
      .then((found) => {
        if (found) setIsoPath(found);
      })
      .catch(() => {});
  }, [open, selectedOsId]);

  useEffect(() => {
    if (!open || !isTauriRuntime()) return;
    const unlisten = listen<IsoProgressEvent>("iso-download-progress", (e) => {
      setDlProgress(e.payload);
      if (e.payload.file_path) {
        setIsoPath(e.payload.file_path);
      }
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [open]);

  useEffect(() => {
    if (!open || !diskLayout) return;
    void previewShrinkPlan(shrinkGb)
      .then(setShrinkPlan)
      .catch(() => {});
  }, [open, diskLayout, shrinkGb]);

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
      size_hint: "~2.8 GB ISO",
    };

  const handleDownloadIso = async () => {
    setBusy(true);
    setStatusMsg(null);
    setDlProgress({
      distro_id: selectedOs.id,
      filename: selectedOs.recommended_filename,
      downloaded_mb: 0,
      status: "resolving",
      file_path: null,
      message: `Starting download for ${selectedOs.name}...`,
    });
    try {
      const res = await downloadDistroIso(selectedOs.id, customIsoUrl || undefined);
      if (res.startsWith("OPEN_URL:")) {
        const url = res.replace("OPEN_URL:", "");
        await openExternalUrl(url);
        setStatusMsg(
          `Opened official release page for ${selectedOs.name}. Once the .iso finishes downloading in your browser, paste or drop its path below.`
        );
      } else {
        setIsoPath(res);
        setStatusMsg(`Ready! Downloaded ${selectedOs.name} ISO to ${res}`);
      }
    } catch (e) {
      setStatusMsg(String(e));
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
                Download OS, Make Bootable Pendrive &amp; Free Space
              </h2>
              <p className="text-[11px] text-slate-400">
                Ryoku Linux, Ubuntu, CachyOS, Fedora, Rocky &amp; Every Linux • BitLocker Guard Included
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
            { num: 3, title: "3. BitLocker & Free Space" },
            { num: 4, title: "4. Boot & Attach" },
          ].map((s) => (
            <button
              key={s.num}
              type="button"
              onClick={() => setStep(s.num as 1 | 2 | 3 | 4)}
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

        <div className="flex-1 space-y-4 overflow-y-auto p-6">
          {statusMsg && (
            <div className="flex items-center justify-between gap-2 rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-200">
              <span>{statusMsg}</span>
              <button type="button" onClick={() => setStatusMsg(null)}>
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {step === 1 && (
            <div className="space-y-4">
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

              {/* In-App ISO Downloader */}
              <div className="rounded-2xl border border-sky-400/30 bg-sky-500/10 p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-bold text-white">
                      Download {selectedOs.name} Directly Inside OS-Bridge
                    </div>
                    <p className="text-[11px] text-slate-300">
                      Saves cleanly to Downloads\OSBridge-ISOs so Rufus can flash it right onto your USB.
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
                      {busy ? "Downloading..." : `Download ${selectedOs.name}`}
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

                {dlProgress && dlProgress.status === "downloading" && (
                  <div className="space-y-1.5 rounded-xl bg-black/40 p-3">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="text-sky-200">{dlProgress.message}</span>
                      <button
                        type="button"
                        onClick={() => void cancelIsoDownload()}
                        className="text-rose-300 underline"
                      >
                        Cancel
                      </button>
                    </div>
                    <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
                      <div className="h-full w-1/2 animate-pulse rounded-full bg-emerald-400" />
                    </div>
                  </div>
                )}

                <div className="grid gap-2 sm:grid-cols-2">
                  <input
                    type="text"
                    value={isoPath}
                    onChange={(e) => setIsoPath(e.target.value)}
                    placeholder="Local .iso path (auto-filled when downloaded)"
                    className="rounded-xl border border-white/15 bg-slate-950/80 px-3 py-2 text-xs text-white placeholder:text-slate-500"
                  />
                  <input
                    type="text"
                    value={customIsoUrl}
                    onChange={(e) => setCustomIsoUrl(e.target.value)}
                    placeholder="Or paste custom https://.../*.iso link"
                    className="rounded-xl border border-white/15 bg-slate-950/80 px-3 py-2 text-xs text-white placeholder:text-slate-500"
                  />
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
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
                    onClick={() => void loadAll()}
                    className="inline-flex items-center gap-1 rounded-full bg-white/[0.08] px-3 py-1 text-[11px] text-white hover:bg-white/15"
                  >
                    <RefreshCw className="h-3 w-3" />
                    Refresh USBs
                  </button>
                </div>

                {usbReport?.drives.length ? (
                  <div className="space-y-3">
                    {usbReport.drives.map((d) => (
                      <div
                        key={d.id}
                        className="rounded-2xl border border-white/15 bg-slate-950/60 p-3.5 space-y-2.5"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <div className="flex items-center gap-3">
                            <OsIcon3D
                              icon={d.detected_os_icon}
                              osId={d.detected_os_id ?? d.detected_os_icon}
                              size={52}
                              active={d.uefi_bootable}
                            />
                            <div>
                              <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-white">
                                <span>
                                  {d.label} ({d.size_gb.toFixed(1)} GB • {d.partition_style})
                                </span>
                                {d.uefi_bootable && (
                                  <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                                    Bootable Ready ✓
                                  </span>
                                )}
                              </div>
                              <div className="mt-0.5 text-[11px] text-sky-300">
                                {d.detected_payload ?? "Blank / standard USB storage"}
                                {d.os_bridge_bundled && " • OS-Bridge Inside USB ✓"}
                              </div>
                              <div className="mt-0.5 text-[10px] text-slate-400">
                                {d.partitions_summary}
                              </div>
                            </div>
                          </div>

                          <div className="flex flex-wrap gap-1.5">
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => {
                                setFormatTargetId(formatTargetId === d.id ? null : d.id);
                                setFormatConfirmText("");
                              }}
                              className="rounded-full border border-amber-400/40 bg-amber-500/15 px-3 py-1.5 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
                            >
                              Format for Linux
                            </button>

                            <button
                              type="button"
                              disabled={busy}
                              onClick={async () => {
                                setBusy(true);
                                try {
                                  const msg = await bundleOsBridgeOnUsb(d.id);
                                  setStatusMsg(msg);
                                  await loadAll();
                                } catch (e) {
                                  setStatusMsg(String(e));
                                } finally {
                                  setBusy(false);
                                }
                              }}
                              className="rounded-full border border-white/15 bg-white/[0.06] px-3 py-1.5 text-[11px] font-medium text-white hover:bg-white/15"
                            >
                              Put OS-Bridge on USB
                            </button>

                            {d.uefi_bootable && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await bootFromUsbNext(d.id);
                                    setStatusMsg(msg);
                                  } catch (e) {
                                    setStatusMsg(String(e));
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

                        {formatTargetId === d.id && (
                          <div className="flex flex-wrap items-center gap-2 rounded-xl border border-amber-400/35 bg-amber-500/10 p-2.5">
                            <input
                              type="text"
                              value={formatConfirmText}
                              onChange={(e) => setFormatConfirmText(e.target.value)}
                              placeholder={`Type FORMAT USB to format ${d.id} safely`}
                              className="flex-1 rounded-full border border-white/15 bg-slate-950/85 px-3 py-1.5 text-xs text-white"
                            />
                            <button
                              type="button"
                              disabled={busy}
                              onClick={async () => {
                                setBusy(true);
                                try {
                                  const msg = await formatUsbForLinux(d.id, formatConfirmText);
                                  setStatusMsg(msg);
                                  setFormatTargetId(null);
                                  await loadAll();
                                } catch (e) {
                                  setStatusMsg(String(e));
                                } finally {
                                  setBusy(false);
                                }
                              }}
                              className="rounded-full bg-amber-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-amber-300"
                            >
                              Format to GPT FAT32
                            </button>
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                ) : (
                  <div className="rounded-xl border border-dashed border-white/15 p-4 text-center text-xs text-slate-400">
                    Plug in a USB pendrive (8 GB+) and click Refresh USBs.
                  </div>
                )}
              </div>

              {/* Rufus Integration Card */}
              <div className="rounded-2xl border border-sky-500/25 bg-sky-500/10 p-4 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                      <Sparkles className="h-3.5 w-3.5 text-sky-400" />
                      Flash {selectedOs.name} with Rufus
                    </div>
                    <p className="mt-0.5 text-[11px] text-slate-300">
                      {rufus?.message ?? "Checking Rufus..."}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    {!rufus?.installed && rufus?.winget_available && (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const msg = await installRufusViaWinget();
                            setStatusMsg(msg);
                            await loadAll();
                          } catch (e) {
                            setStatusMsg(String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="rounded-full bg-white/15 px-3.5 py-1.5 text-[11px] font-semibold text-white hover:bg-white/25"
                      >
                        Install Rufus (1 Click)
                      </button>
                    )}

                    <button
                      type="button"
                      disabled={busy}
                      onClick={async () => {
                        setBusy(true);
                        try {
                          const msg = await launchRufus(isoPath || undefined);
                          setStatusMsg(msg);
                        } catch (e) {
                          setStatusMsg(String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="inline-flex items-center gap-1.5 rounded-full bg-sky-500 px-4 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-sky-400"
                    >
                      <Wrench className="h-3 w-3" />
                      Open Rufus (Pre-fill ISO)
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}

          {step === 3 && diskLayout && (
            <div className="space-y-4">
              {/* BitLocker Guided Card */}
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
                          setStatusMsg(String(e));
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
                            setStatusMsg(msg);
                            await loadAll();
                          } catch (e) {
                            setStatusMsg(String(e));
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

              {/* Free Space Allocator */}
              <div className="rounded-2xl border border-white/10 bg-white/[0.03] p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                      <HardDrive className="h-4 w-4 text-sky-400" />
                      {diskLayout.disk_name} ({diskLayout.total_gb.toFixed(0)} GB)
                    </div>
                    <p className="text-[11px] text-slate-400">{diskLayout.summary}</p>
                  </div>
                  <span className="rounded-full bg-emerald-500/20 px-3 py-1 text-xs font-semibold text-emerald-300">
                    Free {shrinkGb} GB for {selectedOs.name}
                  </span>
                </div>

                <div>
                  <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">
                    Current SSD Layout
                  </div>
                  {renderStorageBar(diskLayout.current_segments)}
                </div>

                {shrinkPlan && (
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-wider text-emerald-300">
                      After Freeing Space Safely
                    </div>
                    {renderStorageBar(shrinkPlan.after_segments)}
                  </div>
                )}

                <div className="space-y-1">
                  <div className="flex justify-between text-[11px] text-slate-300">
                    <span>Space to allocate for {selectedOs.name}</span>
                    <span>Max safe: {diskLayout.max_shrinkable_gb.toFixed(1)} GB</span>
                  </div>
                  <input
                    type="range"
                    min={30}
                    max={Math.max(35, Math.floor(diskLayout.max_shrinkable_gb))}
                    step={5}
                    value={shrinkGb}
                    onChange={(e) => setShrinkGb(Number(e.target.value))}
                    className="w-full accent-emerald-400"
                  />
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

                <div className="flex flex-wrap items-center gap-2 border-t border-white/10 pt-3">
                  <input
                    type="text"
                    value={confirmShrinkText}
                    onChange={(e) => setConfirmShrinkText(e.target.value)}
                    placeholder="Type SHRINK SAFELY to confirm"
                    className="flex-1 rounded-full border border-white/15 bg-slate-950/80 px-3.5 py-2 text-xs text-white placeholder:text-slate-500"
                  />
                  <button
                    type="button"
                    disabled={busy || !diskLayout.gates_passed}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        const res = await executeSafeShrink(shrinkGb, confirmShrinkText);
                        setShrinkPlan(res);
                        setStatusMsg(res.message);
                      } catch (e) {
                        setStatusMsg(String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="rounded-full bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                  >
                    Free Up Space Safely
                  </button>
                </div>
              </div>
            </div>
          )}

          {step === 4 && (
            <div className="space-y-3">
              {[
                {
                  icon: Usb,
                  title: "1. Flash USB & Put OS-Bridge Inside",
                  detail:
                    "In Step 2, flash your downloaded ISO (Ryoku, Ubuntu, CachyOS, Fedora) onto your USB with Rufus, then click 'Put OS-Bridge on USB' so attach-linux.sh & uefi-bridge.efi sit inside your pendrive.",
                },
                {
                  icon: Layers,
                  title: `2. Install ${selectedOs.name} Into Your Free Space`,
                  detail: `Boot your pendrive ('Boot Pendrive Next'), then pick the ${shrinkGb} GB Unallocated Free Space on your SSD. Windows 11 stays completely untouched.`,
                },
                {
                  icon: ShieldCheck,
                  title: "3. Connect All 3 OSes Automatically",
                  detail:
                    "After Linux finishes installing, open OSBridge on your USB and run 'sudo bash attach-linux.sh' (or use OS-Bridge). Every startup will calmly show Windows 11 + Ryoku / Ubuntu / CachyOS with no timer rushing you!",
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
            onClick={() => setStep((s) => (s > 1 ? ((s - 1) as 1 | 2 | 3 | 4) : s))}
            className="rounded-full border border-white/15 bg-white/[0.04] px-4 py-1.5 text-xs text-slate-300 hover:bg-white/10 disabled:opacity-40"
          >
            Back
          </button>
          <div className="flex gap-2">
            {step < 4 ? (
              <button
                type="button"
                onClick={() => setStep((s) => (s < 4 ? ((s + 1) as 1 | 2 | 3 | 4) : s))}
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
