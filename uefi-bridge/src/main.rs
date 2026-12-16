#![no_std]
#![no_main]

extern crate alloc;

mod chainload;
mod input;
mod scanner;
mod ui;

use input::{reboot_to_bios, InputManager, UiAction};
use log::{info, warn};
use os_bridge_shared::BACKUP_UEFI_PATH;
use scanner::{load_bridge_config, save_bridge_config, scan_os_entries, DiscoveredEntry};
use uefi::boot;
use uefi::fs::FileSystem;
use uefi::prelude::*;
use uefi::proto::media::fs::SimpleFileSystem;
use uefi::CString16;
use ui::{render_ui, GopCanvas};

#[entry]
fn main() -> Status {
    uefi::helpers::init().expect("Failed to initialize UEFI helpers");
    info!("OS-Bridge UEFI switcher starting");

    let mut loaded = load_bridge_config();

    // 0. A/B Update Rollback Guard:
    // If an updated uefi-bridge binary crashed on a previous attempt (boot_attempts >= 1),
    // restore the backup binary immediately. Otherwise record boot_attempts = 1 and clear on boot_ok.
    if let Some(mut pending) = loaded.config.pending_update.clone() {
        if pending.boot_attempts >= 1 {
            warn!("Previous A/B update boot failed to commit; restoring previous UEFI binary");
            if let Some(handle) = loaded.config_handle {
                let _ = restore_backup_uefi_binary(handle);
            }
            loaded.config.pending_update = None;
            let _ = save_bridge_config(&loaded.config, loaded.config_handle);
        } else {
            pending.boot_attempts = 1;
            loaded.config.pending_update = Some(pending);
            let _ = save_bridge_config(&loaded.config, loaded.config_handle);
        }
    }

    // 0b. If user paused/deactivated OS-Bridge, boot default_os immediately.
    if loaded.config.deactivated {
        let entries = scan_os_entries(&loaded.config);
        if let Some(target) = find_entry_by_id(&entries, &loaded.config.default_os)
            .or_else(|| entries.first())
        {
            if chainload::boot_entry(target).is_ok() {
                return Status::SUCCESS;
            }
        }
    }

    let entries = scan_os_entries(&loaded.config);

    // 1. One-shot `next_boot` fast-path: clear immediately, commit A/B update if pending, then chainload.
    if let Some(target_id) = loaded.config.take_next_boot() {
        info!("One-shot next_boot requested: {target_id}");
        loaded.config.pending_update = None;
        if !save_bridge_config(&loaded.config, loaded.config_handle) {
            warn!("Failed to persist cleared next_boot to bridge.json");
        }

        if let Some(target) = find_entry_by_id(&entries, &target_id) {
            if chainload::boot_entry(target).is_ok() {
                return Status::SUCCESS;
            }
        } else {
            warn!("Requested next_boot entry '{target_id}' was not found on ESPs");
        }
    }

    // 2. Determine initial selection from `default_os`.
    let mut selected = entries
        .iter()
        .position(|item| item.entry.id.eq_ignore_ascii_case(&loaded.config.default_os))
        .unwrap_or(0);

    // 2b. Silent Boot Mode: boot default_os immediately unless user taps a key.
    if loaded.config.silent_boot && !entries.is_empty() {
        boot::stall(core::time::Duration::from_millis(120));
        let override_key = uefi::system::with_stdin(|stdin| stdin.read_key().ok().flatten()).is_some();
        if !override_key {
            commit_pending_update_if_any(&mut loaded);
            if let Some(target) = entries.get(selected) {
                if chainload::boot_entry(target).is_ok() {
                    return Status::SUCCESS;
                }
            }
        }
    }

    // 3. Initialize GOP graphics & input polling.
    let mut canvas = match GopCanvas::init() {
        Ok(c) => c,
        Err(e) => {
            warn!("GOP unavailable ({e}); falling back to immediate default boot");
            commit_pending_update_if_any(&mut loaded);
            if let Some(target) = entries.get(selected) {
                let _ = chainload::boot_entry(target);
            }
            return Status::ABORTED;
        }
    };

    // Reaching interactive GOP UI cleanly confirms the updated binary boots!
    commit_pending_update_if_any(&mut loaded);

    let mut input_mgr = InputManager::new(canvas.width, canvas.height);
    let mut countdown: Option<i32> = if loaded.config.timeout_seconds >= 0 && !entries.is_empty() {
        Some(loaded.config.timeout_seconds)
    } else {
        None
    };

    let mut status_notice: Option<&str> = None;
    let mut cards = render_ui(
        &mut canvas,
        &loaded.config,
        &entries,
        selected,
        countdown,
        input_mgr.pointer_pos,
        status_notice,
    );

    const POLL_US: u64 = 25_000;
    const TICKS_PER_SECOND: u32 = 40;
    let mut sub_ticks: u32 = 0;

    loop {
        boot::stall(core::time::Duration::from_micros(POLL_US));
        let mut needs_redraw = false;

        match input_mgr.poll(&cards) {
            UiAction::MovePrev if !entries.is_empty() => {
                selected = if selected == 0 {
                    entries.len() - 1
                } else {
                    selected - 1
                };
                countdown = None;
                status_notice = None;
                needs_redraw = true;
            }
            UiAction::MoveNext if !entries.is_empty() => {
                selected = (selected + 1) % entries.len();
                countdown = None;
                status_notice = None;
                needs_redraw = true;
            }
            UiAction::HoverIndex(idx) if idx < entries.len() => {
                if selected != idx {
                    selected = idx;
                    countdown = None;
                }
                needs_redraw = true;
            }
            UiAction::PointerMoved => {
                needs_redraw = true;
            }
            UiAction::ClickIndex(idx) if idx < entries.len() => {
                selected = idx;
                if boot_selected(&entries[selected]).is_err() {
                    status_notice = Some("Chainload failed for selected OS binary.");
                    countdown = None;
                    needs_redraw = true;
                }
            }
            UiAction::Confirm if !entries.is_empty() => {
                if boot_selected(&entries[selected]).is_err() {
                    status_notice = Some("Chainload failed for selected OS binary.");
                    countdown = None;
                    needs_redraw = true;
                }
            }
            UiAction::RebootToBios => {
                reboot_to_bios();
            }
            _ => {}
        }

        if let Some(secs) = countdown {
            sub_ticks += 1;
            if sub_ticks >= TICKS_PER_SECOND {
                sub_ticks = 0;
                if secs <= 0 {
                    if let Some(target) = entries.get(selected) {
                        if boot_selected(target).is_err() {
                            status_notice = Some("Auto-boot chainload failed.");
                            countdown = None;
                            needs_redraw = true;
                        }
                    }
                } else {
                    countdown = Some(secs - 1);
                    needs_redraw = true;
                }
            }
        }

        if needs_redraw {
            cards = render_ui(
                &mut canvas,
                &loaded.config,
                &entries,
                selected,
                countdown,
                input_mgr.pointer_pos,
                status_notice,
            );
        }
    }
}

