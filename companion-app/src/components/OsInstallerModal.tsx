import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ExternalLink,
  HardDrive,
  Layers,
  Power,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Usb,
  Wrench,
  X,
} from "lucide-react";
import {
  bootFromUsbNext,
  bundleOsBridgeOnUsb,
  detectRufus,
  executeSafeShrink,
  inspectDiskLayout,
  inspectUsbDrives,
  installRufusViaWinget,
  launchRufus,
  openExternalUrl,
  previewShrinkPlan,
} from "../lib/tauri";
import type {
  DiskLayoutReport,
  PartitionSegment,
  RufusStatus,
  ShrinkPreviewPlan,
  UsbInspectionReport,
} from "../types/bridge";
import { OsIcon3D } from "./OsIcon3D";

interface OsInstallerModalProps {
  open: boolean;
  initialStep?: 1 | 2 | 3 | 4;
  onClose: () => void;
}

const OS_CATALOG = [
  {
    id: "ubuntu",
    name: "Ubuntu 24.04 LTS",
    tagline: "Best all-round Linux for beginners & developers",
    icon: "ubuntu",
    url: "https://ubuntu.com/download/desktop",
  },
  {
    id: "cachyos",
    name: "CachyOS (Arch)",
    tagline: "Fastest desktop & gaming optimized Arch Linux",
    icon: "arch",
    url: "https://cachyos.org/download/",
  },
  {
    id: "fedora",
    name: "Fedora 41 Workstation",
    tagline: "Clean, modern GNOME desktop & rock-solid updates",
    icon: "fedora",
    url: "https://fedoraproject.org/workstation/download",
  },
  {
    id: "mint",
    name: "Linux Mint 22",
    tagline: "Familiar Windows-style layout out of the box",
    icon: "linux",
    url: "https://linuxmint.com/download.php",
  },
  {
    id: "windows",
    name: "Windows 11",
    tagline: "Official Windows ISO for multi-boot setups",
    icon: "windows",
    url: "https://www.microsoft.com/software-download/windows11",
  },
];

