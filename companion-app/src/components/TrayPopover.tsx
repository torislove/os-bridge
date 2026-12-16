import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowRightLeft,
  Cpu,
  ExternalLink,
  Layers,
  PauseCircle,
  RotateCcw,
} from "lucide-react";
import {
  getAppState,
  hideTrayPopover,
  isTauriRuntime,
  openMainFromTray,
  rebootToBios,
  switchOs,
} from "../lib/tauri";
import type { AppStateSnapshot, SwitchMode } from "../types/bridge";
import { OsIcon3D } from "./OsIcon3D";

export const TrayPopover: React.FC = () => {
  const [state, setState] = useState<AppStateSnapshot | null>(null);
  const [mode, setMode] = useState<SwitchMode>("hibernate");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const load = async () => {
    const snap = await getAppState();
    setState(snap);
    setMode(snap.config.default_switch_mode);
  };

  useEffect(() => {
    void load();
    if (!isTauriRuntime()) return;
    const unlisten = listen("os-bridge-refresh", () => {
      void load();
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  const handleQuickSwitch = async (targetId: string) => {
    const res = await switchOs(targetId, mode);
    setStatusMsg(res.message);
    await load();
  };

  return (
    <div className="flex h-screen flex-col justify-between rounded-2xl border border-white/[0.12] bg-[#0B101C]/95 p-4 text-slate-100 shadow-2xl backdrop-blur-2xl">
      <div>
        <div
          data-tauri-drag-region
          className="flex items-center justify-between border-b border-white/[0.08] pb-3"
        >
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => hideTrayPopover()}
              title="Close Quick Switcher"
              className="h-3 w-3 rounded-full bg-[#FF5F57] transition hover:brightness-110"
            />
            <span data-tauri-drag-region className="text-xs font-semibold text-white">
              OS-Bridge Quick Switch
            </span>
          </div>
          <span className="text-[10px] text-slate-400">Ctrl+Alt+O</span>
        </div>

        <div className="mt-3 grid grid-cols-2 gap-1 rounded-full border border-white/[0.08] bg-black/35 p-1">
          <button
            type="button"
            onClick={() => setMode("hibernate")}
            className={`inline-flex items-center justify-center gap-1.5 rounded-full py-1.5 text-[11px] font-medium transition ${
              mode === "hibernate"
                ? "bg-white/15 text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <Layers className="h-3 w-3" />
            Keep Apps Open
          </button>
          <button
            type="button"
            onClick={() => setMode("reboot")}
            className={`inline-flex items-center justify-center gap-1.5 rounded-full py-1.5 text-[11px] font-medium transition ${
              mode === "reboot"
                ? "bg-white/15 text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <RotateCcw className="h-3 w-3" />
            Restart (0 RAM)
          </button>
        </div>

        {statusMsg && (
          <div className="mt-2.5 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-[11px] text-emerald-200">
            {statusMsg}
          </div>
        )}

        <div className="mt-3 space-y-2">
          {state?.config.entries.map((entry) => {
            const isCurrent =
              entry.id.toLowerCase() === state.current_os.toLowerCase();
            const isHibernated = state.config.hibernated_os.some(
              (h) => h.toLowerCase() === entry.id.toLowerCase()
            );

            return (
              <button
                key={entry.id}
                type="button"
                disabled={isCurrent}
                onClick={() => handleQuickSwitch(entry.id)}
                className={`group flex w-full items-center justify-between rounded-2xl border p-2.5 text-left transition ${
                  isCurrent
                    ? "cursor-default border-sky-400/40 bg-sky-500/10"
                    : "border-white/[0.08] bg-white/[0.03] hover:border-white/20 hover:bg-white/[0.07]"
                }`}
              >
                <div className="flex items-center gap-3">
                  <OsIcon3D
                    icon={entry.icon}
                    osId={entry.id}
                    size={42}
                    active={isCurrent}
                  />
                  <div>
                    <div className="text-xs font-semibold text-white">
                      {entry.name}
                    </div>
                    <div className="text-[10px] text-slate-400">
                      {isCurrent
                        ? "Running now"
                        : mode === "hibernate"
                        ? "Keep open apps & switch"
                        : "Clean restart (0 RAM)"}
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-1.5">
                  {isHibernated && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-300">
                      <PauseCircle className="h-2.5 w-2.5" />
                      Saved
                    </span>
                  )}
                  {!isCurrent && (
                    <ArrowRightLeft className="h-3.5 w-3.5 text-sky-400 opacity-70 group-hover:opacity-100" />
                  )}
                </div>
              </button>
            );
          })}
        </div>
      </div>

      <div className="flex items-center justify-between border-t border-white/[0.08] pt-3">
        <button
          type="button"
          onClick={async () => {
            const msg = await rebootToBios();
            setStatusMsg(msg);
          }}
          className="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1.5 text-[11px] font-medium text-slate-400 transition hover:bg-white/10 hover:text-white"
        >
          <Cpu className="h-3.5 w-3.5" />
          BIOS Setup
        </button>
        <button
          type="button"
          onClick={() => openMainFromTray()}
          className="inline-flex items-center gap-1.5 rounded-full bg-white/10 px-3 py-1.5 text-[11px] font-medium text-white transition hover:bg-white/15"
        >
          Open Full App
          <ExternalLink className="h-3 w-3" />
        </button>
      </div>
    </div>
  );
};
