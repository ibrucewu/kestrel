use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ignore::WalkBuilder;
use regex::Regex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::env_util;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectKind {
    Gradle,
    Maven,
    KotlinStandalone,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunTarget {
    pub id: String,
    pub label: String,
    pub kind: ProjectKind,
    pub description: String,
    pub command_preview: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectRunInfo {
    pub project_kind: ProjectKind,
    pub targets: Vec<RunTarget>,
    pub default_target_id: Option<String>,
    pub kotlinc_available: bool,
    pub gradle_available: bool,
    pub java_home: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildDiagnostic {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
struct RunnerOutputPayload {
    run_id: u64,
    stream: String,
    text: String,
    diagnostic: Option<BuildDiagnostic>,
}

#[derive(Debug, Clone, Serialize)]
struct RunnerFinishedPayload {
    run_id: u64,
    exit_code: i32,
    duration_ms: u64,
    success: bool,
    diagnostics: Vec<BuildDiagnostic>,
}

struct ActiveRun {
    child: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
}

pub struct RunnerManager {
    active: Mutex<Option<ActiveRun>>,
    next_run_id: AtomicU64,
}

impl RunnerManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
            next_run_id: AtomicU64::new(1),
        }
    }

    fn cancel_current(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(run) = guard.take() {
                run.cancelled.store(true, Ordering::SeqCst);
                if let Ok(mut child_guard) = run.child.lock() {
                    if let Some(mut child) = child_guard.take() {
                        let _ = child.kill();
                    }
                }
            }
        }
    }
}

impl Default for RunnerManager {
    fn default() -> Self {
        Self::new()
    }
}

fn normalize_diag_path(raw: &str, workspace_root: &str) -> String {
    let stripped = raw.strip_prefix("file://").unwrap_or(raw).trim();
    let path = Path::new(stripped);
    if path.is_absolute() {
        stripped.to_string()
    } else {
        Path::new(workspace_root)
            .join(path)
            .to_string_lossy()
            .to_string()
    }
}

pub fn parse_diagnostic_line(line: &str, workspace_root: &str) -> Option<BuildDiagnostic> {
    static KOTLINC_2_RE: OnceLock<Regex> = OnceLock::new();
    static KOTLINC_LEGACY_RE: OnceLock<Regex> = OnceLock::new();
    static GENERIC_COLON_RE: OnceLock<Regex> = OnceLock::new();

    // e: file:///abs/path/Foo.kt:12:5 Unresolved reference...
    let re_v2 = KOTLINC_2_RE.get_or_init(|| {
        Regex::new(r"^(e|w):\s+((?:file://)?[^:\r\n]+\.(?:kt|kts|java)):(\d+):(\d+)\s+(.+)$")
            .unwrap()
    });
    if let Some(caps) = re_v2.captures(line.trim()) {
        let severity = if &caps[1] == "w" { "warning" } else { "error" };
        return Some(BuildDiagnostic {
            file: normalize_diag_path(&caps[2], workspace_root),
            line: caps[3].parse().unwrap_or(1),
            column: caps[4].parse().unwrap_or(1),
            severity: severity.to_string(),
            message: caps[5].trim().to_string(),
        });
    }

    // e: /abs/path/Foo.kt: (12, 5): Message
    let re_legacy = KOTLINC_LEGACY_RE.get_or_init(|| {
        Regex::new(r"^(e|w):\s+((?:file://)?[^:\r\n]+\.(?:kt|kts|java)):\s*\((\d+),\s*(\d+)\):\s*(.+)$")
            .unwrap()
    });
    if let Some(caps) = re_legacy.captures(line.trim()) {
        let severity = if &caps[1] == "w" { "warning" } else { "error" };
        return Some(BuildDiagnostic {
            file: normalize_diag_path(&caps[2], workspace_root),
            line: caps[3].parse().unwrap_or(1),
            column: caps[4].parse().unwrap_or(1),
            severity: severity.to_string(),
            message: caps[5].trim().to_string(),
        });
    }

    // /abs/path/Foo.kt:12:5: error: message
    let re_generic = GENERIC_COLON_RE.get_or_init(|| {
        Regex::new(r"^((?:file://)?[^:\r\n]+\.(?:kt|kts|java)):(\d+):(\d+):\s*(error|warning):\s*(.+)$")
            .unwrap()
    });
    if let Some(caps) = re_generic.captures(line.trim()) {
        return Some(BuildDiagnostic {
            file: normalize_diag_path(&caps[1], workspace_root),
            line: caps[2].parse().unwrap_or(1),
            column: caps[3].parse().unwrap_or(1),
            severity: caps[4].to_string(),
            message: caps[5].trim().to_string(),
        });
    }

    None
}

