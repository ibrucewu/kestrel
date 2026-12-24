use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use git2::build::CheckoutBuilder;
use git2::{DiffOptions, Patch, Repository, Signature, Status, StatusOptions};
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
pub struct GitFileChange {
    pub path: String,
    pub relative_path: String,
    pub name: String,
    pub extension: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitStatusSummary {
    pub is_repo: bool,
    pub repo_root: Option<String>,
    pub branch: Option<String>,
    pub staged: Vec<GitFileChange>,
    pub unstaged: Vec<GitFileChange>,
    pub untracked: Vec<GitFileChange>,
    pub status_map: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GutterDiffMark {
    pub line: usize,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnifiedDiffLine {
    pub kind: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileGitDiff {
    pub path: String,
    pub relative_path: String,
    pub gutter_marks: Vec<GutterDiffMark>,
    pub lines: Vec<UnifiedDiffLine>,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitCommitSummary {
    pub hash: String,
    pub short_hash: String,
    pub summary: String,
    pub body: Option<String>,
    pub author: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitCommitFile {
    pub path: String,
    pub relative_path: String,
    pub name: String,
    pub extension: Option<String>,
    pub status: String,
}

fn empty_summary() -> GitStatusSummary {
    GitStatusSummary {
        is_repo: false,
        repo_root: None,
        branch: None,
        staged: Vec::new(),
        unstaged: Vec::new(),
        untracked: Vec::new(),
        status_map: HashMap::new(),
    }
}

fn discover_repo(workspace_path: &str) -> Result<Repository, AppError> {
    Repository::discover(workspace_path)
        .map_err(|err| AppError::InvalidPath(format!("未找到 Git 仓库: {err}")))
}

fn relative_to_workdir(repo: &Repository, file_path: &str) -> Result<PathBuf, AppError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| AppError::InvalidPath("不支持裸 Git 仓库".to_string()))?;
    let canonical_root = fs::canonicalize(workdir).unwrap_or_else(|_| workdir.to_path_buf());
    let canonical_file = fs::canonicalize(file_path).unwrap_or_else(|_| PathBuf::from(file_path));

    canonical_file
        .strip_prefix(&canonical_root)
        .or_else(|_| Path::new(file_path).strip_prefix(workdir))
        .map(|p| p.to_path_buf())
        .map_err(|_| AppError::InvalidPath(format!("文件不在 Git 仓库内: {file_path}")))
}

fn build_change(workdir: &Path, rel_path: &str, status: &str) -> GitFileChange {
    let full = workdir.join(rel_path);
    let name = full
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_path)
        .to_string();
    let extension = full
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    GitFileChange {
        path: full.to_string_lossy().to_string(),
        relative_path: rel_path.to_string(),
        name,
        extension,
        status: status.to_string(),
    }
}

fn read_branch_name(repo: &Repository) -> String {
    match repo.head() {
        Ok(head) => {
            if head.is_branch() {
                head.shorthand().unwrap_or("HEAD").to_string()
            } else {
                "HEAD (detached)".to_string()
            }
        }
        Err(_) => "main".to_string(),
    }
}

fn map_index_status(s: Status) -> Option<&'static str> {
    if s.contains(Status::INDEX_NEW) {
        Some("A")
    } else if s.contains(Status::INDEX_MODIFIED) {
        Some("M")
    } else if s.contains(Status::INDEX_DELETED) {
        Some("D")
    } else if s.contains(Status::INDEX_RENAMED) {
        Some("R")
    } else {
        None
    }
}

fn map_wt_status(s: Status) -> Option<&'static str> {
    if s.contains(Status::WT_MODIFIED) {
        Some("M")
    } else if s.contains(Status::WT_DELETED) {
        Some("D")
    } else if s.contains(Status::WT_RENAMED) {
        Some("R")
    } else {
        None
    }
}

#[tauri::command]
pub fn get_git_status(workspace_path: String) -> Result<GitStatusSummary, AppError> {
    let Ok(repo) = Repository::discover(&workspace_path) else {
        return Ok(empty_summary());
    };
    let Some(workdir_raw) = repo.workdir() else {
        return Ok(empty_summary());
    };
    let workdir = fs::canonicalize(workdir_raw).unwrap_or_else(|_| workdir_raw.to_path_buf());

    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .renames_head_to_index(true);

    let statuses = repo
        .statuses(Some(&mut opts))
        .map_err(|err| AppError::ParseError(format!("读取 Git 状态失败: {err}")))?;

    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    let mut status_map: HashMap<String, String> = HashMap::new();

    for entry in statuses.iter() {
        let Some(rel_path) = entry.path() else {
            continue;
        };
        let s = entry.status();
        let full_path = workdir.join(rel_path).to_string_lossy().to_string();

        if let Some(code) = map_index_status(s) {
            staged.push(build_change(&workdir, rel_path, code));
            status_map.insert(full_path.clone(), code.to_string());
        }

        if let Some(code) = map_wt_status(s) {
            unstaged.push(build_change(&workdir, rel_path, code));
            status_map.insert(full_path.clone(), code.to_string());
        }

        if s.contains(Status::WT_NEW) {
            untracked.push(build_change(&workdir, rel_path, "U"));
            status_map.entry(full_path).or_insert_with(|| "U".to_string());
        }
    }

    Ok(GitStatusSummary {
        is_repo: true,
        repo_root: Some(workdir.to_string_lossy().to_string()),
        branch: Some(read_branch_name(&repo)),
        staged,
        unstaged,
        untracked,
        status_map,
    })
}

fn read_head_blob(repo: &Repository, rel: &Path) -> Vec<u8> {
    let Ok(head) = repo.head() else {
        return Vec::new();
    };
    let Ok(tree) = head.peel_to_tree() else {
        return Vec::new();
    };
    let Ok(entry) = tree.get_path(rel) else {
        return Vec::new();
    };
    let Ok(blob) = repo.find_blob(entry.id()) else {
        return Vec::new();
    };
    blob.content().to_vec()
}

fn build_patch_diff(
    old_bytes: &[u8],
    new_bytes: &[u8],
    rel: &Path,
    abs_path: String,
) -> Result<FileGitDiff, AppError> {
    let rel_str = rel.to_string_lossy().to_string();

    if old_bytes == new_bytes {
        return Ok(FileGitDiff {
            path: abs_path,
            relative_path: rel_str,
            gutter_marks: Vec::new(),
            lines: Vec::new(),
            additions: 0,
            deletions: 0,
        });
    }

    let mut diff_opts = DiffOptions::new();
    diff_opts.context_lines(3);

    let patch = Patch::from_buffers(
        old_bytes,
        Some(rel),
        new_bytes,
        Some(rel),
        Some(&mut diff_opts),
    )
    .map_err(|err| AppError::ParseError(format!("计算 Git Diff 失败: {err}")))?;

    let mut gutter_marks = Vec::new();
    let mut lines = Vec::new();
    let mut additions = 0usize;
    let mut deletions = 0usize;

    let num_hunks = patch.num_hunks();
    for hunk_idx in 0..num_hunks {
        let Ok((hunk, num_lines)) = patch.hunk(hunk_idx) else {
            continue;
        };

        let header = String::from_utf8_lossy(hunk.header()).trim_end().to_string();
        lines.push(UnifiedDiffLine {
            kind: "hunk".to_string(),
            old_line: None,
            new_line: None,
            content: header,
        });

        let mut hunk_adds: Vec<usize> = Vec::new();
        let mut hunk_dels = 0usize;

        for line_idx in 0..num_lines {
            let Ok(line) = patch.line_in_hunk(hunk_idx, line_idx) else {
                continue;
            };
            let content = String::from_utf8_lossy(line.content())
                .trim_end_matches(&['\r', '\n'][..])
                .to_string();

            match line.origin() {
                '+' => {
                    let nl = line.new_lineno().unwrap_or(1) as usize;
                    additions += 1;
                    hunk_adds.push(nl);
                    lines.push(UnifiedDiffLine {
                        kind: "add".to_string(),
                        old_line: None,
                        new_line: Some(nl),
                        content,
                    });
                }
                '-' => {
                    let ol = line.old_lineno().unwrap_or(1) as usize;
                    deletions += 1;
                    hunk_dels += 1;
                    lines.push(UnifiedDiffLine {
                        kind: "delete".to_string(),
                        old_line: Some(ol),
                        new_line: None,
                        content,
                    });
                }
                ' ' => {
                    lines.push(UnifiedDiffLine {
                        kind: "context".to_string(),
                        old_line: line.old_lineno().map(|n| n as usize),
                        new_line: line.new_lineno().map(|n| n as usize),
                        content,
                    });
                }
                _ => {}
            }
        }

        if !hunk_adds.is_empty() && hunk_dels == 0 {
            for ln in hunk_adds {
                gutter_marks.push(GutterDiffMark {
                    line: ln,
                    kind: "added".to_string(),
                });
            }
        } else if !hunk_adds.is_empty() && hunk_dels > 0 {
            for ln in hunk_adds {
                gutter_marks.push(GutterDiffMark {
                    line: ln,
                    kind: "modified".to_string(),
                });
            }
        } else if hunk_dels > 0 {
            let anchor = (hunk.new_start() as usize).max(1);
            gutter_marks.push(GutterDiffMark {
                line: anchor,
                kind: "deleted".to_string(),
            });
        }
    }

    Ok(FileGitDiff {
        path: abs_path,
        relative_path: rel_str,
        gutter_marks,
        lines,
        additions,
        deletions,
    })
}

#[tauri::command]
pub fn get_file_git_diff(workspace_path: String, file_path: String) -> Result<FileGitDiff, AppError> {
    let repo = discover_repo(&workspace_path)?;
    let rel = relative_to_workdir(&repo, &file_path)?;
    let old_bytes = read_head_blob(&repo, &rel);
    let new_bytes = fs::read(&file_path).unwrap_or_default();
    build_patch_diff(&old_bytes, &new_bytes, &rel, file_path)
}

fn read_tree_blob(repo: &Repository, tree: &git2::Tree<'_>, rel: &Path) -> Vec<u8> {
    let Ok(entry) = tree.get_path(rel) else {
        return Vec::new();
    };
    let Ok(blob) = repo.find_blob(entry.id()) else {
        return Vec::new();
    };
    blob.content().to_vec()
}

#[tauri::command]
pub fn get_git_log(
    workspace_path: String,
    limit: Option<usize>,
) -> Result<Vec<GitCommitSummary>, AppError> {
    let Ok(repo) = Repository::discover(&workspace_path) else {
        return Ok(Vec::new());
    };
    let Ok(mut revwalk) = repo.revwalk() else {
        return Ok(Vec::new());
    };
    if revwalk.push_head().is_err() {
        return Ok(Vec::new());
    }
    let _ = revwalk.set_sorting(git2::Sort::TIME);

    let max_count = limit.unwrap_or(50).clamp(1, 300);
    let mut commits = Vec::new();
    for oid in revwalk.flatten().take(max_count) {
        let Ok(commit) = repo.find_commit(oid) else {
            continue;
        };
        let hash = oid.to_string();
        let short_hash: String = hash.chars().take(7).collect();
        let summary = commit.summary().unwrap_or("(无提交信息)").to_string();
        let body = commit
            .body()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let author = commit.author().name().unwrap_or("Unknown").to_string();
        let timestamp = commit.time().seconds();

        commits.push(GitCommitSummary {
            hash,
            short_hash,
            summary,
            body,
            author,
            timestamp,
        });
    }
    Ok(commits)
}

#[tauri::command]
pub fn get_commit_files(
    workspace_path: String,
    commit_hash: String,
) -> Result<Vec<GitCommitFile>, AppError> {
    let repo = discover_repo(&workspace_path)?;
    let workdir_raw = repo
        .workdir()
        .ok_or_else(|| AppError::InvalidPath("不支持裸 Git 仓库".to_string()))?;
    let workdir = fs::canonicalize(workdir_raw).unwrap_or_else(|_| workdir_raw.to_path_buf());

    let oid = git2::Oid::from_str(&commit_hash)
        .map_err(|err| AppError::InvalidPath(format!("无效的 Commit Hash: {err}")))?;
    let commit = repo
        .find_commit(oid)
        .map_err(|err| AppError::ParseError(format!("查找提交失败: {err}")))?;
    let new_tree = commit
        .tree()
        .map_err(|err| AppError::ParseError(format!("读取提交树失败: {err}")))?;
    let old_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());

