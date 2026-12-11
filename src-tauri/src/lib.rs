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
    let mut cfg = state.config.lock().unwrap();
    cfg.scrcpy_dir = None;
    let _ = config::save_config(&cfg);
    Ok(paths)
}

#[tauri::command]
async fn list_devices(state: State<'_, AppState>) -> Result<Vec<AdbDevice>, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let adb_exe = bins
            .adb_exe
            .ok_or_else(|| "adb.exe not found. Download scrcpy or set its folder in Settings.".to_string())?;
        adb::list_devices(&adb_exe)
    })
    .await
}

#[tauri::command]
async fn adb_connect(state: State<'_, AppState>, address: String) -> Result<String, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let adb_exe = bins.adb_exe.ok_or_else(|| "adb.exe not found.".to_string())?;
        adb::connect_wireless(&adb_exe, &address)
    })
    .await
}

#[tauri::command]
async fn adb_disconnect(state: State<'_, AppState>, address: String) -> Result<String, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let adb_exe = bins.adb_exe.ok_or_else(|| "adb.exe not found.".to_string())?;
        adb::disconnect_wireless(&adb_exe, &address)
    })
    .await
}

#[tauri::command]
async fn adb_pair(
    state: State<'_, AppState>,
    address: String,
    code: String,
) -> Result<String, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let adb_exe = bins.adb_exe.ok_or_else(|| "adb.exe not found.".to_string())?;
        adb::pair_wireless(&adb_exe, &address, &code)
    })
    .await
}

#[tauri::command]
async fn switch_to_wifi(
    state: State<'_, AppState>,
    serial: String,
    port: Option<u16>,
) -> Result<String, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let adb_exe = bins.adb_exe.ok_or_else(|| "adb.exe not found.".to_string())?;
        adb::switch_usb_to_wifi(&adb_exe, &serial, port.unwrap_or(5555))
    })
    .await
}

#[tauri::command]
async fn list_device_apps(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<Vec<AndroidApp>, String> {
    let custom_dir = state.config.lock().unwrap().scrcpy_dir.clone();
    tokio_spawn_blocking(move || {
        let bins = adb::find_binaries(custom_dir.as_deref());
        let scrcpy_exe = bins
            .scrcpy_exe
            .ok_or_else(|| "scrcpy.exe not found.".to_string())?;
        adb::list_installed_apps(&scrcpy_exe, serial.as_deref())
    })
    .await
}

#[tauri::command]
fn preview_command(
    state: State<AppState>,
    options: LaunchOptions,
    serial: Option<String>,
) -> String {
    let cfg = state.config.lock().unwrap();
    let rec_preview = if options.record && !options.otg {
        let ext = if options.record_format.eq_ignore_ascii_case("mkv") {
            "mkv"
        } else {
            "mp4"
        };
        Some(PathBuf::from(&cfg.recordings_dir).join(format!("scrcpy-<timestamp>.{ext}")))
    } else {
        None
    };
    let args = scrcpy_args::build_scrcpy_args(&options, serial.as_deref(), rec_preview.as_deref());
    format!("scrcpy {}", args.join(" "))
}

#[tauri::command]
fn launch_session(
    app: AppHandle,
    state: State<AppState>,
    name: String,
    options: LaunchOptions,
    serial: Option<String>,
) -> Result<SessionInfo, String> {
    let (custom_dir, recordings_dir, minimize_to_tray) = {
        let cfg = state.config.lock().unwrap();
        (
            cfg.scrcpy_dir.clone(),
            cfg.recordings_dir.clone(),
            cfg.minimize_to_tray_on_launch,
        )
    };

    let bins = adb::find_binaries(custom_dir.as_deref());
    let scrcpy_exe = bins
        .scrcpy_exe
        .ok_or_else(|| "scrcpy.exe not found. Download scrcpy or set its folder in Settings.".to_string())?;

    let record_path = if options.record && !options.otg {
        Some(process::generate_recording_path(
            &recordings_dir,
            &options.record_format,
        )?)
    } else {
        None
    };

    let args = scrcpy_args::build_scrcpy_args(&options, serial.as_deref(), record_path.as_deref());
    let session = state.sessions.spawn_session(
        &app,
        &scrcpy_exe,
        &args,
        name,
        serial,
        record_path,
    )?;

    if minimize_to_tray {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }

    Ok(session)
}

#[tauri::command]
fn list_sessions(state: State<AppState>) -> Vec<SessionInfo> {
    state.sessions.list_sessions()
}

#[tauri::command]
async fn stop_session(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    let mgr = state.sessions.clone();
    tokio_spawn_blocking(move || mgr.stop_session(&session_id)).await
}

#[tauri::command]
fn clear_finished_sessions(state: State<AppState>) {
    state.sessions.clear_finished();
}

#[tauri::command]
fn open_recordings_folder(state: State<AppState>) -> Result<(), String> {
    let dir = state.config.lock().unwrap().recordings_dir.clone();
    process::open_folder(&dir)
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
async fn pick_folder(app: AppHandle, title: String) -> Result<Option<String>, String> {
    tokio_spawn_blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title(&title)
            .blocking_pick_folder();
        Ok(picked.map(|p| p.to_string()))
    })
    .await
}

async fn tokio_spawn_blocking<F, T>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Background task error: {e}"))?
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn run() {
    let initial_config = config::load_config();
    let app_state = AppState {
        config: Mutex::new(initial_config),
        sessions: SessionManager::default(),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(|app| {
            let show_item =
                MenuItemBuilder::with_id("show", "Open Scrcpy Studio").build(app)?;
            let stop_all_item =
                MenuItemBuilder::with_id("stop_all", "Stop All Sessions & Recordings").build(app)?;
            let open_rec_item =
                MenuItemBuilder::with_id("open_rec", "Open Recordings Folder").build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

            let tray_menu = MenuBuilder::new(app)
                .items(&[&show_item, &stop_all_item, &open_rec_item, &quit_item])
                .build()?;

            let icon = app.default_window_icon().cloned();
            let mut builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Scrcpy Studio — Running in Low-RAM Tray Mode")
                .show_menu_on_left_click(false);

            if let Some(ic) = icon {
                builder = builder.icon(ic);
            }

            builder
                .on_menu_event(|app_handle, event| match event.id().as_ref() {
                    "show" => show_main_window(app_handle),
                    "stop_all" => {
                        let st = app_handle.state::<AppState>();
                        st.sessions.stop_all();
                    }
                    "open_rec" => {
                        let st = app_handle.state::<AppState>();
                        let dir = st.config.lock().unwrap().recordings_dir.clone();
                        let _ = process::open_folder(&dir);
                    }
                    "quit" => {
                        let st = app_handle.state::<AppState>();
                        st.sessions.stop_all();
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let st = window.state::<AppState>();
                let close_to_tray = st.config.lock().unwrap().close_to_tray;
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    st.sessions.stop_all();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            save_custom_profile,
            delete_profile,
            check_binaries,
            download_scrcpy,
            list_devices,
            adb_connect,
            adb_disconnect,
            adb_pair,
            switch_to_wifi,
            list_device_apps,
            preview_command,
            launch_session,
            list_sessions,
            stop_session,
            clear_finished_sessions,
            open_recordings_folder,
            hide_to_tray,
            pick_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Scrcpy Studio");
}
