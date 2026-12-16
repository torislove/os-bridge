#!/usr/bin/env bash
# OS-Bridge Secure Boot / Windows UEFI CA 2023 MOK Signing Helper
# Signs uefi-bridge.efi with a local Machine Owner Key (MOK) so Secure Boot stays enabled.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
KEY_DIR="${REPO_ROOT}/target/mok-keys"
EFI_BIN="${REPO_ROOT}/target/x86_64-unknown-uefi/release/uefi-bridge.efi"
SIGNED_BIN="${REPO_ROOT}/target/x86_64-unknown-uefi/release/uefi-bridge.signed.efi"

if ! command -v sbsign >/dev/null 2>&1 || ! command -v openssl >/dev/null 2>&1; then
  echo "Install sbsigntools and openssl first (e.g. apt/pacman/dnf install sbsigntools openssl)." >&2
  exit 1
fi

echo "==> Building release uefi-bridge.efi..."
(
  cd "${REPO_ROOT}"
  cargo build --package uefi-bridge --target x86_64-unknown-uefi --release
)

mkdir -p "${KEY_DIR}"
if [[ ! -f "${KEY_DIR}/MOK.key" ]]; then
  echo "==> Generating local MOK signing certificate..."
  openssl req -new -x509 -newkey rsa:2048 \
    -keyout "${KEY_DIR}/MOK.key" \
    -out "${KEY_DIR}/MOK.crt" \
    -nodes -days 3650 \
    -subj "/CN=OS-Bridge Local Secure Boot Key/"
  openssl x509 -in "${KEY_DIR}/MOK.crt" -out "${KEY_DIR}/MOK.cer" -outform DER
fi

echo "==> Signing ${EFI_BIN}..."
sbsign --key "${KEY_DIR}/MOK.key" --cert "${KEY_DIR}/MOK.crt" --output "${SIGNED_BIN}" "${EFI_BIN}"

echo "==> Signed binary ready: ${SIGNED_BIN}"
echo "    To enroll the MOK key on your PC with Secure Boot enabled:"
echo "      sudo mokutil --import ${KEY_DIR}/MOK.cer"
echo "    Then reboot once and enroll the key in MokManager."
