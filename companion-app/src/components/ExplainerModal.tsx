import React, { useEffect, useState } from "react";
import {
  ArrowRight,
  Bluetooth,
  CheckCircle2,
  HardDrive,
  Keyboard,
  Layers,
  Lock,
  PauseCircle,
  Play,
  Power,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Usb,
  Wifi,
  X,
} from "lucide-react";
import { OsIcon3D } from "./OsIcon3D";

interface ExplainerModalProps {
  open: boolean;
  onClose: () => void;
  onOpenInstaller?: () => void;
}

const TABS = [
  { id: "boot", label: "1. Power On & Switch", icon: Power },
  { id: "ram", label: "2. Keep Apps Open", icon: Layers },
  { id: "usb", label: "3. OS-Bridge USB & Partition", icon: Usb },
  { id: "hw", label: "4. Wi-Fi, Bluetooth & Keys", icon: Wifi },
  { id: "safe", label: "5. Pause & Safe Uninstall", icon: ShieldCheck },
] as const;

export const ExplainerModal: React.FC<ExplainerModalProps> = ({
  open,
  onClose,
  onOpenInstaller,
}) => {
  const [activeTab, setActiveTab] = useState<(typeof TABS)[number]["id"]>("boot");
  const [simTarget, setSimTarget] = useState<"ubuntu" | "windows" | "usb-boot">("ubuntu");
  const [bootStage, setBootStage] = useState(0);
  const [keepAppsOpen, setKeepAppsOpen] = useState(true);
  const [simFreeGb, setSimFreeGb] = useState(60);
  const [simPaused, setSimPaused] = useState(false);

  useEffect(() => {
    if (!open) return;
    const timer = setInterval(() => {
      setBootStage((s) => (s + 1) % 3);
    }, 1800);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      clearInterval(timer);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, onClose]);

  if (!open) return null;

  const winPct = Math.max(25, Math.round(((496 - simFreeGb) / 512) * 100));
  const freePct = Math.max(8, Math.round((simFreeGb / 512) * 100));

  return (
    <div
      className="fixed inset-0 z-40 flex items-center justify-center bg-black/75 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="explainer-title"
    >
      <div className="liquid-glass animate-soft-reveal relative w-full max-w-3xl overflow-hidden rounded-[28px] border border-white/15 p-6 text-slate-100">
        <div className="flex items-start justify-between gap-4 border-b border-white/10 pb-4">
          <div>
            <div className="inline-flex items-center gap-1.5 rounded-full bg-sky-500/15 px-2.5 py-0.5 text-[11px] font-medium text-sky-300">
              <Sparkles className="h-3 w-3" />
              Interactive Visual Guide • Try Any Toggle Below
            </div>
            <h2 id="explainer-title" className="mt-1.5 text-lg font-bold tracking-tight text-white">
              How OS-Bridge Works (Simple &amp; Animated)
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close guide"
            className="rounded-full bg-white/[0.06] p-2 text-slate-300 transition hover:bg-white/15 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Interactive Feature Tabs */}
        <div className="mt-4 flex flex-wrap gap-1.5">
          {TABS.map((t) => {
            const Icon = t.icon;
            const active = activeTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setActiveTab(t.id)}
                className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium transition-all ${
                  active
                    ? "bg-sky-500 text-slate-950 shadow-lg shadow-sky-500/25"
                    : "border border-white/10 bg-white/[0.04] text-slate-300 hover:bg-white/10 hover:text-white"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {t.label}
              </button>
            );
          })}
        </div>

        {/* Interactive Stage */}
        <div className="mt-4 rounded-3xl border border-white/10 bg-slate-950/55 p-5">
          {activeTab === "boot" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-white">
                    Click an OS below to watch how startup chooses it directly:
                  </h3>
                  <p className="text-xs text-slate-400">
                    When you turn on your PC, OS-Bridge greets you before Windows loads—so choosing Linux uses 0 MB of Windows RAM.
                  </p>
                </div>
                <div className="flex gap-1.5">
                  {(
                    [
                      { id: "ubuntu", label: "Ubuntu Linux" },
                      { id: "windows", label: "Windows 11" },
                      { id: "usb-boot", label: "USB Pendrive" },
                    ] as const
                  ).map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => setSimTarget(opt.id)}
                      className={`rounded-full px-3 py-1 text-[11px] font-medium transition ${
                        simTarget === opt.id
                          ? "bg-emerald-500 text-slate-950"
                          : "bg-white/[0.06] text-slate-300 hover:bg-white/15"
                      }`}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="grid items-center gap-3 md:grid-cols-3">
                {[
                  {
                    title: "1. Power On / Restart",
                    sub: "Press power or click Switch in app.",
                    active: bootStage === 0,
                  },
                  {
                    title: "2. Full-Screen Squircle Menu",
                    sub: "OS-Bridge skips BIOS keys & checks USB + OSes.",
                    active: bootStage === 1,
                  },
                  {
                    title:
                      simTarget === "windows"
                        ? "3. Launches Windows 11"
                        : simTarget === "usb-boot"
                        ? "3. Launches USB Installer"
                        : "3. Launches Ubuntu (0 MB Win RAM)",
                    sub: "Uses firmware BootNext so BitLocker stays happy.",
                    active: bootStage === 2,
                  },
                ].map((stage, i) => (
                  <div
                    key={stage.title}
                    className={`relative rounded-2xl border p-4 transition-all duration-500 ${
                      stage.active
                        ? "scale-[1.02] border-sky-400/60 bg-sky-500/15 shadow-lg shadow-sky-500/15"
                        : "border-white/10 bg-white/[0.03] opacity-75"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-bold uppercase tracking-wider text-sky-300">
                        Step {i + 1}
                      </span>
                      {i < 2 && (
                        <ArrowRight
                          className={`h-3.5 w-3.5 ${
                            stage.active ? "animate-flow-arrow text-sky-300" : "text-slate-600"
                          }`}
                        />
                      )}
                    </div>
                    {i === 2 && (
                      <div className="my-2 flex justify-center">
                        <OsIcon3D
                          icon={simTarget === "usb-boot" ? "linux" : simTarget}
                          osId={simTarget}
                          size={54}
                          active={stage.active}
                        />
                      </div>
                    )}
                    <div className="mt-1 text-xs font-semibold text-white">{stage.title}</div>
                    <p className="mt-0.5 text-[11px] text-slate-400">{stage.sub}</p>
                  </div>
                ))}
              </div>
            </div>
          )}

          {activeTab === "ram" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-white">
                    Switch Modes: Keep Your Work Open OR Zero-RAM Clean Boot
                  </h3>
                  <p className="text-xs text-slate-400">
                    Flip the switch to compare what happens to your open Chrome tabs, editor &amp; Windows drives.
                  </p>
                </div>
                <div className="inline-flex rounded-full border border-white/10 bg-white/[0.04] p-1">
                  <button
                    type="button"
                    onClick={() => setKeepAppsOpen(true)}
                    className={`rounded-full px-3 py-1 text-[11px] font-semibold transition ${
                      keepAppsOpen ? "bg-sky-500 text-slate-950" : "text-slate-300"
                    }`}
                  >
                    Keep Apps Open
                  </button>
                  <button
                    type="button"
                    onClick={() => setKeepAppsOpen(false)}
                    className={`rounded-full px-3 py-1 text-[11px] font-semibold transition ${
                      !keepAppsOpen ? "bg-emerald-500 text-slate-950" : "text-slate-300"
                    }`}
                  >
                    Clean Switch (0 MB)
                  </button>
                </div>
              </div>

              <div className="grid gap-3 md:grid-cols-3">
                <div className="rounded-2xl border border-white/10 bg-white/[0.04] p-4">
                  <div className="text-xs font-semibold text-white">Your Current Apps</div>
                  <div className="mt-2 space-y-1.5">
                    {["VS Code Project", "12 Browser Tabs", "Music & Notes"].map((app) => (
                      <div
                        key={app}
                        className={`flex items-center justify-between rounded-xl px-2.5 py-1.5 text-[11px] transition-all duration-500 ${
                          keepAppsOpen
                            ? "bg-sky-500/20 text-sky-200"
                            : "bg-slate-800/70 text-slate-400 line-through"
                        }`}
                      >
                        <span>{app}</span>
                        <span>{keepAppsOpen ? "Saved" : "Closed"}</span>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="flex flex-col items-center justify-center rounded-2xl border border-white/10 bg-white/[0.03] p-4 text-center">
                  <div
                    className={`flex h-12 w-12 items-center justify-center rounded-2xl transition-all duration-500 ${
                      keepAppsOpen
                        ? "bg-amber-500/20 text-amber-300 shadow-lg shadow-amber-500/15"
                        : "bg-emerald-500/20 text-emerald-300"
                    }`}
                  >
                    {keepAppsOpen ? <Lock className="h-5 w-5" /> : <Power className="h-5 w-5" />}
                  </div>
                  <div className="mt-2 text-xs font-semibold text-white">
                    {keepAppsOpen ? "RAM Vault + NTFS Lock" : "Fresh Cold Kernel"}
                  </div>
                  <p className="mt-1 text-[11px] text-slate-400">
                    {keepAppsOpen
                      ? "Freezes Windows RAM safely to disk & blocks accidental NTFS writes from Linux."
                      : "Full clean shutdown first—zero background memory used."}
                  </p>
                </div>

                <div className="flex flex-col items-center justify-center rounded-2xl border border-emerald-500/25 bg-emerald-500/10 p-4 text-center">
                  <OsIcon3D icon="ubuntu" osId="ubuntu" size={56} active />
                  <div className="mt-2 text-xs font-semibold text-white">Running Linux Now</div>
                  <p className="mt-1 text-[11px] text-emerald-200">
                    {keepAppsOpen
                      ? "Switch back anytime to resume every window exactly where you left it."
                      : "100% of your PC RAM & CPU belong to Linux."}
                  </p>
                </div>
              </div>
            </div>
          )}

          {activeTab === "usb" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-white">
                    Interactive Auto-Partition + OS-Bridge USB Maker Simulator
                  </h3>
                  <p className="text-xs text-slate-400">
                    Slide to preview how OS-Bridge safely makes room without touching your files or recovery partition.
                  </p>
                </div>
                <span className="rounded-full bg-emerald-500/20 px-3 py-1 text-xs font-semibold text-emerald-300">
                  +{simFreeGb} GB Free for Linux
                </span>
              </div>

              <input
                type="range"
                min={35}
                max={200}
                step={5}
                value={simFreeGb}
                onChange={(e) => setSimFreeGb(Number(e.target.value))}
                className="w-full accent-sky-400"
              />

              {/* Animated Liquid Storage Bar */}
              <div className="overflow-hidden rounded-2xl border border-white/15 bg-slate-900/90 p-2">
                <div className="flex h-9 w-full overflow-hidden rounded-xl text-[11px] font-semibold">
                  <div
                    className="flex items-center justify-center bg-slate-600/80 text-white transition-all duration-300"
                    style={{ width: "6%" }}
                    title="Locked EFI"
                  >
                    EFI
                  </div>
                  <div
                    className="flex items-center justify-center bg-sky-500/80 text-slate-950 transition-all duration-300"
                    style={{ width: `${winPct - 8}%` }}
                  >
                    Windows C: ({496 - simFreeGb} GB Safe)
                  </div>
                  <div
                    className="flex items-center justify-center bg-emerald-400 text-slate-950 transition-all duration-300"
                    style={{ width: `${freePct}%` }}
                  >
                    Linux ({simFreeGb} GB)
                  </div>
                  <div
                    className="flex items-center justify-center bg-slate-700 text-slate-300"
                    style={{ width: "8%" }}
                  >
                    Rec
                  </div>
                </div>
              </div>

              <div className="grid gap-2 text-[11px] sm:grid-cols-3">
                <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2">
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                  <span>7 Safety Gates (Power, SMART, BitLocker)</span>
                </div>
                <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2">
                  <Usb className="h-4 w-4 shrink-0 text-sky-400" />
                  <span>OS-Bridge Built-in USB Flasher + Auto-Detect</span>
                </div>
                <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2">
                  <HardDrive className="h-4 w-4 shrink-0 text-violet-400" />
                  <span>1-Click Boot Pendrive (Zero F12 Keys)</span>
                </div>
              </div>
            </div>
          )}

          {activeTab === "hw" && (
            <div className="grid gap-3 sm:grid-cols-2">
              {[
                {
                  icon: Wifi,
                  color: "text-sky-400 bg-sky-500/15",
                  title: "Wi-Fi Never Disappears",
                  desc: "Automatically fixes Windows Fast Startup (D3cold hardware lock) and shares saved Wi-Fi networks with Linux.",
                },
                {
                  icon: Bluetooth,
                  color: "text-indigo-400 bg-indigo-500/15",
                  title: "Zero Bluetooth Re-Pairing",
                  desc: "Syncs pairing keys between Windows Registry and Linux BlueZ so headphones & mice connect in both OSes.",
                },
                {
                  icon: Keyboard,
                  color: "text-emerald-400 bg-emerald-500/15",
                  title: "25ms Keyboard, Mouse & Docks",
                  desc: "Pre-boot picker polls wired, 2.4 GHz USB dongles & trackpads smoothly—and scales cleanly on 4K/USB-C screens.",
                },
                {
                  icon: RefreshCw,
                  color: "text-amber-400 bg-amber-500/15",
                  title: "UTC Clock & BootOrder Healer",
                  desc: "Fixes the 5.5-hour Windows/Linux clock jump and automatically repairs BootOrder if a Windows Update hides Linux.",
                },
              ].map((card) => {
                const Icon = card.icon;
                return (
                  <div
                    key={card.title}
                    className="liquid-glass-card rounded-2xl border border-white/10 p-4"
                  >
                    <div className="flex items-center gap-3">
                      <div className="relative flex h-10 w-10 items-center justify-center rounded-2xl bg-white/[0.06]">
                        <span
                          className={`animate-signal-pulse absolute inset-0 rounded-2xl border border-current opacity-30 ${card.color}`}
                        />
                        <Icon className={`h-5 w-5 ${card.color.split(" ")[0]}`} />
                      </div>
                      <div className="text-xs font-semibold text-white">{card.title}</div>
                    </div>
                    <p className="mt-2 text-[11px] leading-relaxed text-slate-300">{card.desc}</p>
                  </div>
                );
              })}
            </div>
          )}

          {activeTab === "safe" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-white">
                    Test Safe Pause &amp; Instant Rollback
                  </h3>
                  <p className="text-xs text-slate-400">
                    Want a break from OS-Bridge? Pause it in 1 click without losing a single OS, file, or Bluetooth key.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setSimPaused((p) => !p)}
                  className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold transition ${
                    simPaused
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-amber-400 text-slate-950"
                  }`}
                >
                  {simPaused ? <Play className="h-3.5 w-3.5" /> : <PauseCircle className="h-3.5 w-3.5" />}
                  {simPaused ? "Reactivate OS-Bridge" : "Pause / Deactivate"}
                </button>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <div
                  className={`rounded-2xl border p-4 transition-all ${
                    simPaused
                      ? "border-amber-400/40 bg-amber-500/10"
                      : "border-emerald-400/40 bg-emerald-500/10"
                  }`}
                >
                  <div className="text-xs font-semibold text-white">
                    {simPaused ? "Paused State (Stock Windows Boot)" : "Active State (OS-Bridge Boot Picker)"}
                  </div>
                  <p className="mt-1 text-[11px] text-slate-300">
                    {simPaused
                      ? "Restores your original stock bootloader cleanly. All Wi-Fi, BT & OS entries stay safely backed up in EFI\\OSBridge."
                      : "Shows macOS squircle icons at startup and enables instant switching & boot healing."}
                  </p>
                </div>
                <div className="rounded-2xl border border-white/10 bg-white/[0.04] p-4">
                  <div className="text-xs font-semibold text-white">
                    Reversible OS Uninstall (Stage-1 Quarantine)
                  </div>
                  <p className="mt-1 text-[11px] text-slate-300">
                    Removing an OS hides its EFI bootloader into reversible quarantine first—your partitions and files are never wiped accidentally.
                  </p>
                </div>
              </div>
            </div>
          )}
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
          {onOpenInstaller ? (
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenInstaller();
              }}
              className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/20 px-4 py-2 text-xs font-semibold text-emerald-200 ring-1 ring-emerald-400/30 transition hover:bg-emerald-500/30"
            >
              <Usb className="h-3.5 w-3.5" />
              Open OS-Bridge USB &amp; Partition Wizard
            </button>
          ) : (
            <span />
          )}

          <button
            type="button"
            onClick={onClose}
            className="rounded-full bg-sky-500 px-5 py-2 text-xs font-semibold text-slate-950 transition hover:bg-sky-400"
          >
            Got It — Back to Switcher
          </button>
        </div>
      </div>
    </div>
  );
};
