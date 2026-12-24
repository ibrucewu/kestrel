pub mod jdwp;

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::debugger::jdwp::{
    JdwpClient, JdwpEvent, JdwpLocation, RawValue, EVENT_BREAKPOINT, EVENT_SINGLE_STEP,
    STEP_DEPTH_INTO, STEP_DEPTH_OUT, STEP_DEPTH_OVER,
};
use crate::env_util;
use crate::error::AppError;
use crate::runner::parse_diagnostic_line;

const CLASS_PREPARE_EXCLUDES: &[&str] = &[
    "java.*",
    "javax.*",
    "jdk.*",
    "sun.*",
    "com.sun.*",
    "kotlin.*",
    "kotlinx.*",
    "org.intellij.*",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakpointSpec {
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DebugStackFrame {
    pub frame_id: u64,
    pub thread_id: u64,
    pub class_name: String,
    pub method_name: String,
    pub source_name: Option<String>,
    pub file_path: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DebugVariable {
    pub name: String,
    pub type_name: String,
    pub value: String,
    pub object_id: Option<u64>,
    pub expandable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DebugStoppedPayload {
    pub reason: String,
    pub thread_id: u64,
    pub frames: Vec<DebugStackFrame>,
    pub variables: Vec<DebugVariable>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DebugStatePayload {
    pub state: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
struct RunnerLogBridgePayload {
    run_id: u64,
    stream: String,
    text: String,
    diagnostic: Option<crate::runner::BuildDiagnostic>,
}

struct SessionRuntime {
    client: Arc<JdwpClient>,
    child: Mutex<Option<Child>>,
    tmp_jar: Option<PathBuf>,
    kt_files: Vec<PathBuf>,
    breakpoints: Mutex<Vec<BreakpointSpec>>,
    installed_bp_ids: Mutex<Vec<u32>>,
    step_request_id: Mutex<Option<u32>>,
    paused_thread_id: Mutex<Option<u64>>,
}

impl SessionRuntime {
    fn cleanup(&self) {
        let _ = self.client.exit_vm(0);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
            }
        }
        if let Some(ref jar) = self.tmp_jar {
            let _ = std::fs::remove_file(jar);
        }
    }
}

pub struct DebugManager {
    session: Mutex<Option<Arc<SessionRuntime>>>,
}

impl DebugManager {
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
        }
    }

    fn take_session(&self) -> Option<Arc<SessionRuntime>> {
        self.session.lock().ok().and_then(|mut g| g.take())
    }

    fn current_session(&self) -> Option<Arc<SessionRuntime>> {
        self.session.lock().ok().and_then(|g| g.clone())
    }
}

impl Default for DebugManager {
    fn default() -> Self {
        Self::new()
    }
}

fn collect_kt_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                if let Some(name) = entry.file_name().to_str() {
                    if matches!(name, ".git" | ".gradle" | ".idea" | "build" | "target" | "node_modules") {
                        return false;
                    }
                }
            }
            true
        })
        .build();
    for entry in walker.filter_map(Result::ok) {
        if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("kt") {
                files.push(entry.path().to_path_buf());
            }
        }
    }
    files.sort();
    files
}

fn signature_to_class_name(sig: &str) -> String {
    let trimmed = sig
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .unwrap_or(sig);
    trimmed.replace('/', ".")
}

fn short_type_name(sig: &str) -> String {
    match sig {
        "I" => "Int".to_string(),
        "J" => "Long".to_string(),
        "D" => "Double".to_string(),
        "F" => "Float".to_string(),
        "Z" => "Boolean".to_string(),
        "B" => "Byte".to_string(),
        "S" => "Short".to_string(),
        "C" => "Char".to_string(),
        "V" => "Unit".to_string(),
        s if s.starts_with('[') => format!("Array<{}>", short_type_name(&s[1..])),
        s => {
            let full = signature_to_class_name(s);
            full.rsplit('.').next().unwrap_or(&full).to_string()
        }
    }
}

