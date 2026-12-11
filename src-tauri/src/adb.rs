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
