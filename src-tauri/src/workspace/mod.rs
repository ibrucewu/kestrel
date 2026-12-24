use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::env_util;
use crate::error::AppError;

const MAX_FILE_SIZE_BYTES: u64 = 10 * 1024 * 1024; // 10 MB

const IGNORED_NAMES: &[&str] = &[
    ".git",
    ".idea",
    ".gradle",
    "build",
    "target",
    "node_modules",
    ".DS_Store",
];

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub extension: Option<String>,
    pub size: u64,
    pub has_children: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub size_bytes: u64,
    pub line_count: usize,
    pub is_binary: bool,
    pub is_readonly: bool,
    pub library_label: Option<String>,
}

fn should_ignore(name: &str) -> bool {
    IGNORED_NAMES.contains(&name)
}

fn validate_entry_name(name: &str) -> Result<(), AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err(AppError::InvalidPath(format!("非法的名称: {name}")));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(AppError::InvalidPath(format!(
            "名称不能包含路径分隔符: {name}"
        )));
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(AppError::InvalidPath(format!("非法的名称: {name}"))),
    }
}

fn dir_has_visible_children(path: &Path) -> bool {
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    entries
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_str()
                .map(|name| !should_ignore(name))
                .unwrap_or(false)
        })
}

fn build_file_entry(path: &Path) -> Result<FileEntry, AppError> {
    let metadata = fs::metadata(path)?;
    let is_dir = metadata.is_dir();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::InvalidPath(path.display().to_string()))?
        .to_string();

    let extension = if is_dir {
        None
    } else {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
    };

    let has_children = if is_dir {
        dir_has_visible_children(path)
    } else {
        false
    };

    Ok(FileEntry {
        name,
        path: path.to_string_lossy().to_string(),
        is_dir,
        extension,
        size: if is_dir { 0 } else { metadata.len() },
        has_children,
    })
}

#[tauri::command]
pub fn read_dir_entries(path: String) -> Result<Vec<FileEntry>, AppError> {
    let dir_path = PathBuf::from(&path);
    if !dir_path.exists() || !dir_path.is_dir() {
        return Err(AppError::InvalidPath(format!("目录不存在: {path}")));
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(&dir_path)? {
        let entry = entry?;
        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };
        if should_ignore(name_str) {
            continue;
        }
        if let Ok(item) = build_file_entry(&entry.path()) {
            entries.push(item);
        }
    }

    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(entries)
}

fn infer_library_label(archive_path: &str) -> String {
    let fname = Path::new(archive_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("library");
    if fname.eq_ignore_ascii_case("src.zip") {
        if archive_path.contains("openjdk@21") {
            return "JDK 21".to_string();
        }
        if archive_path.contains("openjdk@17") {
            return "JDK 17".to_string();
        }
        return "JDK".to_string();
    }
    if fname.starts_with("kotlin-stdlib") {
        return "kotlin-stdlib".to_string();
    }
    fname
        .trim_end_matches("-sources.jar")
        .trim_end_matches(".jar")
        .trim_end_matches(".zip")
        .to_string()
}

fn read_zip_virtual_file(virtual_path: &str) -> Result<FileContent, AppError> {
    let spec = virtual_path
        .strip_prefix("zip://")
        .ok_or_else(|| AppError::InvalidPath(virtual_path.to_string()))?;
    let (archive_path, entry_path) = spec
        .split_once('!')
        .ok_or_else(|| AppError::InvalidPath(format!("无效的归档路径: {virtual_path}")))?;
    let clean_entry = entry_path.trim_start_matches('/');

    let file = fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| AppError::ParseError(format!("打开压缩包失败 ({archive_path}): {err}")))?;
    let mut entry = archive
        .by_name(clean_entry)
        .map_err(|err| AppError::InvalidPath(format!("归档中不存在 {clean_entry}: {err}")))?;

    let mut content = String::new();
    entry
        .read_to_string(&mut content)
        .map_err(|err| AppError::UnsupportedFile(format!("读取归档文本失败: {err}")))?;

    let size_bytes = content.len() as u64;
    let line_count = if content.is_empty() {
        1
    } else {
        content.lines().count()
    };

    Ok(FileContent {
        path: virtual_path.to_string(),
        content,
        size_bytes,
        line_count,
        is_binary: false,
        is_readonly: true,
        library_label: Some(infer_library_label(archive_path)),
    })
}

