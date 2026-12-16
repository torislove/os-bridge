export type SwitchMode = "hibernate" | "reboot";

export interface ThemeConfig {
  background_hex: string;
  accent_hex: string;
  scale: number;
}

export interface OsEntry {
  id: string;
  name: string;
  efi_path: string;
  icon: string;
  os_family?: string;
  swap_uuid?: string | null;
  uefi_boot_id?: string | null;
}

export interface PendingUpdateState {
  version: string;
  sha256: string;
  source: string;
  boot_attempts: number;
}

export interface BridgeConfig {
  schema_version?: number;
  default_os: string;
  next_boot: string | null;
  timeout_seconds: number;
  silent_boot: boolean;
  always_ask?: boolean;
  default_switch_mode: SwitchMode;
  boot_next_enabled: boolean;
  auto_heal_enabled: boolean;
  wifi_sync_enabled: boolean;
  deactivated?: boolean;
  dismissed_notices?: string[];
  hibernated_os: string[];
  pending_update?: PendingUpdateState | null;
  quarantined_entries?: OsEntry[];
  theme: ThemeConfig;
  entries: OsEntry[];
}

export interface AppStateSnapshot {
  config: BridgeConfig;
  config_path: string;
  dry_run: boolean;
  current_os: string;
  default_target_os: string;
}

export interface SwitchResult {
  success: boolean;
  dry_run: boolean;
  mode: string;
  target_os: string;
  current_os: string;
  rtc_wake_armed: boolean;
  actions_taken: string[];
  message: string;
}

export type GuardStatus = "ok" | "warning" | "action_needed" | "not_applicable";

export interface GuardItem {
  id: string;
  title: string;
  description: string;
  status: GuardStatus;
  details: string;
  technical_details: string;
  can_fix: boolean;
  fix_label: string;
}

export interface GuardsReport {
  dry_run: boolean;
  host_os: string;
  guards: GuardItem[];
}

export interface GuardActionResult {
  success: boolean;
  dry_run: boolean;
  guard_id: string;
  message: string;
}

export interface BluetoothDeviceKey {
  name: string;
  mac: string;
  adapter_mac: string;
  device_type: string;
  key_type: string;
  present_on_windows: boolean;
  present_on_linux: boolean;
  synced: boolean;
}

export interface BluetoothSyncReport {
  dry_run: boolean;
  bundle_path: string;
  synced_count: number;
  total_count: number;
  devices: BluetoothDeviceKey[];
  summary: string;
}

export interface WifiProfile {
  ssid: string;
  security: string;
  present_on_windows: boolean;
  present_on_linux: boolean;
  synced: boolean;
}

export interface WifiSyncReport {
  enabled: boolean;
  dry_run: boolean;
  bundle_path: string;
  profiles: WifiProfile[];
  summary: string;
}

export interface EfiSetupStatus {
  dry_run: boolean;
  deactivated: boolean;
  esp_detected: boolean;
  esp_location: string;
  bridge_installed: boolean;
  nvram_entry_active: boolean;
  secure_boot_enabled: boolean;
  backup_exists: boolean;
  backup_path: string;
  readiness_score: number;
  readiness_label: string;
  issues_count: number;
  summary: string;
}

export interface FirmwareReadiness {
  is_uefi_boot: boolean;
  secure_boot_enabled: boolean;
  uefi_ca_2023_ready: boolean;
  bitlocker_active: boolean;
  boot_next_supported: boolean;
  summary: string;
}

export interface DetectedHardwareDevice {
  name: string;
  category: "keyboard" | "mouse" | "controller" | "display" | string;
  connection: string;
  status: string;
}

export interface PeripheralCheck {
  id: string;
  name: string;
  category: string;
  status: "ready" | "attention";
  summary: string;
  detail: string;
}

export interface PeripheralsReport {
  dry_run: boolean;
  check_duration_ms: number;
  all_ready: boolean;
  items: PeripheralCheck[];
  detected_devices?: DetectedHardwareDevice[];
}

export interface WifiNetworkInfo {
  ssid: string;
  signal_percent: number;
  security: string;
  connected: boolean;
  saved: boolean;
  band: string;
}

export interface BluetoothDeviceLive {
  name: string;
  address_or_id: string;
  kind: "audio" | "keyboard" | "mouse" | "controller" | "other" | string;
  status: string;
  connected: boolean;
  synced_cross_os: boolean;
}

export interface LiveConnectivityState {
  dry_run: boolean;
  scan_duration_ms: number;
  wifi_adapter_name: string;
  wifi_enabled: boolean;
  connected_ssid: string | null;
  wifi_networks: WifiNetworkInfo[];
  bluetooth_enabled: boolean;
  bluetooth_devices: BluetoothDeviceLive[];
  summary: string;
}

export interface ActionNotice {
  id: string;
  severity: "fix" | "info";
  message: string;
  action_label?: string | null;
}

