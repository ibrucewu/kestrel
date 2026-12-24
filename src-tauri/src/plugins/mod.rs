use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::env_util;
use crate::error::AppError;
use crate::session;

pub const PROTOCOL_VERSION: &str = "1.0";
const STDIO_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCommandContribution {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub shortcut: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSnippetContribution {
    pub prefix: String,
    pub label: String,
    pub body: String,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginContributes {
    #[serde(default)]
    pub commands: Vec<PluginCommandContribution>,
    #[serde(default)]
    pub snippets: Vec<PluginSnippetContribution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_protocol")]
    pub protocol_version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_runtime")]
    pub runtime: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub executable: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub contributes: PluginContributes,
}

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_protocol() -> String {
    PROTOCOL_VERSION.to_string()
}

fn default_runtime() -> String {
    "js".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,
    pub scope: String,
    pub plugin_dir: String,
    pub entry_path: Option<String>,
    pub entry_code: Option<String>,
    pub enabled: bool,
    pub load_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StdioPanelItem {
    pub label: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub line: Option<usize>,
    #[serde(default)]
    pub column: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StdioStatusBarItem {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StdioPluginResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub toast: Option<String>,
    #[serde(default)]
    pub toast_kind: Option<String>,
    #[serde(default)]
    pub replace_content: Option<String>,
    #[serde(default)]
    pub insert_text: Option<String>,
    #[serde(default)]
    pub panel_title: Option<String>,
    #[serde(default)]
    pub panel_items: Option<Vec<StdioPanelItem>>,
    #[serde(default)]
    pub status_bar: Option<StdioStatusBarItem>,
}

fn global_plugins_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("plugins")
}

fn config_file_path(base_dir: &Path) -> PathBuf {
    base_dir.join("plugins-config.json")
}

fn load_enabled_map(base_dir: &Path) -> HashMap<String, bool> {
    let Ok(text) = fs::read_to_string(config_file_path(base_dir)) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_enabled_map(base_dir: &Path, map: &HashMap<String, bool>) -> Result<(), AppError> {
    fs::create_dir_all(base_dir)?;
    let json = serde_json::to_string_pretty(map)
        .map_err(|e| AppError::ParseError(format!("序列化插件配置失败: {e}")))?;
    fs::write(config_file_path(base_dir), json)?;
    Ok(())
}

fn slugify_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(AppError::InvalidPath(format!("非法的插件名称: {raw}")));
    }
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_dash = false;
        } else if (ch == '-' || ch == '_' || ch == ' ' || ch == '.') && !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        return Err(AppError::InvalidPath(format!("插件名称需包含字母或数字: {raw}")));
    }
    Ok(slug)
}

fn safe_relative_entry(rel: &str) -> Result<PathBuf, AppError> {
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(AppError::InvalidPath(format!("入口路径必须是相对路径: {rel}")));
    }
    for comp in p.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(AppError::InvalidPath(format!("非法的入口路径: {rel}"))),
        }
    }
    Ok(p.to_path_buf())
}

