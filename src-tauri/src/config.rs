use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LaunchOptions {
    pub otg: bool,
    pub no_video: bool,
    pub no_audio: bool,
    pub no_control: bool,
    pub no_window: bool,
    pub no_playback: bool,
    pub turn_screen_off: bool,
    pub stay_awake: bool,
    pub show_touches: bool,
    pub always_on_top: bool,
    pub fullscreen: bool,
    pub borderless: bool,
    pub disable_screensaver: bool,
    pub power_off_on_close: bool,
    pub flex_display: bool,
    pub keep_active: bool,
    pub audio_dup: bool,
    pub camera_torch: bool,

    pub video_source: String,   // "" | "display" | "camera"
    pub video_codec: String,    // "" | "h264" | "h265" | "av1"
    pub video_bit_rate: String, // e.g. "8M", "16M"
    pub max_size: Option<u32>,
    pub max_fps: Option<u32>,
    pub hwdec: String,          // "" | "auto" | "d3d11va" | "none"

    pub audio_source: String,   // "" | "output" | "playback" | "mic"
    pub audio_codec: String,    // "" | "opus" | "aac" | "flac" | "raw"
    pub audio_bit_rate: String, // e.g. "128K"

    pub keyboard_mode: String,  // "" | "sdk" | "uhid" | "aoa" | "disabled"
    pub mouse_mode: String,     // "" | "sdk" | "uhid" | "aoa" | "disabled"
    pub gamepad_mode: String,   // "" | "disabled" | "uhid" | "aoa"

    pub new_display: String,    // e.g. "1920x1080" or "auto"
    pub start_app: String,      // e.g. "org.videolan.vlc"

    pub camera_facing: String,  // "" | "front" | "back" | "external"
    pub camera_size: String,    // e.g. "1920x1080"
    pub camera_fps: Option<u32>,

    pub record: bool,
    pub record_format: String,  // "mp4" | "mkv"
    pub time_limit: Option<u32>,
    pub window_title: String,
    pub extra_args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub builtin: bool,
    pub options: LaunchOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub scrcpy_dir: Option<String>,
    pub recordings_dir: String,
    pub minimize_to_tray_on_launch: bool,
    pub close_to_tray: bool,
    pub profiles: Vec<LaunchProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            scrcpy_dir: None,
            recordings_dir: default_recordings_dir().to_string_lossy().to_string(),
            minimize_to_tray_on_launch: true,
            close_to_tray: true,
            profiles: default_profiles(),
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("scrcpy-studio")
}

pub fn local_bin_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(app_data_dir);
    base.join("scrcpy-studio").join("bin")
}

pub fn default_recordings_dir() -> PathBuf {
    let user_profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let videos = user_profile.join("Videos");
    if videos.exists() {
        videos.join("scrcpy")
    } else {
        user_profile.join("scrcpy-recordings")
    }
}

fn config_file_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
            if cfg.profiles.is_empty() {
                cfg.profiles = default_profiles();
            }
            if cfg.recordings_dir.trim().is_empty() {
                cfg.recordings_dir = default_recordings_dir().to_string_lossy().to_string();
            }
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))
}

pub fn default_profiles() -> Vec<LaunchProfile> {
    vec![
        LaunchProfile {
            id: "mirror".into(),
            name: "Mirror Screen".into(),
            description: "Low-latency screen & audio mirroring with full keyboard and mouse control.".into(),
            icon: "monitor".into(),
            builtin: true,
            options: LaunchOptions {
                video_codec: "h264".into(),
                video_bit_rate: "8M".into(),
                max_size: Some(1920),
                max_fps: Some(60),
                disable_screensaver: true,
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "mirror-record".into(),
            name: "Mirror & Record".into(),
            description: "Mirror live while recording full-quality H.265 + audio to MP4.".into(),
            icon: "record".into(),
            builtin: true,
            options: LaunchOptions {
                video_codec: "h265".into(),
                video_bit_rate: "16M".into(),
                max_fps: Some(60),
                record: true,
                record_format: "mp4".into(),
                disable_screensaver: true,
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "headless-record".into(),
            name: "Headless Record".into(),
            description: "Record full-quality MP4 without decoding or displaying on PC (lowest RAM/CPU).".into(),
            icon: "disc".into(),
            builtin: true,
            options: LaunchOptions {
                video_codec: "h265".into(),
                video_bit_rate: "16M".into(),
                max_fps: Some(60),
                record: true,
                record_format: "mp4".into(),
                no_playback: true,
                no_window: true,
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "screen-off".into(),
            name: "Screen Off + Awake".into(),
            description: "Mirror and control your phone on PC while keeping the phone screen turned off.".into(),
            icon: "moon".into(),
            builtin: true,
            options: LaunchOptions {
                turn_screen_off: true,
                stay_awake: true,
                video_codec: "h264".into(),
                video_bit_rate: "8M".into(),
                max_size: Some(1920),
                max_fps: Some(60),
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "virtual-display".into(),
            name: "Virtual Display".into(),
            description: "Launch apps in an isolated resizable virtual display separate from the phone screen.".into(),
            icon: "layers".into(),
            builtin: true,
            options: LaunchOptions {
                new_display: "1920x1080".into(),
                flex_display: true,
                keep_active: true,
                video_codec: "h265".into(),
                video_bit_rate: "12M".into(),
                max_fps: Some(60),
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "camera-mirror".into(),
            name: "Camera Mirror".into(),
            description: "Stream the Android camera (Android 12+) at 1080p using H.265.".into(),
            icon: "camera".into(),
            builtin: true,
            options: LaunchOptions {
                video_source: "camera".into(),
                camera_facing: "back".into(),
                camera_size: "1920x1080".into(),
                camera_fps: Some(30),
                video_codec: "h265".into(),
                video_bit_rate: "12M".into(),
                no_audio: true,
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "audio-only".into(),
            name: "Audio Only".into(),
            description: "Forward device audio to PC speakers without opening a video stream.".into(),
            icon: "volume".into(),
            builtin: true,
            options: LaunchOptions {
                no_video: true,
                audio_source: "output".into(),
                audio_codec: "opus".into(),
                audio_bit_rate: "128K".into(),
                ..Default::default()
            },
        },
        LaunchProfile {
            id: "otg-hid".into(),
            name: "OTG Keyboard & Mouse".into(),
            description: "Control a USB-connected phone as physical HID devices (no USB debugging needed).".into(),
            icon: "keyboard".into(),
            builtin: true,
            options: LaunchOptions {
                otg: true,
                ..Default::default()
            },
        },
    ]
}