    let diff = repo
        .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), None)
        .map_err(|err| AppError::ParseError(format!("计算提交变更失败: {err}")))?;

    let mut files = Vec::new();
    for delta in diff.deltas() {
        let status = match delta.status() {
            git2::Delta::Added => "A",
            git2::Delta::Deleted => "D",
            git2::Delta::Renamed => "R",
            _ => "M",
        };
        let path_ref = delta
            .new_file()
            .path()
            .or_else(|| delta.old_file().path());
        let Some(rel) = path_ref else {
            continue;
        };
        let rel_str = rel.to_string_lossy().to_string();
        let full = workdir.join(rel);
        let name = full
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel_str)
            .to_string();
        let extension = full
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        files.push(GitCommitFile {
            path: full.to_string_lossy().to_string(),
            relative_path: rel_str,
            name,
            extension,
            status: status.to_string(),
        });
    }
    Ok(files)
}

#[tauri::command]
pub fn get_commit_file_diff(
    workspace_path: String,
    commit_hash: String,
    relative_path: String,
) -> Result<FileGitDiff, AppError> {
    let repo = discover_repo(&workspace_path)?;
    let workdir_raw = repo
        .workdir()
        .ok_or_else(|| AppError::InvalidPath("不支持裸 Git 仓库".to_string()))?;
    let workdir = fs::canonicalize(workdir_raw).unwrap_or_else(|_| workdir_raw.to_path_buf());

    let oid = git2::Oid::from_str(&commit_hash)
        .map_err(|err| AppError::InvalidPath(format!("无效的 Commit Hash: {err}")))?;
    let commit = repo
        .find_commit(oid)
        .map_err(|err| AppError::ParseError(format!("查找提交失败: {err}")))?;
    let new_tree = commit
        .tree()
        .map_err(|err| AppError::ParseError(format!("读取提交树失败: {err}")))?;
    let old_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());

    let rel = Path::new(&relative_path);
    let old_bytes = old_tree
        .as_ref()
        .map(|t| read_tree_blob(&repo, t, rel))
        .unwrap_or_default();
    let new_bytes = read_tree_blob(&repo, &new_tree, rel);
    let abs_path = workdir.join(rel).to_string_lossy().to_string();

    build_patch_diff(&old_bytes, &new_bytes, rel, abs_path)
}