fn collect_kotlin_sources(root: &Path) -> Vec<PathBuf> {
    let preferred = root.join("src/main/kotlin");
    let scan_root = if preferred.is_dir() {
        preferred
    } else {
        root.to_path_buf()
    };

    let mut files = Vec::new();
    let walker = WalkBuilder::new(&scan_root)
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

fn configure_command(cmd: &mut Command, cwd: &Path) {
    cmd.current_dir(cwd)
        .env("PATH", env_util::augmented_path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(java_home) = env_util::detect_java_home() {
        cmd.env("JAVA_HOME", java_home);
    }
}

fn stream_command(
    mut cmd: Command,
    app: &AppHandle,
    run_id: u64,
    workspace_root: &str,
    child_slot: &Arc<Mutex<Option<Child>>>,
    diagnostics: &Arc<Mutex<Vec<BuildDiagnostic>>>,
) -> Result<i32, AppError> {
    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    {
        let mut slot = child_slot
            .lock()
            .map_err(|_| AppError::ParseError("运行器状态锁异常".to_string()))?;
        *slot = Some(child);
    }

    let spawn_pipe = |pipe: Option<Box<dyn std::io::Read + Send>>, stream_name: &'static str| {
        let app_c = app.clone();
        let ws = workspace_root.to_string();
        let diags = Arc::clone(diagnostics);
        thread::spawn(move || {
            let Some(reader_src) = pipe else { return };
            let reader = BufReader::new(reader_src);
            for line in reader.lines().map_while(Result::ok) {
                let diag = parse_diagnostic_line(&line, &ws);
                if let Some(ref d) = diag {
                    if let Ok(mut guard) = diags.lock() {
                        guard.push(d.clone());
                    }
                }
                let _ = app_c.emit(
                    "runner-output",
                    RunnerOutputPayload {
                        run_id,
                        stream: stream_name.to_string(),
                        text: line,
                        diagnostic: diag,
                    },
                );
            }
        })
    };

    let t_out = spawn_pipe(stdout.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), "stdout");
    let t_err = spawn_pipe(stderr.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), "stderr");

    let exit_code = loop {
        let status = {
            let mut slot = child_slot
                .lock()
                .map_err(|_| AppError::ParseError("运行器状态锁异常".to_string()))?;
            match slot.as_mut() {
                Some(child) => child.try_wait()?,
                None => break -1,
            }
        };
        if let Some(done) = status {
            if let Ok(mut slot) = child_slot.lock() {
                *slot = None;
            }
            break done.code().unwrap_or(-1);
        }
        thread::sleep(std::time::Duration::from_millis(25));
    };

    let _ = t_out.join();
    let _ = t_err.join();
    Ok(exit_code)
}

