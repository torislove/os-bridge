use crate::cmd_exec::run_hidden_with_timeout;
use crate::efi::is_dry_run;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static CANCEL_DOWNLOAD: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
pub struct DistroCatalogItem {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub icon: String,
    pub family: String, // "linux" | "windows"
    pub official_page: String,
    pub direct_iso_url: String,
    pub recommended_filename: String,
    pub size_hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExistingIsoInfo {
    pub path: String,
    pub filename: String,
    pub size_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct IsoProgressEvent {
    pub distro_id: String,
    pub filename: String,
    pub downloaded_gb: f64,
    pub pending_gb: f64,
    pub total_gb: f64,
    pub percent: f64,
    pub speed_mb_s: f64,
    pub eta_label: String,
    pub status: String, // "resolving" | "downloading" | "done" | "error" | "cancelled"
    pub file_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    assets: Vec<GithubAsset>,
}

/// Complete catalog featuring Ryoku Linux + every major Linux distro and Windows 11.
pub fn list_distro_catalog() -> Vec<DistroCatalogItem> {
    vec![
        DistroCatalogItem {
            id: "ryoku".into(),
            name: "Ryoku Linux".into(),
            tagline: "Modern Wayland desktop (Hyprland / Niri / Quickshell) built on Arch / NixOS".into(),
            icon: "ryoku".into(),
            family: "linux".into(),
            official_page: "https://ryoku.dev".into(),
            direct_iso_url: "api:github:Ryoku-dev/Ryoku-on-NixOS".into(),
            recommended_filename: "ryoku-linux-x86_64.iso".into(),
            size_hint: "~1.9 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "ubuntu".into(),
            name: "Ubuntu 24.04.2 LTS".into(),
            tagline: "Best all-round Linux for beginners, developers & hardware compatibility".into(),
            icon: "ubuntu".into(),
            family: "linux".into(),
            official_page: "https://ubuntu.com/download/desktop".into(),
            direct_iso_url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso".into(),
            recommended_filename: "ubuntu-24.04.2-desktop-amd64.iso".into(),
            size_hint: "~5.9 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "cachyos".into(),
            name: "CachyOS (Arch)".into(),
            tagline: "Fastest desktop & gaming optimized Arch Linux with Btrfs snapshots".into(),
            icon: "arch".into(),
            family: "linux".into(),
            official_page: "https://cachyos.org/download/".into(),
            direct_iso_url: "api:github:CachyOS/CachyOS-Live-ISO".into(),
            recommended_filename: "cachyos-desktop-linux.iso".into(),
            size_hint: "~2.7 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "fedora".into(),
            name: "Fedora 41 Workstation".into(),
            tagline: "Clean, upstream GNOME desktop with modern Secure Boot support".into(),
            icon: "fedora".into(),
            family: "linux".into(),
            official_page: "https://fedoraproject.org/workstation/download".into(),
            direct_iso_url: "https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-Live-x86_64-41-1.4.iso".into(),
            recommended_filename: "Fedora-Workstation-Live-x86_64-41-1.4.iso".into(),
            size_hint: "~2.3 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "mint".into(),
            name: "Linux Mint 22.1".into(),
            tagline: "Familiar Windows-style Cinnamon desktop that works immediately".into(),
            icon: "ubuntu".into(),
            family: "linux".into(),
            official_page: "https://linuxmint.com/download.php".into(),
            direct_iso_url: "https://mirrors.kernel.org/linuxmint/stable/22.1/linuxmint-22.1-cinnamon-64bit.iso".into(),
            recommended_filename: "linuxmint-22.1-cinnamon-64bit.iso".into(),
            size_hint: "~2.9 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "rocky".into(),
            name: "Rocky Linux 9 Workstation".into(),
            tagline: "Enterprise-grade RHEL-compatible desktop stability".into(),
            icon: "fedora".into(),
            family: "linux".into(),
            official_page: "https://rockylinux.org/download".into(),
            direct_iso_url: "https://dl.rockylinux.org/pub/rocky/9/live/x86_64/Rocky-9-Workstation-x86_64-latest.iso".into(),
            recommended_filename: "Rocky-9-Workstation-x86_64-latest.iso".into(),
            size_hint: "~2.4 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "debian".into(),
            name: "Debian 12 Live".into(),
            tagline: "Rock-solid universal Linux distribution".into(),
            icon: "debian".into(),
            family: "linux".into(),
            official_page: "https://www.debian.org/CD/live/".into(),
            direct_iso_url: "https://www.debian.org/CD/live/".into(),
            recommended_filename: "debian-live-amd64.iso".into(),
            size_hint: "~3.3 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "arch".into(),
            name: "Arch Linux".into(),
            tagline: "Minimalist rolling-release Linux with archinstall".into(),
            icon: "arch".into(),
            family: "linux".into(),
            official_page: "https://archlinux.org/download/".into(),
            direct_iso_url: "https://geo.mirror.pkgbuild.com/iso/latest/archlinux-x86_64.iso".into(),
            recommended_filename: "archlinux-x86_64.iso".into(),
            size_hint: "~1.2 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "opensuse".into(),
            name: "openSUSE Tumbleweed".into(),
            tagline: "Rolling KDE/GNOME desktop with YaST & Snapper Btrfs rollback".into(),
            icon: "opensuse".into(),
            family: "linux".into(),
            official_page: "https://get.opensuse.org/tumbleweed/".into(),
            direct_iso_url: "https://download.opensuse.org/tumbleweed/iso/openSUSE-Tumbleweed-NET-x86_64-Current.iso".into(),
            recommended_filename: "openSUSE-Tumbleweed-x86_64.iso".into(),
            size_hint: "Net / Full ISO".into(),
        },
        DistroCatalogItem {
            id: "nixos".into(),
            name: "NixOS Graphical ISO".into(),
            tagline: "Declarative, reproducible Linux with atomic upgrades".into(),
            icon: "nixos".into(),
            family: "linux".into(),
            official_page: "https://nixos.org/download/".into(),
            direct_iso_url: "https://channels.nixos.org/nixos-unstable/latest-nixos-graphical-x86_64-linux.iso".into(),
            recommended_filename: "nixos-graphical-x86_64-linux.iso".into(),
            size_hint: "~2.7 GB ISO".into(),
        },
        DistroCatalogItem {
            id: "windows".into(),
            name: "Windows 11 Official".into(),
            tagline: "Official Microsoft Windows 11 64-bit ISO download portal".into(),
            icon: "windows".into(),
            family: "windows".into(),
            official_page: "https://www.microsoft.com/software-download/windows11".into(),
            direct_iso_url: "https://www.microsoft.com/software-download/windows11".into(),
            recommended_filename: "Win11_English_x64.iso".into(),
            size_hint: "~5.5 GB ISO".into(),
        },
    ]
}

pub fn iso_download_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(prof) = std::env::var("USERPROFILE") {
        return PathBuf::from(prof).join("Downloads").join("OSBridge-ISOs");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Downloads").join("OSBridge-ISOs");
    }
    std::env::temp_dir().join("OSBridge-ISOs")
}

/// Checks if a matching `.iso` file is already downloaded in Downloads\OSBridge-ISOs and returns exact size in GB.
pub fn find_existing_downloaded_iso(distro_id: &str) -> Option<ExistingIsoInfo> {
    let dir = iso_download_dir();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("iso"))
                .unwrap_or(false)
            {
                let filename = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if filename.to_ascii_lowercase().contains(&distro_id.to_ascii_lowercase()) {
                    let bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    let size_gb = ((bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
                    return Some(ExistingIsoInfo {
                        path: p.display().to_string(),
                        filename,
                        size_gb,
                    });
                }
            }
        }
    }
    None
}

