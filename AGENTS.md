# OS-Bridge Architecture & Agent Rules

## 1. Project Overview
**OS-Bridge** is an open-source (MIT) Windows + Linux dual-boot UEFI switcher and cross-platform companion app designed for fast, reliable mid-session OS switching.

## 2. Monorepo Layout
- `shared/`: `no_std`-compatible Rust crate defining the canonical `bridge.json` schema (`BridgeConfig`, `ThemeConfig`, `OsEntry`), hex color helpers, and state-transition methods.
- `uefi-bridge/`: Bare-metal Rust UEFI binary (`x86_64-unknown-uefi`, `#![no_std]`, `#![no_main]`) using `uefi = "0.42"` and `embedded-graphics`.
- `companion-app/`: Tauri v2 desktop & system-tray application (Rust backend + React/TypeScript/Tailwind frontend) for Windows and Linux.
- `scripts/`: Safe QEMU + OVMF virtual UEFI test harnesses (`run-vm.ps1`, `run-vm.sh`).
- `.github/FUNDING.yml` & `README.md`: Open-source sponsorship metadata and documentation.

## 3. Architectural Invariants & Safety Rules
1. **Never touch host EFI or Windows Registry during development/testing:**
   - All UEFI tests MUST run in QEMU + OVMF (`scripts/run-vm.ps1` / `scripts/run-vm.sh`).
   - All companion-app tests and dev runs MUST support Dry-Run / Sandbox mode (`OS_BRIDGE_DRY_RUN=1` or `OS_BRIDGE_EFI_DIR`) and never mutate the host machine unless explicitly confirmed in a privileged runtime.
2. **Schema single source of truth:**
   - Both `uefi-bridge` and `companion-app/src-tauri` MUST import `BridgeConfig` from `shared/` (`os-bridge-shared`). Never duplicate `bridge.json` structs.
3. **One-shot `next_boot` semantics:**
   - `uefi-bridge` MUST clear `next_boot` and persist `bridge.json` to the EFI System Partition BEFORE chainloading the target `.efi` binary so a failed or rebooted boot never causes an infinite boot loop.
4. **Hibernation safety:**
   - When switching mid-session, `companion-app` records the leaving OS in `hibernated_os` before suspending/hibernating.
   - `uefi-bridge` displays a prominent **Hibernated** badge for any OS in `hibernated_os`.
   - `companion-app` on Linux locks out unsafe read-write mounting of Windows NTFS volumes whenever `"windows"` is present in `hibernated_os`.
5. **Independent Cargo workspaces:**
   - Root `Cargo.toml` manages `shared` and `uefi-bridge` (supporting `cargo build --target x86_64-unknown-uefi`).
   - `companion-app/src-tauri/Cargo.toml` defines its own `[workspace]` table so host desktop builds stay decoupled from `x86_64-unknown-uefi` target rules.

## 4. Shared `bridge.json` Schema
Stored at `\EFI\OSBridge\bridge.json` on the EFI System Partition (FAT32).

```json
{
  "default_os": "linux",
  "next_boot": null,
  "timeout_seconds": 5,
  "hibernated_os": ["windows"],
  "theme": {
    "background_hex": "#0B0F17",
    "accent_hex": "#38BDF8",
    "scale": 1.0
  },
  "entries": [
    {
      "id": "windows",
      "name": "Windows 11",
      "efi_path": "\\EFI\\Microsoft\\Boot\\bootmgfw.efi",
      "icon": "windows"
    },
    {
      "id": "linux",
      "name": "Linux",
      "efi_path": "\\EFI\\systemd\\systemd-bootx64.efi",
      "icon": "linux"
    }
  ]
}
```

### Field Reference
| Field | Type | Required | Description |
|---|---|---|---|
| `default_os` | `string` | Yes | ID of the default OS selected when `timeout_seconds` expires (e.g. `"windows"`, `"linux"`). |
| `next_boot` | `string \| null` | No | One-shot OS ID override. Read, cleared, and saved back immediately by `uefi-bridge` before chainloading. |
| `timeout_seconds` | `integer` | Yes | Auto-boot countdown in seconds. `-1` waits indefinitely for user input. |
| `hibernated_os` | `string[]` | Yes | OS IDs currently suspended/hibernated to disk (e.g. `["windows"]`). |
| `theme.background_hex` | `string` | Yes | Hex background color (`#RRGGBB`). |
| `theme.accent_hex` | `string` | Yes | Hex highlight/accent color (`#RRGGBB`). |
| `theme.scale` | `number` | Yes | UI scale factor (clamped `0.75..=2.0`, default `1.0`). |
| `entries` | `OsEntry[]` | Yes | List of boot entries (`id`, `name`, `efi_path`, `icon`). |
