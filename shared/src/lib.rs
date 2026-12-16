#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// Canonical path to `bridge.json` on the FAT32 EFI System Partition.
pub const BRIDGE_CONFIG_PATH: &str = r"\EFI\OSBridge\bridge.json";

/// Canonical directory containing OS-Bridge EFI assets.
pub const BRIDGE_DIR_PATH: &str = r"\EFI\OSBridge";

/// Portable Bluetooth pairing keys bundle stored alongside `bridge.json`.
pub const BT_KEYS_PATH: &str = r"\EFI\OSBridge\sync\bt-keys.json";

/// Portable Wi-Fi profile bundle (opt-in) stored alongside `bridge.json`.
pub const WIFI_PROFILES_PATH: &str = r"\EFI\OSBridge\sync\wifi-profiles.json";

/// Staged new UEFI binary path for zero-data-loss A/B updates.
pub const STAGED_UEFI_PATH: &str = r"\EFI\OSBridge\staging\uefi-bridge.new.efi";

/// Backup previous working UEFI binary path for instant A/B rollback.
pub const BACKUP_UEFI_PATH: &str = r"\EFI\OSBridge\backup\uefi-bridge.prev.efi";

/// Well-known Windows Boot Manager EFI path.
pub const WINDOWS_EFI_PATH: &str = r"\EFI\Microsoft\Boot\bootmgfw.efi";

/// Well-known Linux EFI bootloader paths scanned in priority order (plus dynamic `\EFI\*` scan).
pub const LINUX_EFI_PATHS: &[&str] = &[
    r"\EFI\limine\BOOTX64.EFI",
    r"\EFI\cachyos\grubx64.efi",
    r"\EFI\systemd\systemd-bootx64.efi",
    r"\EFI\ubuntu\grubx64.efi",
    r"\EFI\fedora\grubx64.efi",
    r"\EFI\arch\grubx64.efi",
    r"\EFI\debian\grubx64.efi",
    r"\EFI\opensuse\grubx64.efi",
    r"\EFI\endeavouros\grubx64.efi",
    r"\EFI\manjaro\grubx64.efi",
    r"\EFI\nixos\grubx64.efi",
    r"\EFI\refind\refind_x64.efi",
];

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u32 {
    2
}

/// Tracks an A/B staged UEFI binary update so failed boots automatically roll back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdateState {
    pub version: String,
    pub sha256: String,
    pub source: String, // "github" | "usb"
    #[serde(default)]
    pub boot_attempts: u8,
}

/// Root configuration serialized to `\EFI\OSBridge\bridge.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,

    #[serde(default = "default_os_value")]
    pub default_os: String,

    #[serde(default)]
    pub next_boot: Option<String>,

    #[serde(default = "default_timeout_value")]
    pub timeout_seconds: i32,

    /// When true, `uefi-bridge` skips rendering the menu unless a key is pressed at boot.
    #[serde(default)]
    pub silent_boot: bool,

    /// When true, boot menu never highlights or auto-boots a forced default OS — user freely picks every boot.
    #[serde(default = "default_true")]
    pub always_ask: bool,

    /// Preferred switch mode in companion-app (`"hibernate"` or `"reboot"`).
    #[serde(default = "default_switch_mode_value")]
    pub default_switch_mode: String,

    /// Uses UEFI BootNext / fwbootmgr bootsequence alongside bridge.json for BitLocker & Secure Boot 2023 safety.
    #[serde(default = "default_true")]
    pub boot_next_enabled: bool,

    /// Automatically heals BootOrder and clock sync in background.
    #[serde(default = "default_true")]
    pub auto_heal_enabled: bool,

    /// Opt-in Wi-Fi profile sync across Windows and Linux via EFI sync bundle.
    #[serde(default)]
    pub wifi_sync_enabled: bool,

    /// When true, OS-Bridge is safely paused (original bootloader restored, all settings preserved).
    #[serde(default)]
    pub deactivated: bool,

    /// Notices dismissed by the user (Quiet Mode — never nag again).
    #[serde(default)]
    pub dismissed_notices: Vec<String>,

    #[serde(default)]
    pub hibernated_os: Vec<String>,

    /// A/B update rollback guard state.
    #[serde(default)]
    pub pending_update: Option<PendingUpdateState>,

    /// Stage-1 quarantined OS entries (100% reversible before partition reclaim).
    #[serde(default)]
    pub quarantined_entries: Vec<OsEntry>,

    #[serde(default)]
    pub theme: ThemeConfig,

    #[serde(default)]
    pub entries: Vec<OsEntry>,
}