fn ensure_seed_kotlin_toolkit(base_dir: &Path) {
    let seed_dir = global_plugins_dir(base_dir).join("kotlin-toolkit");
    if seed_dir.exists() {
        return;
    }
    if fs::create_dir_all(&seed_dir).is_err() {
        return;
    }

    let manifest = json!({
        "id": "com.kestrel.kotlin-toolkit",
        "name": "Kotlin Toolkit",
        "version": "1.0.0",
        "protocolVersion": "1.0",
        "description": "官方示例插件：Kotlin 代码片段、TODO/FIXME 扫描与文件统计",
        "author": "Kestrel Team",
        "runtime": "js",
        "entry": "main.js",
        "permissions": [
            "editor:read",
            "editor:write",
            "ui:command",
            "ui:statusbar",
            "ui:panel",
            "ui:toast",
            "completion:provide"
        ],
        "contributes": {
            "commands": [
                {
                    "id": "kotlin-toolkit.scanTodos",
                    "title": "Kotlin Toolkit: 扫描 TODO / FIXME",
                    "description": "扫描当前文件内的 TODO / FIXME 注释并支持点击跳转"
                },
                {
                    "id": "kotlin-toolkit.insertDataClass",
                    "title": "Kotlin Toolkit: 插入 data class 模板",
                    "description": "在当前光标处插入标准 Kotlin data class 定义"
                },
                {
                    "id": "kotlin-toolkit.countStats",
                    "title": "Kotlin Toolkit: 统计当前文件信息",
                    "description": "统计行数、单词数与字符数"
                }
            ],
            "snippets": [
                {
                    "prefix": "dclass",
                    "label": "dclass",
                    "detail": "Kotlin Toolkit 片段 · data class",
                    "body": "data class Model(\n    val id: String,\n    val name: String,\n)"
                },
                {
                    "prefix": "sclass",
                    "label": "sclass",
                    "detail": "Kotlin Toolkit 片段 · sealed interface",
                    "body": "sealed interface ResultState {\n    data object Loading : ResultState\n    data class Success(val data: String) : ResultState\n    data class Error(val message: String) : ResultState\n}"
                },
                {
                    "prefix": "mainf",
                    "label": "mainf",
                    "detail": "Kotlin Toolkit 片段 · fun main()",
                    "body": "fun main() {\n    println(\"Hello, Kestrel!\")\n}"
                },
                {
                    "prefix": "coro",
                    "label": "coro",
                    "detail": "Kotlin Toolkit 片段 · suspend fun",
                    "body": "suspend fun fetchData(): String {\n    return \"ok\"\n}"
                },
                {
                    "prefix": "tryc",
                    "label": "tryc",
                    "detail": "Kotlin Toolkit 片段 · try / catch",
                    "body": "try {\n    // TODO\n} catch (e: Exception) {\n    println(e.message)\n}"
                }
            ]
        }
    });

    let main_js = r#"function scanDocumentTodos(api) {
  const doc = api.editor.getActiveDocument();
  if (!doc) {
    api.ui.showToast("请先打开一个文件", "info");
    return;
  }
  const lines = doc.content.split(/\r?\n/);
  const items = [];
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/\b(TODO|FIXME|HACK)\b[:\s]*(.*)/i);
    if (m) {
      items.push({
        label: `${m[1].toUpperCase()}: ${m[2].trim() || "(无说明)"}`,
        detail: `${doc.name}:${i + 1}`,
        path: doc.path,
        line: i + 1,
        column: (m.index || 0) + 1,
      });
    }
  }
  api.ui.setStatusBarItem({
    id: "todo-count",
    text: `TODO: ${items.length}`,
    tooltip: "点击重新扫描 TODO / FIXME",
    command: "kotlin-toolkit.scanTodos",
  });
  api.ui.showPanel("TODO / FIXME 扫描结果", items);
  api.ui.showToast(`发现 ${items.length} 处标记`, items.length > 0 ? "info" : "success");
}

function activate(api) {
  api.commands.register("kotlin-toolkit.scanTodos", () => scanDocumentTodos(api), {
    title: "Kotlin Toolkit: 扫描 TODO / FIXME",
    description: "扫描当前文件中的 TODO/FIXME/HACK 标记",
  });

  api.commands.register("kotlin-toolkit.insertDataClass", () => {
    const doc = api.editor.getActiveDocument();
    if (!doc) {
      api.ui.showToast("请先打开一个 Kotlin 文件", "info");
      return;
    }
    api.editor.insertText("\ndata class NewModel(\n    val id: String,\n    val name: String,\n)\n");
    api.ui.showToast("已插入 data class 模板", "success");
  }, {
    title: "Kotlin Toolkit: 插入 data class 模板",
    description: "在光标处插入 data class",
  });

  api.commands.register("kotlin-toolkit.countStats", () => {
    const doc = api.editor.getActiveDocument();
    if (!doc) {
      api.ui.showToast("请先打开一个文件", "info");
      return;
    }
    const lines = doc.content.split(/\r?\n/).length;
    const words = doc.content.trim() ? doc.content.trim().split(/\s+/).length : 0;
    const chars = doc.content.length;
    api.ui.showToast(`${doc.name}: ${lines} 行 · ${words} 词 · ${chars} 字符`, "info");
  }, {
    title: "Kotlin Toolkit: 统计当前文件信息",
    description: "统计当前文件行数、单词与字符数",
  });

  // Update TODO badge softly when switching files or saving
  const refreshBadge = () => {
    const doc = api.editor.getActiveDocument();
    if (!doc) {
      api.ui.setStatusBarItem({ id: "todo-count", text: "" });
      return;
    }
    const count = (doc.content.match(/\b(TODO|FIXME|HACK)\b/gi) || []).length;
    api.ui.setStatusBarItem({
      id: "todo-count",
      text: count > 0 ? `TODO: ${count}` : "",
      tooltip: "点击扫描 TODO / FIXME",
      command: "kotlin-toolkit.scanTodos",
    });
  };
  api.editor.onDidSave(() => refreshBadge());
  api.editor.onDidChangeActiveDocument(() => refreshBadge());
  refreshBadge();
}

