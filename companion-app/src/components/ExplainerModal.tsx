import React, { useEffect, useState } from "react";
import { ArrowRight, HardDrive, Layers, Power, RefreshCw, ShieldCheck, X } from "lucide-react";

interface ExplainerModalProps {
  open: boolean;
  onClose: () => void;
}

const SCENARIOS = [
  {
    id: "direct",
    title: "Boot Linux Directly (Zero Windows RAM)",
    icon: <Power className="h-4 w-4 text-emerald-400" />,
    steps: [
      { label: "Power On / Restart", detail: "Turn on your PC or restart/shut down normally." },
      { label: "Full-Screen OS-Bridge", detail: "OS-Bridge appears automatically at startup before any OS loads." },
      { label: "Pick Linux", detail: "Ubuntu, CachyOS, or Fedora boots directly with 0 MB of Windows RAM used." },
    ],
  },
  {
    id: "pause",
    title: "Switch & Keep Windows Open",
    icon: <Layers className="h-4 w-4 text-sky-400" />,
    steps: [
      { label: "Click Target OS", detail: "Choose Linux and click Switch & Keep Apps Open." },
      { label: "Save RAM Safely", detail: "Windows freezes your open apps to disk and protects Windows drives." },
      { label: "Wake in Linux", detail: "Your PC wakes straight into Linux. Switch back anytime to resume your exact apps." },
    ],
  },
  {
    id: "install",
    title: "Install 2nd or 3rd OS Safely",
    icon: <HardDrive className="h-4 w-4 text-amber-400" />,
    steps: [
      { label: "Stage USB Installer", detail: "Use Settings -> Safe OS Manager (only removable USBs allowed)." },
      { label: "Install Alongside", detail: "Install Linux onto free disk space without touching Windows files." },
      { label: "Auto-Detected", detail: "OS-Bridge discovers the new OS automatically and adds it to your switcher." },
    ],
  },
  {
    id: "update",
    title: "Zero-Data-Loss Updates (GitHub & USB)",
    icon: <RefreshCw className="h-4 w-4 text-violet-400" />,
    steps: [
      { label: "Verify Signature", detail: "Checks SHA-256 checksum from GitHub or an offline USB pendrive." },
      { label: "Stage Slot B", detail: "Keeps your working bootloader backed up while testing the new version." },
      { label: "Auto-Rollback", detail: "If a boot ever fails, OS-Bridge rolls back automatically with zero config/data loss." },
    ],
  },
];

export const ExplainerModal: React.FC<ExplainerModalProps> = ({ open, onClose }) => {
  const [tabIdx, setTabIdx] = useState(0);
  const [stepIdx, setStepIdx] = useState(0);

  useEffect(() => {
    if (!open) return;
    const timer = setInterval(() => {
      setStepIdx((prev) => (prev + 1) % 3);
    }, 2400);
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

  const active = SCENARIOS[tabIdx];

  return (
    <div
      className="fixed inset-0 z-40 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="explainer-title"
    >
      <div className="animate-soft-reveal w-full max-w-2xl overflow-hidden rounded-2xl border border-slate-800 bg-[#0D121E] shadow-2xl">
        <div className="flex items-center justify-between border-b border-slate-800 px-5 py-3.5">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-sky-400" />
            <h2 id="explainer-title" className="text-sm font-semibold text-white">
              How OS-Bridge Works (Animated Guide)
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close guide"
            className="rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Scenario Pills */}
        <div className="grid grid-cols-2 gap-1.5 border-b border-slate-800/80 bg-[#0A0E17] p-2.5 sm:grid-cols-4">
          {SCENARIOS.map((sc, idx) => (
            <button
              key={sc.id}
              type="button"
              onClick={() => {
                setTabIdx(idx);
                setStepIdx(0);
              }}
              className={`flex items-center gap-1.5 rounded-xl px-2.5 py-2 text-left text-[11px] font-medium transition ${
                idx === tabIdx
                  ? "bg-sky-500 text-slate-950"
                  : "bg-slate-900/70 text-slate-300 hover:bg-slate-800"
              }`}
            >
              <span className={idx === tabIdx ? "text-slate-950" : ""}>{sc.icon}</span>
              <span className="line-clamp-2">{sc.title}</span>
            </button>
          ))}
        </div>

        {/* Animated 3-Step Visual Pipeline */}
        <div className="space-y-4 p-5">
          <div className="grid gap-3 sm:grid-cols-3">
            {active.steps.map((st, idx) => {
              const isCurrent = idx === stepIdx;
              return (
                <button
                  key={st.label}
                  type="button"
                  onClick={() => setStepIdx(idx)}
                  className={`relative rounded-2xl border p-4 text-left transition-all duration-300 ${
                    isCurrent
                      ? "-translate-y-0.5 border-sky-500 bg-sky-500/10 shadow-lg shadow-sky-500/15"
                      : "border-slate-800 bg-slate-900/60 opacity-75 hover:opacity-100"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span
                      className={`inline-flex h-6 w-6 items-center justify-center rounded-full text-xs font-bold ${
                        isCurrent
                          ? "bg-sky-500 text-slate-950"
                          : "bg-slate-800 text-slate-400"
                      }`}
                    >
                      {idx + 1}
                    </span>
                    {idx < 2 && (
                      <ArrowRight
                        className={`hidden h-4 w-4 sm:block ${
                          isCurrent
                            ? "animate-flow-arrow text-sky-400"
                            : "text-slate-600"
                        }`}
                      />
                    )}
                  </div>
                  <div className="mt-3 text-xs font-semibold text-white">
                    {st.label}
                  </div>
                  <p className="mt-1 text-[11px] leading-relaxed text-slate-300">
                    {st.detail}
                  </p>
                </button>
              );
            })}
          </div>

          <p className="rounded-xl border border-slate-800 bg-slate-950/70 px-4 py-2.5 text-center text-[11px] text-slate-400">
            Everything complex—Fast Startup protection, boot order healing, drive locking, and update rollback—runs silently in the background.
          </p>
        </div>
      </div>
    </div>
  );
};
