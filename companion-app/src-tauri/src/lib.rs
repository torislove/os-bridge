mod admin;
mod bluetooth;
mod bootnext;
mod cmd_exec;
mod connectivity;
mod efi;
mod efi_setup;
mod esp_windows;
mod guards;
mod intelligence;
mod iso_downloader;
mod os_manager;
mod partition;
mod peripherals;
mod rufus_bridge;
mod switch;
mod updater;
mod usb_detector;
mod wifi;

use admin::{check_admin_status, relaunch_as_admin, AdminStatus};
use bluetooth::{inspect_bluetooth_keys, sync_bluetooth_keys, BluetoothSyncReport};
use connectivity::{
    connect_bluetooth_device, connect_wifi_network, inspect_live_connectivity,
    LiveConnectivityState,
};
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
use iso_downloader::{
    cancel_iso_download, download_distro_iso, find_existing_downloaded_iso, list_distro_catalog,
    DistroCatalogItem, ExistingIsoInfo,
};
use os_bridge_shared::{BridgeConfig, OsEntry};
use os_manager::{
    inspect_os_manager, prepare_usb_installer, purge_quarantined_entry, quarantine_os,
    restore_quarantined_os, OsManagerState, UsbInstallerPlan,
};
use partition::{
    execute_safe_shrink, get_bitlocker_recovery_key, inspect_disk_layout, preview_shrink_plan,
    suspend_bitlocker_once, unblock_shrink_space, DiskLayoutReport, ShrinkPreviewPlan,
};
use peripherals::{inspect_all_peripherals, PeripheralsReport};
use rufus_bridge::{
    bundle_os_bridge_on_usb, detect_rufus, flash_iso_to_usb, format_usb_for_linux,
    install_rufus_via_winget, launch_rufus, RufusStatus,
};
use serde::Serialize;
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
use usb_detector::{boot_from_usb_next, inspect_usb_drives, UsbInspectionReport};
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

async fn run_bg<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Background task error: {e}"))
}

async fn run_bg_res<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Background task error: {e}"))?
}

#[tauri::command]
async fn get_switcher_overview() -> Result<SwitcherOverview, String> {
    run_bg_res(build_switcher_overview).await
}

#[tauri::command]
async fn dismiss_notice_cmd(notice_id: String) -> Result<(), String> {
    run_bg_res(move || dismiss_notice(&notice_id)).await
}

#[tauri::command]
async fn get_peripherals_report_cmd() -> Result<PeripheralsReport, String> {
    run_bg(inspect_all_peripherals).await
}

#[tauri::command]
async fn get_connectivity_state_cmd() -> Result<LiveConnectivityState, String> {
    run_bg(inspect_live_connectivity).await
}

#[tauri::command]
async fn check_admin_cmd() -> Result<AdminStatus, String> {
    run_bg(check_admin_status).await
}

#[tauri::command]
async fn relaunch_as_admin_cmd() -> Result<String, String> {
    run_bg_res(relaunch_as_admin).await
}

#[tauri::command]
async fn connect_wifi_cmd(ssid: String, password: Option<String>) -> Result<String, String> {
    run_bg_res(move || connect_wifi_network(&ssid, password.as_deref())).await
}

#[tauri::command]
async fn connect_bluetooth_cmd(name_or_id: String) -> Result<String, String> {
    run_bg_res(move || connect_bluetooth_device(&name_or_id)).await
}

#[tauri::command]
async fn get_app_state() -> Result<AppStateSnapshot, String> {
    run_bg_res(|| {
        let (config, path) = load_config()?;
        Ok(build_snapshot(config, path.display().to_string()))
    })
    .await
}

#[tauri::command]
async fn save_bridge_config(config: BridgeConfig) -> Result<AppStateSnapshot, String> {
    run_bg_res(move || {
        let path = save_config(&config)?;
        let (fresh, _) = load_config()?;
        Ok(build_snapshot(fresh, path.display().to_string()))
    })
    .await
}