fn resolve_source_path(
    kt_files: &[PathBuf],
    signature: &str,
    source_file: &str,
) -> Option<String> {
    let full = signature_to_class_name(signature);
    let pkg_dir = full
        .rsplit_once('.')
        .map(|(pkg, _)| pkg.replace('.', "/"))
        .unwrap_or_default();
    let expected_suffix = if pkg_dir.is_empty() {
        source_file.to_string()
    } else {
        format!("{pkg_dir}/{source_file}")
    };

    for path in kt_files {
        let s = path.to_string_lossy();
        if s.ends_with(&expected_suffix) {
            return Some(s.to_string());
        }
    }
    for path in kt_files {
        if path.file_name().and_then(|n| n.to_str()) == Some(source_file) {
            return Some(path.to_string_lossy().to_string());
        }
    }
    None
}

fn is_jdk_signature(sig: &str) -> bool {
    sig.starts_with("Ljava/")
        || sig.starts_with("Ljavax/")
        || sig.starts_with("Ljdk/")
        || sig.starts_with("Lsun/")
        || sig.starts_with("Lcom/sun/")
        || sig.starts_with("Lkotlin/")
        || sig.starts_with("Lkotlinx/")
}

fn format_raw_value(client: &JdwpClient, name: String, sig: &str, val: RawValue) -> DebugVariable {
    let fallback_type = short_type_name(sig);
    match val {
        RawValue::Byte(v) => DebugVariable {
            name,
            type_name: "Byte".into(),
            value: v.to_string(),
            object_id: None,
            expandable: false,
        },
        RawValue::Char(v) => DebugVariable {
            name,
            type_name: "Char".into(),
            value: char::from_u32(v as u32)
                .map(|c| format!("'{c}'"))
                .unwrap_or_else(|| v.to_string()),
            object_id: None,
            expandable: false,
        },
        RawValue::Short(v) => DebugVariable {
            name,
            type_name: "Short".into(),
            value: v.to_string(),
            object_id: None,
            expandable: false,
        },
        RawValue::Int(v) => DebugVariable {
            name,
            type_name: "Int".into(),
            value: v.to_string(),
            object_id: None,
            expandable: false,
        },
        RawValue::Long(v) => DebugVariable {
            name,
            type_name: "Long".into(),
            value: format!("{v}L"),
            object_id: None,
            expandable: false,
        },
        RawValue::Float(v) => DebugVariable {
            name,
            type_name: "Float".into(),
            value: format!("{v}f"),
            object_id: None,
            expandable: false,
        },
        RawValue::Double(v) => DebugVariable {
            name,
            type_name: "Double".into(),
            value: v.to_string(),
            object_id: None,
            expandable: false,
        },
        RawValue::Boolean(v) => DebugVariable {
            name,
            type_name: "Boolean".into(),
            value: v.to_string(),
            object_id: None,
            expandable: false,
        },
        RawValue::Void => DebugVariable {
            name,
            type_name: "Unit".into(),
            value: "Unit".into(),
            object_id: None,
            expandable: false,
        },
        RawValue::String(id) => {
            if id == 0 {
                DebugVariable {
                    name,
                    type_name: "String?".into(),
                    value: "null".into(),
                    object_id: None,
                    expandable: false,
                }
            } else {
                let text = client.string_value(id).unwrap_or_else(|_| "<String>".into());
                DebugVariable {
                    name,
                    type_name: "String".into(),
                    value: format!("\"{text}\""),
                    object_id: None,
                    expandable: false,
                }
            }
        }
        RawValue::Array(id) => {
            if id == 0 {
                DebugVariable {
                    name,
                    type_name: fallback_type,
                    value: "null".into(),
                    object_id: None,
                    expandable: false,
                }
            } else {
                let len = client.array_length(id).unwrap_or(0);
                DebugVariable {
                    name,
                    type_name: fallback_type,
                    value: format!("size = {len}"),
                    object_id: Some(id),
                    expandable: false,
                }
            }
        }
        RawValue::Object(id) | RawValue::Other(_, id) | RawValue::Thread(id) | RawValue::ClassObject(id) => {
            if id == 0 {
                DebugVariable {
                    name,
                    type_name: fallback_type,
                    value: "null".into(),
                    object_id: None,
                    expandable: false,
                }
            } else {
                let real_type = client
                    .object_ref_type(id)
                    .ok()
                    .and_then(|(_, tid)| client.class_signature(tid).ok())
                    .map(|s| short_type_name(&s))
                    .unwrap_or(fallback_type);
                DebugVariable {
                    name,
                    type_name: real_type.clone(),
                    value: format!("{real_type}@{:x}", id & 0xffff),
                    object_id: Some(id),
                    expandable: true,
                }
            }
        }
    }
}