pub fn cancel_iso_download() {
    CANCEL_DOWNLOAD.store(true, Ordering::SeqCst);
}

/// Downloads an ISO safely into `Downloads\OSBridge-ISOs\` while streaming strict GB, Pending GB,
/// % progress, MB/s speed, and ETA updates to the UI.
pub fn download_distro_iso(
    app: Option<&tauri::AppHandle>,
    distro_id: &str,
    custom_url: Option<&str>,
) -> Result<String, String> {
    CANCEL_DOWNLOAD.store(false, Ordering::SeqCst);

    let item = list_distro_catalog()
        .into_iter()
        .find(|d| d.id.eq_ignore_ascii_case(distro_id))
        .unwrap_or_else(|| DistroCatalogItem {
            id: distro_id.to_string(),
            name: distro_id.to_string(),
            tagline: "Custom Linux ISO".into(),
            icon: "linux".into(),
            family: "linux".into(),
            official_page: String::new(),
            direct_iso_url: custom_url.unwrap_or("").to_string(),
            recommended_filename: format!("{distro_id}.iso"),
            size_hint: "Custom ISO".into(),
        });

    let raw_source = custom_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&item.direct_iso_url);

    let emit_progress = |ev: IsoProgressEvent| {
        if let Some(a) = app {
            let _ = a.emit("iso-download-progress", ev);
        }
    };

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Validated ISO download source for {} ({raw_source}).",
            item.name
        ));
    }

    emit_progress(IsoProgressEvent {
        distro_id: item.id.clone(),
        filename: item.recommended_filename.clone(),
        downloaded_gb: 0.0,
        pending_gb: 0.0,
        total_gb: 0.0,
        percent: 0.0,
        speed_mb_s: 0.0,
        eta_label: "Calculating...".into(),
        status: "resolving".into(),
        file_path: None,
        message: format!("Checking exact size & link for {}...", item.name),
    });

    let (resolved_url, mut total_bytes) = resolve_iso_url_and_size(raw_source)?;
    if !resolved_url.starts_with("https://") {
        return Err("Only HTTPS ISO download links are allowed for safety.".into());
    }

    if !resolved_url.to_ascii_lowercase().contains(".iso") {
        emit_progress(IsoProgressEvent {
            distro_id: item.id.clone(),
            filename: item.recommended_filename.clone(),
            downloaded_gb: 0.0,
            pending_gb: 0.0,
            total_gb: 0.0,
            percent: 100.0,
            speed_mb_s: 0.0,
            eta_label: "Browser".into(),
            status: "done".into(),
            file_path: None,
            message: format!("Opened official download page for {} ({resolved_url}).", item.name),
        });
        return Ok(format!("OPEN_URL:{resolved_url}"));
    }

    if total_bytes == 0 {
        total_bytes = probe_content_length_bytes(&resolved_url);
    }

    let total_gb = round2(bytes_to_gb(total_bytes));
    let filename = resolved_url
        .rsplit('/')
        .next()
        .filter(|s| s.to_ascii_lowercase().ends_with(".iso"))
        .unwrap_or(&item.recommended_filename)
        .to_string();

    let dir = iso_download_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    let final_path = dir.join(&filename);

    if final_path.exists() {
        let existing_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
        let size_matches = total_bytes == 0 || existing_bytes >= total_bytes;
        if existing_bytes > 50 * 1024 * 1024 && size_matches {
            let p = final_path.display().to_string();
            let gb = round2(bytes_to_gb(existing_bytes));
            emit_progress(IsoProgressEvent {
                distro_id: item.id.clone(),
                filename: filename.clone(),
                downloaded_gb: gb,
                pending_gb: 0.0,
                total_gb: gb,
                percent: 100.0,
                speed_mb_s: 0.0,
                eta_label: "Complete".into(),
                status: "done".into(),
                file_path: Some(p.clone()),
                message: format!("{} ({:.2} GB) is already downloaded & ready to flash!", item.name, gb),
            });
            return Ok(p);
        }
    }

    let part_path = dir.join(format!("{filename}.part"));
    let _ = fs::remove_file(&part_path);

    let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
    let mut cmd = std::process::Command::new(curl_bin);
    cmd.args(["-fSL", "-o"])
        .arg(&part_path)
        .arg(&resolved_url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start curl download for {}: {e}", item.name))?;

    let started = std::time::Instant::now();
    let status = loop {
        if CANCEL_DOWNLOAD.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&part_path);
            emit_progress(IsoProgressEvent {
                distro_id: item.id.clone(),
                filename: filename.clone(),
                downloaded_gb: 0.0,
                pending_gb: total_gb,
                total_gb,
                percent: 0.0,
                speed_mb_s: 0.0,
                eta_label: "Cancelled".into(),
                status: "cancelled".into(),
                file_path: None,
                message: "Download cancelled.".into(),
            });
            return Err("ISO download cancelled.".into());
        }

        let cur_bytes = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        let elapsed_secs = started.elapsed().as_secs_f64().max(0.2);
        let speed_bytes_s = cur_bytes as f64 / elapsed_secs;
        let speed_mb_s = round2(speed_bytes_s / (1024.0 * 1024.0));

        let downloaded_gb = round2(bytes_to_gb(cur_bytes));
        let pending_bytes = total_bytes.saturating_sub(cur_bytes);
        let pending_gb = round2(bytes_to_gb(pending_bytes));
        let percent = if total_bytes > 0 {
            (((cur_bytes as f64 / total_bytes as f64) * 100.0).min(99.9) * 10.0).round() / 10.0
        } else {
            0.0
        };
        let eta_label = if total_bytes > 0 && speed_bytes_s > 10_000.0 {
            let rem_secs = (pending_bytes as f64 / speed_bytes_s) as u64;
            if rem_secs >= 60 {
                format!("{}m {}s left", rem_secs / 60, rem_secs % 60)
            } else {
                format!("{rem_secs}s left")
            }
        } else {
            "Calculating ETA...".into()
        };

        let msg = if total_gb > 0.0 {
            format!(
                "{:.2} GB downloaded • {:.2} GB pending • Total {:.2} GB ({:.1}%)",
                downloaded_gb, pending_gb, total_gb, percent
            )
        } else {
            format!("{:.2} GB downloaded...", downloaded_gb)
        };

        emit_progress(IsoProgressEvent {
            distro_id: item.id.clone(),
            filename: filename.clone(),
            downloaded_gb,
            pending_gb,
            total_gb,
            percent,
            speed_mb_s,
            eta_label,
            status: "downloading".into(),
            file_path: None,
            message: msg,
        });

        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(350)),
            Err(e) => return Err(format!("Download error: {e}")),
        }
    };

    if !status.success() {
        let _ = fs::remove_file(&part_path);
        emit_progress(IsoProgressEvent {
            distro_id: item.id.clone(),
            filename: filename.clone(),
            downloaded_gb: 0.0,
            pending_gb: total_gb,
            total_gb,
            percent: 0.0,
            speed_mb_s: 0.0,
            eta_label: "Error".into(),
            status: "error".into(),
            file_path: None,
            message: format!("Download interrupted. Official page: {}", item.official_page),
        });
        return Err(format!(
            "Automatic ISO download failed (exit {status}). You can open {} in your browser and select the downloaded .iso.",
            item.official_page
        ));
    }

    fs::rename(&part_path, &final_path)
        .map_err(|e| format!("Failed finalizing ISO file: {e}"))?;
    let final_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    let final_gb = round2(bytes_to_gb(final_bytes));
    let final_str = final_path.display().to_string();

    emit_progress(IsoProgressEvent {
        distro_id: item.id.clone(),
        filename: filename.clone(),
        downloaded_gb: final_gb,
        pending_gb: 0.0,
        total_gb: final_gb,
        percent: 100.0,
        speed_mb_s: 0.0,
        eta_label: "Complete".into(),
        status: "done".into(),
        file_path: Some(final_str.clone()),
        message: format!(
            "Download Complete: {} ({:.2} GB • 0.00 GB pending) — Ready to flash onto your pendrive!",
            item.name, final_gb
        ),
    });

    Ok(final_str)
}