/// Visual theme configuration shared by `uefi-bridge` and `companion-app`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    #[serde(default = "default_background_hex")]
    pub background_hex: String,

    #[serde(default = "default_accent_hex")]
    pub accent_hex: String,

    #[serde(default = "default_scale")]
    pub scale: f32,
}

/// Bootable OS entry stored in `bridge.json` and discovered on EFI partitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsEntry {
    pub id: String,
    pub name: String,
    pub efi_path: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub os_family: String,
    #[serde(default)]
    pub swap_uuid: Option<String>,
    /// Optional UEFI BootXXXX / fwbootmgr GUID for direct BootNext switching.
    #[serde(default)]
    pub uefi_boot_id: Option<String>,
}

fn default_os_value() -> String {
    String::from("cachyos")
}

fn default_timeout_value() -> i32 {
    -1
}

fn default_switch_mode_value() -> String {
    String::from("hibernate")
}

fn default_background_hex() -> String {
    String::from("#090D16")
}

fn default_accent_hex() -> String {
    String::from("#38BDF8")
}

fn default_scale() -> f32 {
    1.0
}

fn default_icon() -> String {
    String::from("linux")
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background_hex: default_background_hex(),
            accent_hex: default_accent_hex(),
            scale: default_scale(),
        }
    }
}

impl ThemeConfig {
    /// Parses `#RRGGBB` (or `RRGGBB`) into `(r, g, b)`.
    pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
        let raw = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        if raw.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
        let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
        let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
        Some((r, g, b))
    }

    /// Returns the background RGB tuple, falling back to `#090D16`.
    pub fn background_rgb(&self) -> (u8, u8, u8) {
        Self::parse_hex_rgb(&self.background_hex).unwrap_or((9, 13, 22))
    }

    /// Returns the accent RGB tuple, falling back to `#38BDF8`.
    pub fn accent_rgb(&self) -> (u8, u8, u8) {
        Self::parse_hex_rgb(&self.accent_hex).unwrap_or((56, 189, 248))
    }

    /// Clamps UI scale to a safe visual range (`0.75..=2.0`).
    pub fn clamped_scale(&self) -> f32 {
        if self.scale.is_nan() {
            1.0
        } else if self.scale < 0.75 {
            0.75
        } else if self.scale > 2.0 {
            2.0
        } else {
            self.scale
        }
    }
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            default_os: String::from("cachyos"),
            next_boot: None,
            timeout_seconds: default_timeout_value(),
            silent_boot: false,
            always_ask: true,
            default_switch_mode: default_switch_mode_value(),
            boot_next_enabled: true,
            auto_heal_enabled: true,
            wifi_sync_enabled: false,
            deactivated: false,
            dismissed_notices: Vec::new(),
            hibernated_os: Vec::new(),
            pending_update: None,
            quarantined_entries: Vec::new(),
            theme: ThemeConfig::default(),
            entries: vec![
                OsEntry {
                    id: String::from("windows"),
                    name: String::from("Windows 11"),
                    efi_path: String::from(WINDOWS_EFI_PATH),
                    icon: String::from("windows"),
                    os_family: String::from("windows"),
                    swap_uuid: None,
                    uefi_boot_id: None,
                },
                OsEntry {
                    id: String::from("cachyos"),
                    name: String::from("CachyOS Linux"),
                    efi_path: String::from(r"\EFI\cachyos\grubx64.efi"),
                    icon: String::from("arch"),
                    os_family: String::from("linux"),
                    swap_uuid: None,
                    uefi_boot_id: None,
                },
                OsEntry {
                    id: String::from("ubuntu"),
                    name: String::from("Ubuntu 24.04 LTS"),
                    efi_path: String::from(r"\EFI\ubuntu\grubx64.efi"),
                    icon: String::from("ubuntu"),
                    os_family: String::from("linux"),
                    swap_uuid: None,
                    uefi_boot_id: None,
                },
            ],
        }
    }
}

