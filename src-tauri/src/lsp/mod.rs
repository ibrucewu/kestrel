pub mod fallback;
pub mod libraries;
pub mod protocol;

use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, State};

use crate::env_util;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
pub struct LspStatusInfo {
    pub mode: String,
    pub server_name: Option<String>,
    pub server_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LspCompletionItem {
    pub label: String,
    pub kind: String,
    pub detail: Option<String>,
    pub insert_text: Option<String>,
    pub documentation: Option<String>,
    pub auto_import: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportCandidate {
    pub symbol: String,
    pub fqcn: String,
    pub package_name: String,
    pub kind: String,
    pub source_label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LspLocation {
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct LspHover {
    pub contents: String,
    pub range_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LspDiagnostic {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub severity: String,
    pub message: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
struct LspDiagnosticsPayload {
    file: String,
    diagnostics: Vec<LspDiagnostic>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LspProgressPayload {
    pub token: String,
    pub kind: String,
    pub title: Option<String>,
    pub message: Option<String>,
    pub percentage: Option<u32>,
}

pub fn parse_lsp_progress(params: &Value) -> Option<LspProgressPayload> {
    let token = match params.get("token")? {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let val = params.get("value")?;
    let kind = val.get("kind").and_then(Value::as_str)?.to_string();
    let title = val.get("title").and_then(Value::as_str).map(str::to_string);
    let message = val.get("message").and_then(Value::as_str).map(str::to_string);
    let percentage = val
        .get("percentage")
        .and_then(Value::as_u64)
        .map(|p| p.min(100) as u32);
    Some(LspProgressPayload {
        token,
        kind,
        title,
        message,
        percentage,
    })
}

fn emit_boot_progress(app: &AppHandle, kind: &str, title: Option<&str>, message: Option<&str>) {
    let _ = app.emit(
        "lsp-progress",
        LspProgressPayload {
            token: "kestrel-lsp-boot".to_string(),
            kind: kind.to_string(),
            title: title.map(str::to_string),
            message: message.map(str::to_string),
            percentage: None,
        },
    );
}

struct ExternalClient {
    child: Mutex<Child>,
    stdin: Arc<Mutex<ChildStdin>>,
    pending: Arc<Mutex<HashMap<i64, mpsc::SyncSender<Value>>>>,
    next_id: AtomicI64,
}

impl ExternalClient {
    fn send_notification(&self, method: &str, params: Value) -> Result<(), AppError> {
        let msg = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        let mut stdin = self
            .stdin
            .lock()
            .map_err(|_| AppError::ParseError("LSP stdin 锁异常".to_string()))?;
        protocol::write_lsp_message(&mut *stdin, &msg)?;
        Ok(())
    }

    fn send_request(&self, method: &str, params: Value, timeout_secs: u64) -> Result<Value, AppError> {
        self.send_request_ms(method, params, timeout_secs * 1000)
    }

    fn send_request_ms(&self, method: &str, params: Value, timeout_ms: u64) -> Result<Value, AppError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut pending = self
                .pending
                .lock()
                .map_err(|_| AppError::ParseError("LSP 请求锁异常".to_string()))?;
            pending.insert(id, tx);
        }

        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        let write_res = {
            let mut stdin = self
                .stdin
                .lock()
                .map_err(|_| AppError::ParseError("LSP stdin 锁异常".to_string()))?;
            protocol::write_lsp_message(&mut *stdin, &msg)
        };
        if let Err(err) = write_res {
            if let Ok(mut pending) = self.pending.lock() {
                pending.remove(&id);
            }
            return Err(AppError::Io(err));
        }

        match rx.recv_timeout(Duration::from_millis(timeout_ms)) {
            Ok(resp) => Ok(resp),
            Err(_) => {
                if let Ok(mut pending) = self.pending.lock() {
                    pending.remove(&id);
                }
                Err(AppError::ParseError(format!("LSP 请求超时: {method}")))
            }
        }
    }

    fn shutdown(&self) {
        let _ = self.send_request("shutdown", Value::Null, 2);
        let _ = self.send_notification("exit", Value::Null);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

pub struct LspManager {
    client: Arc<Mutex<Option<Arc<ExternalClient>>>>,
    status: Arc<Mutex<LspStatusInfo>>,
    doc_state: Arc<Mutex<HashMap<String, (i32, String)>>>,
}

impl LspManager {
    pub fn new() -> Self {
        Self {
            client: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new(LspStatusInfo {
                mode: "builtin".to_string(),
                server_name: Some("Tree-sitter 内置".to_string()),
                server_path: None,
                message: "未检测到外部 Kotlin LSP，已启用内置极速智能模式".to_string(),
            })),
            doc_state: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn active_client(&self) -> Option<Arc<ExternalClient>> {
        self.client.lock().ok().and_then(|g| g.clone())
    }
}

fn set_status_shared(
    status_slot: &Arc<Mutex<LspStatusInfo>>,
    app: Option<&AppHandle>,
    info: LspStatusInfo,
) {
    if let Ok(mut guard) = status_slot.lock() {
        *guard = info.clone();
    }
    if let Some(handle) = app {
        let _ = handle.emit("lsp-status", info);
    }
}

/// Synchronize the external LSP buffer with the exact `content` before a request,
/// eliminating race conditions caused by frontend `didChange` debouncing.
/// Lock order: acquire & release `doc_state` BEFORE locking `client.stdin`.
fn sync_document_if_needed(
    doc_state: &Arc<Mutex<HashMap<String, (i32, String)>>>,
    client: &Arc<ExternalClient>,
    file_path: &str,
    content: &str,
) {
    if file_path.starts_with("zip://") || file_path.starts_with("javap://") {
        return;
    }
    let pending_notification = {
        let Ok(mut docs) = doc_state.lock() else {
            return;
        };
        match docs.get_mut(file_path) {
            None => {
                docs.insert(file_path.to_string(), (1, content.to_string()));
                Some((
                    "textDocument/didOpen",
                    json!({
                        "textDocument": {
                            "uri": protocol::path_to_file_uri(file_path),
                            "languageId": "kotlin",
                            "version": 1,
                            "text": content
                        }
                    }),
                ))
            }
            Some((ver, last_text)) if last_text != content => {
                *ver += 1;
                let next_ver = *ver;
                *last_text = content.to_string();
                Some((
                    "textDocument/didChange",
                    json!({
                        "textDocument": {
                            "uri": protocol::path_to_file_uri(file_path),
                            "version": next_ver
                        },
                        "contentChanges": [{ "text": content }]
                    }),
                ))
            }
            Some(_) => None,
        }
    };

    if let Some((method, params)) = pending_notification {
        let _ = client.send_notification(method, params);
    }
}

impl Default for LspManager {
    fn default() -> Self {
        Self::new()
    }
}

fn find_external_lsp(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    // Prefer Homebrew Caskroom's kotlin-server-*/bin/intellij-server (official non-deprecated launcher)
    let cask_root = Path::new("/opt/homebrew/Caskroom/kotlin-lsp");
    if let Ok(versions) = std::fs::read_dir(cask_root) {
        for ver in versions.filter_map(Result::ok) {
            for rel in ["bin/intellij-server", "bin/kotlin-lsp", "kotlin-lsp.sh"] {
                let p = ver.path().join(rel);
                if p.is_file() {
                    return Some(p);
                }
            }
            if let Ok(subs) = std::fs::read_dir(ver.path()) {
                for sub in subs.filter_map(Result::ok) {
                    let p = sub.path().join("bin/intellij-server");
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }

    for name in ["kotlin-lsp", "kotlin-language-server"] {
        if let Some(found) = env_util::find_executable(name) {
            return Some(found);
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let extras = [
            format!("{home}/.local/bin/kotlin-lsp"),
            format!("{home}/.local/bin/kotlin-language-server"),
            "/opt/homebrew/bin/kotlin-lsp".to_string(),
            "/opt/homebrew/bin/kotlin-language-server".to_string(),
            "/usr/local/bin/kotlin-lsp".to_string(),
        ];
        for candidate in extras {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    None
}

pub fn parse_publish_diagnostics(params: &Value) -> Option<(String, Vec<LspDiagnostic>)> {
    let uri = params.get("uri")?.as_str()?;
    let file = protocol::file_uri_to_path(uri);
    let raw_items = params.get("diagnostics")?.as_array()?;

    let mut items = Vec::with_capacity(raw_items.len());
    for d in raw_items {
        let range = d.get("range");
        let start_line = range
            .and_then(|r| r.pointer("/start/line"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize
            + 1;
        let start_col = range
            .and_then(|r| r.pointer("/start/character"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize
            + 1;
        let end_line = range
            .and_then(|r| r.pointer("/end/line"))
            .and_then(Value::as_u64)
            .unwrap_or((start_line - 1) as u64) as usize
            + 1;
        let end_col = range
            .and_then(|r| r.pointer("/end/character"))
            .and_then(Value::as_u64)
            .unwrap_or(start_col as u64) as usize
            + 1;

        let severity = match d.get("severity").and_then(Value::as_u64) {
            Some(1) => "error",
            Some(2) => "warning",
            Some(3) => "info",
            Some(4) => "hint",
            _ => "error",
        }
        .to_string();

        let message = d
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let source = d
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or("kotlin-lsp")
            .to_string();

        items.push(LspDiagnostic {
            file: file.clone(),
            line: start_line,
            column: start_col,
            end_line,
            end_column: end_col,
            severity,
            message,
            source,
        });
    }

    Some((file, items))
}

fn lsp_completion_kind(kind: Option<u64>) -> &'static str {
    match kind {
        Some(2) | Some(3) => "function",
        Some(4) => "function",
        Some(5) | Some(6) => "property",
        Some(7) => "class",
        Some(8) => "interface",
        Some(9) => "module",
        Some(10) => "property",
        Some(13) => "enum",
        Some(14) => "keyword",
        Some(21) => "constant",
        _ => "text",
    }
}

fn extract_hover_text(contents: &Value) -> Option<String> {
    if let Some(s) = contents.as_str() {
        let trimmed = s.trim();
        return if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
    }
    if let Some(obj) = contents.as_object() {
        if let Some(val) = obj.get("value").and_then(Value::as_str) {
            let trimmed = val.trim();
            return if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
    }
    if let Some(arr) = contents.as_array() {
        let parts: Vec<String> = arr.iter().filter_map(extract_hover_text).collect();
        if !parts.is_empty() {
            return Some(parts.join("\n\n"));
        }
    }
    None
}

fn stop_existing_client_shared(
    client_slot: &Arc<Mutex<Option<Arc<ExternalClient>>>>,
    doc_state: &Arc<Mutex<HashMap<String, (i32, String)>>>,
) {
    if let Ok(mut docs) = doc_state.lock() {
        docs.clear();
    }
    let prev = client_slot.lock().ok().and_then(|mut g| g.take());
    if let Some(client_arc) = prev {
        client_arc.shutdown();
    }
}

#[tauri::command]
pub async fn lsp_start(
    app: AppHandle,
    state: State<'_, LspManager>,
    workspace_path: String,
    custom_server_path: Option<String>,
) -> Result<LspStatusInfo, AppError> {
    let client_slot = Arc::clone(&state.client);
    let status_slot = Arc::clone(&state.status);
    let doc_state = Arc::clone(&state.doc_state);

    tauri::async_runtime::spawn_blocking(move || -> Result<LspStatusInfo, AppError> {
        stop_existing_client_shared(&client_slot, &doc_state);

        let Some(server_bin) = find_external_lsp(custom_server_path.as_deref()) else {
            let info = LspStatusInfo {
                mode: "builtin".to_string(),
                server_name: Some("Tree-sitter 内置".to_string()),
                server_path: None,
                message: "未检测到 kotlin-lsp / kotlin-language-server，当前使用内置 Tree-sitter 极速补全、悬停与跨文件跳转".to_string(),
            };
            set_status_shared(&status_slot, Some(&app), info.clone());
            return Ok(info);
        };

        let server_name = Path::new(&server_bin)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("kotlin-lsp")
            .to_string();

        set_status_shared(
            &status_slot,
            Some(&app),
            LspStatusInfo {
                mode: "starting".to_string(),
                server_name: Some(server_name.clone()),
                server_path: Some(server_bin.to_string_lossy().to_string()),
                message: format!("正在启动 {server_name}..."),
            },
        );

        let mut cmd = Command::new(&server_bin);
        if server_name == "kotlin-lsp" || server_name == "intellij-server" {
            cmd.arg("--stdio");
        }
        cmd.current_dir(&workspace_path)
            .env("PATH", env_util::augmented_path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(java_home) = env_util::detect_java_home() {
            cmd.env("JAVA_HOME", java_home);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                let info = LspStatusInfo {
                    mode: "builtin".to_string(),
                    server_name: Some("Tree-sitter 内置".to_string()),
                    server_path: Some(server_bin.to_string_lossy().to_string()),
                    message: format!("启动 {server_name} 失败 ({err})，已回退到内置智能"),
                };
                set_status_shared(&status_slot, Some(&app), info.clone());
                return Ok(info);
            }
        };

        let stdin = Arc::new(Mutex::new(child.stdin.take().ok_or_else(|| {
            AppError::ParseError("无法打开 LSP stdin".to_string())
        })?));
        let stdout = child.stdout.take().ok_or_else(|| {
            AppError::ParseError("无法打开 LSP stdout".to_string())
        })?;
        let pending: Arc<Mutex<HashMap<i64, mpsc::SyncSender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));

        let reader_pending = Arc::clone(&pending);
        let reader_stdin = Arc::clone(&stdin);
        let reader_app = app.clone();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(msg)) = protocol::read_lsp_message(&mut reader) {
                let has_method = msg.get("method").and_then(Value::as_str);
                let id = msg.get("id").and_then(Value::as_i64);

                if let (Some(method), Some(req_id)) = (has_method, id) {
                    let reply_result = match method {
                        "workspace/configuration" => json!([]),
                        _ => Value::Null,
                    };
                    let reply = json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": reply_result
                    });
                    if let Ok(mut s) = reader_stdin.lock() {
                        let _ = protocol::write_lsp_message(&mut *s, &reply);
                    }
                } else if let Some(method) = has_method {
                    if method == "textDocument/publishDiagnostics" {
                        if let Some(params) = msg.get("params") {
                            if let Some((file, diagnostics)) = parse_publish_diagnostics(params) {
                                let _ = reader_app.emit(
                                    "lsp-diagnostics",
                                    LspDiagnosticsPayload { file, diagnostics },
                                );
                            }
                        }
                    } else if method == "$/progress" {
                        if let Some(params) = msg.get("params") {
                            if let Some(progress) = parse_lsp_progress(params) {
                                let _ = reader_app.emit("lsp-progress", progress);
                            }
                        }
                    }
                } else if let Some(resp_id) = id {
                    let sender = reader_pending.lock().ok().and_then(|mut m| m.remove(&resp_id));
                    if let Some(tx) = sender {
                        let _ = tx.try_send(msg);
                    }
                }
            }
        });

        let client = Arc::new(ExternalClient {
            child: Mutex::new(child),
            stdin,
            pending,
            next_id: AtomicI64::new(1),
        });

        let root_uri = protocol::path_to_file_uri(&workspace_path);
        let workspace_name = Path::new(&workspace_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("workspace");
        let init_params = json!({
            "processId": std::process::id(),
            "rootUri": root_uri,
            "workspaceFolders": [{ "uri": root_uri, "name": workspace_name }],
            "clientInfo": { "name": "Kestrel", "version": "0.1.0" },
            "capabilities": {
                "window": { "workDoneProgress": true },
                "workspace": { "workspaceFolders": true },
                "textDocument": {
                    "completion": { "completionItem": { "snippetSupport": false } },
                    "hover": { "contentFormat": ["plaintext", "markdown"] },
                    "definition": {},
                    "publishDiagnostics": {}
                }
            }
        });

        emit_boot_progress(
            &app,
            "begin",
            Some(&format!("正在启动 {server_name} 并建立索引...")),
            None,
        );

        let init_result = client.send_request("initialize", init_params, 60);

        emit_boot_progress(&app, "end", None, None);

        match init_result {
            Ok(_) => {
                let _ = client.send_notification("initialized", json!({}));
                if let Ok(mut slot) = client_slot.lock() {
                    *slot = Some(client);
                }
                let info = LspStatusInfo {
                    mode: "external".to_string(),
                    server_name: Some(server_name.clone()),
                    server_path: Some(server_bin.to_string_lossy().to_string()),
                    message: format!("已连接外部语言服务器 {server_name}"),
                };
                set_status_shared(&status_slot, Some(&app), info.clone());
                Ok(info)
            }
            Err(err) => {
                client.shutdown();
                let info = LspStatusInfo {
                    mode: "builtin".to_string(),
                    server_name: Some("Tree-sitter 内置".to_string()),
                    server_path: Some(server_bin.to_string_lossy().to_string()),
                    message: format!("{server_name} 初始化失败 ({err})，已回退到内置智能"),
                };
                set_status_shared(&status_slot, Some(&app), info.clone());
                Ok(info)
            }
        }
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP 启动线程异常: {e}")))?
}

#[tauri::command]
pub fn lsp_stop(app: AppHandle, state: State<'_, LspManager>) -> Result<(), AppError> {
    stop_existing_client_shared(&state.client, &state.doc_state);
    emit_boot_progress(&app, "end", None, None);
    set_status_shared(
        &state.status,
        Some(&app),
        LspStatusInfo {
            mode: "builtin".to_string(),
            server_name: Some("Tree-sitter 内置".to_string()),
            server_path: None,
            message: "已断开外部 LSP，当前使用内置 Tree-sitter 极速智能".to_string(),
        },
    );
    Ok(())
}

#[tauri::command]
pub fn lsp_status(state: State<'_, LspManager>) -> Result<LspStatusInfo, AppError> {
    let guard = state
        .status
        .lock()
        .map_err(|_| AppError::ParseError("LSP 状态锁异常".to_string()))?;
    Ok(guard.clone())
}

#[tauri::command]
pub async fn lsp_did_open(
    state: State<'_, LspManager>,
    file_path: String,
    content: String,
) -> Result<(), AppError> {
    let client_opt = state.active_client();
    let doc_state = Arc::clone(&state.doc_state);
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut docs) = doc_state.lock() {
            docs.insert(file_path.clone(), (1, content.clone()));
        }
        if let Some(client) = client_opt {
            let _ = client.send_notification(
                "textDocument/didOpen",
                json!({
                    "textDocument": {
                        "uri": protocol::path_to_file_uri(&file_path),
                        "languageId": "kotlin",
                        "version": 1,
                        "text": content
                    }
                }),
            );
        }
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP didOpen 异常: {e}")))?;
    Ok(())
}

#[tauri::command]
pub async fn lsp_did_change(
    state: State<'_, LspManager>,
    file_path: String,
    version: i32,
    content: String,
) -> Result<(), AppError> {
    let client_opt = state.active_client();
    let doc_state = Arc::clone(&state.doc_state);
    tauri::async_runtime::spawn_blocking(move || {
        let effective_ver = {
            let Ok(mut docs) = doc_state.lock() else {
                return;
            };
            match docs.get_mut(&file_path) {
                Some((stored_ver, last_text)) => {
                    if *last_text == content {
                        return;
                    }
                    let next_ver = (*stored_ver + 1).max(version);
                    *stored_ver = next_ver;
                    *last_text = content.clone();
                    next_ver
                }
                None => {
                    docs.insert(file_path.clone(), (version.max(1), content.clone()));
                    drop(docs);
                    if let Some(client) = client_opt {
                        let _ = client.send_notification(
                            "textDocument/didOpen",
                            json!({
                                "textDocument": {
                                    "uri": protocol::path_to_file_uri(&file_path),
                                    "languageId": "kotlin",
                                    "version": version.max(1),
                                    "text": content
                                }
                            }),
                        );
                    }
                    return;
                }
            }
        };
        if let Some(client) = client_opt {
            let _ = client.send_notification(
                "textDocument/didChange",
                json!({
                    "textDocument": {
                        "uri": protocol::path_to_file_uri(&file_path),
                        "version": effective_ver
                    },
                    "contentChanges": [{ "text": content }]
                }),
            );
        }
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP didChange 异常: {e}")))?;
    Ok(())
}

#[tauri::command]
pub async fn lsp_did_save(
    state: State<'_, LspManager>,
    file_path: String,
    content: String,
) -> Result<(), AppError> {
    let client_opt = state.active_client();
    tauri::async_runtime::spawn_blocking(move || {
        fallback::invalidate_workspace_file_cache(&file_path);
        if let Some(client) = client_opt {
            let _ = client.send_notification(
                "textDocument/didSave",
                json!({
                    "textDocument": { "uri": protocol::path_to_file_uri(&file_path) },
                    "text": content
                }),
            );
        }
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP didSave 异常: {e}")))?;
    Ok(())
}

#[tauri::command]
pub fn lsp_did_close(state: State<'_, LspManager>, file_path: String) -> Result<(), AppError> {
    if let Ok(mut docs) = state.doc_state.lock() {
        docs.remove(&file_path);
    }
    if let Some(client) = state.active_client() {
        let _ = client.send_notification(
            "textDocument/didClose",
            json!({
                "textDocument": { "uri": protocol::path_to_file_uri(&file_path) }
            }),
        );
    }
    Ok(())
}

fn extract_auto_import_from_lsp_item(item: &Value) -> Option<String> {
    let edits = item.get("additionalTextEdits")?.as_array()?;
    for edit in edits {
        let new_text = edit.get("newText").and_then(Value::as_str)?;
        for line in new_text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("import ") {
                let fqcn = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(';');
                if fqcn.contains('.') && !fqcn.ends_with(".*") {
                    return Some(fqcn.to_string());
                }
            }
        }
    }
    None
}

#[tauri::command]
pub async fn lsp_completion(
    state: State<'_, LspManager>,
    workspace_path: String,
    file_path: String,
    content: String,
    line: usize,
    column: usize,
) -> Result<Vec<LspCompletionItem>, AppError> {
    let client_opt = state.active_client();
    let doc_state = Arc::clone(&state.doc_state);

    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<LspCompletionItem>, AppError> {
        let is_dot = fallback::is_dot_completion(&content, line, column);

        if !file_path.starts_with("zip://") && !file_path.starts_with("javap://") {
            if let Some(client) = client_opt {
                sync_document_if_needed(&doc_state, &client, &file_path, &content);
                let mut params = json!({
                    "textDocument": { "uri": protocol::path_to_file_uri(&file_path) },
                    "position": {
                        "line": line.saturating_sub(1),
                        "character": column.saturating_sub(1)
                    }
                });
                if is_dot {
                    params["context"] = json!({
                        "triggerKind": 2,
                        "triggerCharacter": "."
                    });
                }
                let resp = client
                    .send_request_ms("textDocument/completion", params, 400)
                    .ok();

                if let Some(val) = resp {
                    let list = val
                        .pointer("/result/items")
                        .or_else(|| val.get("result"))
                        .and_then(Value::as_array);
                    if let Some(arr) = list {
                        let items: Vec<LspCompletionItem> = arr
                            .iter()
                            .filter_map(|item| {
                                let label = item.get("label")?.as_str()?.to_string();
                                let raw_detail = item
                                    .get("detail")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty());
                                let label_detail = item
                                    .pointer("/labelDetails/detail")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty());
                                let detail = match (label_detail, raw_detail) {
                                    (Some(ld), Some(rd)) if ld.contains('(') && !rd.contains('(') => {
                                        Some(format!("{ld}: {rd}"))
                                    }
                                    (Some(_), Some(rd)) if rd.contains('(') => Some(rd.to_string()),
                                    (Some(ld), _) => Some(ld.to_string()),
                                    (None, Some(rd)) => Some(rd.to_string()),
                                    (None, None) => None,
                                };
                                Some(LspCompletionItem {
                                    label,
                                    kind: lsp_completion_kind(item.get("kind").and_then(Value::as_u64))
                                        .to_string(),
                                    detail,
                                    insert_text: item
                                        .get("insertText")
                                        .and_then(Value::as_str)
                                        .map(str::to_string),
                                    documentation: item
                                        .get("documentation")
                                        .and_then(extract_hover_text),
                                    auto_import: extract_auto_import_from_lsp_item(item),
                                })
                            })
                            .take(120)
                            .collect();
                        let has_useful_dot_members = !is_dot
                            || items
                                .iter()
                                .any(|it| matches!(it.kind.as_str(), "function" | "property" | "enum"));
                        if !items.is_empty() && has_useful_dot_members {
                            return Ok(items);
                        }
                    }
                }
            }
        }

        Ok(fallback::fallback_completion(
            &workspace_path,
            &file_path,
            &content,
            line,
            column,
        ))
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP 补全线程异常: {e}")))?
}

#[tauri::command]
pub async fn lsp_definition(
    state: State<'_, LspManager>,
    workspace_path: String,
    file_path: String,
    content: String,
    line: usize,
    column: usize,
) -> Result<Vec<LspLocation>, AppError> {
    let client_opt = state.active_client();
    let doc_state = Arc::clone(&state.doc_state);

    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<LspLocation>, AppError> {
        if !file_path.starts_with("zip://") && !file_path.starts_with("javap://") {
            if let Some(client) = client_opt {
                sync_document_if_needed(&doc_state, &client, &file_path, &content);
                let params = json!({
                    "textDocument": { "uri": protocol::path_to_file_uri(&file_path) },
                    "position": {
                        "line": line.saturating_sub(1),
                        "character": column.saturating_sub(1)
                    }
                });
                let resp = client.send_request("textDocument/definition", params, 4).ok();

                if let Some(val) = resp {
                    let mut locs = Vec::new();
                    let raw_list = match val.get("result") {
                        Some(Value::Array(arr)) => arr.clone(),
                        Some(obj @ Value::Object(_)) => vec![obj.clone()],
                        _ => Vec::new(),
                    };
                    for loc in raw_list {
                        let uri = loc
                            .get("uri")
                            .or_else(|| loc.get("targetUri"))
                            .and_then(Value::as_str);
                        let range = loc
                            .get("range")
                            .or_else(|| loc.get("targetSelectionRange"))
                            .or_else(|| loc.get("targetRange"));
                        if let (Some(u), Some(r)) = (uri, range) {
                            let s_line = r.pointer("/start/line").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
                            let s_col = r.pointer("/start/character").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
                            let e_line = r.pointer("/end/line").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
                            let e_col = r.pointer("/end/character").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
                            locs.push(LspLocation {
                                path: protocol::lsp_uri_to_kestrel_path(u),
                                line: s_line,
                                column: s_col,
                                end_line: e_line,
                                end_column: e_col,
                            });
                        }
                    }
                    if !locs.is_empty() {
                        return Ok(locs);
                    }
                }
            }
        }

        Ok(fallback::fallback_definition(
            &workspace_path,
            &file_path,
            &content,
            line,
            column,
        ))
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP 跳转线程异常: {e}")))?
}

#[tauri::command]
pub async fn lsp_hover(
    state: State<'_, LspManager>,
    workspace_path: String,
    file_path: String,
    content: String,
    line: usize,
    column: usize,
) -> Result<Option<LspHover>, AppError> {
    let client_opt = state.active_client();
    let doc_state = Arc::clone(&state.doc_state);

    tauri::async_runtime::spawn_blocking(move || -> Result<Option<LspHover>, AppError> {
        if !file_path.starts_with("zip://") && !file_path.starts_with("javap://") {
            if let Some(client) = client_opt {
                sync_document_if_needed(&doc_state, &client, &file_path, &content);
                let params = json!({
                    "textDocument": { "uri": protocol::path_to_file_uri(&file_path) },
                    "position": {
                        "line": line.saturating_sub(1),
                        "character": column.saturating_sub(1)
                    }
                });
                let resp = client.send_request_ms("textDocument/hover", params, 2000).ok();

                if let Some(val) = resp {
                    if let Some(contents) = val.pointer("/result/contents").and_then(extract_hover_text) {
                        return Ok(Some(LspHover {
                            contents,
                            range_line: Some(line),
                        }));
                    }
                }
            }
        }

        Ok(fallback::fallback_hover(
            &workspace_path,
            &file_path,
            &content,
            line,
            column,
        ))
    })
    .await
    .map_err(|e| AppError::ParseError(format!("LSP 悬停线程异常: {e}")))?
}

#[tauri::command]
pub async fn lsp_resolve_imports(
    workspace_path: String,
    file_path: String,
    content: String,
    symbol: String,
) -> Result<Vec<ImportCandidate>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        Ok(fallback::resolve_import_candidates(
            &workspace_path,
            &file_path,
            &content,
            &symbol,
        ))
    })
    .await
    .map_err(|e| AppError::ParseError(format!("自动导包解析线程异常: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_publish_diagnostics() {
        let payload = json!({
            "uri": "file:///tmp/demo/Main.kt",
            "diagnostics": [
                {
                    "range": {
                        "start": { "line": 4, "character": 8 },
                        "end": { "line": 4, "character": 15 }
                    },
                    "severity": 1,
                    "source": "kotlin-lsp",
                    "message": "Unresolved reference: fooBar"
                }
            ]
        });

        let (file, items) = parse_publish_diagnostics(&payload).unwrap();
        assert_eq!(file, "/tmp/demo/Main.kt");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].line, 5);
        assert_eq!(items[0].column, 9);
        assert_eq!(items[0].severity, "error");
        assert_eq!(items[0].message, "Unresolved reference: fooBar");
    }

    #[test]
    fn test_parse_lsp_progress() {
        let begin = json!({
            "token": "idx-1",
            "value": { "kind": "begin", "title": "Indexing", "message": "Scanning files", "percentage": 10 }
        });
        let p1 = parse_lsp_progress(&begin).unwrap();
        assert_eq!(p1.token, "idx-1");
        assert_eq!(p1.kind, "begin");
        assert_eq!(p1.title.as_deref(), Some("Indexing"));
        assert_eq!(p1.message.as_deref(), Some("Scanning files"));
        assert_eq!(p1.percentage, Some(10));

        let report = json!({
            "token": 42,
            "value": { "kind": "report", "message": "Analyzing Main.kt", "percentage": 150 }
        });
        let p2 = parse_lsp_progress(&report).unwrap();
        assert_eq!(p2.token, "42");
        assert_eq!(p2.kind, "report");
        assert_eq!(p2.percentage, Some(100));

        let end = json!({
            "token": "idx-1",
            "value": { "kind": "end" }
        });
        let p3 = parse_lsp_progress(&end).unwrap();
        assert_eq!(p3.kind, "end");
        assert_eq!(p3.title, None);
    }
}