#[tauri::command]
pub fn detect_project_targets(
    workspace_path: String,
    active_file: Option<String>,
) -> Result<ProjectRunInfo, AppError> {
    let root = PathBuf::from(&workspace_path);
    if !root.exists() || !root.is_dir() {
        return Err(AppError::InvalidPath(format!("目录不存在: {workspace_path}")));
    }

    let has_gradlew = root.join("gradlew").is_file();
    let has_gradle_build = root.join("build.gradle.kts").is_file() || root.join("build.gradle").is_file();
    let has_pom = root.join("pom.xml").is_file();
    let has_mvnw = root.join("mvnw").is_file();

    let kotlinc_available = env_util::find_executable("kotlinc").is_some();
    let system_gradle = env_util::find_executable("gradle").is_some();
    let gradle_available = has_gradlew || system_gradle;
    let java_home = env_util::detect_java_home();

    let project_kind = if has_gradle_build {
        ProjectKind::Gradle
    } else if has_pom {
        ProjectKind::Maven
    } else {
        ProjectKind::KotlinStandalone
    };

    let mut targets: Vec<RunTarget> = Vec::new();
    let kt_files = collect_kotlin_sources(&root);

    if !kt_files.is_empty() && kotlinc_available {
        targets.push(RunTarget {
            id: "kotlin-project".to_string(),
            label: "运行 Kotlin 项目".to_string(),
            kind: ProjectKind::KotlinStandalone,
            description: format!("使用 kotlinc 快速编译并运行 {} 个 .kt 源文件", kt_files.len()),
            command_preview: "kotlinc src/main/kotlin/**/*.kt -include-runtime -d app.jar && java -jar app.jar".to_string(),
        });
    }

    if let Some(file) = active_file.as_deref() {
        if file.ends_with(".kt") && kotlinc_available {
            let name = Path::new(file)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file.kt");
            targets.push(RunTarget {
                id: "kotlin-file".to_string(),
                label: format!("运行 {name}"),
                kind: ProjectKind::KotlinStandalone,
                description: format!("单独编译并运行当前文件 {name}"),
                command_preview: format!("kotlinc {name} -include-runtime -d tmp.jar && java -jar tmp.jar"),
            });
        }
    }

    if has_gradle_build && gradle_available {
        let runner_cmd = if has_gradlew { "./gradlew" } else { "gradle" };
        targets.push(RunTarget {
            id: "gradle-run".to_string(),
            label: "Gradle: run".to_string(),
            kind: ProjectKind::Gradle,
            description: "执行 Gradle application run 任务".to_string(),
            command_preview: format!("{runner_cmd} run --console=plain"),
        });
        targets.push(RunTarget {
            id: "gradle-build".to_string(),
            label: "Gradle: build".to_string(),
            kind: ProjectKind::Gradle,
            description: "编译、打包并执行测试".to_string(),
            command_preview: format!("{runner_cmd} build --console=plain"),
        });
        targets.push(RunTarget {
            id: "gradle-test".to_string(),
            label: "Gradle: test".to_string(),
            kind: ProjectKind::Gradle,
            description: "运行 Gradle 单元测试".to_string(),
            command_preview: format!("{runner_cmd} test --console=plain"),
        });
    }

    if has_pom && (has_mvnw || env_util::find_executable("mvn").is_some()) {
        let mvn_cmd = if has_mvnw { "./mvnw" } else { "mvn" };
        targets.push(RunTarget {
            id: "maven-compile".to_string(),
            label: "Maven: compile".to_string(),
            kind: ProjectKind::Maven,
            description: "编译 Maven 项目".to_string(),
            command_preview: format!("{mvn_cmd} compile"),
        });
    }

    let default_target_id = if has_gradlew && has_gradle_build {
        targets
            .iter()
            .find(|t| t.id == "gradle-run")
            .or_else(|| targets.first())
            .map(|t| t.id.clone())
    } else {
        targets
            .iter()
            .find(|t| t.id == "kotlin-project")
            .or_else(|| targets.first())
            .map(|t| t.id.clone())
    };

    Ok(ProjectRunInfo {
        project_kind,
        targets,
        default_target_id,
        kotlinc_available,
        gradle_available,
        java_home,
    })
}

