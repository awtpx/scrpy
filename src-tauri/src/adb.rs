use crate::config::local_bin_dir;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryPaths {
    pub scrcpy_exe: Option<String>,
    pub adb_exe: Option<String>,
    pub scrcpy_version: Option<String>,
    pub managed_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: String,
    pub product: String,
    pub device: String,
    pub connection_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AndroidApp {
    pub name: String,
    pub package: String,
    pub system: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub message: String,
}

fn silent_command(exe: &str) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn find_binaries(custom_dir: Option<&str>) -> BinaryPaths {
    let managed = local_bin_dir();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = custom_dir.map(str::trim).filter(|s| !s.is_empty()) {
        candidates.push(PathBuf::from(dir));
    }

    candidates.push(managed.clone());

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            candidates.push(parent.to_path_buf());
            candidates.push(parent.join("bin"));
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path_var));
    }

    candidates.push(PathBuf::from(r"C:\scrcpy"));
    candidates.push(PathBuf::from(r"C:\Program Files\scrcpy"));

    let mut scrcpy_exe = None;
    let mut adb_exe = None;

    for dir in candidates {
        if scrcpy_exe.is_none() {
            let p = dir.join("scrcpy.exe");
            if p.is_file() {
                scrcpy_exe = Some(p.to_string_lossy().to_string());
            }
        }
        if adb_exe.is_none() {
            let p = dir.join("adb.exe");
            if p.is_file() {
                adb_exe = Some(p.to_string_lossy().to_string());
            }
        }
        if scrcpy_exe.is_some() && adb_exe.is_some() {
            break;
        }
    }

    let scrcpy_version = scrcpy_exe.as_deref().and_then(read_scrcpy_version);

    BinaryPaths {
        scrcpy_exe,
        adb_exe,
        scrcpy_version,
        managed_dir: managed.to_string_lossy().to_string(),
    }
}

fn read_scrcpy_version(scrcpy_exe: &str) -> Option<String> {
    let out = silent_command(scrcpy_exe).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let first_line = text.lines().next()?.trim();
    if first_line.is_empty() {
        None
    } else {
        Some(first_line.to_string())
    }
}

pub fn list_devices(adb_exe: &str) -> Result<Vec<AdbDevice>, String> {
    let out = silent_command(adb_exe)
        .args(["devices", "-l"])
        .output()
        .map_err(|e| format!("Failed to execute adb: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("adb devices failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(parse_adb_devices(&stdout))
}

pub fn parse_adb_devices(output: &str) -> Vec<AdbDevice> {
    let mut devices = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("List of devices attached")
            || line.starts_with('*')
        {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };

        let mut model = String::new();
        let mut product = String::new();
        let mut device = String::new();

        for token in parts {
            if let Some(v) = token.strip_prefix("model:") {
                model = v.replace('_', " ");
            } else if let Some(v) = token.strip_prefix("product:") {
                product = v.to_string();
            } else if let Some(v) = token.strip_prefix("device:") {
                device = v.to_string();
            }
        }

        let connection_type = if serial.starts_with("emulator-") {
            "emulator"
        } else if serial.contains(':') || serial.contains("_adb-tls-connect") {
            "wifi"
        } else {
            "usb"
        }
        .to_string();

        devices.push(AdbDevice {
            serial: serial.to_string(),
            state: state.to_string(),
            model: if model.is_empty() {
                device.clone()
            } else {
                model
            },
            product,
            device,
            connection_type,
        });
    }
    devices
}

pub fn connect_wireless(adb_exe: &str, address: &str) -> Result<String, String> {
    let addr = address.trim();
    if addr.is_empty() {
        return Err("Enter an IP:port address (e.g. 192.168.1.42:5555)".into());
    }
    let normalized = if addr.contains(':') {
        addr.to_string()
    } else {
        format!("{addr}:5555")
    };
    run_adb_simple(adb_exe, &["connect", &normalized])
}

pub fn disconnect_wireless(adb_exe: &str, address: &str) -> Result<String, String> {
    let addr = address.trim();
    if addr.is_empty() {
        run_adb_simple(adb_exe, &["disconnect"])
    } else {
        run_adb_simple(adb_exe, &["disconnect", addr])
    }
}

pub fn pair_wireless(adb_exe: &str, address: &str, code: &str) -> Result<String, String> {
    let addr = address.trim();
    let code = code.trim();
    if addr.is_empty() || code.is_empty() {
        return Err("Both pairing IP:port and 6-digit code are required".into());
    }
    run_adb_simple(adb_exe, &["pair", addr, code])
}

pub fn switch_usb_to_wifi(adb_exe: &str, serial: &str, port: u16) -> Result<String, String> {
    let ip = detect_device_wifi_ip(adb_exe, serial)?;
    let port_str = port.to_string();
    run_adb_simple(adb_exe, &["-s", serial, "tcpip", &port_str])?;
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let target = format!("{ip}:{port}");
    let msg = run_adb_simple(adb_exe, &["connect", &target])?;
    Ok(format!("Switched {serial} to {target}: {msg}"))
}

fn detect_device_wifi_ip(adb_exe: &str, serial: &str) -> Result<String, String> {
    let out = silent_command(adb_exe)
        .args(["-s", serial, "shell", "ip", "route"])
        .output()
        .map_err(|e| format!("Failed to query device IP: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if let Some(pos) = tokens.iter().position(|&t| t == "src") {
            if let Some(ip) = tokens.get(pos + 1) {
                if !ip.starts_with("127.") {
                    return Ok((*ip).to_string());
                }
            }
        }
    }

    let out2 = silent_command(adb_exe)
        .args(["-s", serial, "shell", "ip", "-f", "inet", "addr", "show", "wlan0"])
        .output()
        .map_err(|e| format!("Failed to query wlan0 IP: {e}"))?;
    let stdout2 = String::from_utf8_lossy(&out2.stdout);
    for token in stdout2.split_whitespace() {
        if let Some((ip, _cidr)) = token.split_once('/') {
            if ip.split('.').count() == 4 && !ip.starts_with("127.") {
                return Ok(ip.to_string());
            }
        }
    }

    Err("Could not detect device Wi-Fi IP. Ensure the device is connected to Wi-Fi.".into())
}

fn run_adb_simple(adb_exe: &str, args: &[&str]) -> Result<String, String> {
    let out = silent_command(adb_exe)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to execute adb: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        return Err(if stderr.is_empty() { stdout } else { stderr });
    }
    Ok(if stdout.is_empty() { stderr } else { stdout })
}

