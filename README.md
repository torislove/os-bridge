# OS-Bridge — macOS-Style Multi-OS Switcher, UEFI Picker & Installer Hub

> **Crafted with ❤️ from India by [Kadiyala Manoj](https://github.com/torislove/os-bridge) • 📞 +91 9346793364**  
> **Open-Source (MIT License)** — Built for **Windows 11/10**, **Ubuntu**, **CachyOS**, **Arch**, **Fedora**, **Debian**, **Linux Mint**, and **Bootable USBs**.

OS-Bridge replaces fragile dual-boot menus and confusing BIOS keys (`F12` / `DEL`) with a **2560×1440 macOS-inspired Liquid Glass startup picker**, a **cross-platform Tauri v2 desktop & tray app**, **keep-apps-open switching**, **automatic Wi-Fi & Bluetooth pairing sync**, **built-in 1-click OS-Bridge USB Maker & bootable USB detection**, and a **7-gate non-destructive auto-partitioner**.

---

## ✨ Why OS-Bridge vs. Existing Tools?

| Feature / Capability | **OS-Bridge (MIT)** | rEFInd | Clover | EasyUEFI | Grub2Win | External USB Flashers |
|---|---|---|---|---|---|---|
| **Bare-Metal 2560×1440 Squircle UEFI Menu** | ✅ | ✅ | ✅ | ❌ | ❌ (Text/Legacy) | ❌ |
| **Desktop & Tray Companion App (Win + Linux)** | ✅ Liquid Glass | ❌ | ❌ | ⚠️ Win NVRAM only | ⚠️ Win only | ⚠️ Flasher only |
| **Switch & Keep Apps Open (Hibernate Vault)** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Bootable Pendrive Detection + 1-Click USB Reboot** | ✅ | ⚠️ Boot only | ⚠️ Boot only | ❌ | ❌ | ❌ |
| **Built-In 1-Click USB Maker + 7-Gate Safe Auto-Partitioning** | ✅ | ❌ | ❌ | ❌ | ❌ | ⚠️ Flash only |
| **Wi-Fi (`D3cold` Fix) & Bluetooth Key Sync** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **1-Click Safe Pause / Deactivate (Keep Settings)** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Reversible Stage-1 OS Quarantine & Uninstall** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |

---

## 🧠 How OS-Bridge Works (Plain-English Architecture)

```mermaid
flowchart LR
  P["Power On / Restart"] --> U["uefi-bridge.efi (2560×1440 Squircle Picker)"]
  U -->|"Zero Windows RAM"| L["Ubuntu / CachyOS / Fedora"]
  U --> W["Windows 11 / 10"]
  U -->|"Auto-Detected External Stick"| USB["Bootable USB Installer"]
  W <-->|"Keep Apps Open (Hibernate + NTFS Lock) or Clean BootNext"| L
```

### 1. Boot Linux Directly OR Keep Windows Apps Open
- **At Power-On:** OS-Bridge appears automatically with clean squircle icons, keyboard arrows (`25ms` fast polling), and mouse/touch support. Picking Linux boots directly using **0 MB of Windows RAM**.
- **Mid-Session ("Keep Apps Open"):** Click **Switch & Keep Apps Open** to freeze your current OS RAM safely to disk (`powercfg /h` + RTC wake on Windows, `HibernateMode=reboot` on Linux) and wake directly inside the other OS. OS-Bridge locks Windows NTFS drives on Linux whenever Windows is paused so shared files can never corrupt.

### 2. OS-Bridge Built-In USB Maker, Bootable Pendrive Detection & 1-Click USB Reboot
- **Bootable Pendrive Detector (`usb_detector.rs`):** Plug in any USB pendrive and OS-Bridge safely inspects it read-only (`\EFI\BOOT\BOOTX64.EFI`, Multi-ISO sticks, Windows `install.wim`/`esd`, Ryoku/NixOS, Ubuntu `casper`, Arch/CachyOS, Fedora), warns if a drive is legacy MBR-only, and offers **1-Click Boot Pendrive Next** (`BootNext`)—no more mashing `F12` at startup!
- **OS-Bridge Built-In USB Flasher (`flash_iso_to_usb`):** Formats your selected pendrive cleanly to GPT + FAT32 natively inside Windows, copies Linux ISO boot files, and automatically bundles `uefi-bridge.efi`, `attach-linux.sh`, and Wi-Fi/Bluetooth keys onto the USB in 1 click.

### 3. Safe Non-Destructive Auto-Partitioning (`partition.rs`)
Every resize passes **7 Mandatory Safety Gates** and renders an interactive **Before / After Storage Bar** before touching your disk:
1. AC charger plugged in (or battery ≥ 30%)
2. Primary NVMe/SSD SMART status `Healthy`
3. BitLocker / encryption preflight check
4. Hard-locked protection on **EFI (ESP)**, **MSR**, and **Recovery** partitions
5. Kernel movable-file check (`Get-PartitionSupportedSize`)
6. Minimum free headroom enforced on Windows `C:` (≥ 25 GB or 20%)
7. Non-destructive online `Resize-Partition` leaving clean unallocated space + typed `SHRINK SAFELY` confirmation

### 4. Automatic Wi-Fi, Bluetooth, Peripherals & Self-Healing
- **Wi-Fi (`wifi.rs`):** Fixes the infamous Windows Fast Startup (`HiberbootEnabled=1`) bug that leaves Wi-Fi cards stuck in `D3cold` ("No Wi-Fi Adapter Found" in Linux) and syncs saved Wi-Fi profiles.
- **Bluetooth (`bluetooth.rs`):** Bidirectional `BTHPORT` ↔ BlueZ link-key sync so headphones, mice, and controllers stay paired across OSes without re-pairing.
- **Peripherals (`peripherals.rs`):** Parallel `<50ms` check across Wi-Fi, Bluetooth, wired/wireless keyboards, mice/trackpads, and USB-C displays.
- **UTC Clock & BootOrder Healer (`guards.rs`):** One-click `RealTimeIsUniversal = 1` clock sync + auto-repair if Windows Update overrides `BootOrder`.

### 5. Zero-Irritation Pause & Zero-Data-Loss Updates
- **1-Click Safe Deactivate (`efi_setup.rs`):** Restores your original stock bootloader anytime while preserving 100% of your `bridge.json`, Wi-Fi/BT keys, and OS entries. Reactivate in 1 click.
- **Stage-1 Reversible Quarantine (`os_manager.rs`):** Safely hides an unused OS bootloader before permanent removal is ever allowed.
- **A/B Atomic Updates (`updater.rs`):** Update via **GitHub Releases** or offline **USB Pendrive** with SHA-256 verification and automatic rollback if a boot fails.

---

## 📁 Monorepo Structure

| Path | Purpose |
|---|---|
| [`shared/`](shared/src/lib.rs) | `no_std` Rust crate defining `BridgeConfig` (`bridge.json` single source of truth) |
| [`uefi-bridge/`](uefi-bridge/src/main.rs) | Bare-metal `x86_64-unknown-uefi` bootloader/picker (`uefi = "0.42"`, `embedded-graphics`) |
| [`companion-app/`](companion-app/src/App.tsx) | Tauri v2 + React + TypeScript + Liquid Glass UI desktop & system tray app |
| [`scripts/`](scripts/) | `run-vm.ps1` / `run-vm.sh` (QEMU+OVMF harness), `attach-linux.sh`, `sign-uefi.sh` |
| [`AGENTS.md`](AGENTS.md) | Architectural contracts, schema guarantees, and host safety rules |

---

## 🛠️ Build & Virtual QEMU/OVMF Verification

> **Safety Note:** During development (`debug_assertions` or tests), OS-Bridge runs in `Dry-Run` isolation (`OS_BRIDGE_DRY_RUN=1`) and never mutates the host's real EFI partition, disk partitions, or Windows Registry.

```powershell
# 1. Shared schema unit tests
cargo test -p os-bridge-shared

# 2. Bare-metal UEFI binary
cargo build --package uefi-bridge --target x86_64-unknown-uefi

# 3. Prepare isolated virtual FAT32 ESP & boot in QEMU + OVMF
powershell -ExecutionPolicy Bypass -File .\scripts\run-vm.ps1 -BuildOnly

# 4. Companion App backend tests & checks
cd companion-app\src-tauri
cargo test
cargo check --all-targets

# 5. Frontend TypeScript + Vite build & launch desktop app
cd ..
npm install
npm run build
npm run tauri dev
```

On Linux after dual-booting, attach your OS in 30 seconds:
```bash
curl -fsSL https://raw.githubusercontent.com/torislove/os-bridge/main/scripts/attach-linux.sh | sudo bash
```

---

## 💖 Developer & Support / Sponsor

OS-Bridge is **100% free and open source (MIT)**.  
**Made with ❤️ from India by Kadiyala Manoj** — Mobile / WhatsApp: **`9346793364`**

- **UPI (India):** `9346793364@upi`
- **GitHub Repository:** https://github.com/torislove/os-bridge
- **Buy Me a Coffee / Ko-fi / PayPal / Razorpay:** Configurable cleanly in [`donations.ts`](companion-app/src/config/donations.ts) & [`.github/FUNDING.yml`](.github/FUNDING.yml).
