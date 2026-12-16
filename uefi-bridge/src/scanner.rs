use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use os_bridge_shared::{
    BridgeConfig, OsEntry, BRIDGE_CONFIG_PATH, BRIDGE_DIR_PATH, LINUX_EFI_PATHS, WINDOWS_EFI_PATH,
};
use uefi::boot::{self, SearchType};
use uefi::fs::FileSystem;
use uefi::proto::media::fs::SimpleFileSystem;
use uefi::{cstr16, CString16, Handle, Identify};

/// Discovered bootable entry bound to a specific UEFI filesystem handle.
#[derive(Clone)]
pub struct DiscoveredEntry {
    pub entry: OsEntry,
    pub fs_handle: Handle,
}

/// Loaded `bridge.json` paired with the filesystem handle where it lives (if found).
pub struct LoadedConfig {
    pub config: BridgeConfig,
    pub config_handle: Option<Handle>,
}

/// Enumerates all handles implementing `SimpleFileSystem` (FAT32 ESPs and volumes).
pub fn list_fs_handles() -> Vec<Handle> {
    match boot::locate_handle_buffer(SearchType::ByProtocol(&SimpleFileSystem::GUID)) {
        Ok(handles) => handles.to_vec(),
        Err(_) => Vec::new(),
    }
}