function deactivate() {}
"#;

    let readme = "# Kotlin Toolkit (Kestrel 示例插件)\n\n演示了 `kestrel.plugin/v1` 协议的常用能力：\n- 代码片段补全：`dclass` / `sclass` / `mainf` / `coro` / `tryc`\n- 命令面板与状态栏徽章：`TODO / FIXME` 扫描\n- 编辑器文本插入与文件统计\n";

    let _ = fs::write(
        seed_dir.join("plugin.json"),
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    );
    let _ = fs::write(seed_dir.join("main.js"), main_js);
    let _ = fs::write(seed_dir.join("README.md"), readme);
}

fn load_plugin_from_dir(dir: &Path, scope: &str, enabled_map: &HashMap<String, bool>) -> Option<LoadedPlugin> {
    let manifest_path = dir.join("plugin.json");
    if !manifest_path.is_file() {
        return None;
    }
    let manifest_text = fs::read_to_string(&manifest_path).ok()?;
    let manifest: PluginManifest = match serde_json::from_str(&manifest_text) {
        Ok(m) => m,
        Err(err) => {
            let folder_name = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();
            return Some(LoadedPlugin {
                manifest: PluginManifest {
                    id: format!("invalid.{folder_name}"),
                    name: folder_name,
                    version: "0.0.0".to_string(),
                    protocol_version: PROTOCOL_VERSION.to_string(),
                    description: "plugin.json 解析失败".to_string(),
                    author: String::new(),
                    runtime: "js".to_string(),
                    entry: None,
                    executable: Vec::new(),
                    permissions: Vec::new(),
                    contributes: PluginContributes::default(),
                },
                scope: scope.to_string(),
                plugin_dir: dir.to_string_lossy().to_string(),
                entry_path: None,
                entry_code: None,
                enabled: false,
                load_error: Some(format!("解析 plugin.json 失败: {err}")),
            });
        }
    };

    let enabled = enabled_map.get(&manifest.id).copied().unwrap_or(true);
    let mut entry_path = None;
    let mut entry_code = None;
    let mut load_error = None;

    if manifest.runtime == "js" {
        let rel = manifest.entry.as_deref().unwrap_or("main.js");
        match safe_relative_entry(rel) {
            Ok(safe_rel) => {
                let full_entry = dir.join(safe_rel);
                if full_entry.is_file() {
                    entry_path = Some(full_entry.to_string_lossy().to_string());
                    match fs::read_to_string(&full_entry) {
                        Ok(code) => entry_code = Some(code),
                        Err(e) => load_error = Some(format!("读取入口文件失败: {e}")),
                    }
                } else {
                    load_error = Some(format!("入口文件不存在: {rel}"));
                }
            }
            Err(e) => load_error = Some(e.to_string()),
        }
    } else if manifest.runtime == "stdio" {
        if manifest.executable.is_empty() {
            load_error = Some("stdio 插件必须在 plugin.json 中声明 executable".to_string());
        } else {
            entry_path = manifest.executable.get(1).or_else(|| manifest.executable.first()).map(|arg| {
                let p = dir.join(arg);
                if p.is_file() {
                    p.to_string_lossy().to_string()
                } else {
                    arg.clone()
                }
            });
        }
    }

    Some(LoadedPlugin {
        manifest,
        scope: scope.to_string(),
        plugin_dir: dir.to_string_lossy().to_string(),
        entry_path,
        entry_code,
        enabled,
        load_error,
    })
}

fn scan_plugins_dir(dir: &Path, scope: &str, enabled_map: &HashMap<String, bool>, out: &mut Vec<LoadedPlugin>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    paths.sort();
    for p in paths {
        if let Some(plugin) = load_plugin_from_dir(&p, scope, enabled_map) {
            out.push(plugin);
        }
    }
}

fn list_plugins_in(base_dir: &Path, workspace_path: Option<&str>) -> Vec<LoadedPlugin> {
    ensure_seed_kotlin_toolkit(base_dir);
    let enabled_map = load_enabled_map(base_dir);
    let mut plugins = Vec::new();

    scan_plugins_dir(&global_plugins_dir(base_dir), "global", &enabled_map, &mut plugins);

    if let Some(ws) = workspace_path.filter(|s| !s.trim().is_empty()) {
        let ws_plugins_dir = Path::new(ws).join(".kestrel").join("plugins");
        scan_plugins_dir(&ws_plugins_dir, "workspace", &enabled_map, &mut plugins);
    }

    plugins
}