fn read_javap_virtual_file(virtual_path: &str) -> Result<FileContent, AppError> {
    let spec = virtual_path
        .strip_prefix("javap://")
        .ok_or_else(|| AppError::InvalidPath(virtual_path.to_string()))?;
    let (jar_or_jrt, class_entry) = spec
        .split_once('!')
        .ok_or_else(|| AppError::InvalidPath(format!("无效的 javap 路径: {virtual_path}")))?;

    let fqcn = class_entry
        .trim_start_matches('/')
        .trim_end_matches(".class")
        .replace('/', ".");

    let javap_bin = env_util::detect_java_home()
        .map(|jh| PathBuf::from(jh).join("bin/javap"))
        .filter(|p| p.is_file())
        .or_else(|| env_util::find_executable("javap"))
        .unwrap_or_else(|| PathBuf::from("javap"));

    let mut cmd = Command::new(javap_bin);
    cmd.arg("-p");
    if jar_or_jrt != "jrt" && !jar_or_jrt.is_empty() {
        cmd.arg("-cp").arg(jar_or_jrt);
    }
    cmd.arg(&fqcn);

    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::ParseError(format!(
            "javap 读取类签名失败 ({fqcn}): {stderr}"
        )));
    }

    let decompiled = String::from_utf8_lossy(&output.stdout).to_string();
    let content = format!(
        "// 由 javap 生成的只读字节码签名视图（无源码 JAR）\n\n{decompiled}"
    );
    let size_bytes = content.len() as u64;
    let line_count = content.lines().count().max(1);

    Ok(FileContent {
        path: virtual_path.to_string(),
        content,
        size_bytes,
        line_count,
        is_binary: false,
        is_readonly: true,
        library_label: Some("Bytecode (javap)".to_string()),
    })
}

#[tauri::command]
pub fn read_file_content(path: String) -> Result<FileContent, AppError> {
    if path.starts_with("zip://") {
        return read_zip_virtual_file(&path);
    }
    if path.starts_with("javap://") {
        return read_javap_virtual_file(&path);
    }

    let file_path = PathBuf::from(&path);
    if !file_path.exists() || !file_path.is_file() {
        return Err(AppError::InvalidPath(format!("文件不存在: {path}")));
    }

    let metadata = fs::metadata(&file_path)?;
    let size_bytes = metadata.len();
    if size_bytes > MAX_FILE_SIZE_BYTES {
        return Err(AppError::UnsupportedFile(format!(
            "文件大小超出 10MB 限制 ({size_bytes} bytes)"
        )));
    }

    let raw = fs::read(&file_path)?;
    let sample_len = raw.len().min(8192);
    let is_binary = raw[..sample_len].contains(&0);
    if is_binary {
        return Ok(FileContent {
            path,
            content: String::new(),
            size_bytes,
            line_count: 0,
            is_binary: true,
            is_readonly: false,
            library_label: None,
        });
    }

    let content = String::from_utf8(raw).map_err(|_| {
        AppError::UnsupportedFile("当前仅支持 UTF-8 编码文本文件".to_string())
    })?;
    let line_count = if content.is_empty() {
        1
    } else {
        content.lines().count()
    };

    Ok(FileContent {
        path,
        content,
        size_bytes,
        line_count,
        is_binary: false,
        is_readonly: false,
        library_label: None,
    })
}