fn commit_pending_update_if_any(loaded: &mut scanner::LoadedConfig) {
    if loaded.config.pending_update.is_some() {
        loaded.config.pending_update = None;
        let _ = save_bridge_config(&loaded.config, loaded.config_handle);
    }
}

fn restore_backup_uefi_binary(handle: uefi::Handle) -> bool {
    let Ok(sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(handle) else {
        return false;
    };
    let mut fs = FileSystem::new(sfs);
    let Ok(bak_path) = CString16::try_from(BACKUP_UEFI_PATH) else {
        return false;
    };
    let Ok(bytes) = fs.read(bak_path.as_ref()) else {
        return false;
    };
    let Ok(bootx64) = CString16::try_from(r"\EFI\BOOT\BOOTX64.EFI") else {
        return false;
    };
    let Ok(bridge_efi) = CString16::try_from(r"\EFI\OSBridge\uefi-bridge.efi") else {
        return false;
    };
    let _ = fs.write(bootx64.as_ref(), &bytes);
    fs.write(bridge_efi.as_ref(), &bytes).is_ok()
}

fn find_entry_by_id<'a>(
    entries: &'a [DiscoveredEntry],
    id: &str,
) -> Option<&'a DiscoveredEntry> {
    entries
        .iter()
        .find(|item| item.entry.id.eq_ignore_ascii_case(id))
}

fn boot_selected(target: &DiscoveredEntry) -> uefi::Result<()> {
    chainload::boot_entry(target)
}
