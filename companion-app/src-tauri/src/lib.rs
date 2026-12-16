mod bluetooth;
mod bootnext;
mod efi;
mod efi_setup;
mod esp_windows;
mod guards;
mod intelligence;
mod os_manager;
mod partition;
mod peripherals;
mod rufus_bridge;
mod switch;
mod updater;
mod usb_detector;
mod wifi;

use bluetooth::{inspect_bluetooth_keys, sync_bluetooth_keys, BluetoothSyncReport};
use efi::{is_dry_run, load_config, save_config};
use efi_setup::{
    deactivate_os_bridge, inspect_efi_setup, install_or_backup_efi, reactivate_os_bridge,
    restore_efi_backup, EfiSetupStatus,
};
use guards::{
    apply_disable_fast_startup, apply_utc_clock_fix, enforce_ntfs_lockout, fix_all_guards,
    heal_boot_order, inspect_all_guards, GuardActionResult, GuardsReport,
};
use intelligence::{build_switcher_overview, dismiss_notice, SwitcherOverview};
use os_bridge_shared::{BridgeConfig, OsEntry};
use os_manager::{
    inspect_os_manager, prepare_usb_installer, purge_quarantined_entry, quarantine_os,
    restore_quarantined_os, OsManagerState, UsbInstallerPlan,
};
use partition::{
    execute_safe_shrink, inspect_disk_layout, preview_shrink_plan, DiskLayoutReport,
    ShrinkPreviewPlan,
};
use peripherals::{inspect_all_peripherals, PeripheralsReport};
use rufus_bridge::{
    bundle_os_bridge_on_usb, detect_rufus, install_rufus_via_winget, launch_rufus, RufusStatus,
};
use serde::Serialize;
use usb_detector::{boot_from_usb_next, inspect_usb_drives, UsbInspectionReport};
use switch::{
    current_os_id, default_target_os_id, reboot_to_bios, simulate_boot_into as sim_boot_into,
    switch_to_os, SwitchResult,
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use updater::{check_for_updates, rollback_ab_update, stage_ab_update, UpdateCheckReport};
use wifi::{inspect_wifi_profiles, sync_wifi_profiles, WifiSyncReport};

#[derive(Debug, Clone, Serialize)]
pub struct AppStateSnapshot {
    pub config: BridgeConfig,
    pub config_path: String,
    pub dry_run: bool,
    pub current_os: String,
    pub default_target_os: String,
}

fn build_snapshot(config: BridgeConfig, config_path: String) -> AppStateSnapshot {
    let current_os = current_os_id(Some(&config));
    let default_target_os = default_target_os_id(&config, &current_os);
    AppStateSnapshot {
        config,
        config_path,
        dry_run: is_dry_run(),
        current_os,
        default_target_os,
    }
}

#[tauri::command]
fn get_switcher_overview() -> Result<SwitcherOverview, String> {
    build_switcher_overview()
}

#[tauri::command]
fn dismiss_notice_cmd(notice_id: String) -> Result<(), String> {
    dismiss_notice(&notice_id)
}

#[tauri::command]
fn get_peripherals_report_cmd() -> PeripheralsReport {
    inspect_all_peripherals()
}

#[tauri::command]
fn get_app_state() -> Result<AppStateSnapshot, String> {
    let (config, path) = load_config()?;
    Ok(build_snapshot(config, path.display().to_string()))
}

#[tauri::command]
fn save_bridge_config(config: BridgeConfig) -> Result<AppStateSnapshot, String> {
    let path = save_config(&config)?;
    let (fresh, _) = load_config()?;
    Ok(build_snapshot(fresh, path.display().to_string()))
}

#[tauri::command]
fn upsert_os_entry(entry: OsEntry) -> Result<AppStateSnapshot, String> {
    let (mut cfg, _) = load_config()?;
    let norm_id = entry.id.trim().to_ascii_lowercase();
    cfg.entries.retain(|e| !e.id.eq_ignore_ascii_case(&norm_id));
    cfg.entries.push(entry);
    let path = save_config(&cfg)?;
    let (fresh, _) = load_config()?;
    Ok(build_snapshot(fresh, path.display().to_string()))
}

#[tauri::command]
fn remove_os_entry(os_id: String) -> Result<AppStateSnapshot, String> {
    let (mut cfg, _) = load_config()?;
    cfg.entries.retain(|e| !e.id.eq_ignore_ascii_case(&os_id));
    cfg.clear_hibernated(&os_id);
    if cfg.default_os.eq_ignore_ascii_case(&os_id) {
        if let Some(first) = cfg.entries.first() {
            cfg.default_os = first.id.clone();
        }
    }
    let path = save_config(&cfg)?;
    let (fresh, _) = load_config()?;
    Ok(build_snapshot(fresh, path.display().to_string()))
}

#[tauri::command]
fn simulate_boot_into(os_id: String) -> Result<AppStateSnapshot, String> {
    sim_boot_into(&os_id)?;
    let (fresh, path) = load_config()?;
    Ok(build_snapshot(fresh, path.display().to_string()))
}

#[tauri::command]
fn clear_hibernated_flag(os_id: String) -> Result<AppStateSnapshot, String> {
    let (mut cfg, _) = load_config()?;
    cfg.clear_hibernated(&os_id);
    let path = save_config(&cfg)?;
    Ok(build_snapshot(cfg, path.display().to_string()))
}

#[tauri::command]
fn switch_os(
    target_os: Option<String>,
    switch_mode: Option<String>,
) -> Result<SwitchResult, String> {
    switch_to_os(target_os, switch_mode)
}

#[tauri::command]
fn reboot_to_bios_cmd() -> Result<String, String> {
    reboot_to_bios()
}

#[tauri::command]
fn get_guards_report() -> Result<GuardsReport, String> {
    inspect_all_guards()
}

#[tauri::command]
fn fix_utc_clock() -> Result<GuardActionResult, String> {
    apply_utc_clock_fix()
}

#[tauri::command]
fn fix_fast_startup_cmd() -> Result<GuardActionResult, String> {
    apply_disable_fast_startup()
}

#[tauri::command]
fn heal_boot_order_cmd() -> Result<GuardActionResult, String> {
    heal_boot_order()
}

#[tauri::command]
fn enforce_ntfs_lockout_cmd() -> Result<GuardActionResult, String> {
    enforce_ntfs_lockout()
}

#[tauri::command]
fn fix_all_guards_cmd() -> Result<Vec<GuardActionResult>, String> {
    fix_all_guards()
}

#[tauri::command]
fn get_bluetooth_report() -> Result<BluetoothSyncReport, String> {
    inspect_bluetooth_keys()
}

#[tauri::command]
fn sync_bluetooth_keys_cmd() -> Result<BluetoothSyncReport, String> {
    sync_bluetooth_keys()
}

#[tauri::command]
fn get_wifi_report() -> Result<WifiSyncReport, String> {
    inspect_wifi_profiles()
}

#[tauri::command]
fn set_wifi_sync_enabled(enabled: bool) -> Result<WifiSyncReport, String> {
    let (mut cfg, _) = load_config()?;
    cfg.wifi_sync_enabled = enabled;
    save_config(&cfg)?;
    inspect_wifi_profiles()
}

#[tauri::command]
fn sync_wifi_profiles_cmd() -> Result<WifiSyncReport, String> {
    sync_wifi_profiles()
}

#[tauri::command]
fn get_efi_setup_status() -> Result<EfiSetupStatus, String> {
    inspect_efi_setup()
}

#[tauri::command]
fn install_efi_cmd() -> Result<EfiSetupStatus, String> {
    install_or_backup_efi()
}

#[tauri::command]
fn restore_efi_backup_cmd() -> Result<EfiSetupStatus, String> {
    restore_efi_backup()
}

#[tauri::command]
fn deactivate_os_bridge_cmd() -> Result<EfiSetupStatus, String> {
    deactivate_os_bridge()
}

#[tauri::command]
fn reactivate_os_bridge_cmd() -> Result<EfiSetupStatus, String> {
    reactivate_os_bridge()
}

#[tauri::command]
fn get_linux_attach_command() -> String {
    "sudo bash /path/to/os-bridge/scripts/attach-linux.sh".to_string()
}

#[tauri::command]
fn check_updates_cmd(channel: String, repo_slug: String) -> Result<UpdateCheckReport, String> {
    check_for_updates(&channel, &repo_slug)
}

#[tauri::command]
fn stage_ab_update_cmd(
    source: String,
    version: String,
    expected_sha256: Option<String>,
) -> Result<UpdateCheckReport, String> {
    stage_ab_update(&source, &version, expected_sha256, None)
}

#[tauri::command]
fn rollback_update_cmd() -> Result<UpdateCheckReport, String> {
    rollback_ab_update()
}

#[tauri::command]
fn get_os_manager_state() -> Result<OsManagerState, String> {
    inspect_os_manager()
}

#[tauri::command]
fn quarantine_os_cmd(os_id: String) -> Result<OsManagerState, String> {
    quarantine_os(&os_id)
}

#[tauri::command]
fn restore_quarantined_os_cmd(os_id: String) -> Result<OsManagerState, String> {
    restore_quarantined_os(&os_id)
}

#[tauri::command]
fn purge_quarantined_os_cmd(os_id: String, confirm_text: String) -> Result<OsManagerState, String> {
    purge_quarantined_entry(&os_id, &confirm_text)
}

#[tauri::command]
fn prepare_usb_installer_cmd(distro_id: String, usb_id: String) -> Result<UsbInstallerPlan, String> {
    prepare_usb_installer(&distro_id, &usb_id)
}

#[tauri::command]
fn inspect_usb_drives_cmd() -> UsbInspectionReport {
    inspect_usb_drives()
}

#[tauri::command]
fn boot_from_usb_cmd(usb_id: String) -> Result<String, String> {
    boot_from_usb_next(&usb_id)
}

#[tauri::command]
fn detect_rufus_cmd() -> RufusStatus {
    detect_rufus()
}

#[tauri::command]
fn launch_rufus_cmd(iso_path: Option<String>) -> Result<String, String> {
    launch_rufus(iso_path)
}

#[tauri::command]
fn install_rufus_winget_cmd() -> Result<String, String> {
    install_rufus_via_winget()
}

#[tauri::command]
fn bundle_os_bridge_on_usb_cmd(usb_id: String) -> Result<String, String> {
    bundle_os_bridge_on_usb(&usb_id)
}

#[tauri::command]
fn inspect_disk_layout_cmd() -> Result<DiskLayoutReport, String> {
    inspect_disk_layout()
}

#[tauri::command]
fn preview_shrink_cmd(free_space_gb: f64) -> Result<ShrinkPreviewPlan, String> {
    preview_shrink_plan(free_space_gb)
}

#[tauri::command]
fn execute_safe_shrink_cmd(
    free_space_gb: f64,
    confirm_phrase: String,
) -> Result<ShrinkPreviewPlan, String> {
    execute_safe_shrink(free_space_gb, &confirm_phrase)
}

#[tauri::command]
fn open_main_from_tray(app: tauri::AppHandle) {
    if let Some(pop) = app.get_webview_window("tray-popover") {
        let _ = pop.hide();
    }
    show_main_window(&app);
}

#[tauri::command]
fn hide_tray_popover(app: tauri::AppHandle) {
    if let Some(pop) = app.get_webview_window("tray-popover") {
        let _ = pop.hide();
    }
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http(s) URLs are allowed.".into());
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        return Ok(());
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err("Opening external URLs is not implemented on this OS.".into())
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_tray_popover(app: &tauri::AppHandle, click_pos: Option<PhysicalPosition<f64>>) {
    if let Some(pop) = app.get_webview_window("tray-popover") {
        let visible = pop.is_visible().unwrap_or(false);
        if visible {
            let _ = pop.hide();
            return;
        }
        if let Some(pos) = click_pos {
            let x = (pos.x as i32 - 180).max(12);
            let y = (pos.y as i32 - 470).max(12);
            let _ = pop.set_position(PhysicalPosition::new(x, y));
        } else {
            let _ = pop.center();
        }
        let _ = pop.show();
        let _ = pop.set_focus();
        let _ = pop.emit("os-bridge-refresh", ());
    } else {
        show_main_window(app);
    }
}

pub fn run() {
    let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyO);

    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, event| {
                    if sc == &shortcut && event.state() == ShortcutState::Pressed {
                        toggle_tray_popover(app, None);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyO);
            let _ = app.global_shortcut().register(shortcut);

            let open_item = MenuItem::with_id(app, "open", "Open OS-Bridge", true, None::<&str>)?;
            let quick_item = MenuItem::with_id(
                app,
                "quick",
                "Quick Switch (Ctrl+Alt+O)",
                true,
                None::<&str>,
            )?;
            let switch_item = MenuItem::with_id(
                app,
                "switch",
                "Switch & Keep Apps Open",
                true,
                None::<&str>,
            )?;
            let bios_item = MenuItem::with_id(
                app,
                "bios",
                "Restart to BIOS Setup",
                true,
                None::<&str>,
            )?;
            let support_item = MenuItem::with_id(
                app,
                "support",
                "About Kadiyala Manoj & Support",
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &quick_item,
                    &switch_item,
                    &bios_item,
                    &sep1,
                    &support_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("os-bridge-tray")
                .menu(&menu)
                .tooltip("OS-Bridge • Built with ❤️ from India");

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }

            tray_builder
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        position,
                        ..
                    } = event
                    {
                        toggle_tray_popover(tray.app_handle(), Some(position));
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quick" => toggle_tray_popover(app, None),
                    "switch" => {
                        let _ = switch_to_os(None, Some("hibernate".into()));
                        show_main_window(app);
                        let _ = app.emit("os-bridge-refresh", ());
                    }
                    "bios" => {
                        let _ = reboot_to_bios();
                    }
                    "support" => {
                        show_main_window(app);
                        let _ = app.emit("open-support-modal", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_switcher_overview,
            dismiss_notice_cmd,
            get_peripherals_report_cmd,
            get_app_state,
            save_bridge_config,
            upsert_os_entry,
            remove_os_entry,
            simulate_boot_into,
            clear_hibernated_flag,
            switch_os,
            reboot_to_bios_cmd,
            get_guards_report,
            fix_utc_clock,
            fix_fast_startup_cmd,
            heal_boot_order_cmd,
            enforce_ntfs_lockout_cmd,
            fix_all_guards_cmd,
            get_bluetooth_report,
            sync_bluetooth_keys_cmd,
            get_wifi_report,
            set_wifi_sync_enabled,
            sync_wifi_profiles_cmd,
            get_efi_setup_status,
            install_efi_cmd,
            restore_efi_backup_cmd,
            deactivate_os_bridge_cmd,
            reactivate_os_bridge_cmd,
            get_linux_attach_command,
            check_updates_cmd,
            stage_ab_update_cmd,
            rollback_update_cmd,
            get_os_manager_state,
            quarantine_os_cmd,
            restore_quarantined_os_cmd,
            purge_quarantined_os_cmd,
            prepare_usb_installer_cmd,
            inspect_usb_drives_cmd,
            boot_from_usb_cmd,
            detect_rufus_cmd,
            launch_rufus_cmd,
            install_rufus_winget_cmd,
            bundle_os_bridge_on_usb_cmd,
            inspect_disk_layout_cmd,
            preview_shrink_cmd,
            execute_safe_shrink_cmd,
            open_main_from_tray,
            hide_tray_popover,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OS-Bridge");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deactivate_preserves_settings_and_peripherals_run_fast() {
        std::env::set_var("OS_BRIDGE_DRY_RUN", "1");
        let tmp = std::env::temp_dir().join("os-bridge-unit-test-v6-efi");
        let _ = std::fs::remove_dir_all(&tmp);
        std::env::set_var("OS_BRIDGE_EFI_DIR", &tmp);

        let st_installed = install_or_backup_efi().expect("install");
        assert!(!st_installed.deactivated);
        assert!(st_installed.backup_exists);

        let st_paused = deactivate_os_bridge().expect("deactivate");
        assert!(st_paused.deactivated);
        // Entries & settings preserved
        let (cfg_after, _) = load_config().expect("load after deactivate");
        assert_eq!(cfg_after.entries.len(), 3);

        let st_reactivated = reactivate_os_bridge().expect("reactivate");
        assert!(!st_reactivated.deactivated);

        let periph = inspect_all_peripherals();
        assert_eq!(periph.items.len(), 5);
        assert!(periph.all_ready);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
