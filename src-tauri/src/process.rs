use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

const MAX_LOG_LINES: usize = 250;

#[derive(Debug, Clone, Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub serial: Option<String>,
    pub command_line: String,
    pub record_path: Option<String>,
    pub started_at_ms: u64,
    pub pid: u32,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct SessionLogEvent {
    session_id: String,
    line: String,
}

#[derive(Debug, Clone, Serialize)]
struct SessionEndedEvent {
    session_id: String,
    exit_code: Option<i32>,
}

struct ManagedSession {
    info: SessionInfo,
    child: Option<Child>,
    log_ring: VecDeque<String>,
}

#[derive(Clone, Default)]
pub struct SessionManager {
    inner: Arc<Mutex<HashMap<String, ManagedSession>>>,
    next_id: Arc<Mutex<u64>>,
}

impl SessionManager {
    pub fn list_sessions(&self) -> Vec<SessionInfo> {
        let map = self.inner.lock().unwrap();
        let mut list: Vec<SessionInfo> = map
            .values()
            .map(|s| {
                let mut info = s.info.clone();
                info.logs = s.log_ring.iter().cloned().collect();
                info
            })
            .collect();
        list.sort_by(|a, b| b.started_at_ms.cmp(&a.started_at_ms));
        list
    }

    pub fn spawn_session(
        &self,
        app: &AppHandle,
        scrcpy_exe: &str,
        args: &[String],
        name: String,
        serial: Option<String>,
        record_path: Option<PathBuf>,
    ) -> Result<SessionInfo, String> {
        let mut cmd = Command::new(scrcpy_exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start scrcpy: {e}"))?;

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let id_num = {
            let mut n = self.next_id.lock().unwrap();
            *n += 1;
            *n
        };
        let session_id = format!("sess-{id_num}");
        let started_at_ms = now_ms();
        let command_line = format!("scrcpy {}", args.join(" "));

        let info = SessionInfo {
            id: session_id.clone(),
            name,
            serial,
            command_line,
            record_path: record_path.map(|p| p.to_string_lossy().to_string()),
            started_at_ms,
            pid,
            running: true,
            exit_code: None,
            logs: Vec::new(),
        };

        {
            let mut map = self.inner.lock().unwrap();
            // Prune finished sessions if there are more than 12 to keep memory tiny
            if map.len() > 12 {
                let finished: Vec<String> = map
                    .iter()
                    .filter(|(_, s)| !s.info.running)
                    .map(|(k, _)| k.clone())
                    .collect();
                for k in finished {
                    map.remove(&k);
                }
            }
            map.insert(
                session_id.clone(),
                ManagedSession {
                    info: info.clone(),
                    child: Some(child),
                    log_ring: VecDeque::with_capacity(MAX_LOG_LINES),
                },
            );
        }

        if let Some(out) = stdout {
            spawn_log_reader(
                Arc::clone(&self.inner),
                app.clone(),
                session_id.clone(),
                out,
            );
        }
        if let Some(err) = stderr {
            spawn_log_reader(
                Arc::clone(&self.inner),
                app.clone(),
                session_id.clone(),
                err,
            );
        }

        spawn_exit_watcher(Arc::clone(&self.inner), app.clone(), session_id);

        Ok(info)
    }

    pub fn stop_session(&self, session_id: &str) -> Result<(), String> {
        let pid = {
            let map = self.inner.lock().unwrap();
            let Some(sess) = map.get(session_id) else {
                return Err("Session not found".into());
            };
            if !sess.info.running {
                return Ok(());
            }
            sess.info.pid
        };

        graceful_stop_pid(&self.inner, session_id, pid);
        Ok(())
    }

    pub fn stop_all(&self) {
        let active: Vec<(String, u32)> = {
            let map = self.inner.lock().unwrap();
            map.iter()
                .filter(|(_, s)| s.info.running)
                .map(|(id, s)| (id.clone(), s.info.pid))
                .collect()
        };

        for (id, pid) in active {
            graceful_stop_pid(&self.inner, &id, pid);
        }
    }

    pub fn clear_finished(&self) {
        let mut map = self.inner.lock().unwrap();
        map.retain(|_, s| s.info.running);
    }
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(
    sessions: Arc<Mutex<HashMap<String, ManagedSession>>>,
    app: AppHandle,
    session_id: String,
    reader: R,
) {
    std::thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            {
                let mut map = sessions.lock().unwrap();
                if let Some(sess) = map.get_mut(&session_id) {
                    if sess.log_ring.len() >= MAX_LOG_LINES {
                        sess.log_ring.pop_front();
                    }
                    sess.log_ring.push_back(line.clone());
                } else {
                    break;
                }
            }
            let _ = app.emit(
                "session-log",
                SessionLogEvent {
                    session_id: session_id.clone(),
                    line,
                },
            );
        }
    });
}

