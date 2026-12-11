# Scrcpy Studio

A lightweight **Windows 11+** desktop launcher and controller for [`scrcpy`](https://github.com/Genymobile/scrcpy), built with **Rust (Tauri v2)** and **Vanilla HTML/CSS/JavaScript**.

Scrcpy Studio replaces separate batch/PowerShell scripts for mirroring, recording, wireless ADB, virtual displays, camera streaming, audio forwarding, and OTG HID control with a single unified **one-click** interface—without adding overhead to `scrcpy` itself or reducing recording quality.

---

## Why Scrcpy Studio?

Instead of maintaining separate `.bat` / `.ps1` scripts for every workflow (`mirror.bat`, `record-h265.bat`, `wifi-connect.bat`, `virtual-display.bat`, `camera.bat`, etc.), Scrcpy Studio gives you:

- **One-Click Preset Cards**:
  - **Mirror Screen** — Low-latency H.264 mirroring (`--max-size=1920`, `--max-fps=60`, `--video-bit-rate=8M`).
  - **Mirror & Record** — Live mirroring while saving H.265 + audio to MP4 (`--record=...`, `--video-bit-rate=16M`, `--max-fps=60`).
  - **Headless Record** — Full-quality MP4 recording with `--no-playback --no-window` (zero local video decoding/rendering overhead).
  - **Screen Off + Awake** — Mirror and control on PC while keeping the phone display off (`--turn-screen-off --stay-awake`).
  - **Virtual Display** — Launch Android apps inside an isolated resizable virtual display (`--new-display=1920x1080 --flex-display --keep-active`, with live `--list-apps` package picker).
  - **Camera Mirror** — Stream device camera (`--video-source=camera`, Android 12+) with facing, resolution, FPS, and torch controls.
  - **Audio Only** — Forward device audio (`--no-video`, Opus/AAC/FLAC/RAW) without a video window.
  - **OTG Keyboard & Mouse** — Direct USB HID control (`--otg`) without USB debugging enabled.
- **Custom Builder & Saved Profiles**:
  - Visual builder for video, hardware decoding (`D3D11VA`), audio, virtual displays, camera, input (`sdk`/`uhid`/`aoa`), and recording flags.
  - Live `scrcpy` CLI preview with one-click copy and **Save as Preset** (persisted in `%APPDATA%\scrcpy-studio\config.json`).
