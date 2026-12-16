#!/usr/bin/env bash
# OS-Bridge Safe QEMU + OVMF Test Harness (Linux/macOS)
# Never touches the host machine's real EFI partition or firmware variables.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
ESP_DIR="${REPO_ROOT}/target/vm-esp"
BUILD_ONLY=0

if [[ "${1:-}" == "--build-only" ]]; then
  BUILD_ONLY=1
fi

echo "==> Building uefi-bridge for x86_64-unknown-uefi..."
(
  cd "${REPO_ROOT}"
  cargo build --package uefi-bridge --target x86_64-unknown-uefi
)

EFI_BIN="${REPO_ROOT}/target/x86_64-unknown-uefi/debug/uefi-bridge.efi"
if [[ ! -f "${EFI_BIN}" ]]; then
  echo "Error: UEFI binary not found at ${EFI_BIN}" >&2
  exit 1
fi

echo "==> Preparing isolated virtual FAT32 ESP at ${ESP_DIR}..."
rm -rf "${ESP_DIR}"
mkdir -p \
  "${ESP_DIR}/EFI/BOOT" \
  "${ESP_DIR}/EFI/OSBridge" \
  "${ESP_DIR}/EFI/Microsoft/Boot" \
  "${ESP_DIR}/EFI/systemd"

cp "${EFI_BIN}" "${ESP_DIR}/EFI/BOOT/BOOTX64.EFI"
cp "${EFI_BIN}" "${ESP_DIR}/EFI/Microsoft/Boot/bootmgfw.efi"
cp "${EFI_BIN}" "${ESP_DIR}/EFI/systemd/systemd-bootx64.efi"

cat > "${ESP_DIR}/EFI/OSBridge/bridge.json" <<'EOF'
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
      "name": "Windows 11 (VM Stub)",
      "efi_path": "\\EFI\\Microsoft\\Boot\\bootmgfw.efi",
      "icon": "windows"
    },
    {
      "id": "linux",
      "name": "Linux systemd-boot (VM Stub)",
      "efi_path": "\\EFI\\systemd\\systemd-bootx64.efi",
      "icon": "linux"
    }
  ]
}
EOF

if [[ "${BUILD_ONLY}" -eq 1 ]]; then
  echo "==> --build-only set. Virtual ESP ready at ${ESP_DIR}"
  exit 0
fi

if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
  echo "qemu-system-x86_64 is not installed. Virtual ESP ready at ${ESP_DIR}" >&2
  exit 0
fi

OVMF_CODE="${OVMF_CODE:-}"
for candidate in \
  "/usr/share/OVMF/OVMF_CODE_4M.fd" \
  "/usr/share/OVMF/OVMF_CODE.fd" \
  "/usr/share/edk2/x64/OVMF_CODE.4m.fd" \
  "/usr/share/edk2-ovmf/x64/OVMF_CODE.fd" \
  "/opt/homebrew/share/qemu/edk2-x86_64-code.fd"; do
  if [[ -f "${candidate}" ]]; then
    OVMF_CODE="${candidate}"
    break
  fi
done

if [[ -z "${OVMF_CODE}" ]]; then
  echo "OVMF_CODE firmware not found. Set OVMF_CODE=/path/to/OVMF_CODE.fd" >&2
  exit 1
fi

echo "==> Launching QEMU with OVMF (${OVMF_CODE})..."
exec qemu-system-x86_64 \
  -machine q35 \
  -m 512M \
  -cpu qemu64 \
  -drive "if=pflash,format=raw,readonly=on,file=${OVMF_CODE}" \
  -drive "format=raw,file=fat:rw:${ESP_DIR}" \
  -device virtio-gpu-pci \
  -serial stdio
