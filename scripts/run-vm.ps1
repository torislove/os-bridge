# OS-Bridge Safe QEMU + OVMF Test Harness (Windows PowerShell)
# Never touches the host machine's real EFI partition or Windows Registry.

param(
    [switch]$BuildOnly,
    [int]$TimeoutSeconds = 5,
    [string]$NextBoot = "",
    [string[]]$HibernatedOs = @("windows"),
    [string]$OvmfPath = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$BuildDir = Join-Path $RepoRoot "target\vm-esp"
$EfiBootDir = Join-Path $BuildDir "EFI\BOOT"
$OsBridgeDir = Join-Path $BuildDir "EFI\OSBridge"
$WinBootDir = Join-Path $BuildDir "EFI\Microsoft\Boot"
$LinuxBootDir = Join-Path $BuildDir "EFI\systemd"

Write-Host "==> Building uefi-bridge for x86_64-unknown-uefi..." -ForegroundColor Cyan
Push-Location $RepoRoot
try {
    cargo build --package uefi-bridge --target x86_64-unknown-uefi
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo UEFI build failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$EfiBinary = Join-Path $RepoRoot "target\x86_64-unknown-uefi\debug\uefi-bridge.efi"
if (-not (Test-Path $EfiBinary)) {
    throw "Expected UEFI binary not found at $EfiBinary"
}

Write-Host "==> Preparing isolated virtual FAT32 ESP at $BuildDir..." -ForegroundColor Cyan
if (Test-Path $BuildDir) {
    Remove-Item -Recurse -Force $BuildDir
}
New-Item -ItemType Directory -Force -Path $EfiBootDir, $OsBridgeDir, $WinBootDir, $LinuxBootDir | Out-Null

Copy-Item $EfiBinary (Join-Path $EfiBootDir "BOOTX64.EFI")

# Place harmless placeholder EFI stubs so scanner discovers Windows & Linux entries in QEMU
# without ever touching real host files.
Copy-Item $EfiBinary (Join-Path $WinBootDir "bootmgfw.efi")
Copy-Item $EfiBinary (Join-Path $LinuxBootDir "systemd-bootx64.efi")

$nextBootValue = if ([string]::IsNullOrWhiteSpace($NextBoot)) { $null } else { $NextBoot }
$bridgeConfig = @{
    default_os = "linux"
    next_boot = $nextBootValue
    timeout_seconds = $TimeoutSeconds
    hibernated_os = $HibernatedOs
    theme = @{
        background_hex = "#0B0F17"
        accent_hex = "#38BDF8"
        scale = 1.0
    }
    entries = @(
        @{
            id = "windows"
            name = "Windows 11 (VM Stub)"
            efi_path = "\EFI\Microsoft\Boot\bootmgfw.efi"
            icon = "windows"
        },
        @{
            id = "linux"
            name = "Linux systemd-boot (VM Stub)"
            efi_path = "\EFI\systemd\systemd-bootx64.efi"
            icon = "linux"
        }
    )
} | ConvertTo-Json -Depth 5

Set-Content -Path (Join-Path $OsBridgeDir "bridge.json") -Value $bridgeConfig -Encoding UTF8

if ($BuildOnly) {
    Write-Host "==> BuildOnly specified. Virtual ESP ready at $BuildDir" -ForegroundColor Green
    exit 0
}

$qemu = Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue
if (-not $qemu) {
    $defaultQemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
    if (Test-Path $defaultQemu) {
        $qemu = $defaultQemu
    }
}
else {
    $qemu = $qemu.Source
}

if (-not $qemu) {
    Write-Warning "qemu-system-x86_64 not found on PATH or in C:\Program Files\qemu."
    Write-Host "Install QEMU (winget install SoftwareFreedomConservancy.QEMU) and re-run this script."
    Write-Host "Virtual ESP directory is prepared at: $BuildDir"
    exit 0
}

$ovmfCandidates = @(
    $OvmfPath,
    "C:\Program Files\qemu\share\edk2-x86_64-code.fd",
    "C:\Program Files\qemu\share\OVMF.fd",
    (Join-Path $RepoRoot "target\OVMF_CODE.fd")
) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }

$ovmfCode = $ovmfCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $ovmfCode) {
    Write-Warning "OVMF firmware image (edk2-x86_64-code.fd / OVMF.fd) not found."
    Write-Host "Pass -OvmfPath <path-to-OVMF.fd> to boot in QEMU."
    exit 0
}

Write-Host "==> Launching QEMU with OVMF ($ovmfCode)..." -ForegroundColor Green
& $qemu `
    -machine q35 `
    -m 512M `
    -cpu qemu64 `
    -drive "if=pflash,format=raw,readonly=on,file=$ovmfCode" `
    -drive "format=raw,file=fat:rw:$BuildDir" `
    -device virtio-gpu-pci `
    -serial stdio