/// Loads `\EFI\OSBridge\bridge.json` from the first ESP containing it, or returns defaults.
pub fn load_bridge_config() -> LoadedConfig {
    let config_path = match CString16::try_from(BRIDGE_CONFIG_PATH) {
        Ok(p) => p,
        Err(_) => {
            return LoadedConfig {
                config: BridgeConfig::default(),
                config_handle: None,
            }
        }
    };

    let mut handles = Vec::new();
    if let Ok(img_fs_handle) = boot::get_image_file_system(boot::image_handle()) {
        drop(img_fs_handle);
        if let Ok(loaded) =
            boot::open_protocol_exclusive::<uefi::proto::loaded_image::LoadedImage>(
                boot::image_handle(),
            )
        {
            if let Some(dev_handle) = loaded.device() {
                handles.push(dev_handle);
            }
        }
    }
    for h in list_fs_handles() {
        if !handles.contains(&h) {
            handles.push(h);
        }
    }

    for handle in handles {
        let Ok(sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(handle) else {
            continue;
        };
        let mut fs = FileSystem::new(sfs);
        if let Ok(bytes) = fs.read(config_path.as_ref()) {
            if let Ok(cfg) = BridgeConfig::from_json_bytes(&bytes) {
                return LoadedConfig {
                    config: cfg,
                    config_handle: Some(handle),
                };
            }
        }
    }

    LoadedConfig {
        config: BridgeConfig::default(),
        config_handle: None,
    }
}

/// Persists `bridge.json` back to the ESP handle where it was loaded (or the image's ESP).
pub fn save_bridge_config(config: &BridgeConfig, preferred_handle: Option<Handle>) -> bool {
    let Ok(bytes) = config.to_json_vec() else {
        return false;
    };
    let Ok(dir_path) = CString16::try_from(BRIDGE_DIR_PATH) else {
        return false;
    };
    let Ok(cfg_path) = CString16::try_from(BRIDGE_CONFIG_PATH) else {
        return false;
    };

    let mut targets = Vec::new();
    if let Some(h) = preferred_handle {
        targets.push(h);
    }
    for h in list_fs_handles() {
        if !targets.contains(&h) {
            targets.push(h);
        }
    }

    for handle in targets {
        let Ok(sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(handle) else {
            continue;
        };
        let mut fs = FileSystem::new(sfs);
        let _ = fs.create_dir_all(dir_path.as_ref());
        if fs.write(cfg_path.as_ref(), &bytes).is_ok() {
            return true;
        }
    }

    false
}

/// Checks if `path` exists as a non-empty regular file on the given `SimpleFileSystem` handle.
fn file_exists_nonempty(handle: Handle, efi_path: &str) -> bool {
    let Ok(cpath) = CString16::try_from(efi_path) else {
        return false;
    };
    let Ok(sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(handle) else {
        return false;
    };
    let mut fs = FileSystem::new(sfs);
    match fs.try_exists(cpath.as_ref()) {
        Ok(true) => fs
            .metadata(cpath.as_ref())
            .map(|meta| !meta.is_directory() && meta.file_size() > 0)
            .unwrap_or(true),
        _ => false,
    }
}

/// Scans all FAT32 ESPs for Windows and all Linux distros (known paths + dynamic `\EFI\*` scan),
/// merging configured metadata while filtering out broken, helper, or duplicate entries.
pub fn scan_os_entries(config: &BridgeConfig) -> Vec<DiscoveredEntry> {
    let handles = list_fs_handles();
    let mut results: Vec<DiscoveredEntry> = Vec::new();

    // 1. Validate entries explicitly configured in `bridge.json` first.
    for cfg_entry in &config.entries {
        let norm_path = BridgeConfig::normalize_efi_path(&cfg_entry.efi_path);
        for &handle in &handles {
            if file_exists_nonempty(handle, &norm_path) {
                push_unique(
                    &mut results,
                    DiscoveredEntry {
                        entry: OsEntry {
                            id: cfg_entry.id.clone(),
                            name: cfg_entry.name.clone(),
                            efi_path: norm_path.clone(),
                            icon: cfg_entry.icon.clone(),
                            os_family: cfg_entry.os_family.clone(),
                            swap_uuid: cfg_entry.swap_uuid.clone(),
                            uefi_boot_id: cfg_entry.uefi_boot_id.clone(),
                        },
                        fs_handle: handle,
                    },
                );
                break;
            }
        }
    }

    // 2. Scan well-known Windows & Linux bootloader paths across every ESP.
    for &handle in &handles {
        if file_exists_nonempty(handle, WINDOWS_EFI_PATH) {
            let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(WINDOWS_EFI_PATH);
            push_unique(
                &mut results,
                DiscoveredEntry {
                    entry: OsEntry {
                        id,
                        name,
                        efi_path: WINDOWS_EFI_PATH.to_string(),
                        icon,
                        os_family,
                        swap_uuid: None,
                        uefi_boot_id: None,
                    },
                    fs_handle: handle,
                },
            );
        }

        for &linux_path in LINUX_EFI_PATHS {
            if file_exists_nonempty(handle, linux_path) {
                let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(linux_path);
                push_unique(
                    &mut results,
                    DiscoveredEntry {
                        entry: OsEntry {
                            id,
                            name,
                            efi_path: linux_path.to_string(),
                            icon,
                            os_family,
                            swap_uuid: None,
                            uefi_boot_id: None,
                        },
                        fs_handle: handle,
                    },
                );
            }
        }

        // 3. Dynamically scan `\EFI\*` subdirectories for any other Linux distro or UKI.
        scan_dynamic_efi_dirs(handle, &mut results);
    }

    // 4. Detect external bootable USB pendrives (`\EFI\BOOT\BOOTX64.EFI` on other handles)
    let own_dev = boot::open_protocol_exclusive::<uefi::proto::loaded_image::LoadedImage>(
        boot::image_handle(),
    )
    .ok()
    .and_then(|li| li.device());
    for &handle in &handles {
        if Some(handle) == own_dev {
            continue;
        }
        let has_known = results.iter().any(|r| r.fs_handle == handle);
        if !has_known && file_exists_nonempty(handle, r"\EFI\BOOT\BOOTX64.EFI") {
            push_unique(
                &mut results,
                DiscoveredEntry {
                    entry: OsEntry {
                        id: "usb-boot".to_string(),
                        name: "Bootable USB Installer".to_string(),
                        efi_path: r"\EFI\BOOT\BOOTX64.EFI".to_string(),
                        icon: "usb".to_string(),
                        os_family: "usb".to_string(),
                        swap_uuid: None,
                        uefi_boot_id: None,
                    },
                    fs_handle: handle,
                },
            );
        }
    }

    results
}

fn scan_dynamic_efi_dirs(handle: Handle, results: &mut Vec<DiscoveredEntry>) {
    let Ok(sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(handle) else {
        return;
    };
    let mut fs = FileSystem::new(sfs);

    let subdirs: Vec<String> = match fs.read_dir(cstr16!(r"\EFI")) {
        Ok(iter) => iter
            .filter_map(|res| res.ok())
            .filter(|info| info.is_directory())
            .map(|info| info.file_name().to_string())
            .filter(|name| !is_ignored_efi_dir(name))
            .collect(),
        Err(_) => return,
    };

    for dir_name in subdirs {
        let dir_path = format!(r"\EFI\{dir_name}");
        let Ok(cdir) = CString16::try_from(dir_path.as_str()) else {
            continue;
        };

        let files: Vec<String> = match fs.read_dir(cdir.as_ref()) {
            Ok(iter) => iter
                .filter_map(|res| res.ok())
                .filter(|info| !info.is_directory() && info.file_size() > 0)
                .map(|info| info.file_name().to_string())
                .filter(|fname| is_bootable_efi_filename(fname))
                .collect(),
            Err(_) => continue,
        };

        if files.is_empty() {
            continue;
        }

        if dir_name.eq_ignore_ascii_case("linux") {
            // `\EFI\Linux\*.efi` holds Unified Kernel Images (UKIs); register each distinct UKI.
            for uki_file in files {
                let full = format!(r"{dir_path}\{uki_file}");
                let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(&full);
                push_unique(
                    results,
                    DiscoveredEntry {
                        entry: OsEntry {
                            id,
                            name,
                            efi_path: full,
                            icon,
                            os_family,
                            swap_uuid: None,
                            uefi_boot_id: None,
                        },
                        fs_handle: handle,
                    },
                );
            }
        } else if let Some(chosen_file) = pick_primary_efi_binary(&files) {
            let full = format!(r"{dir_path}\{chosen_file}");
            let (id, name, icon, os_family) = BridgeConfig::classify_efi_path(&full);
            push_unique(
                results,
                DiscoveredEntry {
                    entry: OsEntry {
                        id,
                        name,
                        efi_path: full,
                        icon,
                        os_family,
                        swap_uuid: None,
                        uefi_boot_id: None,
                    },
                    fs_handle: handle,
                },
            );
        }
    }
}

fn is_ignored_efi_dir(dir_name: &str) -> bool {
    let lower = dir_name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "." | ".." | "boot" | "osbridge" | "microsoft" | "tools" | "dell" | "hp" | "lenovo" | "asus"
    )
}

fn is_bootable_efi_filename(fname: &str) -> bool {
    let lower = fname.to_ascii_lowercase();
    if !lower.ends_with(".efi") {
        return false;
    }
    // Filter out firmware updaters, MokManager, fallback helpers
    !matches!(
        lower.as_str(),
        "fwupdx64.efi" | "mmx64.efi" | "mokmanager.efi" | "fbx64.efi" | "bootmgfw.efi"
    )
}

fn pick_primary_efi_binary(files: &[String]) -> Option<&str> {
    let preferred_order = [
        "grubx64.efi",
        "systemd-bootx64.efi",
        "refind_x64.efi",
        "bootx64.efi",
        "shimx64.efi",
        "grubia32.efi",
    ];
    for pref in preferred_order {
        if let Some(found) = files.iter().find(|f| f.eq_ignore_ascii_case(pref)) {
            return Some(found.as_str());
        }
    }
    files.first().map(|s| s.as_str())
}

fn push_unique(list: &mut Vec<DiscoveredEntry>, candidate: DiscoveredEntry) {
    let dup = list.iter().any(|existing| {
        existing
            .entry
            .efi_path
            .eq_ignore_ascii_case(&candidate.entry.efi_path)
            && existing.fs_handle == candidate.fs_handle
    }) || list.iter().any(|existing| {
        existing.entry.id.eq_ignore_ascii_case(&candidate.entry.id)
            && existing
                .entry
                .efi_path
                .eq_ignore_ascii_case(&candidate.entry.efi_path)
    });

    if !dup {
        list.push(candidate);
    }
}