#[tauri::command]
async fn upsert_os_entry(entry: OsEntry) -> Result<AppStateSnapshot, String> {
    run_bg_res(move || {
        let (mut cfg, _) = load_config()?;
        let norm_id = entry.id.trim().to_ascii_lowercase();
        cfg.entries.retain(|e| !e.id.eq_ignore_ascii_case(&norm_id));
        cfg.entries.push(entry);
        let path = save_config(&cfg)?;
        let (fresh, _) = load_config()?;
        Ok(build_snapshot(fresh, path.display().to_string()))
    })
    .await
}

#[tauri::command]
async fn remove_os_entry(os_id: String) -> Result<AppStateSnapshot, String> {
    run_bg_res(move || {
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
    })
    .await
}

#[tauri::command]
async fn simulate_boot_into(os_id: String) -> Result<AppStateSnapshot, String> {
    run_bg_res(move || {
        sim_boot_into(&os_id)?;
        let (fresh, path) = load_config()?;
        Ok(build_snapshot(fresh, path.display().to_string()))
    })
    .await
}

#[tauri::command]
async fn clear_hibernated_flag(os_id: String) -> Result<AppStateSnapshot, String> {
    run_bg_res(move || {
        let (mut cfg, _) = load_config()?;
        cfg.clear_hibernated(&os_id);
        let path = save_config(&cfg)?;
        Ok(build_snapshot(cfg, path.display().to_string()))
    })
    .await
}

#[tauri::command]
async fn switch_os(
    target_os: Option<String>,
    switch_mode: Option<String>,
) -> Result<SwitchResult, String> {
    run_bg_res(move || switch_to_os(target_os, switch_mode)).await
}

#[tauri::command]
async fn reboot_to_bios_cmd() -> Result<String, String> {
    run_bg_res(reboot_to_bios).await
}

#[tauri::command]
async fn get_guards_report() -> Result<GuardsReport, String> {
    run_bg_res(inspect_all_guards).await
}

#[tauri::command]
async fn fix_utc_clock() -> Result<GuardActionResult, String> {
    run_bg_res(apply_utc_clock_fix).await
}

#[tauri::command]
async fn fix_fast_startup_cmd() -> Result<GuardActionResult, String> {
    run_bg_res(apply_disable_fast_startup).await
}

#[tauri::command]
async fn heal_boot_order_cmd() -> Result<GuardActionResult, String> {
    run_bg_res(heal_boot_order).await
}

#[tauri::command]
async fn enforce_ntfs_lockout_cmd() -> Result<GuardActionResult, String> {
    run_bg_res(enforce_ntfs_lockout).await
}

#[tauri::command]
async fn fix_all_guards_cmd() -> Result<Vec<GuardActionResult>, String> {
    run_bg_res(fix_all_guards).await
}

#[tauri::command]
async fn get_bluetooth_report() -> Result<BluetoothSyncReport, String> {
    run_bg_res(inspect_bluetooth_keys).await
}

#[tauri::command]
async fn sync_bluetooth_keys_cmd() -> Result<BluetoothSyncReport, String> {
    run_bg_res(sync_bluetooth_keys).await
}

#[tauri::command]
async fn get_wifi_report() -> Result<WifiSyncReport, String> {
    run_bg_res(inspect_wifi_profiles).await
}

#[tauri::command]
async fn set_wifi_sync_enabled(enabled: bool) -> Result<WifiSyncReport, String> {
    run_bg_res(move || {
        let (mut cfg, _) = load_config()?;
        cfg.wifi_sync_enabled = enabled;
        save_config(&cfg)?;
        inspect_wifi_profiles()
    })
    .await
}

#[tauri::command]
async fn sync_wifi_profiles_cmd() -> Result<WifiSyncReport, String> {
    run_bg_res(sync_wifi_profiles).await
}

#[tauri::command]
async fn get_efi_setup_status() -> Result<EfiSetupStatus, String> {
    run_bg_res(inspect_efi_setup).await
}

#[tauri::command]
async fn install_efi_cmd() -> Result<EfiSetupStatus, String> {
    run_bg_res(install_or_backup_efi).await
}

