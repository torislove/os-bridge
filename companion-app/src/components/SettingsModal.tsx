import React, { useEffect, useState } from "react";
import {
  Bluetooth,
  Check,
  CheckCircle2,
  Copy,
  Cpu,
  Download,
  HardDriveDownload,
  Heart,
  Keyboard,
  Monitor,
  Mouse,
  PauseCircle,
  Play,
  Plus,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  Terminal,
  Trash2,
  Usb,
  Wifi,
  Wrench,
  X,
} from "lucide-react";
import { DONATION_CONFIG } from "../config/donations";
import type {
  BluetoothSyncReport,
  BridgeConfig,
  EfiSetupStatus,
  FirmwareReadiness,
  GuardItem,
  OsEntry,
  OsManagerState,
  PeripheralsReport,
  UpdateCheckReport,
  UsbInstallerPlan,
  WifiSyncReport,
} from "../types/bridge";
import { OsIcon3D } from "./OsIcon3D";

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
  config: BridgeConfig;
  guards: GuardItem[];
  btReport: BluetoothSyncReport | null;
  wifiReport: WifiSyncReport | null;
  efiStatus: EfiSetupStatus | null;
  firmware: FirmwareReadiness;
  peripherals: PeripheralsReport;
  linuxAttachCmd: string;
  currentOs: string;
  updateReport: UpdateCheckReport | null;
  osManager: OsManagerState | null;
  onSaveConfig: (cfg: BridgeConfig) => Promise<void>;
  onUpsertEntry: (entry: OsEntry) => Promise<void>;
  onFixGuard: (guardId: string) => Promise<void>;
  onSyncBluetooth: () => Promise<void>;
  onToggleWifiSync: (enabled: boolean) => Promise<void>;
  onSyncWifi: () => Promise<void>;
  onInstallEfi: () => Promise<void>;
  onDeactivate: () => Promise<void>;
  onReactivate: () => Promise<void>;
  onRebootBios: () => Promise<void>;
  onCheckUpdates: (channel: "github" | "usb") => Promise<void>;
  onStageUpdate: (source: string, version: string, sha?: string | null) => Promise<void>;
  onRollbackUpdate: () => Promise<void>;
  onQuarantineOs: (osId: string) => Promise<void>;
  onRestoreQuarantinedOs: (osId: string) => Promise<void>;
  onPurgeQuarantinedOs: (osId: string, confirmText: string) => Promise<void>;
  onPrepareUsbInstall: (distroId: string, usbId: string) => Promise<UsbInstallerPlan>;
  onOpenInstaller?: () => void;
  onOpenSupport: () => void;
}

