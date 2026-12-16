# OS-Bridge

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![UEFI Target](https://img.shields.io/badge/UEFI-x86__64--unknown--uefi-0ea5e9.svg)](#module-1-uefi-bridge)
[![Tauri v2](https://img.shields.io/badge/Companion-Tauri%20v2-24C8DB.svg)](#module-2-companion-app)

**OS-Bridge** is a 100% free, open-source (MIT) Windows + Linux dual-boot UEFI switcher and cross-platform companion application designed for fast, safe **mid-session OS switching** without closing your work.

---

## Features

- **Bare-Metal UEFI Switcher (`uefi-bridge`):**
  - Written in `#![no_std]` Rust (`uefi = "0.42"`, `embedded-graphics`) targeting `x86_64-unknown-uefi`.
  - Reads `\EFI\OSBridge\bridge.json` on boot; if `next_boot` is set, clears it, saves `bridge.json`, and immediately chainloads the target OS.
  - Scans all FAT32 EFI System Partitions for Windows (`\EFI\Microsoft\Boot\bootmgfw.efi`) and Linux (`\EFI\limine\BOOTX64.EFI`, `\EFI\cachyos\grubx64.efi`, `\EFI\systemd\systemd-bootx64.efi`), deduplicating broken/duplicate entries.
  - Renders a native-resolution dark GOP UI (up to `2560x1440`) with OS cards, countdown timer (`-1` = wait indefinitely), **"HIBERNATED"** status badges, keyboard (`UP`/`DOWN`/`LEFT`/`RIGHT`/`ENTER`/`ESC` to reboot to BIOS), and mouse pointer support.
- **Cross-Platform Desktop & Tray App (`companion-app`):**
  - Built with **Tauri v2** (Rust backend + React/TypeScript/Tailwind CSS frontend) for Windows and Linux.
  - **Mid-Session OS Switcher:** One-click switch that marks the leaving OS in `hibernated_os`, sets `next_boot`, and hibernates (`HibernateMode=reboot` on Linux; `powercfg /h on`, `HiberbootEnabled = 0`, 3s ACPI RTC wake timer + hibernate on Windows).
  - **Safety Guards:**
    1. **One-Click UTC Clock Fix** (`RealTimeIsUniversal = 1` on Windows / `LocalRTC=no` on Linux).
    2. **UEFI BootOrder Self-Healer** (`efibootmgr` / `bcdedit` check & restore).
    3. **Hibernated NTFS Drive Lockout** (warns & blocks unsafe RW NTFS mounts on Linux while Windows is hibernated).
    4. **Linux Swap & Secure Boot Preflight** (verifies active swap `>=` RAM before enabling hibernation).
  - **Visual Theme Editor:** Live-preview editor for `default_os`, `timeout_seconds`, background/accent hex colors, and UI scale.
- **Shared `no_std` Schema (`shared/`):**
  - Canonical `BridgeConfig` struct shared by both `uefi-bridge` and `companion-app`.

---

## Monorepo Architecture

```text
os-bridge/
├── AGENTS.md                  # Architecture invariants & bridge.json schema
├── Cargo.toml                 # Workspace for `shared` & `uefi-bridge`
├── shared/                    # `no_std` config crate (`os-bridge-shared`)
├── uefi-bridge/               # Bare-metal `x86_64-unknown-uefi` bootloader
├── companion-app/             # Tauri v2 desktop + system-tray app
├── scripts/
│   ├── run-vm.ps1             # Safe QEMU + OVMF test harness (Windows)
│   └── run-vm.sh              # Safe QEMU + OVMF test harness (Linux/macOS)
└── .github/FUNDING.yml        # GitHub Sponsor & gift links
```

---

## Safe Testing in QEMU + OVMF (Never Touches Host EFI)

> [!WARNING]
> Never test experimental UEFI binaries or registry mutations directly on your host EFI System Partition. Always use the isolated QEMU/OVMF test harness or Dry-Run mode first.

### 1. Build & Test `shared` + `uefi-bridge`

```powershell
rustup target add x86_64-unknown-uefi
cargo test -p os-bridge-shared
cargo build --package uefi-bridge --target x86_64-unknown-uefi
```

### 2. Boot the Virtual FAT32 ESP in QEMU + OVMF

On Windows (PowerShell):

```powershell
.\scripts\run-vm.ps1
```

On Linux / macOS:

```bash
./scripts/run-vm.sh
```

Use `-BuildOnly` (PowerShell) or `--build-only` (Bash) to prepare `target/vm-esp` without launching QEMU.

### 3. Run `companion-app` in Safe Dry-Run Mode

Debug builds default to **Dry-Run Sandbox Mode** (writing to a temporary sandbox `bridge.json` and leaving your host EFI partition & Windows Registry untouched):

```bash
cd companion-app
npm install
npm run tauri dev
```

---

## How to Attach Any Linux Distro

OS-Bridge works with **Ubuntu, Arch, CachyOS, Fedora, Debian, openSUSE, EndeavourOS, Pop!_OS, Manjaro, NixOS**, and any UEFI Linux distro:

1. Boot into your Linux distribution.
2. Run the universal attach script once:
   ```bash
   sudo bash ./scripts/attach-linux.sh
   ```
   This enables `HibernateMode=reboot`, installs the hibernated Windows NTFS drive-protection `udev` rule, and enables `os-bridge-sync.service` to keep state synced automatically in the background.

## Secure Boot CA 2023 & BitLocker Readiness

- **UEFI `BootNext`:** OS-Bridge uses firmware `BootNext` / `{fwbootmgr} bootsequence` alongside `bridge.json` so BitLocker TPM PCRs and Windows UEFI CA 2023 Secure Boot remain intact.
- **Signing `uefi-bridge.efi` for Secure Boot:** Run `./scripts/sign-uefi.sh` to generate a local Machine Owner Key (MOK) and sign `uefi-bridge.efi` for `shimx64.efi`.

---

## Safety Warnings

- **Never mount Windows NTFS drives read-write from Linux** while `windows` is listed in `hibernated_os`—doing so can corrupt the hibernated Windows filesystem (`hiberfil.sys` mismatch). OS-Bridge includes a Linux guard to detect and block this.
- **Disable Windows Fast Startup (`HiberbootEnabled = 0`)** when dual-booting; OS-Bridge's switcher handles this automatically.
- **Linux Hibernation requires Swap `>=` RAM.** Use the built-in **Linux Swap & Secure Boot Preflight** guard before mid-session switching from Linux.

---

## Support / Sponsor

OS-Bridge is 100% free and MIT open source — **Made with ❤️ from India** by **Kadiyala Manoj** (Mobile: `9346793364`).

If you find it useful, you can support ongoing development here (configurable in `.github/FUNDING.yml` and `companion-app/src/config/donations.ts`):

- **GitHub Sponsors:** `https://github.com/sponsors/YOUR_USERNAME`
- **Buy Me a Coffee / Ko-fi:** `https://buymeacoffee.com/YOUR_USERNAME` · `https://ko-fi.com/YOUR_USERNAME`
- **UPI / Razorpay (India):** `9346793364@upi` · `https://razorpay.me/@YOUR_HANDLE`
- **PayPal:** `https://paypal.me/YOUR_USERNAME`
