use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::env_util;
use crate::error::AppError;

struct TerminalSession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

pub struct TerminalManager {
    sessions: Mutex<HashMap<String, TerminalSession>>,
    next_id: AtomicU64,
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize)]
struct TerminalOutputPayload {
    id: String,
    data: String,
}

#[derive(Debug, Clone, Serialize)]
struct TerminalExitPayload {
    id: String,
}

#[tauri::command]
pub fn spawn_terminal(
    app: AppHandle,
    state: State<'_, TerminalManager>,
    cwd: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<String, AppError> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: rows.max(4),
            cols: cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|err| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, err.to_string())))?;

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
    let mut cmd = CommandBuilder::new(&shell);
    cmd.arg("-l");

    if let Some(dir) = cwd.filter(|s| !s.trim().is_empty()) {
        cmd.cwd(dir);
    }

    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("PATH", env_util::augmented_path());
    if let Some(java_home) = env_util::detect_java_home() {
        cmd.env("JAVA_HOME", java_home);
    }

    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|err| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, err.to_string())))?;

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|err| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, err.to_string())))?;

    let writer = pair
        .master
        .take_writer()
        .map_err(|err| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, err.to_string())))?;

    let id = format!("term-{}", state.next_id.fetch_add(1, Ordering::Relaxed));

    {
        let mut guard = state
            .sessions
            .lock()
            .map_err(|_| AppError::ParseError("终端状态锁异常".to_string()))?;
        guard.insert(
            id.clone(),
            TerminalSession {
                master: pair.master,
                writer,
                child,
            },
        );
    }

    let thread_id = id.clone();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let data = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = app.emit(
                        "terminal-output",
                        TerminalOutputPayload {
                            id: thread_id.clone(),
                            data,
                        },
                    );
                }
                Err(_) => break,
            }
        }
        let _ = app.emit("terminal-exit", TerminalExitPayload { id: thread_id });
    });

    Ok(id)
}

#[tauri::command]
pub fn write_terminal(
    state: State<'_, TerminalManager>,
    id: String,
    data: String,
) -> Result<(), AppError> {
    let mut guard = state
        .sessions
        .lock()
        .map_err(|_| AppError::ParseError("终端状态锁异常".to_string()))?;
    if let Some(session) = guard.get_mut(&id) {
        session.writer.write_all(data.as_bytes())?;
        session.writer.flush()?;
    }
    Ok(())
}

#[tauri::command]
pub fn resize_terminal(
    state: State<'_, TerminalManager>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), AppError> {
    let guard = state
        .sessions
        .lock()
        .map_err(|_| AppError::ParseError("终端状态锁异常".to_string()))?;
    if let Some(session) = guard.get(&id) {
        session
            .master
            .resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, err.to_string())))?;
    }
    Ok(())
}

#[tauri::command]
pub fn kill_terminal(state: State<'_, TerminalManager>, id: String) -> Result<(), AppError> {
    let mut guard = state
        .sessions
        .lock()
        .map_err(|_| AppError::ParseError("终端状态锁异常".to_string()))?;
    if let Some(mut session) = guard.remove(&id) {
        let _ = session.child.kill();
    }
    Ok(())
}