fn find_line_for_location(client: &JdwpClient, loc: &JdwpLocation) -> usize {
    let Ok(table) = client.method_line_table(loc.class_id, loc.method_id) else {
        return 1;
    };
    let mut best_line = 1usize;
    for entry in table {
        if entry.code_index <= loc.index && entry.line_number > 0 {
            best_line = entry.line_number as usize;
        }
    }
    best_line
}

fn collect_stack_frames(
    client: &JdwpClient,
    kt_files: &[PathBuf],
    thread_id: u64,
) -> Vec<DebugStackFrame> {
    let Ok(raw_frames) = client.thread_frames(thread_id, 0, -1) else {
        return Vec::new();
    };
    let mut method_cache: HashMap<u64, HashMap<u64, String>> = HashMap::new();
    let mut frames = Vec::with_capacity(raw_frames.len());

    for f in raw_frames {
        let sig = client
            .class_signature(f.location.class_id)
            .unwrap_or_else(|_| "Unknown".to_string());
        let class_name = signature_to_class_name(&sig);
        let source_name = client.class_source_file(f.location.class_id).ok();
        let file_path = source_name
            .as_deref()
            .and_then(|sf| resolve_source_path(kt_files, &sig, sf));

        let m_map = method_cache.entry(f.location.class_id).or_insert_with(|| {
            client
                .class_methods(f.location.class_id)
                .unwrap_or_default()
                .into_iter()
                .map(|m| (m.method_id, m.name))
                .collect()
        });
        let method_name = m_map
            .get(&f.location.method_id)
            .cloned()
            .unwrap_or_else(|| "<method>".to_string());
        let line = find_line_for_location(client, &f.location);

        frames.push(DebugStackFrame {
            frame_id: f.frame_id,
            thread_id,
            class_name,
            method_name,
            source_name,
            file_path,
            line,
        });
    }
    frames
}

fn collect_frame_variables(
    client: &JdwpClient,
    thread_id: u64,
    frame_id: u64,
    location: &JdwpLocation,
) -> Vec<DebugVariable> {
    let Ok(table) = client.method_variable_table(location.class_id, location.method_id) else {
        return Vec::new();
    };

    let active_vars: Vec<_> = table
        .into_iter()
        .filter(|v| {
            let end = v.code_index + v.length as u64;
            location.index >= v.code_index && location.index <= end && !v.name.starts_with("$i$f$")
        })
        .collect();

    if active_vars.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(active_vars.len());
    for var in active_vars {
        let tag = var.signature.as_bytes().first().copied().unwrap_or(b'L');
        if let Ok(vals) = client.frame_get_values(thread_id, frame_id, &[(var.slot, tag)]) {
            if let Some(raw) = vals.into_iter().next() {
                out.push(format_raw_value(client, var.name, &var.signature, raw));
            }
        }
    }
    out
}