pub fn list_installed_apps(scrcpy_exe: &str, serial: Option<&str>) -> Result<Vec<AndroidApp>, String> {
    let mut cmd = silent_command(scrcpy_exe);
    if let Some(s) = serial.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg(format!("--serial={s}"));
    }
    cmd.arg("--list-apps");
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run scrcpy --list-apps: {e}"))?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() && !combined.contains("List of apps:") {
        return Err(combined.trim().to_string());
    }
    Ok(parse_list_apps_output(&combined))
}

pub fn parse_list_apps_output(output: &str) -> Vec<AndroidApp> {
    let mut apps = Vec::new();
    let mut in_list = false;
    let mut pending: Option<(bool, String)> = None;

    for raw in output.lines() {
        if raw.contains("List of apps:") {
            in_list = true;
            continue;
        }
        if !in_list {
            continue;
        }

        if let Some((system, name)) = pending.take() {
            let pkg = raw.trim();
            if !pkg.is_empty() {
                apps.push(AndroidApp {
                    name,
                    package: pkg.to_string(),
                    system,
                });
                continue;
            }
        }

        let (is_system, rest) = if let Some(r) = raw.strip_prefix(" * ") {
            (true, r)
        } else if let Some(r) = raw.strip_prefix(" - ") {
            (false, r)
        } else {
            continue;
        };

        let trimmed = rest.trim();
        if let Some((name_part, pkg_part)) = trimmed.rsplit_once("  ") {
            let name = name_part.trim().to_string();
            let pkg = pkg_part.trim().to_string();
            if !pkg.is_empty() && pkg.contains('.') && !pkg.contains(' ') {
                apps.push(AndroidApp {
                    name,
                    package: pkg,
                    system: is_system,
                });
            } else {
                pending = Some((is_system, trimmed.to_string()));
            }
        } else {
            pending = Some((is_system, trimmed.to_string()));
        }
    }

    apps
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

pub fn download_official_scrcpy(app: &AppHandle) -> Result<BinaryPaths, String> {
    let emit_progress = |stage: &str, downloaded: u64, total: Option<u64>, msg: &str| {
        let _ = app.emit(
            "download-progress",
            DownloadProgress {
                stage: stage.to_string(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                message: msg.to_string(),
            },
        );
    };

    emit_progress("fetching", 0, None, "Checking latest official scrcpy release...");

    let release: GithubRelease = ureq::get(
        "https://api.github.com/repos/Genymobile/scrcpy/releases/latest",
    )
    .set("User-Agent", "scrcpy-studio/0.1")
    .set("Accept", "application/vnd.github+json")
    .call()
    .map_err(|e| format!("Failed to reach GitHub releases API: {e}"))?
    .into_json()
    .map_err(|e| format!("Invalid GitHub release metadata: {e}"))?;

    let arch_tag = if cfg!(target_arch = "aarch64") {
        "win-arm64"
    } else {
        "win64"
    };

    let asset = release
        .assets
        .iter()
        .find(|a| a.name.contains(arch_tag) && a.name.ends_with(".zip"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.contains("win64") && a.name.ends_with(".zip"))
        })
        .ok_or_else(|| format!("No Windows zip asset found in release {}", release.tag_name))?;

    let target_dir = local_bin_dir();
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed to create bin directory: {e}"))?;
    let temp_zip = target_dir.join("scrcpy-download.zip");

    emit_progress(
        "downloading",
        0,
        asset.size,
        &format!("Downloading {}...", asset.name),
    );

    let resp = ureq::get(&asset.browser_download_url)
        .set("User-Agent", "scrcpy-studio/0.1")
        .call()
        .map_err(|e| format!("Failed to download {}: {e}", asset.name))?;

    let total_bytes = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .or(asset.size);

    let mut reader = resp.into_reader();
    let mut out_file =
        File::create(&temp_zip).map_err(|e| format!("Failed to create temp zip: {e}"))?;

    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit: u64 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download read error: {e}"))?;
        if n == 0 {
            break;
        }
        io::Write::write_all(&mut out_file, &buf[..n])
            .map_err(|e| format!("Failed to write temp zip: {e}"))?;
        downloaded += n as u64;
        if downloaded - last_emit >= 256 * 1024 {
            last_emit = downloaded;
            emit_progress(
                "downloading",
                downloaded,
                total_bytes,
                &format!("Downloading {}...", asset.name),
            );
        }
    }
    drop(out_file);

    emit_progress(
        "extracting",
        downloaded,
        total_bytes,
        "Extracting scrcpy & adb binaries...",
    );

    extract_zip_strip_root(&temp_zip, &target_dir)?;
    let _ = fs::remove_file(&temp_zip);

    emit_progress(
        "done",
        downloaded,
        total_bytes,
        &format!("Installed scrcpy {}", release.tag_name),
    );

    Ok(find_binaries(None))
}

