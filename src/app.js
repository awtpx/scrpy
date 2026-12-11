const { core, event } = window.__TAURI__;
const invoke = core.invoke;

const state = {
  config: null,
  binaries: null,
  devices: [],
  sessions: [],
  deviceTimer: null,
};

const ICONS = {
  monitor: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>`,
  record: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4" fill="currentColor"/></svg>`,
  disc: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="3"/></svg>`,
  moon: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>`,
  layers: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>`,
  camera: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/></svg>`,
  volume: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>`,
  keyboard: `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><line x1="6" y1="8" x2="6" y2="8"/><line x1="10" y1="8" x2="10" y2="8"/><line x1="14" y1="8" x2="14" y2="8"/><line x1="18" y1="8" x2="18" y2="8"/><line x1="7" y1="16" x2="17" y2="16"/></svg>`,
};

const $ = (id) => document.getElementById(id);

function showToast(message, durationMs = 3200) {
  const toast = $("toast");
  toast.textContent = message;
  toast.classList.remove("hidden");
  clearTimeout(toast._timer);
  toast._timer = setTimeout(() => toast.classList.add("hidden"), durationMs);
}

function selectedSerial() {
  const val = $("device-select").value;
  return val ? val : null;
}

function switchTab(tabName) {
  document.querySelectorAll(".tab").forEach((btn) => {
    const active = btn.dataset.tab === tabName;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll(".tab-panel").forEach((panel) => {
    panel.classList.toggle("hidden", panel.id !== `panel-${tabName}`);
  });
}

async function refreshBinaries() {
  state.binaries = await invoke("check_binaries");
  const hasBoth = Boolean(state.binaries.scrcpy_exe && state.binaries.adb_exe);
  $("missing-bin-banner").classList.toggle("hidden", hasBoth);
  $("binary-version-label").textContent = hasBoth
    ? state.binaries.scrcpy_version || "scrcpy ready"
    : "scrcpy / adb not configured";
  $("settings-bin-status").textContent = hasBoth
    ? `Using ${state.binaries.scrcpy_exe}`
    : `Not found (managed folder: ${state.binaries.managed_dir})`;
}

async function refreshDevices() {
  if (!state.binaries?.adb_exe) return;
  const select = $("device-select");
  const prev = select.value;
  try {
    state.devices = await invoke("list_devices");
    select.innerHTML = `<option value="">Auto (single USB/TCP device)</option>`;
    for (const dev of state.devices) {
      const opt = document.createElement("option");
      opt.value = dev.serial;
      const label = dev.model ? `${dev.model} (${dev.serial})` : dev.serial;
      opt.textContent = `[${dev.connection_type.toUpperCase()} · ${dev.state}] ${label}`;
      select.appendChild(opt);
    }
    if (prev && state.devices.some((d) => d.serial === prev)) {
      select.value = prev;
    } else if (state.devices.length === 1) {
      select.value = state.devices[0].serial;
    }
  } catch (err) {
    // Keep UI quiet on background polls
  }
}

function renderPresets() {
  const grid = $("preset-grid");
  grid.innerHTML = "";
  const profiles = state.config?.profiles || [];
  for (const profile of profiles) {
    const card = document.createElement("article");
    card.className = "card preset-card";

    const top = document.createElement("div");
    top.className = "preset-top";

    const icon = document.createElement("div");
    icon.className = "preset-icon";
    icon.innerHTML = ICONS[profile.icon] || ICONS.monitor;

    const info = document.createElement("div");
    info.style.flex = "1";
    const title = document.createElement("h3");
    title.className = "preset-title";
    title.textContent = profile.name;
    const desc = document.createElement("p");
    desc.className = "preset-desc";
    desc.textContent = profile.description || "Custom scrcpy preset";
    info.append(title, desc);

    top.append(icon, info);

    const actions = document.createElement("div");
    actions.className = "preset-actions";

    const rightBtns = document.createElement("div");
    rightBtns.className = "preset-actions-right";

    const editBtn = document.createElement("button");
    editBtn.className = "btn btn-secondary btn-sm";
    editBtn.textContent = "Customize";
    editBtn.addEventListener("click", () => {
      applyOptionsToBuilder(profile.options);
      switchTab("builder");
      updateCmdPreview();
    });
    rightBtns.appendChild(editBtn);

    if (!profile.builtin) {
      const delBtn = document.createElement("button");
      delBtn.className = "btn btn-danger btn-sm";
      delBtn.textContent = "Delete";
      delBtn.addEventListener("click", async () => {
        state.config = await invoke("delete_profile", { profileId: profile.id });
        renderPresets();
        showToast(`Deleted preset "${profile.name}"`);
      });
      rightBtns.appendChild(delBtn);
    }

    const runBtn = document.createElement("button");
    runBtn.className = "btn btn-primary btn-sm";
    runBtn.textContent = "Launch";
    runBtn.addEventListener("click", () => launchProfile(profile.name, profile.options));

    actions.append(rightBtns, runBtn);
    card.append(top, actions);
    grid.appendChild(card);
  }
}

async function launchProfile(name, options) {
  try {
    const session = await invoke("launch_session", {
      name,
      options,
      serial: selectedSerial(),
    });
    showToast(`Started: ${session.name} (PID ${session.pid})`);
    await refreshSessions();
  } catch (err) {
    showToast(String(err), 4800);
  }
}

function readBuilderOptions() {
  const numOrNull = (id) => {
    const raw = $(id).value.trim();
    if (!raw) return null;
    const n = Number.parseInt(raw, 10);
    return Number.isFinite(n) && n > 0 ? n : null;
  };
  return {
    otg: $("opt-otg").checked,
    no_video: $("opt-no-video").checked,
    no_audio: $("opt-no-audio").checked,
    no_control: $("opt-no-control").checked,
    no_window: $("opt-no-window").checked,
    no_playback: $("opt-no-playback").checked,
    no_video_playback: false,
    no_audio_playback: false,
    turn_screen_off: $("opt-turn-screen-off").checked,
    stay_awake: $("opt-stay-awake").checked,
    show_touches: $("opt-show-touches").checked,
    always_on_top: $("opt-always-on-top").checked,
    fullscreen: $("opt-fullscreen").checked,
    borderless: $("opt-borderless").checked,
    disable_screensaver: $("opt-disable-screensaver").checked,
    power_off_on_close: $("opt-power-off-on-close").checked,
    flex_display: $("opt-flex-display").checked,
    keep_active: $("opt-keep-active").checked,
    audio_dup: $("opt-audio-dup").checked,
    camera_torch: $("opt-camera-torch").checked,

    video_source: $("opt-video-source").value,
    video_codec: $("opt-video-codec").value,
    video_bit_rate: $("opt-video-bitrate").value.trim(),
    max_size: numOrNull("opt-max-size"),
    max_fps: numOrNull("opt-max-fps"),
    hwdec: $("opt-hwdec").value,

    audio_source: $("opt-audio-source").value,
    audio_codec: $("opt-audio-codec").value,
    audio_bit_rate: "",

    keyboard_mode: $("opt-keyboard-mode").value,
    mouse_mode: $("opt-mouse-mode").value,
    gamepad_mode: $("opt-gamepad-mode").value,

    new_display: $("opt-new-display").value.trim(),
    start_app: $("opt-start-app").value.trim(),

    camera_facing: $("opt-camera-facing").value,
    camera_size: $("opt-camera-size").value.trim(),
    camera_fps: numOrNull("opt-camera-fps"),

    record: $("opt-record").checked,
    record_format: $("opt-record-format").value,
    time_limit: numOrNull("opt-time-limit"),
    window_title: "",
    extra_args: $("opt-extra-args").value.trim(),
  };
}

function applyOptionsToBuilder(o) {
  $("opt-otg").checked = Boolean(o.otg);
  $("opt-no-video").checked = Boolean(o.no_video);
  $("opt-no-audio").checked = Boolean(o.no_audio);
  $("opt-no-control").checked = Boolean(o.no_control);
  $("opt-no-window").checked = Boolean(o.no_window);
  $("opt-no-playback").checked = Boolean(o.no_playback);
  $("opt-turn-screen-off").checked = Boolean(o.turn_screen_off);
  $("opt-stay-awake").checked = Boolean(o.stay_awake);
  $("opt-show-touches").checked = Boolean(o.show_touches);
  $("opt-always-on-top").checked = Boolean(o.always_on_top);
  $("opt-fullscreen").checked = Boolean(o.fullscreen);
  $("opt-borderless").checked = Boolean(o.borderless);
  $("opt-disable-screensaver").checked = Boolean(o.disable_screensaver);
  $("opt-power-off-on-close").checked = Boolean(o.power_off_on_close);
  $("opt-flex-display").checked = Boolean(o.flex_display);
  $("opt-keep-active").checked = Boolean(o.keep_active);
  $("opt-audio-dup").checked = Boolean(o.audio_dup);
  $("opt-camera-torch").checked = Boolean(o.camera_torch);

  $("opt-video-source").value = o.video_source || "display";
  $("opt-video-codec").value = o.video_codec || "h264";
  $("opt-video-bitrate").value = o.video_bit_rate || "";
  $("opt-max-size").value = o.max_size ?? "";
  $("opt-max-fps").value = o.max_fps ?? "";
  $("opt-hwdec").value = o.hwdec || "auto";

  $("opt-audio-source").value = o.audio_source || "";
  $("opt-audio-codec").value = o.audio_codec || "";
  $("opt-keyboard-mode").value = o.keyboard_mode || "";
  $("opt-mouse-mode").value = o.mouse_mode || "";
  $("opt-gamepad-mode").value = o.gamepad_mode || "";

  $("opt-new-display").value = o.new_display || "";
  $("opt-start-app").value = o.start_app || "";

  $("opt-camera-facing").value = o.camera_facing || "back";
  $("opt-camera-size").value = o.camera_size || "";
  $("opt-camera-fps").value = o.camera_fps ?? "";

  $("opt-record").checked = Boolean(o.record);
  $("opt-record-format").value = o.record_format || "mp4";
  $("opt-time-limit").value = o.time_limit ?? "";
  $("opt-extra-args").value = o.extra_args || "";

  $("camera-fields").classList.toggle("hidden", $("opt-video-source").value !== "camera");
}

async function updateCmdPreview() {
  const cmd = await invoke("preview_command", {
    options: readBuilderOptions(),
    serial: selectedSerial(),
  });
  $("cmd-preview").textContent = cmd;
}

async function refreshSessions() {
  state.sessions = await invoke("list_sessions");
  const activeCount = state.sessions.filter((s) => s.running).length;
  const badge = $("active-session-count");
  badge.textContent = String(activeCount);
  badge.classList.toggle("hidden", activeCount === 0);

  const list = $("sessions-list");
  list.innerHTML = "";
  if (state.sessions.length === 0) {
    const empty = document.createElement("div");
    empty.className = "card muted";
    empty.textContent = "No active or recent sessions yet. Launch a preset to begin.";
    list.appendChild(empty);
    return;
  }

  for (const sess of state.sessions) {
    const card = document.createElement("div");
    card.className = "card session-card";

    const head = document.createElement("div");
    head.className = "session-head";

    const meta = document.createElement("div");
    meta.className = "session-meta";
    const title = document.createElement("strong");
    title.textContent = sess.name;
    const pill = document.createElement("span");
    pill.className = `pill ${sess.running ? "pill-live" : "pill-ended"}`;
    pill.textContent = sess.running
      ? `Running · PID ${sess.pid}`
      : `Exited (${sess.exit_code ?? "?"})`;
    meta.append(title, pill);

    if (sess.serial) {
      const dev = document.createElement("span");
      dev.className = "muted";
      dev.textContent = sess.serial;
      meta.appendChild(dev);
    }

    const btns = document.createElement("div");
    btns.className = "inline-row";
    if (sess.running) {
      const stopBtn = document.createElement("button");
      stopBtn.className = "btn btn-danger btn-sm";
      stopBtn.textContent = sess.record_path ? "Stop & Finalize" : "Stop";
      stopBtn.addEventListener("click", async () => {
        stopBtn.disabled = true;
        stopBtn.textContent = "Stopping...";
        await invoke("stop_session", { sessionId: sess.id });
        await refreshSessions();
      });
      btns.appendChild(stopBtn);
    }

    head.append(meta, btns);

    const cmdLine = document.createElement("code");
    cmdLine.className = "cmd-preview";
    cmdLine.textContent = sess.record_path
      ? `${sess.command_line}  →  ${sess.record_path}`
      : sess.command_line;

    card.append(head, cmdLine);

    if (sess.logs && sess.logs.length > 0) {
      const logsEl = document.createElement("pre");
      logsEl.className = "session-logs";
      logsEl.dataset.sessionId = sess.id;
      logsEl.textContent = sess.logs.slice(-60).join("\n");
      card.appendChild(logsEl);
      requestAnimationFrame(() => {
        logsEl.scrollTop = logsEl.scrollHeight;
      });
    }

    list.appendChild(card);
  }
}

function syncSettingsUI() {
  if (!state.config) return;
  $("set-recordings-dir").value = state.config.recordings_dir;
  $("set-scrcpy-dir").value = state.config.scrcpy_dir || "";
  $("set-auto-tray").checked = Boolean(state.config.minimize_to_tray_on_launch);
  $("quick-auto-tray").checked = Boolean(state.config.minimize_to_tray_on_launch);
  $("set-close-tray").checked = Boolean(state.config.close_to_tray);
}

async function persistSettings(patch) {
  state.config = await invoke("save_config", {
    config: { ...state.config, ...patch },
  });
  syncSettingsUI();
}

async function startDownloadScrcpy() {
  const wrap = $("download-progress-wrap");
  wrap.classList.remove("hidden");
  $("download-scrcpy-btn").disabled = true;
  $("settings-download-btn").disabled = true;
  try {
    await invoke("download_scrcpy");
    await refreshBinaries();
    await refreshDevices();
    showToast("Official scrcpy & adb installed!");
  } catch (err) {
    showToast(String(err), 5000);
  } finally {
    $("download-scrcpy-btn").disabled = false;
    $("settings-download-btn").disabled = false;
  }
}

async function pickFolder(title) {
  return await invoke("pick_folder", { title });
}

function setupPolling() {
  clearInterval(state.deviceTimer);
  state.deviceTimer = setInterval(() => {
    // Pause background ADB polling while hidden in tray so CPU/RAM stay idle.
    if (!document.hidden) {
      refreshDevices();
    }
  }, 5000);
}

async function init() {
  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  $("refresh-devices-btn").addEventListener("click", async () => {
    await refreshDevices();
    showToast("Device list refreshed");
  });

  $("toggle-wifi-panel-btn").addEventListener("click", () => {
    $("wifi-panel").classList.toggle("hidden");
  });

  $("tray-btn").addEventListener("click", () => invoke("hide_to_tray"));

  $("usb-to-wifi-btn").addEventListener("click", async () => {
    const serial = selectedSerial();
    if (!serial) {
      showToast("Select a USB-connected device first.");
      return;
    }
    try {
      const msg = await invoke("switch_to_wifi", { serial, port: 5555 });
      showToast(msg);
      await refreshDevices();
    } catch (err) {
      showToast(String(err), 4500);
    }
  });

  $("wifi-connect-btn").addEventListener("click", async () => {
    try {
      const msg = await invoke("adb_connect", { address: $("wifi-connect-addr").value });
      showToast(msg);
      await refreshDevices();
    } catch (err) {
      showToast(String(err), 4500);
    }
  });

  $("wifi-disconnect-btn").addEventListener("click", async () => {
    try {
      const msg = await invoke("adb_disconnect", { address: "" });
      showToast(msg || "Disconnected wireless devices");
      await refreshDevices();
    } catch (err) {
      showToast(String(err), 4500);
    }
  });

  $("wifi-pair-btn").addEventListener("click", async () => {
    try {
      const msg = await invoke("adb_pair", {
        address: $("wifi-pair-addr").value,
        code: $("wifi-pair-code").value,
      });
      showToast(msg);
    } catch (err) {
      showToast(String(err), 4500);
    }
  });

  $("download-scrcpy-btn").addEventListener("click", startDownloadScrcpy);
  $("settings-download-btn").addEventListener("click", startDownloadScrcpy);

  const pickScrcpyFolder = async () => {
    const folder = await pickFolder("Select folder containing scrcpy.exe and adb.exe");
    if (folder) {
      await persistSettings({ scrcpy_dir: folder });
      await refreshBinaries();
      await refreshDevices();
    }
  };
  $("pick-scrcpy-banner-btn").addEventListener("click", pickScrcpyFolder);
  $("pick-scrcpy-btn").addEventListener("click", pickScrcpyFolder);
  $("clear-scrcpy-dir-btn").addEventListener("click", async () => {
    await persistSettings({ scrcpy_dir: null });
    await refreshBinaries();
  });

  $("pick-recordings-btn").addEventListener("click", async () => {
    const folder = await pickFolder("Select recordings output folder");
    if (folder) {
      await persistSettings({ recordings_dir: folder });
    }
  });

  $("quick-auto-tray").addEventListener("change", (e) => {
    persistSettings({ minimize_to_tray_on_launch: e.target.checked });
  });
  $("set-auto-tray").addEventListener("change", (e) => {
    persistSettings({ minimize_to_tray_on_launch: e.target.checked });
  });
  $("set-close-tray").addEventListener("change", (e) => {
    persistSettings({ close_to_tray: e.target.checked });
  });

  $("open-recordings-btn").addEventListener("click", () => invoke("open_recordings_folder"));
  $("open-recordings-btn-2").addEventListener("click", () => invoke("open_recordings_folder"));
  $("clear-sessions-btn").addEventListener("click", async () => {
    await invoke("clear_finished_sessions");
    await refreshSessions();
  });

  $("opt-video-source").addEventListener("change", () => {
    $("camera-fields").classList.toggle("hidden", $("opt-video-source").value !== "camera");
  });

  document.querySelectorAll("#panel-builder input, #panel-builder select").forEach((el) => {
    el.addEventListener("input", updateCmdPreview);
    el.addEventListener("change", updateCmdPreview);
  });
  $("device-select").addEventListener("change", updateCmdPreview);

  $("fetch-apps-btn").addEventListener("click", async () => {
    try {
      showToast("Fetching installed apps from device...");
      const apps = await invoke("list_device_apps", { serial: selectedSerial() });
      const datalist = $("device-apps-list");
      datalist.innerHTML = "";
      for (const app of apps) {
        const opt = document.createElement("option");
        opt.value = app.package;
        opt.label = `${app.name} (${app.package})`;
        datalist.appendChild(opt);
      }
      showToast(`Loaded ${apps.length} apps`);
    } catch (err) {
      showToast(String(err), 4500);
    }
  });

  $("copy-cmd-btn").addEventListener("click", async () => {
    await navigator.clipboard.writeText($("cmd-preview").textContent);
    showToast("Command copied to clipboard");
  });

  $("save-preset-btn").addEventListener("click", async () => {
    const name = window.prompt("Name for this one-click preset:");
    if (!name || !name.trim()) return;
    const options = readBuilderOptions();
    const id = `custom-${Date.now()}`;
    const icon = options.record
      ? "record"
      : options.video_source === "camera"
      ? "camera"
      : options.new_display
      ? "layers"
      : options.no_video
      ? "volume"
      : "monitor";
    state.config = await invoke("save_custom_profile", {
      profile: {
        id,
        name: name.trim(),
        description: $("cmd-preview").textContent,
        icon,
        builtin: false,
        options,
      },
    });
    renderPresets();
    switchTab("presets");
    showToast(`Saved preset "${name.trim()}"`);
  });

  $("launch-custom-btn").addEventListener("click", () => {
    launchProfile("Custom Session", readBuilderOptions());
  });

  await event.listen("download-progress", (ev) => {
    const p = ev.payload;
    $("download-progress-wrap").classList.remove("hidden");
    $("download-progress-text").textContent = p.message;
    if (p.total_bytes && p.total_bytes > 0) {
      const pct = Math.min(100, Math.round((p.downloaded_bytes / p.total_bytes) * 100));
      $("download-progress-fill").style.width = `${pct}%`;
    }
  });

  await event.listen("session-log", (ev) => {
    const { session_id, line } = ev.payload;
    const pre = document.querySelector(`pre.session-logs[data-session-id="${session_id}"]`);
    if (pre) {
      const lines = pre.textContent ? pre.textContent.split("\n") : [];
      lines.push(line);
      if (lines.length > 60) lines.splice(0, lines.length - 60);
      pre.textContent = lines.join("\n");
      pre.scrollTop = pre.scrollHeight;
    } else {
      refreshSessions();
    }
  });

  await event.listen("session-ended", () => {
    refreshSessions();
  });

  state.config = await invoke("get_config");
  syncSettingsUI();
  renderPresets();
  if (state.config.profiles?.length) {
    applyOptionsToBuilder(state.config.profiles[0].options);
  }
  await refreshBinaries();
  await refreshDevices();
  await refreshSessions();
  await updateCmdPreview();
  setupPolling();
}

window.addEventListener("DOMContentLoaded", init);