fn install_breakpoints_on_class(
    client: &JdwpClient,
    kt_files: &[PathBuf],
    breakpoints: &[BreakpointSpec],
    class_id: u64,
    signature: &str,
) -> Vec<u32> {
    if is_jdk_signature(signature) || breakpoints.is_empty() {
        return Vec::new();
    }
    let Ok(source_file) = client.class_source_file(class_id) else {
        return Vec::new();
    };
    let Some(abs_path) = resolve_source_path(kt_files, signature, &source_file) else {
        return Vec::new();
    };

    let matching_lines: Vec<usize> = breakpoints
        .iter()
        .filter(|bp| bp.file == abs_path || bp.file.ends_with(&source_file))
        .map(|bp| bp.line)
        .collect();

    if matching_lines.is_empty() {
        return Vec::new();
    }

    let Ok(methods) = client.class_methods(class_id) else {
        return Vec::new();
    };

    let mut req_ids = Vec::new();
    for m in methods {
        let Ok(lines) = client.method_line_table(class_id, m.method_id) else {
            continue;
        };
        for target_line in &matching_lines {
            if let Some(hit) = lines
                .iter()
                .find(|entry| entry.line_number == *target_line as i32)
            {
                let loc = JdwpLocation {
                    type_tag: 1, // CLASS
                    class_id,
                    method_id: m.method_id,
                    index: hit.code_index,
                };
                if let Ok(req_id) = client.set_breakpoint(&loc) {
                    req_ids.push(req_id);
                }
            }
        }
    }
    req_ids
}

fn install_all_breakpoints(runtime: &SessionRuntime) {
    let bps = runtime
        .breakpoints
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    if let Ok(mut old_ids) = runtime.installed_bp_ids.lock() {
        for id in old_ids.drain(..) {
            let _ = runtime.client.clear_event_request(EVENT_BREAKPOINT, id);
        }
    }

    if bps.is_empty() {
        return;
    }

    if let Ok(classes) = runtime.client.all_classes() {
        let mut new_ids = Vec::new();
        for cls in classes {
            if cls.ref_type_tag == 1 {
                new_ids.extend(install_breakpoints_on_class(
                    &runtime.client,
                    &runtime.kt_files,
                    &bps,
                    cls.type_id,
                    &cls.signature,
                ));
            }
        }
        if let Ok(mut guard) = runtime.installed_bp_ids.lock() {
            guard.extend(new_ids);
        }
    }
}

fn emit_state(app: &AppHandle, state: &str, message: impl Into<String>) {
    let _ = app.emit(
        "debug-state",
        DebugStatePayload {
            state: state.to_string(),
            message: message.into(),
        },
    );
}

fn spawn_event_loop(app: AppHandle, runtime: Arc<SessionRuntime>, rx: std::sync::mpsc::Receiver<jdwp::JdwpEventBatch>) {
    thread::spawn(move || {
        while let Ok(batch) = rx.recv() {
            let mut should_resume = false;
            let mut stopped = false;

            for evt in batch.events {
                match evt {
                    JdwpEvent::VmStart { .. } => {
                        let _ = runtime
                            .client
                            .set_class_prepare_request(CLASS_PREPARE_EXCLUDES);
                        install_all_breakpoints(&runtime);
                        should_resume = true;
                        emit_state(&app, "running", "调试会话已启动");
                    }
                    JdwpEvent::ClassPrepare {
                        ref_type_tag,
                        type_id,
                        signature,
                        ..
                    } => {
                        if ref_type_tag == 1 {
                            let bps = runtime
                                .breakpoints
                                .lock()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            let added = install_breakpoints_on_class(
                                &runtime.client,
                                &runtime.kt_files,
                                &bps,
                                type_id,
                                &signature,
                            );
                            if !added.is_empty() {
                                if let Ok(mut guard) = runtime.installed_bp_ids.lock() {
                                    guard.extend(added);
                                }
                            }
                        }
                        should_resume = true;
                    }
                    JdwpEvent::Breakpoint { thread_id, ref location, .. }
                    | JdwpEvent::SingleStep { thread_id, ref location, .. } => {
                        let reason = if matches!(evt, JdwpEvent::Breakpoint { .. }) {
                            "breakpoint"
                        } else {
                            "step"
                        };
                        if let Ok(mut step_id) = runtime.step_request_id.lock() {
                            if let Some(id) = step_id.take() {
                                let _ = runtime
                                    .client
                                    .clear_event_request(EVENT_SINGLE_STEP, id);
                            }
                        }
                        if let Ok(mut pt) = runtime.paused_thread_id.lock() {
                            *pt = Some(thread_id);
                        }
                        let frames =
                            collect_stack_frames(&runtime.client, &runtime.kt_files, thread_id);
                        let variables = frames
                            .first()
                            .map(|top| {
                                collect_frame_variables(
                                    &runtime.client,
                                    thread_id,
                                    top.frame_id,
                                    &location,
                                )
                            })
                            .unwrap_or_default();
                        let _ = app.emit(
                            "debug-stopped",
                            DebugStoppedPayload {
                                reason: reason.to_string(),
                                thread_id,
                                frames,
                                variables,
                            },
                        );
                        emit_state(&app, "paused", "已在断点/单步处暂停");
                        stopped = true;
                    }
                    JdwpEvent::VmDeath | JdwpEvent::VmDisconnect => {
                        if let Some(ref jar) = runtime.tmp_jar {
                            let _ = std::fs::remove_file(jar);
                        }
                        emit_state(&app, "stopped", "调试会话已结束");
                        return;
                    }
                }
            }

            if should_resume && !stopped {
                let _ = runtime.client.resume_vm();
            }
        }
    });
}