fn emit_system(app: &AppHandle, run_id: u64, text: impl Into<String>) {
    let _ = app.emit(
        "runner-output",
        RunnerOutputPayload {
            run_id,
            stream: "system".to_string(),
            text: text.into(),
            diagnostic: None,
        },
    );
}

#[tauri::command]
pub fn run_target(
    app: AppHandle,
    state: State<'_, RunnerManager>,
    workspace_path: String,
    target_id: String,
    active_file: Option<String>,
) -> Result<u64, AppError> {
    state.cancel_current();

    let run_id = state.next_run_id.fetch_add(1, Ordering::Relaxed);
    let child_slot = Arc::new(Mutex::new(None));
    let cancelled = Arc::new(AtomicBool::new(false));
    let diagnostics = Arc::new(Mutex::new(Vec::<BuildDiagnostic>::new()));

    {
        let mut guard = state
            .active
            .lock()
            .map_err(|_| AppError::ParseError("运行器状态锁异常".to_string()))?;
        *guard = Some(ActiveRun {
            child: Arc::clone(&child_slot),
            cancelled: Arc::clone(&cancelled),
        });
    }

    thread::spawn(move || {
        let start = Instant::now();
        let root = PathBuf::from(&workspace_path);

        let result_code = match target_id.as_str() {
            "kotlin-project" | "kotlin-file" => {
                match env_util::find_executable("kotlinc") {
                    None => {
                        emit_system(&app, run_id, "错误：未找到 kotlinc 编译器");
                        -1
                    }
                    Some(kotlinc) => {
                        let sources = if target_id == "kotlin-file" {
                            active_file
                                .map(|f| vec![PathBuf::from(f)])
                                .unwrap_or_default()
                        } else {
                            collect_kotlin_sources(&root)
                        };

                        if sources.is_empty() {
                            emit_system(&app, run_id, "未找到可编译的 .kt 源文件");
                            -1
                        } else {
                            let nanos = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_nanos())
                                .unwrap_or(0);
                            let jar_path = std::env::temp_dir().join(format!("kestrel_run_{run_id}_{nanos}.jar"));

                            emit_system(
                                &app,
                                run_id,
                                format!("▸ 编译 {} 个 Kotlin 文件...", sources.len()),
                            );

                            let mut compile_cmd = Command::new(&kotlinc);
                            for src in &sources {
                                compile_cmd.arg(src);
                            }
                            compile_cmd.arg("-include-runtime").arg("-d").arg(&jar_path);
                            configure_command(&mut compile_cmd, &root);

                            let compile_code = stream_command(
                                compile_cmd,
                                &app,
                                run_id,
                                &workspace_path,
                                &child_slot,
                                &diagnostics,
                            )
                            .unwrap_or(-1);

                            if cancelled.load(Ordering::SeqCst) {
                                let _ = std::fs::remove_file(&jar_path);
                                emit_system(&app, run_id, "■ 已终止执行");
                                -1
                            } else if compile_code != 0 {
                                let _ = std::fs::remove_file(&jar_path);
                                compile_code
                            } else {
                                let java_bin = env_util::detect_java_home()
                                    .map(|jh| PathBuf::from(jh).join("bin/java"))
                                    .filter(|p| p.is_file())
                                    .or_else(|| env_util::find_executable("java"))
                                    .unwrap_or_else(|| PathBuf::from("java"));

                                emit_system(&app, run_id, "▸ 编译成功，正在运行...");
                                let mut run_cmd = Command::new(java_bin);
                                run_cmd.arg("-jar").arg(&jar_path);
                                configure_command(&mut run_cmd, &root);

                                let run_code = stream_command(
                                    run_cmd,
                                    &app,
                                    run_id,
                                    &workspace_path,
                                    &child_slot,
                                    &diagnostics,
                                )
                                .unwrap_or(-1);

                                let _ = std::fs::remove_file(&jar_path);
                                run_code
                            }
                        }
                    }
                }
            }
            "gradle-run" | "gradle-build" | "gradle-test" => {
                let task = target_id.strip_prefix("gradle-").unwrap_or("build");
                let gradlew = root.join("gradlew");
                let bin = if gradlew.is_file() {
                    gradlew
                } else if let Some(g) = env_util::find_executable("gradle") {
                    g
                } else {
                    emit_system(&app, run_id, "错误：未找到 ./gradlew 或全局 gradle");
                    PathBuf::new()
                };

                if bin.as_os_str().is_empty() {
                    -1
                } else {
                    emit_system(&app, run_id, format!("▸ 执行 {} {task} --console=plain", bin.display()));
                    let mut cmd = Command::new(bin);
                    cmd.arg(task).arg("--console=plain");
                    configure_command(&mut cmd, &root);
                    stream_command(cmd, &app, run_id, &workspace_path, &child_slot, &diagnostics)
                        .unwrap_or(-1)
                }
            }
            "maven-compile" => {
                let mvnw = root.join("mvnw");
                let bin = if mvnw.is_file() {
                    mvnw
                } else {
                    env_util::find_executable("mvn").unwrap_or_else(|| PathBuf::from("mvn"))
                };
                emit_system(&app, run_id, format!("▸ 执行 {} compile", bin.display()));
                let mut cmd = Command::new(bin);
                cmd.arg("compile");
                configure_command(&mut cmd, &root);
                stream_command(cmd, &app, run_id, &workspace_path, &child_slot, &diagnostics)
                    .unwrap_or(-1)
            }
            other => {
                emit_system(&app, run_id, format!("未知的运行目标: {other}"));
                -1
            }
        };

        let final_diags = diagnostics
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let duration_ms = start.elapsed().as_millis() as u64;
        let success = result_code == 0 && !cancelled.load(Ordering::SeqCst);

        let _ = app.emit(
            "runner-finished",
            RunnerFinishedPayload {
                run_id,
                exit_code: result_code,
                duration_ms,
                success,
                diagnostics: final_diags,
            },
        );
    });

    Ok(run_id)
}

