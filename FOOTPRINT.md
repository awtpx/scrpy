# Resource & Performance Footprint

**Scrcpy Studio** is engineered specifically to keep host **RAM, CPU, GPU, and disk footprint minimal** while ensuring **zero degradation to `scrcpy` mirroring latency or recording quality**.

---

## 1. Zero-Impact Recording Architecture

Scrcpy Studio **never intercepts, proxies, decodes, or re-encodes** video or audio streams:

1. **Direct Native Process Execution** ([`src-tauri/src/process.rs`](src-tauri/src/process.rs)):
   - Clicking a preset spawns `scrcpy.exe` directly via `std::process::Command` with `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`.
   - Video/audio encoding happens on the Android device (`MediaCodec`) and muxing/recording happens directly inside `scrcpy.exe` (native C + FFmpeg) at full native bitrate, resolution, and frame rate.
2. **Headless Recording Preset (`--no-playback --no-window`)**:
   - The built-in **Headless Record** preset skips PC video decoding, texture upload, and SDL audio/video rendering completely.
   - `scrcpy.exe` simply writes incoming encoded packets straight to MP4/MKV, keeping PC CPU and GPU usage near zero during long recordings.
3. **Clean MP4/MKV Finalization**:
   - Stopping an active recording sends `CTRL_BREAK_EVENT` to the `scrcpy.exe` process group (matching `scrcpy`'s Windows `SetConsoleCtrlHandler` handler) instead of immediately calling `TerminateProcess`.
   - `scrcpy` exits cleanly through `SDL_EVENT_QUIT` and writes the final container metadata (`moov` atom) intact, falling back to `child.kill()` only after a 3-second timeout.

---

## 2. Memory (RAM) Footprint Design

| Design Choice | Implementation | Why It Saves RAM |
| --- | --- | --- |
| **System WebView2 (No Bundled Browser)** | Tauri v2 (`tauri.conf.json`) | Uses Windows 11's shared Edge WebView2 runtime instead of shipping a separate ~150+ MB Chromium/Electron instance |
| **Zero-Framework Vanilla JS Frontend** | [`src/index.html`](src/index.html), [`src/app.js`](src/app.js), [`src/styles.css`](src/styles.css) with `withGlobalTauri: true` | No React/Vue/Angular virtual DOM, no runtime state library, and no Node.js runtime process in production (~50 KB total frontend assets) |
| **Auto-Hide to System Tray** | `minimize_to_tray_on_launch: true` in [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs) | Hides the WebView2 window immediately after starting `scrcpy.exe`, allowing Windows 11 to trim inactive WebView memory while sessions keep running from the system tray |
| **Bounded Log Ring Buffer** | `MAX_LOG_LINES = 250` `VecDeque<String>` in [`src-tauri/src/process.rs`](src-tauri/src/process.rs) and 60-line UI cap in [`src/app.js`](src/app.js) | Prevents memory growth during multi-hour recording or high-FPS sessions |
| **Automatic Session Pruning** | Prunes finished sessions when `map.len() > 12` | Caps long-lived `SessionManager` heap state |
| **Minimal Rust Crate Graph** | `ureq` (sync HTTP) + `zip` (`deflate` only, `default-features = false`) | Avoids pulling heavy async HTTP clients or unused compression codecs |

---

## 3. CPU & Background Polling Overhead

- **Visibility-Aware Polling** ([`src/app.js`](src/app.js)):
  ```js
  if (!document.hidden) {
    refreshDevices();
  }
  ```
  When minimized/hidden to the Windows 11 System Tray during a session or recording, background `adb devices -l` polling pauses completely—meaning **0 background ADB subprocess spawns** and **0 UI re-renders** while hidden.
- **Event-Driven Exit & Log Updates**:
  - Child process exit detection checks `child.try_wait()` every `250 ms` on a lightweight watcher thread and terminates as soon as `scrcpy.exe` exits.
  - Download progress emits events only every `256 KiB` transferred instead of per-chunk.

---

## 4. Binary & Disk Footprint

In [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml), the release profile enables aggressive binary size optimization:

```toml
[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

- **Frontend payload** (`src/`): ~50 KB total uncompressed (`index.html`, `styles.css`, `app.js`).
- **Icons** (`src-tauri/icons/`): ~15 KB (`icon.ico` + `icon.png`).
- **Runtime user data**:
  - Config & saved presets: `%APPDATA%\scrcpy-studio\config.json` (a few KB).
  - Optional managed binaries (only if downloaded via the in-app button): `%LOCALAPPDATA%\scrcpy-studio\bin\`.
  - Recordings: `%USERPROFILE%\Videos\scrcpy\` (or your custom chosen folder).