export interface SwitcherOverview {
  config: BridgeConfig;
  dry_run: boolean;
  current_os: string;
  current_os_name: string;
  default_target_os: string;
  can_hibernate_now: boolean;
  hibernate_reason: string;
  recommended_mode: SwitchMode;
  action_notices: ActionNotice[];
  guards: GuardItem[];
  efi_status: EfiSetupStatus;
  firmware: FirmwareReadiness;
  peripherals: PeripheralsReport;
}

export interface UpdateCheckReport {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  source: string;
  usb_bundle_path?: string | null;
  release_notes: string;
  sha256?: string | null;
  pending_rollback_ready: boolean;
  backup_exists: boolean;
  dry_run: boolean;
  message: string;
}

export interface RemovableUsbDrive {
  id: string;
  label: string;
  size_gb: number;
}

export interface OsManagerState {
  dry_run: boolean;
  current_os: string;
  active_entries: OsEntry[];
  quarantined_entries: OsEntry[];
  removable_usb_drives: RemovableUsbDrive[];
  bitlocker_active: boolean;
  free_disk_hint: string;
}

export interface UsbInstallerPlan {
  distro_id: string;
  target_usb: string;
  safe_checks_passed: boolean;
  steps: string[];
  message: string;
}

export interface UsbDriveReport {
  id: string;
  disk_number?: number | null;
  needs_format?: boolean;
  label: string;
  size_gb: number;
  free_gb: number;
  filesystem: string;
  partition_style: string;
  partitions_summary: string;
  created_by: string | null;
  uefi_bootable: boolean;
  boot_partition_id?: string | null;
  detected_payload: string | null;
  detected_os_id: string | null;
  detected_os_icon: string;
  detected_os_family: "windows" | "linux" | "multi" | "empty" | string;
  ventoy_isos: string[];
  legacy_warning: string | null;
  os_bridge_bundled: boolean;
  guide_title: string;
  guide_steps: string[];
  recommended_action: string;
  is_preview: boolean;
}

export interface UsbInspectionReport {
  dry_run: boolean;
  drives: UsbDriveReport[];
  bootable_count: number;
  summary: string;
}

export interface RufusStatus {
  installed: boolean;
  exe_path: string | null;
  platform_supported: boolean;
  winget_available: boolean;
  license_note: string;
  message: string;
}

export interface SafetyGate {
  id: string;
  label: string;
  passed: boolean;
  detail: string;
}

export interface PartitionSegment {
  label: string;
  kind: "efi" | "windows" | "recovery" | "free_new" | "linux";
  size_gb: number;
  percent: number;
  locked: boolean;
}

export interface PhysicalPartitionInfo {
  number: number;
  drive_letter: string;
  kind: string;
  label: string;
  filesystem: string;
  size_gb: number;
  free_gb: number;
}

export interface PhysicalDiskInfo {
  disk_number: number;
  name: string;
  bus_type: string;
  partition_style: string;
  total_gb: number;
  health: string;
  partitions: PhysicalPartitionInfo[];
}

export interface AdminStatus {
  is_admin: boolean;
  dry_run: boolean;
  message: string;
}

export interface BitLockerInfo {
  protection_on: boolean;
  status_label: string;
  detail: string;
}

export interface DistroCatalogItem {
  id: string;
  name: string;
  tagline: string;
  icon: string;
  family: "linux" | "windows" | string;
  official_page: string;
  direct_iso_url: string;
  recommended_filename: string;
  size_hint: string;
}

export interface ExistingIsoInfo {
  path: string;
  filename: string;
  size_gb: number;
}

export interface UsbFlashProgress {
  step: number;
  total_steps: number;
  stage: string;
  message: string;
}

export interface IsoProgressEvent {
  distro_id: string;
  filename: string;
  downloaded_gb: number;
  pending_gb: number;
  total_gb: number;
  percent: number;
  speed_mb_s: number;
  eta_label: string;
  status: "resolving" | "downloading" | "done" | "error" | "cancelled" | string;
  file_path: string | null;
  message: string;
}

export interface ShrinkBlockerInfo {
  found: boolean;
  blocker_name: string;
  can_auto_unblock: boolean;
  detail: string;
}

export interface DiskLayoutReport {
  dry_run: boolean;
  disk_name: string;
  total_gb: number;
  resizable_drive: string;
  resizable_volumes: string[];
  current_drive_gb: number;
  free_gb: number;
  min_drive_gb: number;
  max_shrinkable_gb: number;
  recommended_linux_gb: number;
  bitlocker: BitLockerInfo;
  shrink_blocker?: ShrinkBlockerInfo | null;
  gates_passed: boolean;
  gates: SafetyGate[];
  current_segments: PartitionSegment[];
  all_disks: PhysicalDiskInfo[];
  summary: string;
}

export interface ShrinkPreviewPlan {
  dry_run: boolean;
  target_shrink_gb: number;
  windows_after_gb: number;
  before_segments: PartitionSegment[];
  after_segments: PartitionSegment[];
  gates_passed: boolean;
  gates: SafetyGate[];
  can_apply: boolean;
  message: string;
}
