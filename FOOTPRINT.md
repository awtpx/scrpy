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
