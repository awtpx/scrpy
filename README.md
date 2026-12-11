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
- **Built-In Wireless & Device Management**:
  - Live `adb devices -l` device selector (USB, Wi-Fi, emulator).
  - One-click **USB → Wi-Fi** conversion (auto-detects device Wi-Fi IP via `ip route` / `wlan0`, enables `adb tcpip 5555`, and connects).
  - Built-in **Connect (`IP:Port`)** and **Android 11+ Wireless Pairing (`IP:Port` + 6-digit code)**.
- **Zero-Setup Binary Discovery & Auto-Downloader**:
  - Auto-detects `scrcpy.exe` and `adb.exe` from custom folder, `%LOCALAPPDATA%\scrcpy-studio\bin`, app directory, `PATH`, or common Windows paths.
  - One-click **Download Official scrcpy** fetches and extracts the latest official Windows release from GitHub (`Genymobile/scrcpy`).
- **Safe Recording Stop**:
  - Stopping a recording from the UI or System Tray sends `CTRL_BREAK_EVENT` to the `scrcpy` process group so `scrcpy` triggers `SDL_EVENT_QUIT` and cleanly finalizes MP4/MKV headers before exiting.

---

## Architecture

| Layer | Technology | Location | Responsibility |
| --- | --- | --- | --- |
| **Desktop Shell & IPC** | Rust + Tauri v2 | [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs) | Window lifecycle, Windows 11 Mica/Acrylic effects, system tray menu, native folder picker, IPC commands |
| **CLI Builder** | Rust | [`src-tauri/src/scrcpy_args.rs`](src-tauri/src/scrcpy_args.rs) | Maps UI/preset options into exact `scrcpy` CLI arguments |
| **Process Manager** | Rust | [`src-tauri/src/process.rs`](src-tauri/src/process.rs) | Spawns `scrcpy.exe` silently (`CREATE_NO_WINDOW`), bounded log ring buffer, graceful `CTRL_BREAK_EVENT` shutdown |
| **ADB & Downloader** | Rust + `ureq` + `zip` | [`src-tauri/src/adb.rs`](src-tauri/src/adb.rs) | Binary discovery, `adb devices -l`, wireless pairing/TCP-IP, `--list-apps` parsing, GitHub release downloader |
| **Config & Presets** | Rust + `serde_json` | [`src-tauri/src/config.rs`](src-tauri/src/config.rs) | Loads/saves `%APPDATA%\scrcpy-studio\config.json` and built-in/custom profiles |
| **Frontend UI** | Vanilla HTML/CSS/JS | [`src/`](src/) | Adaptive light/dark Fluent UI using Windows 11 WebView2 (`withGlobalTauri: true`, zero JS framework/bundler) |

For a detailed breakdown of memory, CPU, GPU, disk, and recording performance, see [**FOOTPRINT.md**](FOOTPRINT.md).

---

## Requirements (Windows 11 or Later)

### To Run (Prebuilt)
- Windows 11 (or Windows 10 with Microsoft Edge WebView2 Runtime)
- Android device with USB Debugging enabled (not required for `--otg` mode)

### To Build From Source
1. **Node.js** (v18+ recommended)
2. **Rust toolchain** (`rustup`, `rustc`, `cargo` — `https://rustup.rs/`)
3. **Microsoft C++ Build Tools** (`https://aka.ms/vs/17/release/vs_BuildTools.exe` with **Desktop development with C++** + Windows SDK)
4. **Microsoft Edge WebView2** (pre-installed on Windows 11)

---

## Build & Run

```powershell
npm install
npm run dev     # Launch in development mode
npm run build   # Build optimized release binary & NSIS installer
```

Release outputs are written to `src-tauri/target/release/` and `src-tauri/target/release/bundle/nsis/`.
