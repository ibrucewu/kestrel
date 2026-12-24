use std::path::{Path, PathBuf};
use std::time::Instant;

use grep_matcher::Matcher as GrepMatcher;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::sinks::UTF8;
use grep_searcher::{BinaryDetection, SearcherBuilder};
use ignore::overrides::OverrideBuilder;
use ignore::WalkBuilder;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use serde::Serialize;

use crate::error::AppError;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".idea",
    ".gradle",
    "build",
    "target",
    "node_modules",
    ".DS_Store",
];

#[derive(Debug, Clone, Serialize)]
pub struct FileMatch {
    pub name: String,
    pub path: String,
    pub relative_path: String,
    pub extension: Option<String>,
    pub score: u32,
    pub match_indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileSearchResult {
    pub matches: Vec<FileMatch>,
    pub total_scanned: usize,
    pub duration_us: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentMatchLine {
    pub line_number: usize,
    pub column: usize,
    pub match_len: usize,
    pub line_text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileContentMatches {
    pub path: String,
    pub relative_path: String,
    pub name: String,
    pub extension: Option<String>,
    pub matches: Vec<ContentMatchLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentSearchResult {
    pub files: Vec<FileContentMatches>,
    pub total_matches: usize,
    pub truncated: bool,
    pub duration_us: u64,
}

fn is_ignored_dir_name(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

fn build_walker(root: &Path, file_glob: Option<&str>) -> Result<WalkBuilder, AppError> {
    let mut builder = WalkBuilder::new(root);
    builder.hidden(false).git_ignore(true).ignore(true).filter_entry(|entry| {
        if entry.depth() == 0 {
            return true;
        }
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(name) = entry.file_name().to_str() {
                if is_ignored_dir_name(name) {
                    return false;
                }
            }
        } else if let Some(name) = entry.file_name().to_str() {
            if name == ".DS_Store" {
                return false;
            }
        }
        true
    });

    if let Some(glob_str) = file_glob.map(str::trim).filter(|s| !s.is_empty()) {
        let mut overrides = OverrideBuilder::new(root);
        for part in glob_str.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            overrides
                .add(part)
                .map_err(|err| AppError::InvalidPath(format!("无效的文件过滤规则 '{part}': {err}")))?;
        }
        let built = overrides
            .build()
            .map_err(|err| AppError::InvalidPath(format!("构建文件过滤规则失败: {err}")))?;
        builder.overrides(built);
    }

    Ok(builder)
}

fn relative_path_str(root: &Path, full: &Path) -> String {
    full.strip_prefix(root)
        .unwrap_or(full)
        .to_string_lossy()
        .to_string()
}

fn file_priority(extension: Option<&str>) -> u32 {
    match extension {
        Some("kt") => 0,
        Some("kts") => 1,
        Some("java") => 2,
        Some("toml") | Some("json") | Some("xml") => 3,
        Some("md") => 4,
        _ => 5,
    }
}

fn snippet_around_match(line: &str, byte_col: usize, byte_len: usize) -> (String, usize, usize) {
    let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
    let max_chars = 220usize;
    let total_chars = trimmed.chars().count();

    let safe_byte_col = byte_col.min(trimmed.len());
    let char_col = trimmed[..safe_byte_col].chars().count();
    let safe_byte_end = (byte_col + byte_len).min(trimmed.len());
    let char_len = trimmed[safe_byte_col..safe_byte_end].chars().count();

    if total_chars <= max_chars {
        return (trimmed.to_string(), char_col + 1, char_len.max(1));
    }

    let half = max_chars / 2;
    let start_char = char_col.saturating_sub(half);
    let end_char = (start_char + max_chars).min(total_chars);
    let actual_start = end_char.saturating_sub(max_chars);

    let slice: String = trimmed
        .chars()
        .skip(actual_start)
        .take(end_char - actual_start)
        .collect();

    let mut result = String::new();
    let mut display_col = char_col.saturating_sub(actual_start);
    if actual_start > 0 {
        result.push('…');
        display_col += 1;
    }
    result.push_str(&slice);
    if end_char < total_chars {
        result.push('…');
    }

    (result, display_col + 1, char_len.max(1))
}

#[tauri::command]
pub fn search_files(
    root: String,
    query: String,
    limit: Option<usize>,
) -> Result<FileSearchResult, AppError> {
    let start = Instant::now();
    let root_path = PathBuf::from(&root);
    if !root_path.exists() || !root_path.is_dir() {
        return Err(AppError::InvalidPath(format!("目录不存在: {root}")));
    }

    let max_items = limit.unwrap_or(50).clamp(1, 200);
    let trimmed_query = query.trim();
    let walker = build_walker(&root_path, None)?.build();

    let mut total_scanned = 0usize;
    let mut matches: Vec<FileMatch> = Vec::new();

    if trimmed_query.is_empty() {
        for entry in walker.filter_map(Result::ok) {
            if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            total_scanned += 1;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            let rel = relative_path_str(&root_path, path);
            matches.push(FileMatch {
                name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                relative_path: rel,
                extension: ext,
                score: 0,
                match_indices: Vec::new(),
            });
        }

        matches.sort_by(|a, b| {
            file_priority(a.extension.as_deref())
                .cmp(&file_priority(b.extension.as_deref()))
                .then_with(|| {
                    a.relative_path
                        .matches('/')
                        .count()
                        .cmp(&b.relative_path.matches('/').count())
                })
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        matches.truncate(max_items);
    } else {
        let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
        let pattern = Pattern::parse(trimmed_query, CaseMatching::Smart, Normalization::Smart);
        let mut buf = Vec::new();
        let mut indices: Vec<u32> = Vec::new();

        for entry in walker.filter_map(Result::ok) {
            if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            total_scanned += 1;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let rel = relative_path_str(&root_path, path);
            indices.clear();
            buf.clear();
            let haystack = Utf32Str::new(&rel, &mut buf);
            if let Some(score) = pattern.indices(haystack, &mut matcher, &mut indices) {
                indices.sort_unstable();
                indices.dedup();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                matches.push(FileMatch {
                    name: name.to_string(),
                    path: path.to_string_lossy().to_string(),
                    relative_path: rel,
                    extension: ext,
                    score,
                    match_indices: indices.clone(),
                });
            }
        }

        matches.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.relative_path.len().cmp(&b.relative_path.len()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        matches.truncate(max_items);
    }

    Ok(FileSearchResult {
        matches,
        total_scanned,
        duration_us: start.elapsed().as_micros() as u64,
    })
}

#[tauri::command]
pub fn search_content(
    root: String,
    query: String,
    case_sensitive: bool,
    use_regex: bool,
    file_glob: Option<String>,
    max_results: Option<usize>,
) -> Result<ContentSearchResult, AppError> {
    let start = Instant::now();
    let root_path = PathBuf::from(&root);
    if !root_path.exists() || !root_path.is_dir() {
        return Err(AppError::InvalidPath(format!("目录不存在: {root}")));
    }

    if query.is_empty() {
        return Ok(ContentSearchResult {
            files: Vec::new(),
            total_matches: 0,
            truncated: false,
            duration_us: start.elapsed().as_micros() as u64,
        });
    }

    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(!case_sensitive)
        .fixed_strings(!use_regex)
        .build(&query)
        .map_err(|err| AppError::ParseError(format!("搜索表达式无效: {err}")))?;

    let mut searcher = SearcherBuilder::new()
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .line_number(true)
        .build();

    let cap = max_results.unwrap_or(500).clamp(1, 2000);
    let walker = build_walker(&root_path, file_glob.as_deref())?.build();

    let mut files: Vec<FileContentMatches> = Vec::new();
    let mut total_matches = 0usize;
    let mut truncated = false;

    for entry in walker.filter_map(Result::ok) {
        if total_matches >= cap {
            truncated = true;
            break;
        }
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }

        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };

        let mut file_matches: Vec<ContentMatchLine> = Vec::new();
        let remaining = cap - total_matches;

        let _ = searcher.search_path(
            &matcher,
            path,
            UTF8(|line_num, line| {
                if file_matches.len() >= remaining {
                    truncated = true;
                    return Ok(false);
                }

                let (byte_col, byte_len) = matcher
                    .find(line.as_bytes())
                    .ok()
                    .flatten()
                    .map(|m| (m.start(), m.end().saturating_sub(m.start())))
                    .unwrap_or((0, query.len().max(1)));

                let (line_text, col, match_len) = snippet_around_match(line, byte_col, byte_len);
                file_matches.push(ContentMatchLine {
                    line_number: line_num as usize,
                    column: col,
                    match_len,
                    line_text,
                });
                Ok(true)
            }),
        );

        if !file_matches.is_empty() {
            total_matches += file_matches.len();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            files.push(FileContentMatches {
                path: path.to_string_lossy().to_string(),
                relative_path: relative_path_str(&root_path, path),
                name: name.to_string(),
                extension: ext,
                matches: file_matches,
            });
        }
    }

    Ok(ContentSearchResult {
        files,
        total_matches,
        truncated,
        duration_us: start.elapsed().as_micros() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_project() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kestrel_search_test_{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("build")).unwrap();
        fs::write(
            dir.join("src/Main.kt"),
            "fun main() {\n    val greeting = \"Hello Kestrel\"\n    println(greeting)\n}\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/Models.kt"),
            "data class TaskItem(val title: String, val urgent: Boolean)\n",
        )
        .unwrap();
        fs::write(dir.join("build/Generated.kt"), "val ignored = \"Hello Kestrel\"\n").unwrap();
        dir
    }

    #[test]
    fn test_search_files_fuzzy_and_ignore() {
        let dir = make_temp_project();
        let res = search_files(dir.to_string_lossy().to_string(), "mnkt".into(), Some(10)).unwrap();
        assert!(!res.matches.is_empty());
        assert_eq!(res.matches[0].name, "Main.kt");
        assert!(!res.matches[0].match_indices.is_empty());
        assert!(res.matches.iter().all(|m| !m.relative_path.starts_with("build/")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn test_search_content_literal_case_and_regex() {
        let dir = make_temp_project();
        let root = dir.to_string_lossy().to_string();

        let literal = search_content(root.clone(), "hello kestrel".into(), false, false, None, None).unwrap();
        assert_eq!(literal.total_matches, 1);
        assert_eq!(literal.files[0].name, "Main.kt");
        assert_eq!(literal.files[0].matches[0].line_number, 2);

        let case_miss = search_content(root.clone(), "hello kestrel".into(), true, false, None, None).unwrap();
        assert_eq!(case_miss.total_matches, 0);

        let regex_res = search_content(root, r"val\s+\w+:\s*String".into(), false, true, Some("*.kt".into()), None).unwrap();
        assert_eq!(regex_res.total_matches, 1);
        assert_eq!(regex_res.files[0].name, "Models.kt");

        let _ = fs::remove_dir_all(dir);
    }
}
