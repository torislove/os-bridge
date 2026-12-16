use crate::scanner::DiscoveredEntry;
use alloc::vec::Vec;
use log::{error, info, warn};
use uefi::boot::{self, LoadImageSource};
use uefi::fs::FileSystem;
use uefi::proto::device_path::build::{self, DevicePathBuilder};
use uefi::proto::device_path::DevicePath;
use uefi::proto::media::fs::SimpleFileSystem;
use uefi::{CString16, Status};

/// Loads and starts the target OS `.efi` binary using `boot::load_image` and `boot::start_image`.
pub fn boot_entry(target: &DiscoveredEntry) -> uefi::Result<()> {
    info!(
        "Chainloading '{}' ({})",
        target.entry.name, target.entry.efi_path
    );

    let file_path_c16 = CString16::try_from(target.entry.efi_path.as_str())
        .map_err(|_| uefi::Error::from(Status::INVALID_PARAMETER))?;

    // Try constructing a full DevicePath (Partition DevicePath + FilePath node) first so
    // bootloaders like Windows bootmgfw.efi and systemd-boot receive their exact ESP handle.
    let loaded_handle = match build_full_device_path(target.fs_handle, &file_path_c16) {
        Some(dp_bytes) => {
            if let Ok(dp) = <&DevicePath>::try_from(dp_bytes.as_slice()) {
                match boot::load_image(
                    boot::image_handle(),
                    LoadImageSource::FromDevicePath {
                        device_path: dp,
                        boot_policy: uefi::proto::BootPolicy::ExactMatch,
                    },
                ) {
                    Ok(h) => h,
                    Err(e) => {
                        warn!("FromDevicePath load_image failed ({e}), falling back to FromBuffer");
                        load_from_buffer(target, &file_path_c16)?
                    }
                }
            } else {
                load_from_buffer(target, &file_path_c16)?
            }
        }
        None => load_from_buffer(target, &file_path_c16)?,
    };

    if let Err(err) = boot::start_image(loaded_handle) {
        error!("start_image failed for {}: {err}", target.entry.efi_path);
        let _ = boot::unload_image(loaded_handle);
        return Err(err);
    }

    Ok(())
}

fn load_from_buffer(
    target: &DiscoveredEntry,
    file_path_c16: &CString16,
) -> uefi::Result<uefi::Handle> {
    let sfs = boot::open_protocol_exclusive::<SimpleFileSystem>(target.fs_handle)?;
    let mut fs = FileSystem::new(sfs);
    let image_bytes = fs
        .read(file_path_c16.as_ref())
        .map_err(|_| uefi::Error::from(Status::NOT_FOUND))?;

    boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromBuffer {
            buffer: &image_bytes,
            file_path: None,
        },
    )
}

fn build_full_device_path(fs_handle: uefi::Handle, file_path: &CString16) -> Option<Vec<u8>> {
    let base_dp = boot::open_protocol_exclusive::<DevicePath>(fs_handle).ok()?;
    let mut storage: Vec<u8> = Vec::new();
    let mut builder = DevicePathBuilder::with_vec(&mut storage);

    for node in base_dp.node_iter() {
        builder = builder.push(&node).ok()?;
    }

    builder = builder
        .push(&build::media::FilePath {
            path_name: file_path.as_ref(),
        })
        .ok()?;

    let _dp = builder.finalize().ok()?;
    Some(storage)
}