#[tauri::command]
pub fn write_file_content(path: String, content: String) -> Result<(), AppError> {
    if path.starts_with("zip://") || path.starts_with("javap://") {
        return Err(AppError::InvalidPath(
            "外部库源码为只读文件，无法保存修改".to_string(),
        ));
    }
    let file_path = PathBuf::from(&path);
    if let Some(parent) = file_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&file_path, content.as_bytes())?;
    Ok(())
}

#[tauri::command]
pub fn create_entry(parent_dir: String, name: String, is_dir: bool) -> Result<FileEntry, AppError> {
    validate_entry_name(&name)?;
    let parent = PathBuf::from(&parent_dir);
    if !parent.exists() || !parent.is_dir() {
        return Err(AppError::InvalidPath(format!("父目录不存在: {parent_dir}")));
    }

    let target = parent.join(name.trim());
    if target.exists() {
        return Err(AppError::AlreadyExists(target.to_string_lossy().to_string()));
    }

    if is_dir {
        fs::create_dir_all(&target)?;
    } else {
        fs::write(&target, b"")?;
    }

    build_file_entry(&target)
}

#[tauri::command]
pub fn delete_entry(path: String) -> Result<(), AppError> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(AppError::InvalidPath(format!("目标不存在: {path}")));
    }
    if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }
    Ok(())
}

#[tauri::command]
pub fn rename_entry(old_path: String, new_name: String) -> Result<FileEntry, AppError> {
    validate_entry_name(&new_name)?;
    let source = PathBuf::from(&old_path);
    if !source.exists() {
        return Err(AppError::InvalidPath(format!("目标不存在: {old_path}")));
    }
    let parent = source
        .parent()
        .ok_or_else(|| AppError::InvalidPath(format!("无法定位父目录: {old_path}")))?;
    let destination = parent.join(new_name.trim());
    if destination.exists() {
        return Err(AppError::AlreadyExists(
            destination.to_string_lossy().to_string(),
        ));
    }
    fs::rename(&source, &destination)?;
    build_file_entry(&destination)
}

#[tauri::command]
pub fn get_sample_project_path() -> Result<Option<String>, AppError> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("sample-kotlin-project"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("sample-kotlin-project"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(6) {
            candidates.push(ancestor.join("sample-kotlin-project"));
        }
    }

    for candidate in candidates {
        if candidate.is_dir() {
            let canonical = fs::canonicalize(&candidate).unwrap_or(candidate);
            return Ok(Some(canonical.to_string_lossy().to_string()));
        }
    }
    Ok(None)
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
        let dir = std::env::temp_dir().join(format!("kestrel_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_workspace_crud_and_sorting() {
        let root = make_temp_dir("crud");
        let created_dir = create_entry(root.to_string_lossy().to_string(), "src".into(), true).unwrap();
        assert!(created_dir.is_dir);

        let created_file = create_entry(root.to_string_lossy().to_string(), "Main.kt".into(), false).unwrap();
        assert!(!created_file.is_dir);
        assert_eq!(created_file.extension.as_deref(), Some("kt"));

        // Ignored folder should not show up
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("build")).unwrap();

        write_file_content(created_file.path.clone(), "fun main() {\n    println(\"hi\")\n}\n".into()).unwrap();
        let content = read_file_content(created_file.path.clone()).unwrap();
        assert_eq!(content.line_count, 3);
        assert!(!content.is_binary);

        let entries = read_dir_entries(root.to_string_lossy().to_string()).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "src");
        assert_eq!(entries[1].name, "Main.kt");

        let renamed = rename_entry(created_file.path.clone(), "App.kt".into()).unwrap();
        assert_eq!(renamed.name, "App.kt");

        // Reject path traversal
        assert!(create_entry(root.to_string_lossy().to_string(), "../evil.kt".into(), false).is_err());

        delete_entry(renamed.path).unwrap();
        delete_entry(created_dir.path).unwrap();
        let _ = fs::remove_dir_all(root);
    }
}
