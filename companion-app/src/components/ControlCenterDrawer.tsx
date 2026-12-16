import React, { useEffect, useState } from "react";
import {
  Bluetooth,
  CheckCircle2,
  Gamepad2,
  Keyboard,
  Lock,
  Mouse,
  RefreshCw,
  Wifi,
  X,
} from "lucide-react";
import { connectBluetooth, connectWifi } from "../lib/tauri";
import type {
  LiveConnectivityState,
  PeripheralsReport,
} from "../types/bridge";

export type ControlCenterTab = "wifi" | "bluetooth" | "hardware";

interface ControlCenterDrawerProps {
  open: boolean;
  initialTab: ControlCenterTab;
  onClose: () => void;
  connectivity: LiveConnectivityState | null;
  peripherals: PeripheralsReport | null;
  onRefresh: () => Promise<void>;
  onSyncWifi: () => Promise<void>;
  onSyncBluetooth: () => Promise<void>;
}

export const ControlCenterDrawer: React.FC<ControlCenterDrawerProps> = ({
  open,
  initialTab,
  onClose,
  connectivity,
  peripherals,
  onRefresh,
  onSyncWifi,
  onSyncBluetooth,
}) => {
  const [tab, setTab] = useState<ControlCenterTab>(initialTab);
  const [promptSsid, setPromptSsid] = useState<string | null>(null);
  const [wifiPassword, setWifiPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab, open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const detectedDevices = peripherals?.detected_devices ?? [];

  const renderDeviceIcon = (kind: string) => {
    if (kind === "keyboard") return <Keyboard className="h-4 w-4 text-emerald-300" />;
    if (kind === "mouse") return <Mouse className="h-4 w-4 text-sky-300" />;
    if (kind === "controller") return <Gamepad2 className="h-4 w-4 text-violet-300" />;
    return <Bluetooth className="h-4 w-4 text-indigo-300" />;
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="cc-title"
    >
      <div className="liquid-glass animate-soft-reveal flex max-h-[86vh] w-full max-w-2xl flex-col overflow-hidden rounded-[28px] border border-white/15 text-slate-100">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-white/10 px-6 py-4">
          <div>
            <h2 id="cc-title" className="text-base font-bold text-white">
              macOS Control Center — Live Connections &amp; Auto-Detected Hardware
            </h2>
            <p className="text-[11px] text-slate-400">
              {connectivity?.summary ?? "Scanning Wi-Fi, Bluetooth, keyboards & mice..."}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await onRefresh();
                  setNotice("Hardware & wireless scan refreshed.");
                } finally {
                  setBusy(false);
                }
              }}
              className="inline-flex items-center gap-1 rounded-full bg-white/[0.08] px-3 py-1.5 text-[11px] font-medium text-white hover:bg-white/15"
            >
              <RefreshCw className={`h-3 w-3 ${busy ? "animate-spin" : ""}`} />
              Re-Scan
            </button>
            <button
              type="button"
              onClick={onClose}
              aria-label="Close control center"
              className="rounded-full bg-white/[0.06] p-2 text-slate-300 hover:bg-white/15 hover:text-white"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Section Pills */}
        <div className="flex gap-2 border-b border-white/10 bg-white/[0.02] px-6 py-2.5">
          {[
            { id: "wifi", label: "Wi-Fi Connect & Sync", icon: Wifi },
            { id: "bluetooth", label: "Bluetooth Devices", icon: Bluetooth },
            { id: "hardware", label: "Keyboards & Mice", icon: Keyboard },
          ].map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id as ControlCenterTab)}
                className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium transition ${
                  active
                    ? "bg-sky-500 text-slate-950 shadow-md shadow-sky-500/20"
                    : "bg-white/[0.05] text-slate-300 hover:bg-white/10"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {item.label}
              </button>
            );
          })}
        </div>

        {/* Body */}
        <div className="flex-1 space-y-3 overflow-y-auto p-6">
          {notice && (
            <div className="flex items-center justify-between gap-2 rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2 text-xs text-emerald-200">
              <span>{notice}</span>
              <button type="button" onClick={() => setNotice(null)}>
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {tab === "wifi" && (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3.5">
                <div>
                  <div className="text-xs font-semibold text-white">
                    Adapter: {connectivity?.wifi_adapter_name ?? "Wi-Fi"}
                  </div>
                  <div className="text-[11px] text-sky-300">
                    {connectivity?.connected_ssid
                      ? `Connected to ${connectivity.connected_ssid}`
                      : "Not connected yet — pick any network below"}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    await onSyncWifi();
                    setNotice("Queued Wi-Fi networks for Linux dual-boot sync.");
                  }}
                  className="rounded-full bg-sky-500/20 px-3.5 py-1.5 text-[11px] font-semibold text-sky-200 ring-1 ring-sky-400/30 hover:bg-sky-500/30"
                >
                  Sync Wi-Fi to Linux
                </button>
              </div>

              {(connectivity?.wifi_networks ?? []).length === 0 ? (
                <div className="rounded-2xl border border-dashed border-white/15 p-5 text-center text-xs text-slate-400">
                  No Wi-Fi networks reported yet. Click Re-Scan above to search nearby networks.
                </div>
              ) : (
                <div className="space-y-2">
                  {connectivity?.wifi_networks.map((net) => (
                    <div
                      key={net.ssid}
                      className="rounded-2xl border border-white/10 bg-slate-950/55 p-3 space-y-2"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2.5">
                          <Wifi
                            className={`h-4 w-4 ${
                              net.connected ? "text-emerald-400" : "text-sky-400"
                            }`}
                          />
                          <div>
                            <div className="flex items-center gap-2 text-xs font-semibold text-white">
                              <span>{net.ssid}</span>
                              {net.connected && (
                                <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] text-emerald-300">
                                  Connected
                                </span>
                              )}
                              {!net.connected && net.saved && (
                                <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] text-slate-300">
                                  Saved
                                </span>
                              )}
                            </div>
                            <div className="flex items-center gap-2 text-[10px] text-slate-400">
                              <span>Signal {net.signal_percent}%</span>
                              <span>• {net.security}</span>
                              <span>• {net.band}</span>
                            </div>
                          </div>
                        </div>

                        {!net.connected && (
                          <div className="flex items-center gap-1.5">
                            {!net.saved && net.security.toLowerCase() !== "open" ? (
                              <button
                                type="button"
                                onClick={() => {
                                  setPromptSsid(promptSsid === net.ssid ? null : net.ssid);
                                  setWifiPassword("");
                                }}
                                className="inline-flex items-center gap-1 rounded-full bg-sky-500 px-3 py-1 text-[11px] font-semibold text-slate-950 hover:bg-sky-400"
                              >
                                <Lock className="h-3 w-3" />
                                Enter Password &amp; Connect
                              </button>
                            ) : (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={async () => {
                                  setBusy(true);
                                  try {
                                    const msg = await connectWifi(net.ssid);
                                    setNotice(msg);
                                    await onRefresh();
                                  } catch (e) {
                                    setNotice(String(e));
                                  } finally {
                                    setBusy(false);
                                  }
                                }}
                                className="rounded-full bg-sky-500 px-3.5 py-1 text-[11px] font-semibold text-slate-950 hover:bg-sky-400"
                              >
                                Connect
                              </button>
                            )}
                          </div>
                        )}
                      </div>

                      {promptSsid === net.ssid && (
                        <div className="flex items-center gap-2 pt-1">
                          <input
                            type="password"
                            value={wifiPassword}
                            onChange={(e) => setWifiPassword(e.target.value)}
                            placeholder={`Password for ${net.ssid}`}
                            className="flex-1 rounded-full border border-white/15 bg-slate-900 px-3.5 py-1.5 text-xs text-white"
                          />
                          <button
                            type="button"
                            disabled={busy || !wifiPassword}
                            onClick={async () => {
                              setBusy(true);
                              try {
                                const msg = await connectWifi(net.ssid, wifiPassword);
                                setNotice(msg);
                                setPromptSsid(null);
                                await onRefresh();
                              } catch (e) {
                                setNotice(String(e));
                              } finally {
                                setBusy(false);
                              }
                            }}
                            className="rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                          >
                            Join
                          </button>
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {tab === "bluetooth" && (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3.5">
                <div>
                  <div className="text-xs font-semibold text-white">
                    Auto-Detected Bluetooth Devices
                  </div>
                  <div className="text-[11px] text-slate-400">
                    Syncs pairing keys between Windows &amp; Linux so headphones, mice &amp; keyboards stay paired.
                  </div>
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    await onSyncBluetooth();
                    setNotice("Synced Bluetooth link keys across Windows & Linux.");
                    await onRefresh();
                  }}
                  className="rounded-full bg-indigo-500 px-3.5 py-1.5 text-[11px] font-semibold text-white hover:bg-indigo-400"
                >
                  Sync Bluetooth Keys
                </button>
              </div>

              {(connectivity?.bluetooth_devices ?? []).length === 0 ? (
                <div className="rounded-2xl border border-dashed border-white/15 p-5 text-center text-xs text-slate-400">
                  No paired Bluetooth peripherals detected yet.
                </div>
              ) : (
                <div className="space-y-2">
                  {connectivity?.bluetooth_devices.map((dev) => (
                    <div
                      key={`${dev.name}-${dev.address_or_id}`}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-slate-950/55 p-3"
                    >
                      <div className="flex items-center gap-3">
                        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-500/15">
                          {renderDeviceIcon(dev.kind)}
                        </div>
                        <div>
                          <div className="flex items-center gap-2 text-xs font-semibold text-white">
                            <span>{dev.name}</span>
                            {dev.synced_cross_os && (
                              <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] text-emerald-300">
                                Win + Linux Synced ✓
                              </span>
                            )}
                          </div>
                          <div className="text-[10px] text-slate-400">
                            {dev.status} • {dev.address_or_id}
                          </div>
                        </div>
                      </div>

                      <button
                        type="button"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const msg = await connectBluetooth(dev.address_or_id || dev.name);
                            setNotice(msg);
                          } catch (e) {
                            setNotice(String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="rounded-full border border-white/15 bg-white/[0.06] px-3.5 py-1.5 text-[11px] font-medium text-white hover:bg-white/15"
                      >
                        {dev.connected ? "Manage / Reconnect" : "Connect"}
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {tab === "hardware" && (
            <div className="space-y-3">
              <div className="rounded-2xl border border-emerald-500/25 bg-emerald-500/10 p-3.5 text-xs text-emerald-200">
                <div className="font-semibold text-white">
                  Auto-Detected Keyboards, Mice, Trackpads &amp; Pre-Boot HID
                </div>
                <p className="mt-0.5 text-[11px] text-emerald-200/85">
                  Scanned in {peripherals?.check_duration_ms ?? 1} ms • Startup boot menu polls wired, 2.4 GHz USB dongles &amp; laptop trackpads every 25 ms.
                </p>
              </div>

              {detectedDevices.length > 0 && (
                <div className="space-y-2">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                    Connected Input Hardware ({detectedDevices.length})
                  </div>
                  {detectedDevices.map((hw) => (
                    <div
                      key={`${hw.category}-${hw.name}`}
                      className="flex items-center justify-between rounded-2xl border border-white/10 bg-slate-950/55 px-3.5 py-2.5"
                    >
                      <div className="flex items-center gap-3">
                        <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-white/[0.06]">
                          {renderDeviceIcon(hw.category)}
                        </div>
                        <div>
                          <div className="text-xs font-semibold text-white">{hw.name}</div>
                          <div className="text-[10px] text-slate-400">{hw.connection}</div>
                        </div>
                      </div>
                      <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[10px] font-medium text-emerald-300">
                        <CheckCircle2 className="h-3 w-3" />
                        {hw.status}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              <div className="space-y-2 pt-1">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  Cross-OS Readiness Checks
                </div>
                {(peripherals?.items ?? []).map((item) => (
                  <div
                    key={item.id}
                    className="rounded-2xl border border-white/10 bg-white/[0.03] px-3.5 py-2.5 text-xs"
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-semibold text-white">{item.name}</span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                          item.status === "ready"
                            ? "bg-emerald-500/20 text-emerald-300"
                            : "bg-amber-500/20 text-amber-300"
                        }`}
                      >
                        {item.status === "ready" ? "Ready" : "Attention"}
                      </span>
                    </div>
                    <div className="mt-1 text-[11px] text-slate-300">{item.summary}</div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
