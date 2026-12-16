import React, { useEffect, useState } from "react";
import { ArrowRight, Download, Power, RefreshCw, ShieldAlert, Usb, X } from "lucide-react";
import { formatUsbForLinux } from "../lib/tauri";
import type { UsbDriveReport } from "../types/bridge";
import { OsIcon3D } from "./OsIcon3D";

interface SameOsPopupProps {
  open: boolean;
  currentOsName: string;
  currentOsIcon: string;
  usb: UsbDriveReport | null;
  onClose: () => void;
  onChooseLinuxAndFlash: (distroId: string) => void;
  onBootAnyway: (usbId: string) => void;
  onFormatted: (message: string) => void;
}

const SUGGESTED_LINUX = [
  { id: "ryoku", name: "Ryoku Linux", icon: "ryoku", tag: "Arch / NixOS • Wayland" },
  { id: "ubuntu", name: "Ubuntu 24.04", icon: "ubuntu", tag: "Beginner Friendly" },
  { id: "cachyos", name: "CachyOS", icon: "arch", tag: "Ultra Fast Arch" },
  { id: "fedora", name: "Fedora 41", icon: "fedora", tag: "Modern Workstation" },
];

export const SameOsPopup: React.FC<SameOsPopupProps> = ({
  open,
  currentOsName,
  currentOsIcon,
  usb,
  onClose,
  onChooseLinuxAndFlash,
  onBootAnyway,
  onFormatted,
}) => {
  const [selectedDistro, setSelectedDistro] = useState("ryoku");
  const [confirmFormatOpen, setConfirmFormatOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [errMsg, setErrMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setConfirmFormatOpen(false);
    setErrMsg(null);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, busy, onClose]);

  if (!open || !usb) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="same-os-title"
    >
      {/* iOS / macOS Frosted Glass Sheet */}
      <div className="liquid-glass animate-soft-reveal relative w-full max-w-lg overflow-hidden rounded-[32px] border border-white/20 p-6 text-slate-100 shadow-2xl">
        {/* Authentic iOS / macOS Sheet Drag Handle */}
        <div className="mx-auto mb-4 h-1 w-10 rounded-full bg-white/25" />

        <button
          type="button"
          onClick={onClose}
          aria-label="Close"
          className="absolute right-5 top-5 rounded-full bg-white/[0.08] p-1.5 text-slate-300 hover:bg-white/20 hover:text-white"
        >
          <X className="h-4 w-4" />
        </button>

        {/* Side-by-Side Original 3D OS Icons */}
        <div className="flex items-center justify-center gap-4 py-1">
          <div className="flex flex-col items-center gap-1">
            <OsIcon3D icon={currentOsIcon} osId={currentOsIcon} size={64} active />
            <span className="text-[10px] font-medium text-slate-300">PC: {currentOsName}</span>
          </div>

          <div className="flex flex-col items-center">
            <span className="rounded-full bg-amber-500/20 px-2.5 py-0.5 text-[10px] font-bold text-amber-300 ring-1 ring-amber-400/30">
              Same OS
            </span>
            <ArrowRight className="mt-1 h-4 w-4 text-slate-400" />
          </div>

          <div className="flex flex-col items-center gap-1">
            <OsIcon3D
              icon={usb.detected_os_icon}
              osId={usb.detected_os_id ?? usb.detected_os_icon}
              size={64}
              active
            />
            <span className="text-[10px] font-medium text-slate-300">USB: {usb.id}</span>
          </div>
        </div>

        <h2
          id="same-os-title"
          className="mt-3 text-center text-base font-bold tracking-tight text-white"
        >
          Same OS Detected on Your Pendrive
        </h2>
        <p className="mt-1.5 text-center text-xs leading-relaxed text-slate-300">
          Your PC is already running <strong className="text-white">{currentOsName}</strong>, and your{" "}
          <strong className="text-sky-300">
            {usb.label} ({usb.id})
          </strong>{" "}
          also contains <strong className="text-white">{usb.detected_payload}</strong>. If you want to
          install <strong className="text-emerald-300">Linux</strong> instead, we can safely format this
          pendrive for Linux and set up dual-boot for you!
        </p>

        {/* Pick Another OS Right Here */}
        <div className="mt-4 grid grid-cols-2 gap-2">
          {SUGGESTED_LINUX.map((d) => {
            const picked = selectedDistro === d.id;
            return (
              <button
                key={d.id}
                type="button"
                onClick={() => setSelectedDistro(d.id)}
                className={`flex items-center gap-2.5 rounded-2xl border p-2.5 text-left transition ${
                  picked
                    ? "border-emerald-400/60 bg-emerald-500/15 shadow-lg shadow-emerald-500/10"
                    : "border-white/10 bg-white/[0.04] hover:border-white/25"
                }`}
              >
                <OsIcon3D icon={d.icon} osId={d.id} size={36} active={picked} />
                <div className="min-w-0">
                  <div className="truncate text-xs font-semibold text-white">{d.name}</div>
                  <div className="truncate text-[10px] text-slate-400">{d.tag}</div>
                </div>
              </button>
            );
          })}
        </div>

        {errMsg && (
          <div className="mt-3 rounded-2xl border border-rose-500/35 bg-rose-500/10 px-3.5 py-2 text-[11px] text-rose-200">
            {errMsg}
          </div>
        )}

        {/* Safe Format Confirmation Sub-Panel (1-Click, No Typing Hoops) */}
        {confirmFormatOpen ? (
          <div className="mt-4 space-y-2.5 rounded-2xl border border-amber-400/40 bg-amber-500/10 p-3.5">
            <div className="flex items-start gap-2 text-xs text-amber-200">
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-amber-300" />
              <span>
                This erases <strong>{usb.label} ({usb.id})</strong> ONLY and formats it to clean GPT + FAT32 with OS-Bridge ready. Your PC SSD stays 100% untouched.
              </span>
            </div>
            <div className="flex flex-wrap items-center justify-end gap-2">
              <button
                type="button"
                disabled={busy}
                onClick={() => setConfirmFormatOpen(false)}
                className="rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-xs text-slate-200 hover:bg-white/15"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  setErrMsg(null);
                  try {
                    const msg = await formatUsbForLinux(usb.id, "OSBRIDGE_CONFIRM");
                    onFormatted(msg);
                    onChooseLinuxAndFlash(selectedDistro);
                  } catch (e) {
                    setErrMsg(String(e));
                  } finally {
                    setBusy(false);
                  }
                }}
                className="rounded-full bg-amber-400 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-amber-300 disabled:opacity-50"
              >
                {busy ? "Formatting USB..." : `Yes, Erase ${usb.id} & Format Now`}
              </button>
            </div>
          </div>
        ) : (
          <div className="mt-5 flex flex-col gap-2">
            <button
              type="button"
              onClick={() => onChooseLinuxAndFlash(selectedDistro)}
              className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-emerald-500 px-5 py-2.5 text-xs font-bold text-slate-950 shadow-lg shadow-emerald-500/20 hover:bg-emerald-400"
            >
              <Download className="h-4 w-4" />
              Download {SUGGESTED_LINUX.find((x) => x.id === selectedDistro)?.name} &amp; Flash USB
            </button>

            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => setConfirmFormatOpen(true)}
                className="inline-flex items-center justify-center gap-1.5 rounded-full border border-white/15 bg-white/[0.06] px-3 py-2 text-[11px] font-semibold text-white hover:bg-white/15"
              >
                <RefreshCw className="h-3.5 w-3.5 text-amber-300" />
                Format Pendrive First
              </button>

              <button
                type="button"
                onClick={() => onBootAnyway(usb.id)}
                className="inline-flex items-center justify-center gap-1.5 rounded-full border border-white/15 bg-white/[0.06] px-3 py-2 text-[11px] font-semibold text-white hover:bg-white/15"
              >
                <Power className="h-3.5 w-3.5 text-sky-400" />
                Boot This USB Anyway
              </button>
            </div>

            <button
              type="button"
              onClick={onClose}
              className="inline-flex w-full items-center justify-center gap-1 py-1 text-[11px] text-slate-400 hover:text-white"
            >
              <Usb className="h-3 w-3" />
              Not Now
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
