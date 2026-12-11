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