fn find_free_port() -> Result<u16, AppError> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

fn connect_jdwp_with_retry(addr: &str) -> Result<(Arc<JdwpClient>, std::sync::mpsc::Receiver<jdwp::JdwpEventBatch>), AppError> {
    let mut last_err = None;
    for _ in 0..40 {
        match JdwpClient::connect(addr) {
            Ok(pair) => return Ok(pair),
            Err(err) => {
                last_err = Some(err);
                thread::sleep(Duration::from_millis(80));
            }
        }
    }
    Err(AppError::ParseError(format!(
        "无法连接 JDWP ({addr}): {}",
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "超时".into())
    )))
}

fn emit_log(app: &AppHandle, stream: &str, text: String, ws: &str) {
    let diag = parse_diagnostic_line(&text, ws);
    let _ = app.emit(
        "runner-output",
        RunnerLogBridgePayload {
            run_id: 0,
            stream: stream.to_string(),
            text,
            diagnostic: diag,
        },
    );
}

#[tauri::command]
pub fn debug_start_kotlin(
    app: AppHandle,
    state: State<'_, DebugManager>,
    workspace_path: String,
    target_id: Option<String>,
    active_file: Option<String>,
    breakpoints: Vec<BreakpointSpec>,
) -> Result<(), AppError> {
    if let Some(old) = state.take_session() {
        old.cleanup();
    }

    emit_state(&app, "starting", "正在编译 Kotlin 源码（含调试信息）...");

    let kotlinc = env_util::find_executable("kotlinc")
        .ok_or_else(|| AppError::InvalidPath("未找到 kotlinc 编译器".to_string()))?;

    let root = PathBuf::from(&workspace_path);
    let sources = if target_id.as_deref() == Some("kotlin-file") {
        active_file
            .map(|f| vec![PathBuf::from(f)])
            .unwrap_or_default()
    } else {
        let preferred = root.join("src/main/kotlin");
        collect_kt_files(if preferred.is_dir() { &preferred } else { &root })
    };

    if sources.is_empty() {
        emit_state(&app, "stopped", "未找到可调试的 .kt 源文件");
        return Err(AppError::InvalidPath("未找到可调试的 .kt 源文件".to_string()));
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let jar_path = std::env::temp_dir().join(format!("kestrel_debug_{nanos}.jar"));

    let mut compile_cmd = Command::new(kotlinc);
    for src in &sources {
        compile_cmd.arg(src);
    }
    compile_cmd
        .arg("-include-runtime")
        .arg("-d")
        .arg(&jar_path)
        .current_dir(&root)
        .env("PATH", env_util::augmented_path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(jh) = env_util::detect_java_home() {
        compile_cmd.env("JAVA_HOME", jh);
    }

    let output = compile_cmd.output()?;
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        emit_log(&app, "stderr", line.to_string(), &workspace_path);
    }
    if !output.status.success() {
        let _ = std::fs::remove_file(&jar_path);
        emit_state(&app, "stopped", "编译失败，无法启动调试");
        return Err(AppError::ParseError("Kotlin 编译失败，请查看输出/问题面板".to_string()));
    }

    let port = find_free_port()?;
    let java_bin = env_util::detect_java_home()
        .map(|jh| PathBuf::from(jh).join("bin/java"))
        .filter(|p| p.is_file())
        .or_else(|| env_util::find_executable("java"))
        .unwrap_or_else(|| PathBuf::from("java"));

    let mut java_cmd = Command::new(java_bin);
    java_cmd
        .arg(format!(
            "-agentlib:jdwp=transport=dt_socket,server=y,suspend=y,address=127.0.0.1:{port}"
        ))
        .arg("-jar")
        .arg(&jar_path)
        .current_dir(&root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = java_cmd.spawn()?;
    if let Some(stdout) = child.stdout.take() {
        let app_c = app.clone();
        let ws = workspace_path.clone();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                emit_log(&app_c, "stdout", line, &ws);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_c = app.clone();
        let ws = workspace_path.clone();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                emit_log(&app_c, "stderr", line, &ws);
            }
        });
    }

    let addr = format!("127.0.0.1:{port}");
    let (client, event_rx) = connect_jdwp_with_retry(&addr)?;

    let runtime = Arc::new(SessionRuntime {
        client,
        child: Mutex::new(Some(child)),
        tmp_jar: Some(jar_path),
        kt_files: collect_kt_files(&root),
        breakpoints: Mutex::new(breakpoints),
        installed_bp_ids: Mutex::new(Vec::new()),
        step_request_id: Mutex::new(None),
        paused_thread_id: Mutex::new(None),
    });

    if let Ok(mut slot) = state.session.lock() {
        *slot = Some(Arc::clone(&runtime));
    }

    emit_log(&app, "system", format!("▸ 调试器已连接 JDWP {addr}"), &workspace_path);
    spawn_event_loop(app, runtime, event_rx);
    Ok(())
}

