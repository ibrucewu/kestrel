use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

const MAX_RECENT_PROJECTS: usize = 10;
const MAX_RECENT_FILES: usize = 15;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedTab {
    pub path: String,
    #[serde(default)]
    pub is_preview: bool,
    #[serde(default = "default_one")]
    pub cursor_line: usize,
    #[serde(default = "default_one")]
    pub cursor_col: usize,
}

fn default_one() -> usize {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceSession {
    #[serde(default)]
    pub open_tabs: Vec<SavedTab>,
    #[serde(default)]
    pub active_tab_path: Option<String>,
    #[serde(default)]
    pub expanded_dirs: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub last_workspace: Option<String>,
    #[serde(default)]
    pub open_tabs: Vec<SavedTab>,
    #[serde(default)]
    pub active_tab_path: Option<String>,
    #[serde(default)]
    pub expanded_dirs: Vec<String>,
    #[serde(default)]
    pub workspace_sessions: HashMap<String, WorkspaceSession>,
    #[serde(default)]
    pub recent_projects: Vec<String>,
    #[serde(default)]
    pub recent_files: Vec<String>,
}

pub fn kestrel_home_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".kestrel")
    } else if let Ok(profile) = std::env::var("USERPROFILE") {
        PathBuf::from(profile).join(".kestrel")
    } else {
        PathBuf::from(".kestrel")
    }
}

fn session_file_path(base_dir: &Path) -> PathBuf {
    base_dir.join("session.json")
}

fn is_virtual_path(path: &str) -> bool {
    path.starts_with("zip://") || path.starts_with("javap://")
}