impl BridgeConfig {
    /// Parses `bridge.json` from UTF-8 bytes.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let mut cfg: Self = serde_json::from_slice(bytes)?;
        cfg.sanitize();
        Ok(cfg)
    }

    /// Serializes the config to a pretty-printed UTF-8 JSON string.
    pub fn to_json_string_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Serializes the config to UTF-8 JSON bytes.
    pub fn to_json_vec(&self) -> Result<Vec<u8>, serde_json::Error> {
        let s = self.to_json_string_pretty()?;
        Ok(s.into_bytes())
    }

    /// Consumes and clears the one-shot `next_boot` field if set.
    pub fn take_next_boot(&mut self) -> Option<String> {
        self.next_boot
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Returns `true` if `os_id` is currently recorded as hibernated.
    pub fn is_hibernated(&self, os_id: &str) -> bool {
        self.hibernated_os
            .iter()
            .any(|item| item.eq_ignore_ascii_case(os_id))
    }

    /// Marks `os_id` as hibernated without introducing duplicates.
    pub fn mark_hibernated(&mut self, os_id: &str) {
        let trimmed = os_id.trim();
        if trimmed.is_empty() || self.is_hibernated(trimmed) {
            return;
        }
        self.hibernated_os.push(trimmed.to_ascii_lowercase());
    }

    /// Removes `os_id` from `hibernated_os` (e.g., after clean shutdown or wake).
    pub fn clear_hibernated(&mut self, os_id: &str) {
        self.hibernated_os
            .retain(|item| !item.eq_ignore_ascii_case(os_id));
    }

    /// Moves an OS entry into `quarantined_entries` (Stage 1 safe uninstall, 100% reversible).
    pub fn quarantine_entry(&mut self, os_id: &str) -> bool {
        let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.id.eq_ignore_ascii_case(os_id))
        else {
            return false;
        };
        let removed = self.entries.remove(pos);
        self.clear_hibernated(os_id);
        if self.default_os.eq_ignore_ascii_case(os_id) {
            if let Some(first) = self.entries.first() {
                self.default_os = first.id.clone();
            }
        }
        if !self
            .quarantined_entries
            .iter()
            .any(|q| q.id.eq_ignore_ascii_case(&removed.id))
        {
            self.quarantined_entries.push(removed);
        }
        true
    }

    /// Restores a previously quarantined OS entry back into the boot menu.
    pub fn restore_quarantined_entry(&mut self, os_id: &str) -> bool {
        let Some(pos) = self
            .quarantined_entries
            .iter()
            .position(|e| e.id.eq_ignore_ascii_case(os_id))
        else {
            return false;
        };
        let restored = self.quarantined_entries.remove(pos);
        if !self
            .entries
            .iter()
            .any(|e| e.id.eq_ignore_ascii_case(&restored.id))
        {
            self.entries.push(restored);
        }
        true
    }

    /// Normalizes a UEFI path to use leading backslash format for comparison.
    pub fn normalize_efi_path(path: &str) -> String {
        let replaced = path.trim().replace('/', "\\");
        if replaced.starts_with('\\') {
            replaced
        } else {
            alloc::format!("\\{replaced}")
        }
    }

    /// Infers `(id, display_name, icon, os_family)` from a discovered `.efi` path.
    pub fn classify_efi_path(efi_path: &str) -> (String, String, String, String) {
        let norm = Self::normalize_efi_path(efi_path);
        let lower = norm.to_ascii_lowercase();

        if lower.contains("\\microsoft\\") || lower.ends_with("bootmgfw.efi") {
            return (
                String::from("windows"),
                String::from("Windows Boot Manager"),
                String::from("windows"),
                String::from("windows"),
            );
        }

        let folder = norm
            .trim_start_matches('\\')
            .split('\\')
            .nth(1)
            .unwrap_or("linux")
            .to_ascii_lowercase();

        let (id, name, icon) = match folder.as_str() {
            "ubuntu" => ("ubuntu", "Ubuntu Linux", "ubuntu"),
            "debian" => ("debian", "Debian Linux", "debian"),
            "fedora" => ("fedora", "Fedora Linux", "fedora"),
            "arch" => ("arch", "Arch Linux", "arch"),
            "cachyos" => ("cachyos", "CachyOS Linux", "arch"),
            "ryoku" => ("ryoku", "Ryoku Linux", "ryoku"),
            "endeavouros" => ("endeavouros", "EndeavourOS", "arch"),
            "manjaro" => ("manjaro", "Manjaro Linux", "arch"),
            "garuda" => ("garuda", "Garuda Linux", "arch"),
            "opensuse" | "suse" => ("opensuse", "openSUSE Linux", "opensuse"),
            "nixos" => ("nixos", "NixOS", "nixos"),
            "pop" | "pop_os" => ("pop_os", "Pop!_OS", "ubuntu"),
            "nobara" => ("nobara", "Nobara Linux", "fedora"),
            "bazzite" => ("bazzite", "Bazzite Linux", "fedora"),
            "rocky" | "rockylinux" => ("rocky", "Rocky Linux", "fedora"),
            "alma" | "almalinux" => ("alma", "AlmaLinux", "fedora"),
            "mint" | "linuxmint" => ("linuxmint", "Linux Mint", "ubuntu"),
            "zorin" => ("zorin", "Zorin OS", "ubuntu"),
            "elementary" => ("elementary", "elementary OS", "ubuntu"),
            "steamos" => ("steamos", "SteamOS", "arch"),
            "chimera" | "chimeraos" => ("chimeraos", "ChimeraOS", "arch"),
            "kali" => ("kali", "Kali Linux", "debian"),
            "gentoo" => ("gentoo", "Gentoo Linux", "linux"),
            "void" => ("void", "Void Linux", "linux"),
            "alpine" => ("alpine", "Alpine Linux", "linux"),
            "limine" => ("limine", "Linux (Limine)", "linux"),
            "systemd" => ("systemd-boot", "Linux (systemd-boot)", "linux"),
            "refind" => ("refind", "rEFInd Boot Manager", "linux"),
            "linux" => {
                let stem = norm
                    .rsplit('\\')
                    .next()
                    .unwrap_or("linux-uki")
                    .trim_end_matches(".efi")
                    .trim_end_matches(".EFI")
                    .to_ascii_lowercase();
                return (
                    stem.clone(),
                    alloc::format!("Linux UKI ({stem})"),
                    String::from("linux"),
                    String::from("linux"),
                );
            }
            other => {
                return (
                    String::from(other),
                    alloc::format!("Linux ({other})"),
                    String::from("linux"),
                    String::from("linux"),
                );
            }
        };

        (
            String::from(id),
            String::from(name),
            String::from(icon),
            String::from("linux"),
        )
    }

    /// Normalizes fields and removes duplicate entries / hibernated flags.
    pub fn sanitize(&mut self) {
        if self.schema_version == 0 {
            self.schema_version = default_schema_version();
        }
        if self.default_os.trim().is_empty() {
            self.default_os = default_os_value();
        }
        if self.timeout_seconds < -1 {
            self.timeout_seconds = -1;
        }
        if !self.default_switch_mode.eq_ignore_ascii_case("reboot") {
            self.default_switch_mode = default_switch_mode_value();
        } else {
            self.default_switch_mode = String::from("reboot");
        }
        if ThemeConfig::parse_hex_rgb(&self.theme.background_hex).is_none() {
            self.theme.background_hex = default_background_hex();
        }
        if ThemeConfig::parse_hex_rgb(&self.theme.accent_hex).is_none() {
            self.theme.accent_hex = default_accent_hex();
        }
        self.theme.scale = self.theme.clamped_scale();

        let mut dedup_hib: Vec<String> = Vec::new();
        for os in self.hibernated_os.drain(..) {
            let norm = os.trim().to_ascii_lowercase();
            if !norm.is_empty() && !dedup_hib.iter().any(|x| x == &norm) {
                dedup_hib.push(norm);
            }
        }
        self.hibernated_os = dedup_hib;

        let mut dedup_entries: Vec<OsEntry> = Vec::new();
        for entry in self.entries.drain(..) {
            if let Some(norm) = sanitize_entry(entry) {
                let duplicate = dedup_entries.iter().any(|existing| {
                    existing.id == norm.id
                        || existing.efi_path.eq_ignore_ascii_case(&norm.efi_path)
                });
                if !duplicate {
                    dedup_entries.push(norm);
                }
            }
        }
        self.entries = dedup_entries;

        let mut dedup_q: Vec<OsEntry> = Vec::new();
        for entry in self.quarantined_entries.drain(..) {
            if let Some(norm) = sanitize_entry(entry) {
                let duplicate = dedup_q.iter().any(|existing| existing.id == norm.id);
                if !duplicate {
                    dedup_q.push(norm);
                }
            }
        }
        self.quarantined_entries = dedup_q;
    }
}