#[tauri::command]
pub fn stop_run(state: State<'_, RunnerManager>) -> Result<(), AppError> {
    state.cancel_current();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_kotlinc_diagnostics() {
        let ws = "/tmp/demo";

        let line_v2 = "e: file:///tmp/demo/src/Main.kt:12:5 Unresolved reference 'foo'.";
        let d1 = parse_diagnostic_line(line_v2, ws).expect("should parse kotlinc 2.x error");
        assert_eq!(d1.severity, "error");
        assert_eq!(d1.file, "/tmp/demo/src/Main.kt");
        assert_eq!(d1.line, 12);
        assert_eq!(d1.column, 5);
        assert!(d1.message.contains("Unresolved reference"));

        let line_warn = "w: file:///tmp/demo/src/Models.kt:4:9 Variable 'x' is never used";
        let d2 = parse_diagnostic_line(line_warn, ws).expect("should parse warning");
        assert_eq!(d2.severity, "warning");
        assert_eq!(d2.line, 4);

        let line_generic = "src/Main.kt:7:3: error: expecting '}'";
        let d3 = parse_diagnostic_line(line_generic, ws).expect("should parse generic format");
        assert_eq!(d3.file, "/tmp/demo/src/Main.kt");
        assert_eq!(d3.line, 7);
        assert_eq!(d3.column, 3);

        assert!(parse_diagnostic_line("Kestrel Kotlin Demo 启动", ws).is_none());
    }

    #[test]
    fn test_detect_sample_project_targets() {
        let sample_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("sample-kotlin-project");
        let info = detect_project_targets(sample_dir.to_string_lossy().to_string(), None).unwrap();
        assert_eq!(info.project_kind, ProjectKind::Gradle);
        if info.kotlinc_available {
            assert!(info.targets.iter().any(|t| t.id == "kotlin-project"));
        }
    }
}