fn create_plugin_template_in(base_dir: &Path, name: &str) -> Result<LoadedPlugin, AppError> {
    let slug = slugify_name(name)?;
    let target_dir = global_plugins_dir(base_dir).join(&slug);
    if target_dir.exists() {
        return Err(AppError::InvalidPath(format!("插件目录已存在: {slug}")));
    }
    fs::create_dir_all(&target_dir)?;

    let plugin_id = format!("local.{slug}");
    let display_name = name.trim();
    let manifest = json!({
        "id": plugin_id,
        "name": display_name,
        "version": "0.1.0",
        "protocolVersion": PROTOCOL_VERSION,
        "description": format!("自定义 Kestrel 插件：{display_name}"),
        "author": "Developer",
        "runtime": "js",
        "entry": "main.js",
        "permissions": [
            "editor:read",
            "editor:write",
            "ui:command",
            "ui:toast",
            "ui:panel",
            "ui:statusbar"
        ],
        "contributes": {
            "commands": [
                {
                    "id": format!("{slug}.hello"),
                    "title": format!("{display_name}: Hello World"),
                    "description": "运行示例命令"
                }
            ],
            "snippets": []
        }
    });

    let main_js = format!(
        r#"function activate(api) {{
  api.commands.register("{slug}.hello", () => {{
    const doc = api.editor.getActiveDocument();
    const target = doc ? doc.name : "无活动文件";
    api.ui.showToast("{display_name} 已运行（当前： " + target + " ）", "success");
  }}, {{
    title: "{display_name}: Hello World",
    description: "运行示例命令",
  }});
}}

function deactivate() {{}}
"#
    );

    let readme = format!(
        "# {display_name}\n\n使用 Kestrel Plugin Protocol v{PROTOCOL_VERSION} 创建。\n\n- 修改 `plugin.json` 添加命令、代码片段或声明 `runtime: \"stdio\"`\n- 修改 `main.js` 实现 `activate(api)`\n- 保存后在侧边栏插件面板点击「重载」即可生效\n"
    );

    fs::write(
        target_dir.join("plugin.json"),
        serde_json::to_string_pretty(&manifest)
            .map_err(|e| AppError::ParseError(e.to_string()))?,
    )?;
    fs::write(target_dir.join("main.js"), main_js)?;
    fs::write(target_dir.join("README.md"), readme)?;

    let enabled_map = load_enabled_map(base_dir);
    load_plugin_from_dir(&target_dir, "global", &enabled_map)
        .ok_or_else(|| AppError::ParseError("创建插件模板后加载失败".to_string()))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), AppError> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), dest_path)?;
        }
    }
    Ok(())
}

fn install_plugin_from_dir_in(base_dir: &Path, source_dir: &str) -> Result<LoadedPlugin, AppError> {
    let src = Path::new(source_dir);
    if !src.is_dir() {
        return Err(AppError::InvalidPath(format!("插件目录不存在: {source_dir}")));
    }
    let manifest_path = src.join("plugin.json");
    if !manifest_path.is_file() {
        return Err(AppError::InvalidPath("所选目录缺少 plugin.json 清单文件".to_string()));
    }
    let text = fs::read_to_string(&manifest_path)?;
    let manifest: PluginManifest = serde_json::from_str(&text)
        .map_err(|e| AppError::ParseError(format!("plugin.json 格式错误: {e}")))?;
    let safe_id = slugify_name(&manifest.id)?;
    let dst = global_plugins_dir(base_dir).join(&safe_id);
    if dst.exists() {
        fs::remove_dir_all(&dst)?;
    }
    copy_dir_recursive(src, &dst)?;

    let enabled_map = load_enabled_map(base_dir);
    load_plugin_from_dir(&dst, "global", &enabled_map)
        .ok_or_else(|| AppError::ParseError("安装后加载插件失败".to_string()))
}