fn sanitize_entry(mut entry: OsEntry) -> Option<OsEntry> {
    entry.id = entry.id.trim().to_ascii_lowercase();
    entry.efi_path = BridgeConfig::normalize_efi_path(&entry.efi_path);
    if entry.id.is_empty() || entry.efi_path == "\\" {
        return None;
    }
    if entry.name.trim().is_empty() {
        entry.name = entry.id.clone();
    }
    let (_, _, inferred_icon, inferred_family) = BridgeConfig::classify_efi_path(&entry.efi_path);
    if entry.icon.trim().is_empty() {
        entry.icon = inferred_icon;
    }
    if entry.os_family.trim().is_empty() {
        entry.os_family = if entry.id.contains("win") || entry.icon == "windows" {
            String::from("windows")
        } else {
            inferred_family
        };
    } else {
        entry.os_family = entry.os_family.trim().to_ascii_lowercase();
    }
    entry.swap_uuid = entry
        .swap_uuid
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    entry.uefi_boot_id = entry
        .uefi_boot_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_next_boot_consumed() {
        let json = r##"{
            "default_os": "windows",
            "next_boot": "cachyos",
            "timeout_seconds": 7,
            "silent_boot": true,
            "default_switch_mode": "reboot",
            "boot_next_enabled": true,
            "auto_heal_enabled": true,
            "wifi_sync_enabled": true,
            "hibernated_os": ["windows", "WINDOWS"],
            "theme": {
                "background_hex": "#10141E",
                "accent_hex": "#22D3EE",
                "scale": 1.25
            },
            "entries": [
                {
                    "id": "windows",
                    "name": "Windows 11",
                    "efi_path": "/EFI/Microsoft/Boot/bootmgfw.efi",
                    "icon": "windows"
                },
                {
                    "id": "cachyos",
                    "name": "CachyOS",
                    "efi_path": "\\EFI\\cachyos\\grubx64.efi",
                    "icon": "arch",
                    "uefi_boot_id": "0003"
                }
            ]
        }"##;

        let mut cfg = BridgeConfig::from_json_bytes(json.as_bytes()).expect("valid json");
        assert!(cfg.silent_boot);
        assert!(cfg.wifi_sync_enabled);
        assert!(cfg.boot_next_enabled);
        assert_eq!(cfg.default_switch_mode, "reboot");
        assert_eq!(cfg.entries[1].uefi_boot_id.as_deref(), Some("0003"));
        assert_eq!(cfg.take_next_boot().as_deref(), Some("cachyos"));
        assert_eq!(cfg.next_boot, None);
    }

    #[test]
    fn quarantine_and_restore_preserves_os() {
        let mut cfg = BridgeConfig::default();
        assert_eq!(cfg.entries.len(), 3);
        assert!(cfg.quarantine_entry("ubuntu"));
        assert_eq!(cfg.entries.len(), 2);
        assert_eq!(cfg.quarantined_entries.len(), 1);
        assert!(cfg.restore_quarantined_entry("ubuntu"));
        assert_eq!(cfg.entries.len(), 3);
        assert!(cfg.quarantined_entries.is_empty());
    }
}
