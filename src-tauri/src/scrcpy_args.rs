use crate::config::LaunchOptions;
use std::path::Path;

pub fn build_scrcpy_args(
    opts: &LaunchOptions,
    serial: Option<&str>,
    record_path: Option<&Path>,
) -> Vec<String> {
    let mut args = Vec::new();

    if let Some(s) = serial.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(format!("--serial={s}"));
    }

    if opts.otg {
        args.push("--otg".into());
        append_extra_args(&mut args, &opts.extra_args);
        return args;
    }

    if opts.no_video {
        args.push("--no-video".into());
    } else {
        if opts.video_source == "camera" {
            args.push("--video-source=camera".into());
            if !opts.camera_facing.is_empty() {
                args.push(format!("--camera-facing={}", opts.camera_facing));
            }
            if !opts.camera_size.trim().is_empty() {
                args.push(format!("--camera-size={}", opts.camera_size.trim()));
            }
            if let Some(fps) = opts.camera_fps.filter(|&v| v > 0) {
                args.push(format!("--camera-fps={fps}"));
            }
            if opts.camera_torch {
                args.push("--camera-torch".into());
            }
        }

        if !opts.video_codec.is_empty() {
            args.push(format!("--video-codec={}", opts.video_codec));
        }
        if !opts.video_bit_rate.trim().is_empty() {
            args.push(format!("--video-bit-rate={}", opts.video_bit_rate.trim()));
        }
        if let Some(max_size) = opts.max_size.filter(|&v| v > 0) {
            args.push(format!("--max-size={max_size}"));
        }
        if let Some(max_fps) = opts.max_fps.filter(|&v| v > 0) {
            args.push(format!("--max-fps={max_fps}"));
        }
        if !opts.hwdec.is_empty() && opts.hwdec != "auto" {
            args.push(format!("--hwdec={}", opts.hwdec));
        }
        if opts.no_video_playback {
            args.push("--no-video-playback".into());
        }

        let nd = opts.new_display.trim();
        if !nd.is_empty() {
            if nd.eq_ignore_ascii_case("auto") {
                args.push("--new-display".into());
            } else {
                args.push(format!("--new-display={nd}"));
            }
            if opts.flex_display {
                args.push("--flex-display".into());
            }
        }
        if opts.keep_active {
            args.push("--keep-active".into());
        }
        if !opts.start_app.trim().is_empty() {
            args.push(format!("--start-app={}", opts.start_app.trim()));
        }
    }

    if opts.no_audio {
        args.push("--no-audio".into());
    } else {
        if !opts.audio_source.is_empty() {
            args.push(format!("--audio-source={}", opts.audio_source));
        }
        if opts.audio_dup {
            args.push("--audio-dup".into());
        }
        if !opts.audio_codec.is_empty() {
            args.push(format!("--audio-codec={}", opts.audio_codec));
        }
        if !opts.audio_bit_rate.trim().is_empty() {
            args.push(format!("--audio-bit-rate={}", opts.audio_bit_rate.trim()));
        }
        if opts.no_audio_playback {
            args.push("--no-audio-playback".into());
        }
    }

    if opts.no_playback {
        args.push("--no-playback".into());
    }
    if opts.no_window {
        args.push("--no-window".into());
    }
    if opts.no_control {
        args.push("--no-control".into());
    } else {
        if !opts.keyboard_mode.is_empty() {
            args.push(format!("--keyboard={}", opts.keyboard_mode));
        }
        if !opts.mouse_mode.is_empty() {
            args.push(format!("--mouse={}", opts.mouse_mode));
        }
        if !opts.gamepad_mode.is_empty() && opts.gamepad_mode != "disabled" {
            args.push(format!("--gamepad={}", opts.gamepad_mode));
        }
    }

    if opts.turn_screen_off {
        args.push("--turn-screen-off".into());
    }
    if opts.stay_awake {
        args.push("--stay-awake".into());
    }
    if opts.show_touches {
        args.push("--show-touches".into());
    }
    if opts.always_on_top {
        args.push("--always-on-top".into());
    }
    if opts.fullscreen {
        args.push("--fullscreen".into());
    }
    if opts.borderless {
        args.push("--window-borderless".into());
    }
    if opts.disable_screensaver {
        args.push("--disable-screensaver".into());
    }
    if opts.power_off_on_close {
        args.push("--power-off-on-close".into());
    }
    if !opts.window_title.trim().is_empty() {
        args.push(format!("--window-title={}", opts.window_title.trim()));
    }

    if opts.record {
        if let Some(path) = record_path {
            args.push(format!("--record={}", path.to_string_lossy()));
        }
        if !opts.record_format.is_empty() {
            args.push(format!("--record-format={}", opts.record_format));
        }
    }
    if let Some(limit) = opts.time_limit.filter(|&v| v > 0) {
        args.push(format!("--time-limit={limit}"));
    }

    append_extra_args(&mut args, &opts.extra_args);
    args
}

pub fn append_extra_args(out: &mut Vec<String>, extra: &str) {
    out.extend(split_extra_args(extra));
}

pub fn split_extra_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes: Option<char> = None;

    for ch in input.chars() {
        match (in_quotes, ch) {
            (Some(q), c) if c == q => {
                in_quotes = None;
            }
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                in_quotes = Some(ch);
            }
            (None, c) if c.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            (None, c) => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn builds_headless_recording_args() {
        let opts = LaunchOptions {
            video_codec: "h265".into(),
            video_bit_rate: "16M".into(),
            max_fps: Some(60),
            record: true,
            record_format: "mp4".into(),
            no_playback: true,
            no_window: true,
            ..Default::default()
        };
        let path = PathBuf::from(r"C:\Videos\clip.mp4");
        let args = build_scrcpy_args(&opts, Some("ABC123"), Some(&path));
        assert!(args.contains(&"--serial=ABC123".to_string()));
        assert!(args.contains(&"--video-codec=h265".to_string()));
        assert!(args.contains(&"--no-playback".to_string()));
        assert!(args.contains(&"--no-window".to_string()));
        assert!(args.contains(&"--record=C:\\Videos\\clip.mp4".to_string()));
        assert!(args.contains(&"--record-format=mp4".to_string()));
    }

    #[test]
    fn otg_mode_omits_stream_flags() {
        let opts = LaunchOptions {
            otg: true,
            max_fps: Some(60),
            extra_args: "--window-title=\"My OTG\"".into(),
            ..Default::default()
        };
        let args = build_scrcpy_args(&opts, Some("DEV1"), None);
        assert_eq!(
            args,
            vec!["--serial=DEV1", "--otg", "--window-title=My OTG"]
        );
    }
}