#[tauri::command]
pub fn git_stage_file(workspace_path: String, file_path: String) -> Result<(), AppError> {
    let repo = discover_repo(&workspace_path)?;
    let rel = relative_to_workdir(&repo, &file_path)?;
    let mut index = repo
        .index()
        .map_err(|err| AppError::ParseError(format!("读取 Git 索引失败: {err}")))?;

    if Path::new(&file_path).exists() {
        index
            .add_path(&rel)
            .map_err(|err| AppError::ParseError(format!("暂存文件失败: {err}")))?;
    } else {
        index
            .remove_path(&rel)
            .map_err(|err| AppError::ParseError(format!("暂存删除失败: {err}")))?;
    }
    index
        .write()
        .map_err(|err| AppError::ParseError(format!("写入 Git 索引失败: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn git_unstage_file(workspace_path: String, file_path: String) -> Result<(), AppError> {
    let repo = discover_repo(&workspace_path)?;
    let rel = relative_to_workdir(&repo, &file_path)?;

    if let Ok(head) = repo.head() {
        if let Ok(target) = head.peel(git2::ObjectType::Commit) {
            repo.reset_default(Some(&target), [rel.as_path()])
                .map_err(|err| AppError::ParseError(format!("取消暂存失败: {err}")))?;
            return Ok(());
        }
    }

    let mut index = repo
        .index()
        .map_err(|err| AppError::ParseError(format!("读取 Git 索引失败: {err}")))?;
    index
        .remove_path(&rel)
        .map_err(|err| AppError::ParseError(format!("取消暂存失败: {err}")))?;
    index
        .write()
        .map_err(|err| AppError::ParseError(format!("写入 Git 索引失败: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn git_discard_file(workspace_path: String, file_path: String) -> Result<(), AppError> {
    let repo = discover_repo(&workspace_path)?;
    let rel = relative_to_workdir(&repo, &file_path)?;
    let mut checkout = CheckoutBuilder::new();
    checkout.force().path(&rel);
    repo.checkout_head(Some(&mut checkout))
        .map_err(|err| AppError::ParseError(format!("放弃更改失败: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn git_commit(workspace_path: String, message: String) -> Result<String, AppError> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(AppError::ParseError("提交信息不能为空".to_string()));
    }

    let repo = discover_repo(&workspace_path)?;
    let mut index = repo
        .index()
        .map_err(|err| AppError::ParseError(format!("读取 Git 索引失败: {err}")))?;
    let tree_oid = index
        .write_tree()
        .map_err(|err| AppError::ParseError(format!("生成提交树失败: {err}")))?;
    let tree = repo
        .find_tree(tree_oid)
        .map_err(|err| AppError::ParseError(format!("查找提交树失败: {err}")))?;

    let sig = repo
        .signature()
        .or_else(|_| Signature::now("Kestrel User", "kestrel@local"))
        .map_err(|err| AppError::ParseError(format!("创建提交签名失败: {err}")))?;

    let parent_commit = repo.head().ok().and_then(|h| h.peel_to_commit().ok());

    if let Some(ref parent) = parent_commit {
        if let Ok(parent_tree) = parent.tree() {
            if parent_tree.id() == tree.id() {
                return Err(AppError::ParseError("当前没有已暂存的更改".to_string()));
            }
        }
    }

    let parents: Vec<&git2::Commit<'_>> = parent_commit.iter().collect();
    let oid = repo
        .commit(Some("HEAD"), &sig, &sig, trimmed, &tree, &parents)
        .map_err(|err| AppError::ParseError(format!("提交失败: {err}")))?;

    Ok(oid.to_string().chars().take(7).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_git_status_diff_stage_and_commit() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kestrel_git_test_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let ws = dir.to_string_lossy().to_string();

        // Non-repo returns is_repo: false cleanly
        let non_repo = get_git_status(ws.clone()).unwrap();
        assert!(!non_repo.is_repo);

        let repo = Repository::init(&dir).unwrap();
        let main_kt = dir.join("Main.kt");
        fs::write(&main_kt, "fun main() {\n    println(\"v1\")\n}\n").unwrap();

        let sig = Signature::now("Test", "test@local").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("Main.kt")).unwrap();
        index.write().unwrap();
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "init", &tree, &[]).unwrap();

        // Modify Main.kt and add untracked Extra.kt
        fs::write(
            &main_kt,
            "fun main() {\n    println(\"v2\")\n    println(\"extra\")\n}\n",
        )
        .unwrap();
        let extra_kt = dir.join("Extra.kt");
        fs::write(&extra_kt, "class Extra\n").unwrap();

        let status = get_git_status(ws.clone()).unwrap();
        assert!(status.is_repo);
        assert_eq!(status.unstaged.len(), 1);
        assert_eq!(status.unstaged[0].name, "Main.kt");
        assert_eq!(status.unstaged[0].status, "M");
        assert_eq!(status.untracked.len(), 1);
        assert_eq!(status.untracked[0].name, "Extra.kt");
        assert_eq!(status.untracked[0].status, "U");

        let diff = get_file_git_diff(ws.clone(), main_kt.to_string_lossy().to_string()).unwrap();
        assert!(diff.additions >= 2);
        assert!(diff.deletions >= 1);
        assert!(!diff.gutter_marks.is_empty());

        git_stage_file(ws.clone(), main_kt.to_string_lossy().to_string()).unwrap();
        let commit_hash = git_commit(ws.clone(), "update main".into()).unwrap();
        assert_eq!(commit_hash.len(), 7);

        let after = get_git_status(ws.clone()).unwrap();
        assert!(after.staged.is_empty());
        assert!(after.unstaged.is_empty());
        assert_eq!(after.untracked.len(), 1);

        let log = get_git_log(ws.clone(), Some(10)).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].summary, "update main");
        assert_eq!(log[1].summary, "init");

        let changed = get_commit_files(ws.clone(), log[0].hash.clone()).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].name, "Main.kt");
        assert_eq!(changed[0].status, "M");

        let commit_diff =
            get_commit_file_diff(ws, log[0].hash.clone(), changed[0].relative_path.clone())
                .unwrap();
        assert!(commit_diff.additions >= 2);
        assert!(commit_diff.deletions >= 1);

        let _ = fs::remove_dir_all(dir);
    }
}