const DISTRO_PRESETS: Array<{ label: string; entry: OsEntry }> = [
  {
    label: "Windows 11",
    entry: {
      id: "windows",
      name: "Windows 11",
      efi_path: "\\EFI\\Microsoft\\Boot\\bootmgfw.efi",
      icon: "windows",
      os_family: "windows",
      swap_uuid: null,
    },
  },
  {
    label: "Ubuntu",
    entry: {
      id: "ubuntu",
      name: "Ubuntu 24.04 LTS",
      efi_path: "\\EFI\\ubuntu\\grubx64.efi",
      icon: "ubuntu",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "Arch Linux",
    entry: {
      id: "arch",
      name: "Arch Linux",
      efi_path: "\\EFI\\arch\\grubx64.efi",
      icon: "arch",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "Ryoku Linux",
    entry: {
      id: "ryoku",
      name: "Ryoku Linux",
      efi_path: "\\EFI\\ryoku\\grubx64.efi",
      icon: "ryoku",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "Rocky Linux",
    entry: {
      id: "rocky",
      name: "Rocky Linux 9",
      efi_path: "\\EFI\\rocky\\grubx64.efi",
      icon: "fedora",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "CachyOS",
    entry: {
      id: "cachyos",
      name: "CachyOS Linux",
      efi_path: "\\EFI\\cachyos\\grubx64.efi",
      icon: "arch",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "Fedora",
    entry: {
      id: "fedora",
      name: "Fedora 41",
      efi_path: "\\EFI\\fedora\\grubx64.efi",
      icon: "fedora",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "Debian",
    entry: {
      id: "debian",
      name: "Debian 12",
      efi_path: "\\EFI\\debian\\grubx64.efi",
      icon: "debian",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "openSUSE",
    entry: {
      id: "opensuse",
      name: "openSUSE",
      efi_path: "\\EFI\\opensuse\\grubx64.efi",
      icon: "opensuse",
      os_family: "linux",
      swap_uuid: null,
    },
  },
  {
    label: "NixOS",
    entry: {
      id: "nixos",
      name: "NixOS",
      efi_path: "\\EFI\\nixos\\grubx64.efi",
      icon: "nixos",
      os_family: "linux",
      swap_uuid: null,
    },
  },
];

function peripheralIcon(cat: string) {
  switch (cat) {
    case "wifi":
      return <Wifi className="h-3.5 w-3.5 text-sky-400" />;
    case "keyboard":
      return <Keyboard className="h-3.5 w-3.5 text-sky-400" />;
    case "mouse":
      return <Mouse className="h-3.5 w-3.5 text-sky-400" />;
    case "bluetooth":
      return <Bluetooth className="h-3.5 w-3.5 text-sky-400" />;
    default:
      return <Monitor className="h-3.5 w-3.5 text-sky-400" />;
  }
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  onClose,
  config,
  guards,
  btReport,
  wifiReport,
  efiStatus,
  firmware,
  peripherals,
  linuxAttachCmd,
  currentOs,
  updateReport,
  osManager,
  onSaveConfig,
  onUpsertEntry,
  onFixGuard,
  onSyncBluetooth,
  onToggleWifiSync,
  onSyncWifi,
  onInstallEfi,
  onDeactivate,
  onReactivate,
  onRebootBios,
  onCheckUpdates,
  onStageUpdate,
  onRollbackUpdate,
  onQuarantineOs,
  onRestoreQuarantinedOs,
  onPurgeQuarantinedOs,
  onPrepareUsbInstall,
  onOpenInstaller,
  onOpenSupport,
}) => {
  const [section, setSection] = useState<
    "startup" | "peripherals" | "systems" | "updates"
  >("startup");
  const [draft, setDraft] = useState<BridgeConfig>(config);
  const [saving, setSaving] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState(false);

  const [installDistro, setInstallDistro] = useState("ubuntu");
  const [selectedUsb, setSelectedUsb] = useState("");
  const [usbPlan, setUsbPlan] = useState<UsbInstallerPlan | null>(null);
  const [purgeTargetId, setPurgeTargetId] = useState<string | null>(null);
  const [purgeConfirmText, setPurgeConfirmText] = useState("");

  useEffect(() => {
    setDraft(config);
  }, [config]);

  useEffect(() => {
    if (osManager?.removable_usb_drives.length && !selectedUsb) {
      setSelectedUsb(osManager.removable_usb_drives[0].id);
    }
  }, [osManager, selectedUsb]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onSaveConfig(draft);
    } finally {
      setSaving(false);
    }
  };

  const copyAttachCmd = async () => {
    try {
      await navigator.clipboard.writeText(linuxAttachCmd);
      setCopiedCmd(true);
      setTimeout(() => setCopiedCmd(false), 2000);
    } catch {
      // Clipboard blocked
    }
  };

  return (
    <div
      className="fixed inset-0 z-40 flex items-center justify-center bg-black/75 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-title"
    >
      <div className="animate-soft-reveal flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-3xl border border-white/[0.12] bg-[#0F1422]/95 shadow-2xl backdrop-blur-2xl">
        <div className="flex items-center justify-between border-b border-white/[0.08] px-5 py-3.5">
          <h2 id="settings-title" className="text-sm font-semibold text-white">
            Preferences, Peripherals &amp; OS Manager
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close settings"
            className="rounded-full p-1 text-slate-400 hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* macOS Segmented Control Bar */}
        <div className="p-2.5 border-b border-white/[0.07] bg-black/20">
          <div className="grid grid-cols-2 gap-1 rounded-2xl border border-white/[0.07] bg-black/30 p-1 sm:grid-cols-4">
            <button
              type="button"
              onClick={() => setSection("startup")}
              className={`rounded-xl py-1.5 text-xs font-medium transition ${
                section === "startup"
                  ? "bg-white/15 text-white shadow-sm"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Startup &amp; Boot
            </button>
            <button
              type="button"
              onClick={() => setSection("peripherals")}
              className={`rounded-xl py-1.5 text-xs font-medium transition ${
                section === "peripherals"
                  ? "bg-white/15 text-white shadow-sm"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Peripherals &amp; Sync
            </button>
            <button
              type="button"
              onClick={() => setSection("systems")}
              className={`rounded-xl py-1.5 text-xs font-medium transition ${
                section === "systems"
                  ? "bg-white/15 text-white shadow-sm"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              OS &amp; Deactivate
            </button>
            <button
              type="button"
              onClick={() => setSection("updates")}
              className={`rounded-xl py-1.5 text-xs font-medium transition ${
                section === "updates"
                  ? "bg-white/15 text-white shadow-sm"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Updates
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-5">
          {section === "startup" && (
            <form onSubmit={handleSave} className="space-y-3.5">
              <div className="grid gap-3 sm:grid-cols-2">
                <label htmlFor="s-default-os" className="space-y-1 text-xs">
                  <span className="text-slate-300">Default OS at power-on</span>
                  <select
                    id="s-default-os"
                    name="defaultOs"
                    value={draft.default_os}
                    onChange={(e) => setDraft({ ...draft, default_os: e.target.value })}
                    className="w-full rounded-xl border border-white/10 bg-black/40 px-3 py-2 text-xs text-white outline-none focus:border-sky-400"
                  >
                    {draft.entries.map((entry) => (
                      <option key={entry.id} value={entry.id}>
                        {entry.name}
                      </option>
                    ))}
                  </select>
                </label>

                <label htmlFor="s-timeout" className="space-y-1 text-xs">
                  <span className="text-slate-300">
                    Boot timer (-1 = Wait calmly, no timer)
                  </span>
                  <input
                    id="s-timeout"
                    name="timeoutSeconds"
                    type="number"
                    min={-1}
                    max={60}
                    value={draft.timeout_seconds}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        timeout_seconds: Number.parseInt(e.target.value || "-1", 10),
                      })
                    }
                    className="w-full rounded-xl border border-white/10 bg-black/40 px-3 py-2 text-xs text-white outline-none focus:border-sky-400"
                  />
                </label>
              </div>

              <label
                htmlFor="s-always-ask"
                className="flex cursor-pointer items-center justify-between rounded-2xl border border-white/[0.08] bg-white/[0.03] px-4 py-3"
              >
                <div>
                  <div className="text-xs font-medium text-white">
                    Always Ask at Startup (No Forced Default OS)
                  </div>
                  <div className="text-[11px] text-slate-400">
                    Removes the &quot;Default&quot; OS badge &amp; timer so you calmly pick Windows or Linux every startup
                  </div>
                </div>
                <input
                  id="s-always-ask"
                  name="alwaysAsk"
                  type="checkbox"
                  checked={draft.always_ask ?? true}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      always_ask: e.target.checked,
                      timeout_seconds: e.target.checked ? -1 : draft.timeout_seconds,
                    })
                  }
                  className="h-4 w-4 accent-emerald-400"
                />
              </label>

              <label
                htmlFor="s-silent-boot"
                className="flex cursor-pointer items-center justify-between rounded-2xl border border-white/[0.08] bg-white/[0.03] px-4 py-3"
              >
                <div>
                  <div className="text-xs font-medium text-white">Silent Boot</div>
                  <div className="text-[11px] text-slate-400">
                    Off = always show OS-Bridge on power-on, shutdown, and restart
                  </div>
                </div>
                <input
                  id="s-silent-boot"
                  name="silentBoot"
                  type="checkbox"
                  checked={draft.silent_boot}
                  onChange={(e) => setDraft({ ...draft, silent_boot: e.target.checked })}
                  className="h-4 w-4 accent-sky-400"
                />
              </label>

              <label
                htmlFor="s-bootnext"
                className="flex cursor-pointer items-center justify-between rounded-2xl border border-white/[0.08] bg-white/[0.03] px-4 py-3"
              >
                <div>
                  <div className="text-xs font-medium text-white">
                    Firmware BootNext (Secure Boot 2023 &amp; BitLocker Safe)
                  </div>
                  <div className="text-[11px] text-slate-400">{firmware.summary}</div>
                </div>
                <input
                  id="s-bootnext"
                  name="bootNextEnabled"
                  type="checkbox"
                  checked={draft.boot_next_enabled}
                  onChange={(e) =>
                    setDraft({ ...draft, boot_next_enabled: e.target.checked })
                  }
                  className="h-4 w-4 accent-sky-400"
                />
              </label>

              <div className="grid gap-3 sm:grid-cols-2">
                <label htmlFor="s-accent" className="space-y-1 text-xs">
                  <span className="text-slate-300">Highlight Color</span>
                  <div className="flex items-center gap-2">
                    <input
                      id="s-accent-picker"
                      name="accentPicker"
                      type="color"
                      value={draft.theme.accent_hex}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          theme: { ...draft.theme, accent_hex: e.target.value.toUpperCase() },
                        })
                      }
                      className="h-9 w-10 cursor-pointer rounded-lg border border-white/10 bg-transparent"
                    />
                    <input
                      id="s-accent"
                      name="accentHex"
                      type="text"
                      value={draft.theme.accent_hex}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          theme: { ...draft.theme, accent_hex: e.target.value },
                        })
                      }
                      className="w-full rounded-xl border border-white/10 bg-black/40 px-3 py-2 font-mono text-xs text-white"
                    />
                  </div>
                </label>

                <div className="flex items-end">
                  <button
                    type="submit"
                    disabled={saving}
                    className="w-full rounded-full bg-sky-500 px-4 py-2.5 text-xs font-semibold text-slate-950 transition hover:bg-sky-400 disabled:opacity-50"
                  >
                    {saving ? "Saving..." : "Save Startup Settings"}
                  </button>
                </div>
              </div>
            </form>
          )}

          {section === "peripherals" && (
            <div className="space-y-3">
              {/* Parallel Peripheral Readiness Readout */}
              <div className="flex items-center justify-between rounded-2xl border border-emerald-500/25 bg-emerald-500/10 px-4 py-2.5 text-xs">
                <span className="font-medium text-emerald-200">
                  All Peripherals Checked in Parallel (Wi-Fi, Keyboard, Mouse, Bluetooth, Docks)
                </span>
                <span className="font-mono text-[11px] text-emerald-300">
                  {peripherals.check_duration_ms} ms
                </span>
              </div>

              {peripherals.items.map((p) => (
                <div
                  key={p.id}
                  className="flex items-start justify-between gap-3 rounded-2xl border border-white/[0.08] bg-white/[0.03] p-3.5"
                >
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2 text-xs font-semibold text-white">
                      {peripheralIcon(p.category)}
                      {p.name}
                    </div>
                    <div className="text-[11px] text-slate-300">{p.summary}</div>
                    <div className="text-[10px] text-slate-500">{p.detail}</div>
                  </div>
                  <span
                    className={`shrink-0 rounded-full px-2.5 py-0.5 text-[10px] font-semibold ${
                      p.status === "ready"
                        ? "bg-emerald-500/15 text-emerald-300"
                        : "bg-amber-500/20 text-amber-300"
                    }`}
                  >
                    {p.status === "ready" ? "Ready" : "Attention"}
                  </span>
                </div>
              ))}

              {/* Background Safety Guards */}
              {guards.map((g) => (
                <div
                  key={g.id}
                  className="flex items-center justify-between gap-3 rounded-2xl border border-white/[0.08] bg-white/[0.03] p-3.5"
                >
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2 text-xs font-semibold text-white">
                      <ShieldCheck
                        className={`h-3.5 w-3.5 ${
                          g.status === "ok" ? "text-emerald-400" : "text-amber-400"
                        }`}
                      />
                      {g.title}
                    </div>
                    <div className="text-[11px] text-slate-400">{g.details}</div>
                  </div>
                  {g.can_fix ? (
                    <button
                      type="button"
                      onClick={() => onFixGuard(g.id)}
                      className="inline-flex shrink-0 items-center gap-1 rounded-full bg-sky-500 px-3 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-sky-400"
                    >
                      <Wrench className="h-3 w-3" />
                      {g.fix_label}
                    </button>
                  ) : (
                    <span className="shrink-0 text-[11px] text-slate-500">
                      {g.fix_label}
                    </span>
                  )}
                </div>
              ))}

              {/* Bluetooth & Opt-In Wi-Fi Sync */}
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="rounded-2xl border border-white/[0.08] bg-white/[0.03] p-3.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                      <Bluetooth className="h-3.5 w-3.5 text-sky-400" />
                      Bluetooth Sync
                    </div>
                    <button
                      type="button"
                      onClick={onSyncBluetooth}
                      className="rounded-full bg-white/10 px-2.5 py-1 text-[10px] font-semibold text-sky-300 hover:bg-white/15"
                    >
                      Sync
                    </button>
                  </div>
                  <p className="mt-1 text-[11px] text-slate-400">
                    {btReport?.summary}
                  </p>
                </div>

                <div className="rounded-2xl border border-white/[0.08] bg-white/[0.03] p-3.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 text-xs font-semibold text-white">
                      <Wifi className="h-3.5 w-3.5 text-sky-400" />
                      Wi-Fi Sync (Opt-in)
                    </div>
                    <div className="flex items-center gap-1.5">
                      <input
                        id="s-wifi-toggle"
                        name="wifiSyncEnabled"
                        type="checkbox"
                        aria-label="Enable Wi-Fi profile sync"
                        checked={Boolean(wifiReport?.enabled)}
                        onChange={(e) => onToggleWifiSync(e.target.checked)}
                        className="h-3.5 w-3.5 accent-sky-400"
                      />
                      {wifiReport?.enabled && (
                        <button
                          type="button"
                          onClick={onSyncWifi}
                          className="rounded-full bg-white/10 px-2.5 py-1 text-[10px] font-semibold text-sky-300 hover:bg-white/15"
                        >
                          Sync
                        </button>
                      )}
                    </div>
                  </div>
                  <p className="mt-1 text-[11px] text-slate-400">{wifiReport?.summary}</p>
                </div>
              </div>
            </div>
          )}

          {section === "systems" && (
            <div className="space-y-4">
              {/* 1-Click Safe Deactivate / Reactivate OS-Bridge */}
              <div className="rounded-2xl border border-white/[0.1] bg-white/[0.04] p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2 text-xs font-semibold text-white">
                      {efiStatus?.deactivated ? (
                        <PauseCircle className="h-4 w-4 text-amber-400" />
                      ) : (
                        <HardDriveDownload className="h-4 w-4 text-sky-400" />
                      )}
                      {efiStatus?.deactivated
                        ? "OS-Bridge is Paused (Original Bootloader Active)"
                        : "Deactivate / Pause OS-Bridge Safely"}
                    </div>
                    <p className="mt-1 text-[11px] text-slate-400">
                      Turn off OS-Bridge anytime without losing a single file, OS entry, or sync setting. Your PC returns to its original startup until you click Reactivate.
                    </p>
                  </div>

                  <div className="flex items-center gap-2">
                    {efiStatus?.deactivated ? (
                      <button
                        type="button"
                        onClick={onReactivate}
                        className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
                      >
                        <Play className="h-3.5 w-3.5" />
                        Switch Back to OS-Bridge Menu
                      </button>
                    ) : (
                      <>
                        <button
                          type="button"
                          onClick={onInstallEfi}
                          className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/5 px-3 py-1.5 text-[11px] font-medium text-white hover:bg-white/10"
                        >
                          <CheckCircle2 className="h-3 w-3 text-emerald-400" />
                          {efiStatus?.bridge_installed && efiStatus?.nvram_entry_active
                            ? "Verify Boot Menu (#1)"
                            : "Activate OS-Bridge Menu (#1)"}
                        </button>
                        <button
                          type="button"
                          onClick={onDeactivate}
                          className="inline-flex items-center gap-1 rounded-full border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-[11px] font-semibold text-amber-200 hover:bg-amber-500/25"
                        >
                          <PauseCircle className="h-3 w-3" />
                          Return to Windows Primary
                        </button>
                      </>
                    )}
                  </div>
                </div>
                {efiStatus?.secure_boot_enabled && !efiStatus?.deactivated && (
                  <p className="mt-2 rounded-xl border border-amber-400/35 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                    Secure Boot is currently ON — turn Secure Boot OFF once in BIOS/UEFI so OS-Bridge Menu &amp; Linux ISOs boot cleanly instead of jumping directly to Windows.
                  </p>
                )}
              </div>

              {/* Safe USB Installer Wizard */}
              <div className="space-y-2.5 rounded-2xl border border-sky-500/25 bg-sky-500/5 p-3.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-semibold text-sky-300">
                    <Usb className="h-4 w-4" />
                    Install a New OS Safely (OS-Bridge USB Maker &amp; Auto-Partition)
                  </div>
                  {onOpenInstaller && (
                    <button
                      type="button"
                      onClick={onOpenInstaller}
                      className="rounded-full bg-emerald-500 px-3 py-1 text-[11px] font-semibold text-slate-950 hover:bg-emerald-400"
                    >
                      Open Guided 4-Step Wizard
                    </button>
                  )}
                </div>
                <p className="text-[11px] text-slate-300">{osManager?.free_disk_hint}</p>
                <div className="grid gap-2 sm:grid-cols-3">
                  <select
                    id="usb-install-distro"
                    name="installDistro"
                    aria-label="Select Linux distribution to install"
                    value={installDistro}
                    onChange={(e) => setInstallDistro(e.target.value)}
                    className="rounded-xl border border-white/10 bg-black/40 px-2.5 py-1.5 text-xs text-white"
                  >
                    {DISTRO_PRESETS.filter((p) => p.entry.os_family === "linux").map((p) => (
                      <option key={p.entry.id} value={p.entry.id}>
                        {p.label}
                      </option>
                    ))}
                  </select>

                  <select
                    id="usb-target-drive"
                    name="targetUsb"
                    aria-label="Select removable USB pendrive"
                    value={selectedUsb}
                    onChange={(e) => setSelectedUsb(e.target.value)}
                    className="rounded-xl border border-white/10 bg-black/40 px-2.5 py-1.5 text-xs text-white"
                  >
                    {(osManager?.removable_usb_drives ?? []).map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.id} ({u.label} • {u.size_gb} GB)
                      </option>
                    ))}
                    {(osManager?.removable_usb_drives.length ?? 0) === 0 && (
                      <option value="">Insert a USB Pendrive</option>
                    )}
                  </select>

                  <button
                    type="button"
                    disabled={!selectedUsb}
                    onClick={async () => {
                      const plan = await onPrepareUsbInstall(installDistro, selectedUsb);
                      setUsbPlan(plan);
                    }}
                    className="rounded-full bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
                  >
                    Prepare Safe Install
                  </button>
                </div>

                {usbPlan && (
                  <div className="space-y-1 rounded-xl border border-emerald-500/30 bg-emerald-950/30 p-2.5 text-[11px] text-emerald-200">
                    <div className="font-semibold">{usbPlan.message}</div>
                    {usbPlan.steps.map((st, idx) => (
                      <div key={idx}>• {st}</div>
                    ))}
                  </div>
                )}
              </div>

              {/* Attach Existing Linux */}
              <div className="rounded-2xl border border-white/[0.08] bg-white/[0.03] p-3.5">
                <div className="flex items-center gap-2 text-xs font-semibold text-slate-200">
                  <Terminal className="h-4 w-4 text-sky-400" />
                  Attach an Already-Installed Linux (30 Seconds)
                </div>
                <div className="mt-2 flex items-center gap-2">
                  <code className="flex-1 truncate rounded-xl border border-white/10 bg-black/40 px-2.5 py-1.5 font-mono text-[10px] text-emerald-300">
                    {linuxAttachCmd}
                  </code>
                  <button
                    type="button"
                    onClick={copyAttachCmd}
                    className="inline-flex shrink-0 items-center gap-1 rounded-full border border-white/10 bg-white/5 px-3 py-1.5 text-[11px] text-slate-200 hover:bg-white/10"
                  >
                    {copiedCmd ? (
                      <>
                        <Check className="h-3 w-3 text-emerald-400" />
                        Copied
                      </>
                    ) : (
                      <>
                        <Copy className="h-3 w-3" />
                        Copy
                      </>
                    )}
                  </button>
                </div>
              </div>

              {/* Installed OS List + Stage-1 Quarantine */}
              <div className="space-y-2">
                <div className="text-xs font-semibold text-slate-200">
                  Active Operating Systems (Stage 1: Safe Quarantine)
                </div>
                {config.entries.map((entry) => {
                  const isCurrent =
                    entry.id.toLowerCase() === currentOs.toLowerCase();
                  return (
                    <div
                      key={entry.id}
                      className="flex items-center justify-between rounded-2xl border border-white/[0.08] bg-white/[0.03] px-3.5 py-2"
                    >
                      <div className="flex items-center gap-3">
                        <OsIcon3D icon={entry.icon} osId={entry.id} size={28} />
                        <div>
                          <div className="text-xs font-medium text-white">
                            {entry.name}
                          </div>
                          <div className="font-mono text-[10px] text-slate-500">
                            {entry.efi_path}
                          </div>
                        </div>
                      </div>
                      {isCurrent ? (
                        <span className="text-[10px] text-sky-400">Active (Protected)</span>
                      ) : (
                        <button
                          type="button"
                          onClick={() => onQuarantineOs(entry.id)}
                          className="inline-flex items-center gap-1 rounded-full border border-white/10 px-2.5 py-1 text-[11px] text-slate-300 hover:border-amber-500/50 hover:text-amber-300"
                        >
                          <Trash2 className="h-3 w-3" />
                          Quarantine / Remove
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>

              {(osManager?.quarantined_entries.length ?? 0) > 0 && (
                <div className="space-y-2 rounded-2xl border border-amber-500/30 bg-amber-500/5 p-3.5">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-amber-300">
                    <ShieldAlert className="h-4 w-4" />
                    Quarantined OSes (100% Reversible)
                  </div>
                  {osManager?.quarantined_entries.map((q) => (
                    <div key={q.id} className="space-y-2 rounded-xl bg-black/30 p-2.5">
                      <div className="flex items-center justify-between">
                        <span className="text-xs font-medium text-white">{q.name}</span>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => onRestoreQuarantinedOs(q.id)}
                            className="rounded-full bg-emerald-500/20 px-2.5 py-1 text-[11px] font-semibold text-emerald-300 hover:bg-emerald-500/30"
                          >
                            Undo / Restore
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setPurgeTargetId(q.id);
                              setPurgeConfirmText("");
                            }}
                            className="rounded-full bg-rose-500/20 px-2.5 py-1 text-[11px] font-semibold text-rose-300 hover:bg-rose-500/30"
                          >
                            Delete Permanently...
                          </button>
                        </div>
                      </div>
                      {purgeTargetId === q.id && (
                        <div className="flex items-center gap-2 pt-1">
                          <input
                            id={`purge-confirm-${q.id}`}
                            name="purgeConfirm"
                            type="text"
                            placeholder={`Type "${q.name}" to confirm`}
                            value={purgeConfirmText}
                            onChange={(e) => setPurgeConfirmText(e.target.value)}
                            className="flex-1 rounded-xl border border-rose-500/40 bg-slate-900 px-2.5 py-1 text-xs text-white"
                          />
                          <button
                            type="button"
                            onClick={async () => {
                              await onPurgeQuarantinedOs(q.id, purgeConfirmText);
                              setPurgeTargetId(null);
                            }}
                            className="rounded-full bg-rose-500 px-3 py-1 text-[11px] font-semibold text-white hover:bg-rose-400"
                          >
                            Confirm
                          </button>
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}

              <div className="space-y-2">
                <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-200">
                  <Plus className="h-3.5 w-3.5 text-sky-400" />
                  Quick-Add OS Entry
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {DISTRO_PRESETS.map((p) => (
                    <button
                      key={p.entry.id}
                      type="button"
                      onClick={() => onUpsertEntry(p.entry)}
                      className="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.03] px-2.5 py-1 text-[11px] text-slate-200 hover:border-sky-400/50 hover:text-sky-300"
                    >
                      <OsIcon3D icon={p.entry.icon} osId={p.entry.id} size={16} />
                      {p.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}

          {section === "updates" && (
            <div className="space-y-4">
              <div className="space-y-3 rounded-2xl border border-white/[0.08] bg-white/[0.03] p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-semibold text-white">
                      Zero-Data-Loss A/B Atomic Updater
                    </div>
                    <div className="text-[11px] text-slate-400">
                      Update via GitHub Releases or offline USB Pendrive. Automatic rollback if a boot fails.
                    </div>
                  </div>
                  <span className="rounded-full bg-white/10 px-2.5 py-0.5 font-mono text-[10px] text-sky-300">
                    v{updateReport?.current_version ?? "0.3.0"}
                  </span>
                </div>

                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() => onCheckUpdates("github")}
                    className="inline-flex items-center gap-1.5 rounded-full bg-sky-500 px-3.5 py-2 text-xs font-semibold text-slate-950 hover:bg-sky-400"
                  >
                    <Download className="h-3.5 w-3.5" />
                    Check GitHub Releases
                  </button>

                  <button
                    type="button"
                    onClick={() => onCheckUpdates("usb")}
                    className="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-white/[0.04] px-3.5 py-2 text-xs font-medium text-slate-200 hover:border-sky-400/50 hover:text-sky-300"
                  >
                    <Usb className="h-3.5 w-3.5" />
                    Scan USB Pendrive Offline
                  </button>

                  {updateReport?.pending_rollback_ready && (
                    <button
                      type="button"
                      onClick={onRollbackUpdate}
                      className="inline-flex items-center gap-1.5 rounded-full border border-amber-500/40 bg-amber-500/15 px-3.5 py-2 text-xs font-semibold text-amber-200 hover:bg-amber-500/25"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Rollback to Previous Slot
                    </button>
                  )}
                </div>

                {updateReport && (
                  <div className="space-y-1.5 rounded-xl border border-white/10 bg-black/30 p-3 text-xs">
                    <div className="font-medium text-white">{updateReport.message}</div>
                    <div className="text-[11px] text-slate-400">
                      {updateReport.release_notes}
                    </div>
                    {updateReport.update_available && (
                      <button
                        type="button"
                        onClick={() =>
                          onStageUpdate(
                            updateReport.source,
                            updateReport.latest_version,
                            updateReport.sha256
                          )
                        }
                        className="mt-1 inline-flex items-center gap-1.5 rounded-full bg-emerald-500 px-3 py-1.5 text-[11px] font-semibold text-slate-950 hover:bg-emerald-400"
                      >
                        Install v{updateReport.latest_version} (A/B Safe)
                      </button>
                    )}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[0.08] bg-black/30 px-5 py-3">
          <button
            type="button"
            onClick={onRebootBios}
            className="inline-flex items-center gap-1.5 text-xs text-slate-400 hover:text-white"
          >
            <Cpu className="h-3.5 w-3.5" />
            Restart to BIOS Setup
          </button>

          <button
            type="button"
            onClick={onOpenSupport}
            className="inline-flex items-center gap-1.5 text-xs text-slate-300 hover:text-rose-300"
          >
            <Heart className="h-3.5 w-3.5 text-rose-400" />
            {DONATION_CONFIG.originBadge} • {DONATION_CONFIG.developerName} ({DONATION_CONFIG.developerPhone})
          </button>
        </div>
      </div>
    </div>
  );
};