#[tauri::command]
async fn restore_efi_backup_cmd() -> Result<EfiSetupStatus, String> {
    run_bg_res(restore_efi_backup).await
}

#[tauri::command]
async fn deactivate_os_bridge_cmd() -> Result<EfiSetupStatus, String> {
    run_bg_res(deactivate_os_bridge).await
}

#[tauri::command]
async fn reactivate_os_bridge_cmd() -> Result<EfiSetupStatus, String> {
    run_bg_res(reactivate_os_bridge).await
}

#[tauri::command]
async fn get_linux_attach_command() -> Result<String, String> {
    run_bg(|| {
        if let Some(script) = [
            std::path::PathBuf::from("scripts/attach-linux.sh"),
            std::path::PathBuf::from("../scripts/attach-linux.sh"),
            std::path::PathBuf::from("../../scripts/attach-linux.sh"),
        ]
        .into_iter()
        .find(|p| p.exists())
        {
            return format!("sudo bash \"{}\"", script.display());
        }
        "curl -fsSL https://raw.githubusercontent.com/torislove/os-bridge/main/scripts/attach-linux.sh | sudo bash".into()
    })
    .await
}

#[tauri::command]
async fn check_updates_cmd(
    channel: String,
    repo_slug: String,
) -> Result<UpdateCheckReport, String> {
    run_bg_res(move || check_for_updates(&channel, &repo_slug)).await
}

#[tauri::command]
async fn stage_ab_update_cmd(
    source: String,
    version: String,
    expected_sha256: Option<String>,
) -> Result<UpdateCheckReport, String> {
    run_bg_res(move || stage_ab_update(&source, &version, expected_sha256, None)).await
}

#[tauri::command]
async fn rollback_update_cmd() -> Result<UpdateCheckReport, String> {
    run_bg_res(rollback_ab_update).await
}

#[tauri::command]
async fn get_os_manager_state() -> Result<OsManagerState, String> {
    run_bg_res(inspect_os_manager).await
}

#[tauri::command]
async fn quarantine_os_cmd(os_id: String) -> Result<OsManagerState, String> {
    run_bg_res(move || quarantine_os(&os_id)).await
}

#[tauri::command]
async fn restore_quarantined_os_cmd(os_id: String) -> Result<OsManagerState, String> {
    run_bg_res(move || restore_quarantined_os(&os_id)).await
}

#[tauri::command]
async fn purge_quarantined_os_cmd(
    os_id: String,
    confirm_text: String,
) -> Result<OsManagerState, String> {
    run_bg_res(move || purge_quarantined_entry(&os_id, &confirm_text)).await
}

#[tauri::command]
async fn prepare_usb_installer_cmd(
    distro_id: String,
    usb_id: String,
) -> Result<UsbInstallerPlan, String> {
    run_bg_res(move || prepare_usb_installer(&distro_id, &usb_id)).await
}

#[tauri::command]
async fn inspect_usb_drives_cmd() -> Result<UsbInspectionReport, String> {
    run_bg(inspect_usb_drives).await
}

#[tauri::command]
async fn boot_from_usb_cmd(usb_id: String) -> Result<String, String> {
    run_bg_res(move || boot_from_usb_next(&usb_id)).await
}

#[tauri::command]
async fn detect_rufus_cmd() -> Result<RufusStatus, String> {
    run_bg(detect_rufus).await
}

#[tauri::command]
async fn launch_rufus_cmd(iso_path: Option<String>) -> Result<String, String> {
    run_bg_res(move || launch_rufus(iso_path)).await
}

#[tauri::command]
async fn install_rufus_winget_cmd() -> Result<String, String> {
    run_bg_res(install_rufus_via_winget).await
}

#[tauri::command]
async fn bundle_os_bridge_on_usb_cmd(usb_id: String) -> Result<String, String> {
    run_bg_res(move || bundle_os_bridge_on_usb(&usb_id)).await
}