#[tauri::command]
pub fn debug_attach_jdwp(
    app: AppHandle,
    state: State<'_, DebugManager>,
    workspace_path: String,
    host: String,
    port: u16,
    breakpoints: Vec<BreakpointSpec>,
) -> Result<(), AppError> {
    if let Some(old) = state.take_session() {
        old.cleanup();
    }

    let addr = format!("{}:{port}", host.trim());
    let (client, event_rx) = connect_jdwp_with_retry(&addr)?;

    let runtime = Arc::new(SessionRuntime {
        client,
        child: Mutex::new(None),
        tmp_jar: None,
        kt_files: collect_kt_files(Path::new(&workspace_path)),
        breakpoints: Mutex::new(breakpoints),
        installed_bp_ids: Mutex::new(Vec::new()),
        step_request_id: Mutex::new(None),
        paused_thread_id: Mutex::new(None),
    });

    let _ = runtime
        .client
        .set_class_prepare_request(CLASS_PREPARE_EXCLUDES);
    install_all_breakpoints(&runtime);

    if let Ok(mut slot) = state.session.lock() {
        *slot = Some(Arc::clone(&runtime));
    }

    emit_state(&app, "running", format!("已附加到 {addr}"));
    spawn_event_loop(app, runtime, event_rx);
    Ok(())
}

#[tauri::command]
pub fn debug_set_breakpoints(
    state: State<'_, DebugManager>,
    breakpoints: Vec<BreakpointSpec>,
) -> Result<(), AppError> {
    if let Some(runtime) = state.current_session() {
        if let Ok(mut guard) = runtime.breakpoints.lock() {
            *guard = breakpoints;
        }
        install_all_breakpoints(&runtime);
    }
    Ok(())
}

fn send_step(app: &AppHandle, state: &State<'_, DebugManager>, depth: u32) -> Result<(), AppError> {
    let Some(runtime) = state.current_session() else {
        return Ok(());
    };
    let thread_id = runtime.paused_thread_id.lock().ok().and_then(|mut g| g.take());
    if let Some(tid) = thread_id {
        if let Ok(mut prev) = runtime.step_request_id.lock() {
            if let Some(old_id) = prev.take() {
                let _ = runtime.client.clear_event_request(EVENT_SINGLE_STEP, old_id);
            }
            if let Ok(req_id) = runtime.client.set_step_request(tid, depth) {
                *prev = Some(req_id);
            }
        }
        let _ = runtime.client.resume_vm();
        emit_state(app, "running", "继续执行...");
    }
    Ok(())
}

