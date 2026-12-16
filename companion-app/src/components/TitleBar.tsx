import React from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Heart, HelpCircle, Settings } from "lucide-react";
import { isTauriRuntime } from "../lib/tauri";

interface TitleBarProps {
  issueCount: number;
  deactivated: boolean;
  isFullscreen: boolean;
  onToggleFullscreen: () => void;
  onOpenExplainer: () => void;
  onOpenSettings: () => void;
  onOpenSupport: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  issueCount,
  deactivated,
  isFullscreen,
  onToggleFullscreen,
  onOpenExplainer,
  onOpenSettings,
  onOpenSupport,
}) => {
  const handleMinimize = async () => {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().minimize();
  };

  const handleCloseToTray = async () => {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().hide();
  };

  return (
    <header
      data-tauri-drag-region
      className="flex h-12 shrink-0 items-center justify-between border-b border-white/[0.08] bg-white/[0.03] px-4 backdrop-blur-2xl"
    >
      {/* Left: Authentic macOS Traffic-Light Controls */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={handleCloseToTray}
          aria-label="Hide to system tray"
          title="Hide to System Tray"
          className="group flex h-3.5 w-3.5 items-center justify-center rounded-full bg-[#FF5F57] ring-1 ring-black/20 transition hover:brightness-110"
        >
          <span className="text-[9px] font-bold leading-none text-black/70 opacity-0 group-hover:opacity-100">
            ×
          </span>
        </button>

        <button
          type="button"
          onClick={handleMinimize}
          aria-label="Minimize window"
          title="Minimize"
          className="group flex h-3.5 w-3.5 items-center justify-center rounded-full bg-[#FEBC2E] ring-1 ring-black/20 transition hover:brightness-110"
        >
          <span className="text-[9px] font-bold leading-none text-black/70 opacity-0 group-hover:opacity-100">
            −
          </span>
        </button>

        <button
          type="button"
          onClick={onToggleFullscreen}
          aria-label={isFullscreen ? "Exit Full Screen (F11)" : "Enter Full Screen (F11)"}
          title={isFullscreen ? "Exit Full Screen (F11)" : "Full Screen (F11)"}
          className="group flex h-3.5 w-3.5 items-center justify-center rounded-full bg-[#28C840] ring-1 ring-black/20 transition hover:brightness-110"
        >
          <span className="text-[8px] font-bold leading-none text-black/70 opacity-0 group-hover:opacity-100">
            ⤢
          </span>
        </button>
      </div>

      {/* Center: macOS Frosted Pill Title & Status */}
      <div
        data-tauri-drag-region
        className="flex items-center gap-2 rounded-full border border-white/[0.08] bg-white/[0.04] px-3.5 py-1 shadow-inner"
      >
        <span data-tauri-drag-region className="text-xs font-semibold tracking-tight text-white">
          OS-Bridge
        </span>
        <span
          className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium ${
            deactivated
              ? "bg-slate-500/20 text-slate-300"
              : issueCount === 0
              ? "bg-emerald-500/15 text-emerald-300"
              : "bg-amber-500/20 text-amber-300"
          }`}
        >
          <span
            className={`h-1.5 w-1.5 rounded-full ${
              deactivated
                ? "bg-slate-400"
                : issueCount === 0
                ? "bg-emerald-400"
                : "bg-amber-400"
            }`}
          />
          {deactivated ? "Paused" : issueCount === 0 ? "Ready" : `${issueCount} Fix`}
        </span>
      </div>

      {/* Right: Quiet macOS Toolbar Icons */}
      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={onOpenExplainer}
          aria-label="How switching works (animated guide)"
          title="How it works"
          className="inline-flex h-7 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium text-slate-300 transition hover:bg-white/[0.08] hover:text-white"
        >
          <HelpCircle className="h-3.5 w-3.5" />
          <span className="hidden sm:inline">Guide</span>
        </button>

        <button
          type="button"
          onClick={onOpenSettings}
          aria-label="Open Settings"
          title="Settings, Peripherals & Updates"
          className="flex h-7 w-7 items-center justify-center rounded-full text-slate-300 transition hover:bg-white/[0.08] hover:text-white"
        >
          <Settings className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          onClick={onOpenSupport}
          aria-label="About Kadiyala Manoj & Support"
          title="Made with ❤️ from India • Kadiyala Manoj"
          className="flex h-7 w-7 items-center justify-center rounded-full text-rose-400/90 transition hover:bg-white/[0.08] hover:text-rose-300"
        >
          <Heart className="h-3.5 w-3.5" />
        </button>
      </div>
    </header>
  );
};
