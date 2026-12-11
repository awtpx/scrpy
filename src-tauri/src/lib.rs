mod adb;
mod config;
mod process;
mod scrcpy_args;

use adb::{AdbDevice, AndroidApp, BinaryPaths};
use config::{AppConfig, LaunchOptions, LaunchProfile};
use process::{SessionInfo, SessionManager};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    config: Mutex<AppConfig>,
    sessions: SessionManager,
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn save_config(state: State<AppState>, config: AppConfig) -> Result<AppConfig, String> {
    config::save_config(&config)?;
    let mut guard = state.config.lock().unwrap();
    *guard = config.clone();
    Ok(config)
}

#[tauri::command]
fn save_custom_profile(state: State<AppState>, profile: LaunchProfile) -> Result<AppConfig, String> {
    let mut guard = state.config.lock().unwrap();
    if let Some(existing) = guard.profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        guard.profiles.push(profile);
    }
    config::save_config(&guard)?;
    Ok(guard.clone())
}

#[tauri::command]
fn delete_profile(state: State<AppState>, profile_id: String) -> Result<AppConfig, String> {
    let mut guard = state.config.lock().unwrap();
    guard.profiles.retain(|p| p.builtin || p.id != profile_id);
    config::save_config(&guard)?;
    Ok(guard.clone())
}

#[tauri::command]
fn check_binaries(state: State<AppState>) -> BinaryPaths {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    adb::find_binaries(custom_dir.as_deref())
}

#[tauri::command]
async fn download_scrcpy(app: AppHandle, state: State<'_, AppState>) -> Result<BinaryPaths, String> {
    let paths = tokio_spawn_blocking(move || adb::download_official_scrcpy(&app)).await?;
