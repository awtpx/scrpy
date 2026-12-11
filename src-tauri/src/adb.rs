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