fn bytes_to_gb(bytes: u64) -> f64 {
    (bytes as f64) / (1024.0 * 1024.0 * 1024.0)
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn resolve_iso_url_and_size(raw: &str) -> Result<(String, u64), String> {
    if let Some(repo) = raw.strip_prefix("api:github:") {
        let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
        let out = run_hidden_with_timeout(
            curl_bin,
            &["-fsSL", "-H", "User-Agent: OS-Bridge", &api_url],
            4500,
        )?;
        if out.success {
            if let Ok(rel) = serde_json::from_str::<GithubRelease>(&out.stdout) {
                if let Some(iso_asset) = rel
                    .assets
                    .into_iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".iso"))
                {
                    return Ok((iso_asset.browser_download_url, iso_asset.size));
                }
            }
        }
        return Ok((format!("https://github.com/{repo}/releases"), 0));
    }
    Ok((raw.to_string(), 0))
}

fn probe_content_length_bytes(url: &str) -> u64 {
    let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
    if let Ok(out) = run_hidden_with_timeout(curl_bin, &["-sIL", url], 4000) {
        if out.success {
            let mut last_len: u64 = 0;
            for line in out.stdout.lines() {
                if let Some(rest) = line.trim().to_ascii_lowercase().strip_prefix("content-length:") {
                    if let Ok(n) = rest.trim().parse::<u64>() {
                        if n > 0 {
                            last_len = n;
                        }
                    }
                }
            }
            return last_len;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_includes_ryoku_and_major_distros() {
        std::env::set_var("OS_BRIDGE_DRY_RUN", "1");
        let list = list_distro_catalog();
        assert!(list.iter().any(|d| d.id == "ryoku"));
        assert!(list.iter().any(|d| d.id == "ubuntu"));
        assert!(list.iter().any(|d| d.id == "cachyos"));
        assert!(list.iter().any(|d| d.id == "rocky"));
        let res = download_distro_iso(None, "ryoku", None).expect("dry run");
        assert!(res.contains("Ryoku Linux"));
    }
}