fn extract_zip_strip_root(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("Failed to open zip: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };

        let mut components = rel.components();
        let _root = components.next();
        let stripped: PathBuf = components.collect();
        if stripped.as_os_str().is_empty() {
            continue;
        }

        let out_path = dest_dir.join(&stripped);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create dir {}: {e}", parent.display()))?;
            }
            let mut out = File::create(&out_path)
                .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
            io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to extract {}: {e}", out_path.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_adb_devices_output() {
        let sample = "\
List of devices attached
R5CT1234567\tdevice product:b0qxxx model:SM_S908B device:b0q transport_id:1
192.168.1.50:5555\tdevice product:raven model:Pixel_6_Pro device:raven transport_id:2
emulator-5554\toffline transport_id:3
";
        let list = parse_adb_devices(sample);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].serial, "R5CT1234567");
        assert_eq!(list[0].model, "SM S908B");
        assert_eq!(list[0].connection_type, "usb");
        assert_eq!(list[1].connection_type, "wifi");
        assert_eq!(list[2].state, "offline");
        assert_eq!(list[2].connection_type, "emulator");
    }

    #[test]
    fn parses_scrcpy_list_apps_single_and_wrapped_lines() {
        let sample = "\
[server] INFO: List of apps:
 * Settings                       com.android.settings
 - VLC                            org.videolan.vlc
 - Very Long Application Name That Wraps Over Thirty
                                  com.example.longapp
";
        let apps = parse_list_apps_output(sample);
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[0].name, "Settings");
        assert_eq!(apps[0].package, "com.android.settings");
        assert!(apps[0].system);
        assert_eq!(apps[1].package, "org.videolan.vlc");
        assert!(!apps[1].system);
        assert_eq!(apps[2].package, "com.example.longapp");
    }
}