#[tauri::command]
pub fn debug_continue(app: AppHandle, state: State<'_, DebugManager>) -> Result<(), AppError> {
    if let Some(runtime) = state.current_session() {
        if let Ok(mut pt) = runtime.paused_thread_id.lock() {
            *pt = None;
        }
        let _ = runtime.client.resume_vm();
        emit_state(&app, "running", "继续执行...");
    }
    Ok(())
}

#[tauri::command]
pub fn debug_step_over(app: AppHandle, state: State<'_, DebugManager>) -> Result<(), AppError> {
    send_step(&app, &state, STEP_DEPTH_OVER)
}

#[tauri::command]
pub fn debug_step_into(app: AppHandle, state: State<'_, DebugManager>) -> Result<(), AppError> {
    send_step(&app, &state, STEP_DEPTH_INTO)
}

#[tauri::command]
pub fn debug_step_out(app: AppHandle, state: State<'_, DebugManager>) -> Result<(), AppError> {
    send_step(&app, &state, STEP_DEPTH_OUT)
}

#[tauri::command]
pub fn debug_stop(app: AppHandle, state: State<'_, DebugManager>) -> Result<(), AppError> {
    if let Some(runtime) = state.take_session() {
        runtime.cleanup();
    }
    emit_state(&app, "stopped", "调试会话已停止");
    Ok(())
}

#[tauri::command]
pub fn debug_get_frame_variables(
    state: State<'_, DebugManager>,
    thread_id: u64,
    frame_id: u64,
) -> Result<Vec<DebugVariable>, AppError> {
    let Some(runtime) = state.current_session() else {
        return Ok(Vec::new());
    };
    let frames = runtime
        .client
        .thread_frames(thread_id, 0, -1)
        .map_err(|e| AppError::ParseError(e.to_string()))?;
    let Some(target) = frames.into_iter().find(|f| f.frame_id == frame_id) else {
        return Ok(Vec::new());
    };
    Ok(collect_frame_variables(
        &runtime.client,
        thread_id,
        frame_id,
        &target.location,
    ))
}

