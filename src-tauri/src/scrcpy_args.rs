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

