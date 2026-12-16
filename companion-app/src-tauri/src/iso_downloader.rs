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
pub struct IsoProgressEvent {
    pub distro_id: String,
    pub filename: String,
    pub downloaded_mb: f64,
    pub status: String, // "resolving" | "downloading" | "done" | "error" | "cancelled"
    pub file_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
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
            size_hint: "~2.8 GB ISO".into(),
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

/// Checks if a matching `.iso` file is already downloaded in Downloads\OSBridge-ISOs or Downloads.
pub fn find_existing_downloaded_iso(distro_id: &str) -> Option<String> {
    let dir = iso_download_dir();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("iso")).unwrap_or(false) {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                if name.contains(&distro_id.to_ascii_lowercase()) {
                    return Some(p.display().to_string());
                }
            }
        }
    }
    None
}

pub fn cancel_iso_download() {
    CANCEL_DOWNLOAD.store(true, Ordering::SeqCst);
}

/// Downloads an ISO safely into `Downloads\OSBridge-ISOs\` while streaming progress events to the UI.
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

    let emit_progress = |status: &str, downloaded_mb: f64, filename: &str, path: Option<String>, msg: &str| {
        if let Some(a) = app {
            let _ = a.emit(
                "iso-download-progress",
                IsoProgressEvent {
                    distro_id: item.id.clone(),
                    filename: filename.to_string(),
                    downloaded_mb,
                    status: status.to_string(),
                    file_path: path,
                    message: msg.to_string(),
                },
            );
        }
    };

    if is_dry_run() {
        return Ok(format!(
            "[Dry-Run] Validated ISO download source for {} ({raw_source}).",
            item.name
        ));
    }

    emit_progress(
        "resolving",
        0.0,
        &item.recommended_filename,
        None,
        &format!("Finding latest official {} ISO download...", item.name),
    );

    let resolved_url = resolve_iso_url(raw_source)?;
    if !resolved_url.starts_with("https://") {
        return Err("Only HTTPS ISO download links are allowed for safety.".into());
    }

    if !resolved_url.to_ascii_lowercase().contains(".iso") {
        // Portal URL (e.g. Microsoft Windows 11 / Debian) — open browser cleanly if not a direct .iso file
        emit_progress(
            "done",
            0.0,
            &item.recommended_filename,
            None,
            &format!("Opened official download page for {} ({resolved_url}). Pick your saved .iso file once downloaded.", item.name),
        );
        return Ok(format!("OPEN_URL:{resolved_url}"));
    }

    let filename = resolved_url
        .rsplit('/')
        .next()
        .filter(|s| s.to_ascii_lowercase().ends_with(".iso"))
        .unwrap_or(&item.recommended_filename)
        .to_string();

    let dir = iso_download_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    let final_path = dir.join(&filename);
    if final_path.exists() && fs::metadata(&final_path).map(|m| m.len() > 1024 * 1024).unwrap_or(false) {
        let p = final_path.display().to_string();
        emit_progress(
            "done",
            (fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0) as f64) / (1024.0 * 1024.0),
            &filename,
            Some(p.clone()),
            &format!("{} ISO already downloaded and ready!", item.name),
        );
        return Ok(p);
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

    let status = loop {
        if CANCEL_DOWNLOAD.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&part_path);
            emit_progress("cancelled", 0.0, &filename, None, "Download cancelled.");
            return Err("ISO download cancelled.".into());
        }

        let mb = fs::metadata(&part_path)
            .map(|m| m.len() as f64 / (1024.0 * 1024.0))
            .unwrap_or(0.0);
        emit_progress(
            "downloading",
            (mb * 10.0).round() / 10.0,
            &filename,
            None,
            &format!("Downloading {}... {:.1} MB saved", item.name, mb),
        );

        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(450)),
            Err(e) => return Err(format!("Download error: {e}")),
        }
    };

    if !status.success() {
        let _ = fs::remove_file(&part_path);
        emit_progress(
            "error",
            0.0,
            &filename,
            None,
            &format!("Could not download automatically from mirror. Official page: {}", item.official_page),
        );
        return Err(format!(
            "Automatic ISO download failed (exit {status}). You can open {} in your browser and select the downloaded .iso.",
            item.official_page
        ));
    }

    fs::rename(&part_path, &final_path)
        .map_err(|e| format!("Failed finalizing ISO file: {e}"))?;
    let mb = fs::metadata(&final_path)
        .map(|m| m.len() as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0);
    let final_str = final_path.display().to_string();
    emit_progress(
        "done",
        (mb * 10.0).round() / 10.0,
        &filename,
        Some(final_str.clone()),
        &format!("Downloaded {} ({:.1} MB) — Ready to flash with Rufus!", item.name, mb),
    );
    Ok(final_str)
}

fn resolve_iso_url(raw: &str) -> Result<String, String> {
    if let Some(repo) = raw.strip_prefix("api:github:") {
        let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
        let out = run_hidden_with_timeout(
            curl_bin,
            &["-fsSL", "-H", "User-Agent: OS-Bridge", &api_url],
            4000,
        )?;
        if out.success {
            if let Ok(rel) = serde_json::from_str::<GithubRelease>(&out.stdout) {
                if let Some(iso_asset) = rel
                    .assets
                    .into_iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".iso"))
                {
                    return Ok(iso_asset.browser_download_url);
                }
            }
        }
        // Fallback to releases webpage if no direct .iso asset in latest release
        return Ok(format!("https://github.com/{repo}/releases"));
    }
    Ok(raw.to_string())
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