#[tauri::command]
async fn inspect_disk_layout_cmd(target_drive: Option<String>) -> Result<DiskLayoutReport, String> {
    run_bg_res(move || inspect_disk_layout(target_drive.as_deref())).await
}

#[tauri::command]
async fn preview_shrink_cmd(
    target_drive: Option<String>,
    free_space_gb: f64,
) -> Result<ShrinkPreviewPlan, String> {
    run_bg_res(move || preview_shrink_plan(target_drive.as_deref(), free_space_gb)).await
}

#[tauri::command]
async fn execute_safe_shrink_cmd(
    target_drive: Option<String>,
    free_space_gb: f64,
    confirm_phrase: String,
) -> Result<ShrinkPreviewPlan, String> {
    run_bg_res(move || {
        execute_safe_shrink(target_drive.as_deref(), free_space_gb, &confirm_phrase)
    })
    .await
}

#[tauri::command]
async fn unblock_shrink_space_cmd(target_drive: Option<String>) -> Result<String, String> {
    run_bg_res(move || unblock_shrink_space(target_drive.as_deref())).await
}

#[tauri::command]
async fn format_usb_for_linux_cmd(usb_id: String, confirm_phrase: String) -> Result<String, String> {
    run_bg_res(move || format_usb_for_linux(&usb_id, &confirm_phrase)).await
}

#[tauri::command]
async fn flash_iso_to_usb_cmd(
    app: tauri::AppHandle,
    usb_id: String,
    iso_path: String,
    confirm_phrase: String,
) -> Result<String, String> {
    run_bg_res(move || flash_iso_to_usb(Some(&app), &usb_id, &iso_path, &confirm_phrase)).await
}

#[tauri::command]
async fn get_bitlocker_key_cmd() -> Result<String, String> {
    run_bg_res(get_bitlocker_recovery_key).await
}

#[tauri::command]
async fn suspend_bitlocker_cmd() -> Result<String, String> {
    run_bg_res(suspend_bitlocker_once).await
}

#[tauri::command]
async fn list_distro_catalog_cmd() -> Result<Vec<DistroCatalogItem>, String> {
    run_bg(list_distro_catalog).await
}

#[tauri::command]
async fn find_existing_iso_cmd(distro_id: String) -> Result<Option<ExistingIsoInfo>, String> {
    run_bg(move || find_existing_downloaded_iso(&distro_id)).await
}

#[tauri::command]
async fn download_distro_iso_cmd(
    app: tauri::AppHandle,
    distro_id: String,
    custom_url: Option<String>,
) -> Result<String, String> {
    run_bg_res(move || download_distro_iso(Some(&app), &distro_id, custom_url.as_deref())).await
}

#[tauri::command]
fn cancel_iso_download_cmd() {
    cancel_iso_download();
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
async fn open_external_url(url: String) -> Result<(), String> {
    run_bg_res(move || {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err("Only http(s) URLs are allowed.".into());
        }

        #[cfg(target_os = "windows")]
        {
            cmd_exec::run_hidden_with_timeout("cmd", &["/C", "start", "", &url], 2000)?;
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
    })
    .await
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
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = tauri::async_runtime::spawn_blocking(|| {
                                switch_to_os(None, Some("hibernate".into()))
                            })
                            .await;
                            show_main_window(&app_handle);
                            let _ = app_handle.emit("os-bridge-refresh", ());
                        });
                    }
                    "bios" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = tauri::async_runtime::spawn_blocking(reboot_to_bios).await;
                        });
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
            get_connectivity_state_cmd,
            check_admin_cmd,
            relaunch_as_admin_cmd,
            connect_wifi_cmd,
            connect_bluetooth_cmd,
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
            unblock_shrink_space_cmd,
            format_usb_for_linux_cmd,
            flash_iso_to_usb_cmd,
            get_bitlocker_key_cmd,
            suspend_bitlocker_cmd,
            list_distro_catalog_cmd,
            find_existing_iso_cmd,
            download_distro_iso_cmd,
            cancel_iso_download_cmd,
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
        assert!(!periph.detected_devices.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