fn load_raw(base_dir: &Path) -> SessionState {
    let file = session_file_path(base_dir);
    let Ok(text) = fs::read_to_string(&file) else {
        return SessionState::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_raw(base_dir: &Path, state: &SessionState) -> Result<(), AppError> {
    fs::create_dir_all(base_dir)?;
    let file = session_file_path(base_dir);
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| AppError::ParseError(format!("序列化会话失败: {e}")))?;
    fs::write(file, json)?;
    Ok(())
}

fn filter_existing(mut state: SessionState) -> SessionState {
    state
        .recent_projects
        .retain(|p| Path::new(p).is_dir());
    state
        .recent_files
        .retain(|p| !is_virtual_path(p) && Path::new(p).is_file());
    if let Some(ref ws) = state.last_workspace {
        if !Path::new(ws).is_dir() {
            state.last_workspace = None;
        }
    }
    state
        .open_tabs
        .retain(|t| !is_virtual_path(&t.path) && Path::new(&t.path).is_file());
    if let Some(ref active) = state.active_tab_path {
        if !state.open_tabs.iter().any(|t| &t.path == active) {
            state.active_tab_path = state.open_tabs.first().map(|t| t.path.clone());
        }
    }
    state
}

fn prepend_unique(list: &mut Vec<String>, item: String, max_len: usize) {
    list.retain(|existing| existing != &item);
    list.insert(0, item);
    if list.len() > max_len {
        list.truncate(max_len);
    }
}

pub fn load_session_snapshot() -> SessionState {
    filter_existing(load_raw(&kestrel_home_dir()))
}

fn load_session_in(base_dir: &Path) -> SessionState {
    filter_existing(load_raw(base_dir))
}

fn save_session_in(
    base_dir: &Path,
    workspace_path: Option<String>,
    open_tabs: Vec<SavedTab>,
    active_tab_path: Option<String>,
    expanded_dirs: Vec<String>,
) -> Result<(), AppError> {
    let mut state = load_raw(base_dir);
    let clean_tabs: Vec<SavedTab> = open_tabs
        .into_iter()
        .filter(|t| !is_virtual_path(&t.path))
        .collect();
    let clean_active = active_tab_path.filter(|p| !is_virtual_path(p));

    state.last_workspace = workspace_path.clone();
    state.open_tabs = clean_tabs.clone();
    state.active_tab_path = clean_active.clone();
    state.expanded_dirs = expanded_dirs.clone();

    if let Some(ws) = workspace_path {
        state.workspace_sessions.insert(
            ws,
            WorkspaceSession {
                open_tabs: clean_tabs,
                active_tab_path: clean_active,
                expanded_dirs,
            },
        );
    }

    save_raw(base_dir, &state)
}

fn record_recent_project_in(base_dir: &Path, path: String) -> Result<SessionState, AppError> {
    let mut state = load_raw(base_dir);
    let trimmed = path.trim().to_string();
    if !trimmed.is_empty() && Path::new(&trimmed).is_dir() {
        prepend_unique(&mut state.recent_projects, trimmed, MAX_RECENT_PROJECTS);
        save_raw(base_dir, &state)?;
    }
    Ok(filter_existing(state))
}

fn record_recent_file_in(base_dir: &Path, path: String) -> Result<SessionState, AppError> {
    let mut state = load_raw(base_dir);
    let trimmed = path.trim().to_string();
    if !trimmed.is_empty() && !is_virtual_path(&trimmed) && Path::new(&trimmed).is_file() {
        prepend_unique(&mut state.recent_files, trimmed, MAX_RECENT_FILES);
        save_raw(base_dir, &state)?;
    }
    Ok(filter_existing(state))
}

fn clear_recent_in(base_dir: &Path) -> Result<SessionState, AppError> {
    let mut state = load_raw(base_dir);
    state.recent_projects.clear();
    state.recent_files.clear();
    save_raw(base_dir, &state)?;
    Ok(filter_existing(state))
}

#[tauri::command]
pub fn load_session_state() -> Result<SessionState, AppError> {
    Ok(load_session_in(&kestrel_home_dir()))
}

#[tauri::command]
pub fn save_session_state(
    workspace_path: Option<String>,
    open_tabs: Vec<SavedTab>,
    active_tab_path: Option<String>,
    expanded_dirs: Vec<String>,
) -> Result<(), AppError> {
    save_session_in(
        &kestrel_home_dir(),
        workspace_path,
        open_tabs,
        active_tab_path,
        expanded_dirs,
    )
}

#[tauri::command]
pub fn record_recent_project(path: String) -> Result<SessionState, AppError> {
    record_recent_project_in(&kestrel_home_dir(), path)
}

#[tauri::command]
pub fn record_recent_file(path: String) -> Result<SessionState, AppError> {
    record_recent_file_in(&kestrel_home_dir(), path)
}

#[tauri::command]
pub fn clear_recent_history() -> Result<SessionState, AppError> {
    clear_recent_in(&kestrel_home_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kestrel_session_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_session_roundtrip_and_recent_dedup() {
        let tmp = make_temp_dir("roundtrip");
        let base = tmp.join("cfg");
        let proj_a = tmp.join("proj_a");
        let proj_b = tmp.join("proj_b");
        fs::create_dir_all(&proj_a).unwrap();
        fs::create_dir_all(&proj_b).unwrap();
        let file_1 = proj_a.join("Main.kt");
        let file_2 = proj_a.join("Util.kt");
        fs::write(&file_1, "fun main() {}").unwrap();
        fs::write(&file_2, "fun util() {}").unwrap();

        let s1 = record_recent_project_in(&base, proj_a.to_string_lossy().to_string()).unwrap();
        assert_eq!(s1.recent_projects.len(), 1);
        record_recent_project_in(&base, proj_b.to_string_lossy().to_string()).unwrap();
        let s2 = record_recent_project_in(&base, proj_a.to_string_lossy().to_string()).unwrap();
        assert_eq!(s2.recent_projects.len(), 2);
        assert_eq!(s2.recent_projects[0], proj_a.to_string_lossy());

        record_recent_file_in(&base, "zip:///foo.jar!String.kt".into()).unwrap();
        record_recent_file_in(&base, file_1.to_string_lossy().to_string()).unwrap();
        record_recent_file_in(&base, file_2.to_string_lossy().to_string()).unwrap();
        let s3 = record_recent_file_in(&base, file_1.to_string_lossy().to_string()).unwrap();
        assert_eq!(s3.recent_files.len(), 2);
        assert_eq!(s3.recent_files[0], file_1.to_string_lossy());

        save_session_in(
            &base,
            Some(proj_a.to_string_lossy().to_string()),
            vec![SavedTab {
                path: file_1.to_string_lossy().to_string(),
                is_preview: false,
                cursor_line: 12,
                cursor_col: 5,
            }],
            Some(file_1.to_string_lossy().to_string()),
            vec![proj_a.to_string_lossy().to_string()],
        )
        .unwrap();

        let loaded = load_session_in(&base);
        assert_eq!(loaded.last_workspace.as_deref(), Some(proj_a.to_string_lossy().as_ref()));
        assert_eq!(loaded.open_tabs.len(), 1);
        assert_eq!(loaded.open_tabs[0].cursor_line, 12);
        assert!(loaded.workspace_sessions.contains_key(proj_a.to_string_lossy().as_ref()));

        let cleared = clear_recent_in(&base).unwrap();
        assert!(cleared.recent_projects.is_empty());
        assert!(cleared.recent_files.is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_recent_files_cap() {
        let tmp = make_temp_dir("cap");
        let base = tmp.join("cfg");
        for i in 0..20 {
            let f = tmp.join(format!("F{i}.kt"));
            fs::write(&f, "").unwrap();
            record_recent_file_in(&base, f.to_string_lossy().to_string()).unwrap();
        }
        let state = load_session_in(&base);
        assert_eq!(state.recent_files.len(), MAX_RECENT_FILES);
        let _ = fs::remove_dir_all(&tmp);
    }
}