fn spawn_exit_watcher(
    sessions: Arc<Mutex<HashMap<String, ManagedSession>>>,
    app: AppHandle,
    session_id: String,
) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let mut exit_status: Option<Option<i32>> = None;
        {
            let mut map = sessions.lock().unwrap();
            let Some(sess) = map.get_mut(&session_id) else {
                break;
            };
            if let Some(child) = sess.child.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        sess.info.running = false;
                        sess.info.exit_code = status.code();
                        sess.child = None;
                        exit_status = Some(status.code());
                    }
                    Ok(None) => {}
                    Err(_) => {
                        sess.info.running = false;
                        sess.child = None;
                        exit_status = Some(None);
                    }
                }
            } else {
                break;
            }
        }
        if let Some(code) = exit_status {
            let _ = app.emit(
                "session-ended",
                SessionEndedEvent {
                    session_id: session_id.clone(),
                    exit_code: code,
                },
            );
            break;
        }
    });
}

fn graceful_stop_pid(
    sessions: &Arc<Mutex<HashMap<String, ManagedSession>>>,
    session_id: &str,
    pid: u32,
) {
    #[cfg(windows)]
    {
        // Ask scrcpy to quit cleanly (SDL_EVENT_QUIT) so MP4/MKV recordings finalize properly.
        send_ctrl_break_windows(pid);
    }

    // Wait up to 3 seconds for graceful exit before force-killing.
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let still_running = {
            let map = sessions.lock().unwrap();
            map.get(session_id).map(|s| s.info.running).unwrap_or(false)
        };
        if !still_running {
            return;
        }
    }

    let mut map = sessions.lock().unwrap();
    if let Some(sess) = map.get_mut(session_id) {
        if let Some(child) = sess.child.as_mut() {
            let _ = child.kill();
        }
    }
}

#[cfg(windows)]
fn send_ctrl_break_windows(pid: u32) {
    const CTRL_BREAK_EVENT: u32 = 1;
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
        fn FreeConsole() -> i32;
        fn GenerateConsoleCtrlEvent(dwCtrlEvent: u32, dwProcessGroupId: u32) -> i32;
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }

    unsafe {
        if AttachConsole(pid) != 0 {
            SetConsoleCtrlHandler(None, 1);
            GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid);
            FreeConsole();
            SetConsoleCtrlHandler(None, 0);
        }
    }
}

pub fn generate_recording_path(recordings_dir: &str, format: &str) -> Result<PathBuf, String> {
    let dir = Path::new(recordings_dir);
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create recordings directory: {e}"))?;

    let ext = match format.trim().to_ascii_lowercase().as_str() {
        "mkv" => "mkv",
        _ => "mp4",
    };

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let filename = format!("scrcpy-{secs}.{ext}");
    Ok(dir.join(filename))
}

pub fn open_folder(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        std::fs::create_dir_all(p).map_err(|e| format!("Failed to create folder: {e}"))?;
    }
    Command::new("explorer")
        .arg(p)
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