fn uninstall_plugin_in(base_dir: &Path, plugin_id: &str) -> Result<(), AppError> {
    let plugins_root = global_plugins_dir(base_dir);
    let canonical_root = fs::canonicalize(&plugins_root)
        .map_err(|_| AppError::InvalidPath("全局插件目录不存在".to_string()))?;

    let enabled_map = load_enabled_map(base_dir);
    let mut found_dir: Option<PathBuf> = None;
    if let Ok(entries) = fs::read_dir(&plugins_root) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                if let Some(p) = load_plugin_from_dir(&path, "global", &enabled_map) {
                    if p.manifest.id == plugin_id {
                        found_dir = Some(path);
                        break;
                    }
                }
            }
        }
    }

    let Some(dir) = found_dir else {
        return Err(AppError::InvalidPath(format!("未找到可卸载的全局插件: {plugin_id}")));
    };
    let canonical_target = fs::canonicalize(&dir)?;
    if !canonical_target.starts_with(&canonical_root) || canonical_target == canonical_root {
        return Err(AppError::InvalidPath("拒绝删除全局插件目录以外的路径".to_string()));
    }
    fs::remove_dir_all(canonical_target)?;
    Ok(())
}

fn run_stdio_plugin_command_in(
    base_dir: &Path,
    plugin_id: &str,
    workspace_path: Option<&str>,
    command_id: &str,
    payload: Value,
) -> Result<StdioPluginResponse, AppError> {
    let plugins = list_plugins_in(base_dir, workspace_path);
    let plugin = plugins
        .into_iter()
        .find(|p| p.manifest.id == plugin_id)
        .ok_or_else(|| AppError::InvalidPath(format!("未找到插件: {plugin_id}")))?;

    if !plugin.enabled {
        return Err(AppError::ParseError(format!("插件已禁用: {}", plugin.manifest.name)));
    }
    if plugin.manifest.runtime != "stdio" {
        return Err(AppError::ParseError(format!("插件不是 stdio 运行时: {}", plugin.manifest.runtime)));
    }
    let Some((prog, args)) = plugin.manifest.executable.split_first() else {
        return Err(AppError::ParseError("stdio 插件缺少 executable 配置".to_string()));
    };

    let req = json!({
        "protocolVersion": PROTOCOL_VERSION,
        "pluginId": plugin.manifest.id,
        "command": command_id,
        "workspacePath": workspace_path,
        "payload": payload,
    });
    let req_bytes = serde_json::to_vec(&req)
        .map_err(|e| AppError::ParseError(format!("序列化插件请求失败: {e}")))?;

    let mut cmd = Command::new(prog);
    cmd.args(args)
        .current_dir(&plugin.plugin_dir)
        .env("PATH", env_util::augmented_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::ParseError(format!("启动 stdio 插件失败 ({prog}): {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&req_bytes);
        let _ = stdin.flush();
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, rx) = mpsc::channel::<(Vec<u8>, Vec<u8>)>();

    thread::spawn(move || {
        let mut out_buf = Vec::new();
        let mut err_buf = Vec::new();
        if let Some(mut s) = stdout {
            let _ = s.read_to_end(&mut out_buf);
        }
        if let Some(mut e) = stderr {
            let _ = e.read_to_end(&mut err_buf);
        }
        let _ = tx.send((out_buf, err_buf));
    });

    let (out_buf, err_buf) = match rx.recv_timeout(Duration::from_secs(STDIO_TIMEOUT_SECS)) {
        Ok(data) => {
            let _ = child.wait();
            data
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AppError::ParseError(format!(
                "stdio 插件执行超时 (>{STDIO_TIMEOUT_SECS}s): {command_id}"
            )));
        }
    };

    let out_text = String::from_utf8_lossy(&out_buf).trim().to_string();
    let err_text = String::from_utf8_lossy(&err_buf).trim().to_string();

    if out_text.is_empty() {
        return Ok(StdioPluginResponse {
            ok: err_text.is_empty(),
            error: if err_text.is_empty() { None } else { Some(err_text) },
            ..Default::default()
        });
    }

    let mut resp: StdioPluginResponse = serde_json::from_str(&out_text).map_err(|e| {
        AppError::ParseError(format!(
            "stdio 插件输出不符合协议 JSON ({e}): {}",
            if !out_text.is_empty() { &out_text } else { &err_text }
        ))
    })?;
    if resp.error.is_none() && !err_text.is_empty() && !resp.ok {
        resp.error = Some(err_text);
    }
    Ok(resp)
}

#[tauri::command]
pub fn list_plugins(workspace_path: Option<String>) -> Result<Vec<LoadedPlugin>, AppError> {
    Ok(list_plugins_in(&session::kestrel_home_dir(), workspace_path.as_deref()))
}

#[tauri::command]
pub fn set_plugin_enabled(plugin_id: String, enabled: bool) -> Result<(), AppError> {
    let base = session::kestrel_home_dir();
    let mut map = load_enabled_map(&base);
    map.insert(plugin_id, enabled);
    save_enabled_map(&base, &map)
}

#[tauri::command]
pub fn create_plugin_template(name: String) -> Result<LoadedPlugin, AppError> {
    create_plugin_template_in(&session::kestrel_home_dir(), &name)
}

#[tauri::command]
pub fn install_plugin_from_dir(source_dir: String) -> Result<LoadedPlugin, AppError> {
    install_plugin_from_dir_in(&session::kestrel_home_dir(), &source_dir)
}

#[tauri::command]
pub fn uninstall_plugin(plugin_id: String) -> Result<(), AppError> {
    uninstall_plugin_in(&session::kestrel_home_dir(), &plugin_id)
}

#[tauri::command]
pub fn run_stdio_plugin_command(
    plugin_id: String,
    workspace_path: Option<String>,
    command_id: String,
    payload: Value,
) -> Result<StdioPluginResponse, AppError> {
    run_stdio_plugin_command_in(
        &session::kestrel_home_dir(),
        &plugin_id,
        workspace_path.as_deref(),
        &command_id,
        payload,
    )
}

#[tauri::command]
pub fn get_plugins_dir() -> Result<String, AppError> {
    let dir = global_plugins_dir(&session::kestrel_home_dir());
    fs::create_dir_all(&dir)?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn get_plugin_protocol_doc_path() -> Option<String> {
    let mut candidates = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|p| p.join("docs/PLUGIN_PROTOCOL.md"))
            .unwrap_or_default(),
        PathBuf::from("docs/PLUGIN_PROTOCOL.md"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(6) {
            candidates.push(anc.join("docs/PLUGIN_PROTOCOL.md"));
        }
    }
    for cand in candidates {
        if cand.is_file() {
            return Some(cand.to_string_lossy().to_string());
        }
    }
    None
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
        let dir = std::env::temp_dir().join(format!("kestrel_plugins_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_seed_plugin_and_template_and_uninstall() {
        let base = make_temp_dir("seed_template");
        let plugins = list_plugins_in(&base, None);
        assert!(plugins.iter().any(|p| p.manifest.id == "com.kestrel.kotlin-toolkit"));

        let created = create_plugin_template_in(&base, "My Helper").unwrap();
        assert_eq!(created.manifest.id, "local.my-helper");
        assert!(created.entry_code.unwrap_or_default().contains("activate"));

        // Path traversal rejected
        assert!(create_plugin_template_in(&base, "../evil").is_err());

        uninstall_plugin_in(&base, "local.my-helper").unwrap();
        let after = list_plugins_in(&base, None);
        assert!(!after.iter().any(|p| p.manifest.id == "local.my-helper"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_stdio_plugin_protocol_roundtrip() {
        let base = make_temp_dir("stdio");
        let pdir = global_plugins_dir(&base).join("echo-stdio");
        fs::create_dir_all(&pdir).unwrap();

        let manifest = json!({
            "id": "test.echo-stdio",
            "name": "Echo Stdio",
            "version": "1.0.0",
            "protocolVersion": "1.0",
            "description": "stdio test plugin",
            "author": "Test",
            "runtime": "stdio",
            "executable": ["python3", "plugin.py"],
            "permissions": ["ui:command", "ui:toast", "process:exec"],
            "contributes": {
                "commands": [
                    { "id": "echo.ping", "title": "Echo Ping" }
                ]
            }
        });
        fs::write(pdir.join("plugin.json"), serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
        fs::write(
            pdir.join("plugin.py"),
            r#"import json, sys
req = json.loads(sys.stdin.read())
resp = {
    "ok": True,
    "toast": f"pong:{req['command']}",
    "toastKind": "success",
    "panelTitle": "Echo",
    "panelItems": [{"label": req["protocolVersion"], "line": 1}]
}
print(json.dumps(resp))
"#,
        )
        .unwrap();

        let resp = run_stdio_plugin_command_in(
            &base,
            "test.echo-stdio",
            None,
            "echo.ping",
            json!({ "hello": "world" }),
        )
        .unwrap();
        assert!(resp.ok);
        assert_eq!(resp.toast.as_deref(), Some("pong:echo.ping"));
        assert_eq!(resp.panel_title.as_deref(), Some("Echo"));
        assert_eq!(resp.panel_items.unwrap().len(), 1);

        let _ = fs::remove_dir_all(&base);
    }
}
