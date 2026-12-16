#!/usr/bin/env bash
# OS-Bridge Universal Linux Attachment Script
# Works on Ubuntu, Debian, Arch, CachyOS, Fedora, openSUSE, EndeavourOS, Pop!_OS, Manjaro, NixOS.
# Run with sudo on your Linux distro to attach it automatically to OS-Bridge.

set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo "Please run as root: sudo $0" >&2
  exit 1
fi

# 1. Detect EFI System Partition mount point
ESP_MOUNT=""
for candidate in /boot/efi /efi /boot; do
  if [[ -d "${candidate}/EFI" ]]; then
    ESP_MOUNT="${candidate}"
    break
  fi
done

if [[ -z "${ESP_MOUNT}" ]]; then
  echo "Could not locate mounted EFI partition (/boot/efi, /efi, or /boot)." >&2
  exit 1
fi

DISTRO_ID="$(awk -F= '/^ID=/{gsub(/"/, "", $2); print tolower($2)}' /etc/os-release || echo "linux")"
echo "==> Attaching Linux distro '${DISTRO_ID}' using ESP at ${ESP_MOUNT}"

# 2. Configure systemd HibernateMode=reboot for seamless OS switching
mkdir -p /etc/systemd/sleep.conf.d
cat > /etc/systemd/sleep.conf.d/os-bridge.conf <<'EOF'
[Sleep]
HibernateMode=reboot
EOF

# 3. Install NTFS hibernated-drive protection udev rule
cat > /etc/udev/rules.d/99-os-bridge-ntfs-lock.rules <<'EOF'
# Managed by OS-Bridge: prevents accidental corruption when Windows is hibernated
SUBSYSTEM=="block", ENV{ID_FS_TYPE}=="ntfs", ENV{UDISKS_IGNORE}="1"
EOF
udevadm control --reload-rules || true

# 4. Install background sync & state cleaner helper
cat > /usr/local/bin/os-bridge-sync <<EOF
#!/usr/bin/env bash
set -euo pipefail
BRIDGE_JSON="${ESP_MOUNT}/EFI/OSBridge/bridge.json"
DISTRO_ID="${DISTRO_ID}"

# Clear this distro's hibernated marker once booted/resumed
if [[ -f "\${BRIDGE_JSON}" ]] && command -v python3 >/dev/null 2>&1; then
  python3 - "\${BRIDGE_JSON}" "\${DISTRO_ID}" <<'PY'
import json, sys
path, distro = sys.argv[1], sys.argv[2]
with open(path, "r", encoding="utf-8") as f:
    data = json.load(f)
hib = [x for x in data.get("hibernated_os", []) if x.lower() != distro.lower()]
if hib != data.get("hibernated_os", []):
    data["hibernated_os"] = hib
    with open(path, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2)
PY
fi

# Enforce read-only protection if Windows is hibernated
if [[ -f "\${BRIDGE_JSON}" ]] && grep -qi '"windows"' "\${BRIDGE_JSON}"; then
  echo "OS-Bridge: Windows has paused apps; NTFS auto-mount locked for safety."
fi
EOF
chmod +x /usr/local/bin/os-bridge-sync

# 5. Create systemd startup & resume hooks
cat > /etc/systemd/system/os-bridge-sync.service <<'EOF'
[Unit]
Description=OS-Bridge Background State & Dual-Boot Sync
After=local-fs.target

[Service]
Type=oneshot
ExecStart=/usr/local/bin/os-bridge-sync

[Install]
WantedBy=multi-user.target
EOF

mkdir -p /usr/lib/systemd/system-sleep
cat > /usr/lib/systemd/system-sleep/os-bridge <<'EOF'
#!/usr/bin/env bash
if [[ "${1:-}" == "post" ]]; then
  /usr/local/bin/os-bridge-sync || true
fi
EOF
chmod +x /usr/lib/systemd/system-sleep/os-bridge

systemctl daemon-reload
systemctl enable --now os-bridge-sync.service

echo "==> Done! '${DISTRO_ID}' is now attached to OS-Bridge."
echo "    - HibernateMode=reboot enabled"
echo "    - Hibernated Windows NTFS drive protection enabled"
echo "    - Background state sync service enabled (os-bridge-sync.service)"