export const OsInstallerModal: React.FC<OsInstallerModalProps> = ({
  open,
  initialStep = 1,
  onClose,
}) => {
  const [step, setStep] = useState<1 | 2 | 3 | 4>(initialStep);
  const [selectedOsId, setSelectedOsId] = useState("ubuntu");
  const [isoPath, setIsoPath] = useState("");
  const [usbReport, setUsbReport] = useState<UsbInspectionReport | null>(null);
  const [rufus, setRufus] = useState<RufusStatus | null>(null);
  const [diskLayout, setDiskLayout] = useState<DiskLayoutReport | null>(null);
  const [shrinkGb, setShrinkGb] = useState(60);
  const [shrinkPlan, setShrinkPlan] = useState<ShrinkPreviewPlan | null>(null);
  const [confirmShrinkText, setConfirmShrinkText] = useState("");
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    try {
      const [usb, rf, disk] = await Promise.all([
        inspectUsbDrives(),
        detectRufus(),
        inspectDiskLayout(),
      ]);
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
    void loadAll();
  }, [open, initialStep, loadAll]);

  useEffect(() => {
    if (!open || !diskLayout) return;
    void previewShrinkPlan(shrinkGb)
      .then(setShrinkPlan)
      .catch(() => {});
  }, [open, diskLayout, shrinkGb]);

  if (!open) return null;

  const selectedOs = OS_CATALOG.find((o) => o.id === selectedOsId) ?? OS_CATALOG[0];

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
      <div className="liquid-glass animate-soft-reveal flex max-h-[90vh] w-full max-w-3xl flex-col overflow-hidden rounded-[28px] border border-white/15 text-slate-100">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-white/10 px-6 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-2xl bg-emerald-500/20 text-emerald-300">
              <Usb className="h-4 w-4" />
            </div>
            <div>
              <h2 id="installer-title" className="text-base font-bold text-white">
                Guided OS Installer, Rufus &amp; Safe Auto-Partitioner
              </h2>
              <p className="text-[11px] text-slate-400">
                Zero-data-loss workflow • Removable USBs only • 7 safety gates enforced
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close installer wizard"
            className="rounded-full bg-white/[0.06] p-2 text-slate-300 hover:bg-white/15 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Stepper Pills */}
        <div className="flex flex-wrap gap-1.5 border-b border-white/10 bg-white/[0.02] px-6 py-2.5">
          {[
            { num: 1, title: "1. Pick OS & ISO" },
            { num: 2, title: "2. Pendrive & Rufus" },
            { num: 3, title: "3. Auto-Partition Space" },
            { num: 4, title: "4. Boot USB & Attach" },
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

        {/* Body */}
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
                {OS_CATALOG.map((item) => {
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
                      <OsIcon3D icon={item.icon} osId={item.id} size={56} active={selected} />
                      <div className="mt-2 text-xs font-semibold text-white">{item.name}</div>
                      <p className="mt-0.5 text-[10px] text-slate-400">{item.tagline}</p>
                    </button>
                  );
                })}
              </div>

              <div className="rounded-2xl border border-white/10 bg-white/[0.03] p-4 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-xs font-semibold text-white">
                    ISO File Path (Optional — Pre-fills Rufus Automatically)
                  </span>
                  <button
                    type="button"
                    onClick={() => void openExternalUrl(selectedOs.url)}
                    className="inline-flex items-center gap-1 rounded-full bg-white/[0.08] px-3 py-1 text-[11px] font-medium text-sky-300 hover:bg-white/15"
                  >
                    Download {selectedOs.name} ISO
                    <ExternalLink className="h-3 w-3" />
                  </button>
                </div>
                <input
                  type="text"
                  value={isoPath}
                  onChange={(e) => setIsoPath(e.target.value)}
                  placeholder="e.g. C:\Users\manoj\Downloads\ubuntu-24.04-desktop-amd64.iso"
                  className="w-full rounded-xl border border-white/15 bg-slate-950/80 px-3 py-2 text-xs text-white placeholder:text-slate-500"
                />
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
              {/* Detected Bootable Pendrives */}
              <div className="rounded-2xl border border-white/10 bg-white/[0.03] p-4 space-y-3">
                <div className="flex items-center justify-between">
                  <div>
                    <h3 className="text-xs font-semibold text-white">
                      Bootable Pendrive Auto-Detection
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {usbReport?.summary ?? "Scanning removable USB drives..."}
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
                  <div className="space-y-2.5">
                    {usbReport.drives.map((d) => (
                      <div
                        key={d.id}
                        className="rounded-2xl border border-white/15 bg-slate-950/60 p-3.5 space-y-2"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <div className="flex items-center gap-2 text-xs font-semibold text-white">
                              <span>
                                {d.id} • {d.label} ({d.size_gb.toFixed(1)} GB • {d.filesystem} / {d.partition_style})
                              </span>
                              {d.uefi_bootable ? (
                                <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                                  UEFI Bootable Ready
                                </span>
                              ) : (
                                <span className="rounded-full bg-slate-600/30 px-2 py-0.5 text-[10px] text-slate-300">
                                  Needs Flash
                                </span>
                              )}
                            </div>
                            <div className="mt-0.5 text-[11px] text-sky-300">
                              {d.detected_payload ?? "Blank / standard USB storage"}
                              {d.os_bridge_bundled && " • OS-Bridge Auto-Attach Bundled ✓"}
                            </div>
                            <div className="mt-0.5 text-[10px] text-slate-400">
                              Partitions: {d.partitions_summary}
                            </div>
                            {d.guide_steps.length > 0 && (
                              <ul className="mt-1.5 space-y-0.5 text-[11px] text-slate-300">
                                {d.guide_steps.map((gs) => (
                                  <li key={gs}>• {gs}</li>
                                ))}
                              </ul>
                            )}
                            {d.ventoy_isos.length > 0 && (
                              <div className="mt-1 text-[10px] text-slate-400">
                                Ventoy ISOs: {d.ventoy_isos.join(", ")}
                              </div>
                            )}
                            {d.legacy_warning && (
                              <div className="mt-1 flex items-center gap-1 text-[11px] text-amber-300">
                                <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                                {d.legacy_warning}
                              </div>
                            )}
                          </div>

                          <div className="flex flex-wrap gap-1.5">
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
                              Bundle Auto-Attach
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
                      Rufus Bridge Integration (Windows)
                    </div>
                    <p className="mt-0.5 text-[11px] text-slate-300">
                      {rufus?.message ?? "Checking Rufus installation..."}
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
                        Install Official Rufus (winget)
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
                {rufus && <p className="text-[10px] text-slate-400">{rufus.license_note}</p>}
              </div>
            </div>
          )}

          {step === 3 && diskLayout && (
            <div className="space-y-4">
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
                    Reserve {shrinkGb} GB Unallocated
                  </span>
                </div>

                <div>
                  <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">
                    Before Shrink
                  </div>
                  {renderStorageBar(diskLayout.current_segments)}
                </div>

                {shrinkPlan && (
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-wider text-emerald-300">
                      After Safe Shrink Preview
                    </div>
                    {renderStorageBar(shrinkPlan.after_segments)}
                  </div>
                )}

                <div className="space-y-1">
                  <div className="flex justify-between text-[11px] text-slate-300">
                    <span>Space for {selectedOs.name}</span>
                    <span>
                      Max safe limit: {diskLayout.max_shrinkable_gb.toFixed(1)} GB
                    </span>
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

                {/* 7 Safety Preflight Gates */}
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
                      <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                      <div>
                        <div className="font-semibold">{g.label}</div>
                        <div className="text-[10px] opacity-85">{g.detail}</div>
                      </div>
                    </div>
                  ))}
                </div>

                {/* Guarded Confirm Shrink */}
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
                    Carve Free Space Safely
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
                  title: "1. Reboot Straight Into Your Pendrive (No F12 Spamming)",
                  detail:
                    "Use 'Boot Pendrive Next' in Step 2 — or simply restart normally and pick 'Bootable USB Installer' on OS-Bridge's macOS-style startup screen.",
                },
                {
                  icon: Layers,
                  title: "2. Choose 'Install Alongside' / Free Unallocated Space",
                  detail: `Pick the ${shrinkGb} GB unallocated space we reserved safely in Step 3. Your Windows C: files, Recovery, and EFI stay completely untouched.`,
                },
                {
                  icon: ShieldCheck,
                  title: "3. One-Command Auto-Attach With Wi-Fi & Bluetooth",
                  detail:
                    "Right after Linux boots, open OS-Bridge (or run sudo bash OSBridge/attach-linux.sh from the USB) — it restores OS-Bridge as default and imports your Wi-Fi + Bluetooth devices!",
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

        {/* Footer Nav */}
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