#[tauri::command]
pub fn debug_get_object_fields(
    state: State<'_, DebugManager>,
    object_id: u64,
) -> Result<Vec<DebugVariable>, AppError> {
    let Some(runtime) = state.current_session() else {
        return Ok(Vec::new());
    };
    let (_, ref_type_id) = runtime
        .client
        .object_ref_type(object_id)
        .map_err(|e| AppError::ParseError(e.to_string()))?;
    let fields = runtime
        .client
        .class_fields(ref_type_id)
        .map_err(|e| AppError::ParseError(e.to_string()))?;
    let instance_fields: Vec<_> = fields
        .into_iter()
        .filter(|f| f.mod_bits & 0x0008 == 0) // exclude static fields
        .take(40)
        .collect();
    if instance_fields.is_empty() {
        return Ok(Vec::new());
    }
    let fids: Vec<u64> = instance_fields.iter().map(|f| f.field_id).collect();
    let values = runtime
        .client
        .object_get_values(object_id, &fids)
        .map_err(|e| AppError::ParseError(e.to_string()))?;

    Ok(instance_fields
        .into_iter()
        .zip(values)
        .map(|(f, v)| format_raw_value(&runtime.client, f.name, &f.signature, v))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_kotlin_jdwp_breakpoint_vars_and_step() {
        let Some(kotlinc) = env_util::find_executable("kotlinc") else {
            return;
        };
        let java_bin = env_util::detect_java_home()
            .map(|jh| PathBuf::from(jh).join("bin/java"))
            .filter(|p| p.is_file())
            .or_else(|| env_util::find_executable("java"));
        let Some(java_bin) = java_bin else {
            return;
        };

        let sample_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("sample-kotlin-project");
        let kt_files = collect_kt_files(&sample_dir.join("src/main/kotlin"));
        let main_kt = sample_dir.join("src/main/kotlin/com/kestrel/demo/Main.kt");
        let main_src = std::fs::read_to_string(&main_kt).unwrap();
        let bp_line = main_src
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("val runner = TaskRunner"))
            .map(|(i, _)| i + 1)
            .expect("target line in Main.kt");

        let jar_path = std::env::temp_dir().join("kestrel_jdwp_e2e_test.jar");
        let mut c = Command::new(kotlinc);
        for f in &kt_files {
            c.arg(f);
        }
        c.arg("-include-runtime").arg("-d").arg(&jar_path);
        c.env("PATH", env_util::augmented_path());
        if let Some(jh) = env_util::detect_java_home() {
            c.env("JAVA_HOME", jh);
        }
        let status = c.status().expect("kotlinc should run");
        assert!(status.success(), "kotlinc failed");

        let port = find_free_port().unwrap();
        let mut child = Command::new(java_bin)
            .arg(format!(
                "-agentlib:jdwp=transport=dt_socket,server=y,suspend=y,address=127.0.0.1:{port}"
            ))
            .arg("-jar")
            .arg(&jar_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("java should spawn");

        let (client, rx) = connect_jdwp_with_retry(&format!("127.0.0.1:{port}")).unwrap();
        let bps = vec![BreakpointSpec {
            file: main_kt.to_string_lossy().to_string(),
            line: bp_line,
        }];

        let mut hit_bp = false;
        let mut saw_urgent_count = false;
        let mut stepped_line = 0usize;

        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        while std::time::Instant::now() < deadline {
            let Ok(batch) = rx.recv_timeout(Duration::from_secs(4)) else {
                break;
            };
            let mut finished = false;
            for evt in batch.events {
                match evt {
                    JdwpEvent::VmStart { .. } => {
                        let _ = client.set_class_prepare_request(CLASS_PREPARE_EXCLUDES);
                        let _ = client.resume_vm();
                    }
                    JdwpEvent::ClassPrepare {
                        ref_type_tag,
                        type_id,
                        signature,
                        ..
                    } => {
                        if ref_type_tag == 1 {
                            let _ = install_breakpoints_on_class(
                                &client, &kt_files, &bps, type_id, &signature,
                            );
                        }
                        let _ = client.resume_vm();
                    }
                    JdwpEvent::Breakpoint {
                        thread_id,
                        location,
                        ..
                    } => {
                        hit_bp = true;
                        let frames = collect_stack_frames(&client, &kt_files, thread_id);
                        assert!(!frames.is_empty(), "raw frames error: {:?}", client.thread_frames(thread_id, 0, -1));
                        assert_eq!(frames[0].line, bp_line);
                        assert_eq!(frames[0].method_name, "main");
                        let vars = collect_frame_variables(
                            &client,
                            thread_id,
                            frames[0].frame_id,
                            &location,
                        );
                        saw_urgent_count = vars
                            .iter()
                            .any(|v| v.name == "urgentCount" && v.value == "2");
                        let _ = client.set_step_request(thread_id, STEP_DEPTH_OVER);
                        let _ = client.resume_vm();
                    }
                    JdwpEvent::SingleStep {
                        request_id,
                        thread_id,
                        ..
                    } => {
                        let _ = client.clear_event_request(EVENT_SINGLE_STEP, request_id);
                        let frames = collect_stack_frames(&client, &kt_files, thread_id);
                        if let Some(top) = frames.first() {
                            stepped_line = top.line;
                        }
                        let _ = client.resume_vm();
                    }
                    JdwpEvent::VmDeath | JdwpEvent::VmDisconnect => {
                        finished = true;
                    }
                }
            }
            if finished {
                break;
            }
        }

        let _ = child.wait();
        let _ = std::fs::remove_file(&jar_path);

        assert!(hit_bp, "expected breakpoint at line {bp_line} to be hit");
        assert!(saw_urgent_count, "expected local variable urgentCount == 2");
        assert!(
            stepped_line > bp_line,
            "expected step over to advance past line {bp_line}, got {stepped_line}"
        );
    }
}
