use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::env_util;
use crate::lsp::{LspHover, LspLocation};

const STDLIB_CANDIDATE_ENTRIES: &[&str] = &[
    "jvmMain/kotlin/String.kt",
    "commonMain/kotlin/String.kt",
    "jvmMain/kotlin/Collections.kt",
    "commonMain/kotlin/Collections.kt",
    "commonMain/kotlin/collections/Collections.kt",
    "commonMain/kotlin/collections/CollectionsH.kt",
    "commonMain/generated/_Collections.kt",
    "commonMain/kotlin/collections/MutableCollections.kt",
    "commonMain/generated/_Strings.kt",
    "commonMain/kotlin/text/Strings.kt",
    "commonMain/kotlin/text/StringBuilder.kt",
    "jvmMain/kotlin/io/Console.kt",
    "commonMain/kotlin/util/Standard.kt",
    "commonMain/kotlin/util/Preconditions.kt",
    "commonMain/kotlin/util/Tuples.kt",
    "commonMain/kotlin/util/Result.kt",
    "commonMain/kotlin/sequences/Sequences.kt",
    "commonMain/generated/_Sequences.kt",
    "commonMain/kotlin/collections/Maps.kt",
    "commonMain/generated/_Maps.kt",
    "commonMain/kotlin/collections/Sets.kt",
];

pub fn find_jdk_src_zip() -> Option<PathBuf> {
    let java_home = env_util::detect_java_home()?;
    let candidate = Path::new(&java_home).join("lib/src.zip");
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

pub fn find_kotlin_stdlib_sources_jar() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(kotlinc) = env_util::find_executable("kotlinc") {
        let resolved = fs::canonicalize(&kotlinc).unwrap_or(kotlinc);
        for ancestor in resolved.ancestors().take(4) {
            candidates.push(ancestor.join("lib/kotlin-stdlib-sources.jar"));
            candidates.push(ancestor.join("libexec/lib/kotlin-stdlib-sources.jar"));
        }
    }

    candidates.push(PathBuf::from(
        "/opt/homebrew/opt/kotlin/libexec/lib/kotlin-stdlib-sources.jar",
    ));

    let cellar = Path::new("/opt/homebrew/Cellar/kotlin");
    if let Ok(entries) = fs::read_dir(cellar) {
        for entry in entries.filter_map(Result::ok) {
            candidates.push(entry.path().join("libexec/lib/kotlin-stdlib-sources.jar"));
        }
    }

    for cand in candidates {
        if cand.is_file() {
            return Some(cand);
        }
    }

    // Fallback: ~/.gradle/caches/modules-2/files-2.1/org.jetbrains.kotlin/kotlin-stdlib/
    if let Ok(home) = std::env::var("HOME") {
        let base = PathBuf::from(home)
            .join(".gradle/caches/modules-2/files-2.1/org.jetbrains.kotlin/kotlin-stdlib");
        if let Some(jar) = find_first_matching_file(&base, "-sources.jar", 4) {
            return Some(jar);
        }
    }

    None
}

fn find_first_matching_file(dir: &Path, suffix: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 || !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(suffix) {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_first_matching_file(&path, suffix, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn collect_matching_jars(dir: &Path, suffix: &str, max_depth: usize, out: &mut Vec<PathBuf>) {
    if max_depth == 0 || out.len() >= 40 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(suffix) {
                    out.push(path);
                }
            }
        } else if path.is_dir() {
            collect_matching_jars(&path, suffix, max_depth - 1, out);
        }
    }
}

fn read_zip_entry_text(archive_path: &Path, entry_name: &str) -> Option<String> {
    let file = fs::File::open(archive_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(entry_name).ok()?;
    let mut buf = String::new();
    entry.read_to_string(&mut buf).ok()?;
    Some(buf)
}

fn zip_has_entry(archive_path: &Path, entry_name: &str) -> bool {
    let Ok(file) = fs::File::open(archive_path) else {
        return false;
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return false;
    };
    let found = archive.by_name(entry_name).is_ok();
    found
}

fn find_kt_declaration_line(text: &str, word: &str) -> Option<(usize, String)> {
    let type_keywords = ["class ", "interface ", "object ", "typealias "];

    // Pass 1: exact type declaration (handles `public actual class String`, `public expect interface List`, etc.)
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            continue;
        }
        for kw in &type_keywords {
            if let Some(pos) = trimmed.find(kw) {
                let prefix_ok = pos == 0 || trimmed.as_bytes()[pos - 1] == b' ';
                if !prefix_ok {
                    continue;
                }
                let rest = &trimmed[pos + kw.len()..];
                let ident: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if ident == word {
                    return Some((idx + 1, trimmed.to_string()));
                }
            }
        }
    }

    // Pass 2: function declaration (handles extension funs like Iterable<T>.forEach(...) and plain fun println(...))
    let paren_needle = format!("{word}(");
    let dot_needle = format!(".{word}(");
    let generic_needle = format!("{word}<");
    let dot_generic = format!(".{word}<");
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            continue;
        }
        if !trimmed.contains("fun ") {
            continue;
        }
        let has_sig = trimmed.contains(&format!(" {paren_needle}"))
            || trimmed.contains(&dot_needle)
            || trimmed.contains(&format!(" {generic_needle}"))
            || trimmed.contains(&dot_generic);
        if has_sig {
            return Some((idx + 1, trimmed.to_string()));
        }
    }

    None
}

fn find_java_declaration_line(text: &str, word: &str) -> Option<(usize, String)> {
    let keywords = ["class ", "interface ", "enum ", "record "];
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            continue;
        }
        for kw in &keywords {
            if let Some(pos) = trimmed.find(kw) {
                let rest = &trimmed[pos + kw.len()..];
                let ident: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if ident == word {
                    return Some((idx + 1, trimmed.to_string()));
                }
            }
        }
    }
    None
}

fn lookup_in_jdk_src(fqcn: &str) -> Option<LspLocation> {
    let src_zip = find_jdk_src_zip()?;
    let rel_java = format!("{}.java", fqcn.replace('.', "/"));
    let class_name = fqcn.rsplit('.').next().unwrap_or(fqcn);

    let candidates = [
        format!("java.base/{rel_java}"),
        format!("java.desktop/{rel_java}"),
        format!("java.sql/{rel_java}"),
        format!("java.net.http/{rel_java}"),
        format!("java.logging/{rel_java}"),
        format!("java.xml/{rel_java}"),
        rel_java.clone(),
    ];

    for entry in candidates {
        if let Some(text) = read_zip_entry_text(&src_zip, &entry) {
            let line = find_java_declaration_line(&text, class_name)
                .map(|(l, _)| l)
                .unwrap_or(1);
            return Some(LspLocation {
                path: format!("zip://{}!{entry}", src_zip.to_string_lossy()),
                line,
                column: 1,
                end_line: line,
                end_column: 1 + class_name.len(),
            });
        }
    }

    // Fallback: scan zip names for uncommon JDK module prefix
    let file = fs::File::open(&src_zip).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let suffix = format!("/{rel_java}");
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        drop(entry);
        if name.ends_with(&suffix) {
            let text = read_zip_entry_text(&src_zip, &name).unwrap_or_default();
            let line = find_java_declaration_line(&text, class_name)
                .map(|(l, _)| l)
                .unwrap_or(1);
            return Some(LspLocation {
                path: format!("zip://{}!{name}", src_zip.to_string_lossy()),
                line,
                column: 1,
                end_line: line,
                end_column: 1 + class_name.len(),
            });
        }
    }

    None
}

pub fn find_gradle_dependency_source(fqcn: &str) -> Option<LspLocation> {
    let home = std::env::var("HOME").ok()?;
    let cache_root = PathBuf::from(home).join(".gradle/caches/modules-2/files-2.1");
    if !cache_root.is_dir() {
        return None;
    }

    let parts: Vec<&str> = fqcn.split('.').collect();
    if parts.len() < 2 {
        return None;
    }
    let class_name = *parts.last()?;
    let rel_base = parts.join("/");
    let rel_kt = format!("{rel_base}.kt");
    let rel_java = format!("{rel_base}.java");
    let rel_class = format!("{rel_base}.class");

    // Match top-level package group directories under Gradle cache
    let mut search_roots = Vec::new();
    for take in (2..parts.len()).rev() {
        let prefix = parts[..take].join(".");
        let candidate = cache_root.join(&prefix);
        if candidate.is_dir() {
            search_roots.push(candidate);
        }
    }

    for root in &search_roots {
        let mut src_jars = Vec::new();
        collect_matching_jars(root, "-sources.jar", 5, &mut src_jars);
        for jar in src_jars {
            for entry in [&rel_kt, &rel_java] {
                if let Some(text) = read_zip_entry_text(&jar, entry) {
                    let line = if entry.ends_with(".kt") {
                        find_kt_declaration_line(&text, class_name)
                    } else {
                        find_java_declaration_line(&text, class_name)
                    }
                    .map(|(l, _)| l)
                    .unwrap_or(1);
                    return Some(LspLocation {
                        path: format!("zip://{}!{entry}", jar.to_string_lossy()),
                        line,
                        column: 1,
                        end_line: line,
                        end_column: 1 + class_name.len(),
                    });
                }
            }
        }
    }

    // Fallback: binary JAR -> javap read-only signature view
    for root in &search_roots {
        let mut bin_jars = Vec::new();
        collect_matching_jars(root, ".jar", 5, &mut bin_jars);
        for jar in bin_jars {
            let fname = jar.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname.ends_with("-sources.jar") || fname.ends_with("-javadoc.jar") {
                continue;
            }
            if zip_has_entry(&jar, &rel_class) {
                return Some(LspLocation {
                    path: format!("javap://{}!{rel_class}", jar.to_string_lossy()),
                    line: 1,
                    column: 1,
                    end_line: 1,
                    end_column: 1,
                });
            }
        }
    }

    None
}

fn parse_imports(source: &str) -> (Vec<(String, String)>, Vec<String>) {
    let mut explicit = Vec::new();
    let mut wildcards = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("import ") {
            let cleaned = rest.trim_end_matches(';').trim();
            if let Some(pkg) = cleaned.strip_suffix(".*") {
                wildcards.push(pkg.to_string());
            } else if let Some((fqcn, alias)) = cleaned.split_once(" as ") {
                explicit.push((alias.trim().to_string(), fqcn.trim().to_string()));
            } else if let Some(simple) = cleaned.rsplit('.').next() {
                explicit.push((simple.to_string(), cleaned.to_string()));
            }
        }
    }

    (explicit, wildcards)
}

fn lookup_in_kotlin_stdlib(word: &str) -> Option<LspLocation> {
    let jar = find_kotlin_stdlib_sources_jar()?;
    let file = fs::File::open(&jar).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;

    // Fast path: curated high-frequency stdlib files
    for entry_name in STDLIB_CANDIDATE_ENTRIES {
        if let Ok(mut entry) = archive.by_name(entry_name) {
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                if let Some((line, _)) = find_kt_declaration_line(&text, word) {
                    return Some(LspLocation {
                        path: format!("zip://{}!{entry_name}", jar.to_string_lossy()),
                        line,
                        column: 1,
                        end_line: line,
                        end_column: 1 + word.len(),
                    });
                }
            }
        }
    }

    None
}

pub fn resolve_library_definition(source: &str, word: &str) -> Option<LspLocation> {
    if word.is_empty() {
        return None;
    }

    // 1. Check explicit & wildcard imports in the current file
    let (explicit, wildcards) = parse_imports(source);
    for (simple, fqcn) in &explicit {
        if simple == word {
            if fqcn.starts_with("java.") || fqcn.starts_with("javax.") || fqcn.starts_with("jdk.") {
                if let Some(loc) = lookup_in_jdk_src(fqcn) {
                    return Some(loc);
                }
            } else if fqcn.starts_with("kotlin.") {
                if let Some(loc) = lookup_in_kotlin_stdlib(word) {
                    return Some(loc);
                }
            } else if let Some(loc) = find_gradle_dependency_source(fqcn) {
                return Some(loc);
            }
        }
    }

    for pkg in &wildcards {
        let fqcn = format!("{pkg}.{word}");
        if pkg.starts_with("java.") || pkg.starts_with("javax.") || pkg.starts_with("jdk.") {
            if let Some(loc) = lookup_in_jdk_src(&fqcn) {
                return Some(loc);
            }
        } else if let Some(loc) = find_gradle_dependency_source(&fqcn) {
            return Some(loc);
        }
    }

    // 2. Kotlin stdlib (String, List, MutableList, forEach, println, let, map, filter, ...)
    if let Some(loc) = lookup_in_kotlin_stdlib(word) {
        return Some(loc);
    }

    // 3. Default java.lang.* classes in JDK src.zip
    if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        if let Some(loc) = lookup_in_jdk_src(&format!("java.lang.{word}")) {
            return Some(loc);
        }
    }

    None
}

pub fn extract_doc_comment_above(text: &str, decl_line_1based: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    if decl_line_1based <= 1 || decl_line_1based - 1 > lines.len() {
        return None;
    }

    let mut idx = decl_line_1based - 1;
    // Skip blank lines and annotations directly above the declaration
    let mut in_paren_annotation = false;
    while idx > 0 {
        let prev = lines[idx - 1].trim();
        if prev.is_empty() {
            idx -= 1;
            continue;
        }
        if prev.ends_with("*/") {
            break;
        }
        if in_paren_annotation {
            idx -= 1;
            if prev.starts_with('@') {
                in_paren_annotation = false;
            }
            continue;
        }
        if prev.starts_with('@') {
            idx -= 1;
            continue;
        }
        if prev.ends_with(')') && !prev.contains('(') {
            in_paren_annotation = true;
            idx -= 1;
            continue;
        }
        break;
    }

    if idx == 0 {
        return None;
    }

    let end_line = lines[idx - 1].trim();
    if !end_line.ends_with("*/") {
        return None;
    }

    // Single-line block comment: /** foo */ or /* foo */
    if end_line.starts_with("/*") {
        let inner = end_line
            .trim_start_matches("/**")
            .trim_start_matches("/*")
            .trim_end_matches("*/")
            .trim();
        return if inner.is_empty() {
            None
        } else {
            Some(inner.to_string())
        };
    }

    // Multi-line block comment: walk upward to opening /** or /*
    let end_idx = idx - 1;
    let mut start_idx = end_idx;
    let mut found_open = false;
    while start_idx > 0 {
        start_idx -= 1;
        let t = lines[start_idx].trim();
        if t.starts_with("/*") {
            found_open = true;
            break;
        }
    }
    if !found_open {
        return None;
    }

    let mut cleaned_lines: Vec<String> = Vec::new();
    for &raw in &lines[start_idx..=end_idx] {
        let mut s = raw.trim();
        if let Some(rest) = s.strip_prefix("/**") {
            s = rest;
        } else if let Some(rest) = s.strip_prefix("/*") {
            s = rest;
        }
        if let Some(rest) = s.strip_suffix("*/") {
            s = rest;
        }
        s = s.trim();
        if let Some(rest) = s.strip_prefix('*') {
            s = rest.trim_start();
        }
        cleaned_lines.push(s.to_string());
    }

    while cleaned_lines.first().map(|s| s.is_empty()).unwrap_or(false) {
        cleaned_lines.remove(0);
    }
    while cleaned_lines.last().map(|s| s.is_empty()).unwrap_or(false) {
        cleaned_lines.pop();
    }

    if cleaned_lines.is_empty() {
        return None;
    }

    // Collapse consecutive blank lines
    let mut out = Vec::new();
    let mut prev_blank = false;
    for l in cleaned_lines {
        if l.is_empty() {
            if !prev_blank {
                out.push(String::new());
            }
            prev_blank = true;
        } else {
            out.push(l);
            prev_blank = false;
        }
    }

    Some(out.join("\n"))
}

fn find_java_member_declaration_line(text: &str, word: &str) -> Option<(usize, String)> {
    let needle_paren = format!("{word}(");
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            continue;
        }
        if trimmed.starts_with("return ") || trimmed.starts_with("if ") || trimmed.starts_with("while ") || trimmed.starts_with("for ") {
            continue;
        }
        if let Some(pos) = trimmed.find(&needle_paren) {
            let before_ok = pos == 0 || trimmed.as_bytes()[pos - 1] == b' ';
            let looks_like_decl = trimmed.contains("public ")
                || trimmed.contains("protected ")
                || trimmed.contains("private ")
                || trimmed.contains("default ")
                || trimmed.contains("static ")
                || trimmed.ends_with('{')
                || trimmed.ends_with(';');
            if before_ok && looks_like_decl && !trimmed.contains(" = ") && !trimmed.contains("new ") {
                return Some((idx + 1, trimmed.trim_end_matches('{').trim().to_string()));
            }
        }
    }
    None
}

fn format_hover_payload(sig: &str, doc: Option<&str>, footer: &str) -> String {
    match doc {
        Some(d) if !d.is_empty() => format!("{sig}\n---\n{d}\n---\n{footer}"),
        _ => format!("{sig}\n---\n{footer}"),
    }
}

pub fn resolve_hover_in_source(
    file_path: &str,
    source: &str,
    cursor_line: usize,
    _cursor_col: usize,
    word: &str,
) -> Option<LspHover> {
    if word.is_empty() {
        return None;
    }

    let lower = file_path.to_lowercase();
    let is_java = lower.ends_with(".java");
    let is_kt = lower.ends_with(".kt") || lower.ends_with(".kts");
    if !is_java && !is_kt {
        return None;
    }

    let file_name = file_path
        .rsplit_once('!')
        .map(|(_, entry)| entry.rsplit('/').next().unwrap_or(entry))
        .unwrap_or_else(|| {
            Path::new(file_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(file_path)
        });

    let lib_label = if file_path.contains("src.zip") {
        "JDK"
    } else if file_path.contains("kotlin-stdlib") {
        "kotlin-stdlib"
    } else if file_path.starts_with("zip://") || file_path.starts_with("javap://") {
        "外部依赖"
    } else {
        "源码"
    };

    // Check if the cursor line itself is the declaration of `word`
    let mut hit: Option<(usize, String)> = None;
    if let Some(raw_line) = source.lines().nth(cursor_line.saturating_sub(1)) {
        let trimmed = raw_line.trim();
        let is_decl_line = (is_kt
            && (trimmed.contains(&format!("fun {word}("))
                || trimmed.contains(&format!("fun {word}<"))
                || trimmed.contains(&format!(".{word}("))
                || trimmed.contains(&format!(".{word}<"))
                || trimmed.contains(&format!("class {word}"))
                || trimmed.contains(&format!("interface {word}"))
                || trimmed.contains(&format!("object {word}"))))
            || (is_java
                && (trimmed.contains(&format!(" {word}("))
                    || trimmed.contains(&format!("class {word}"))
                    || trimmed.contains(&format!("interface {word}"))
                    || trimmed.contains(&format!("enum {word}"))
                    || trimmed.contains(&format!("record {word}"))));
        if is_decl_line {
            hit = Some((cursor_line, trimmed.trim_end_matches('{').trim().to_string()));
        }
    }

    if hit.is_none() {
        hit = if is_kt {
            find_kt_declaration_line(source, word)
        } else {
            find_java_declaration_line(source, word)
                .or_else(|| find_java_member_declaration_line(source, word))
        };
    }

    let (decl_line, sig) = hit?;
    let doc = extract_doc_comment_above(source, decl_line);
    let footer = format!("{lib_label} · {file_name}:{decl_line}");

    Some(LspHover {
        contents: format_hover_payload(&sig, doc.as_deref(), &footer),
        range_line: Some(decl_line),
    })
}

pub fn resolve_library_hover(source: &str, word: &str) -> Option<LspHover> {
    let loc = resolve_library_definition(source, word)?;
    let (archive_path, entry_path) = loc
        .path
        .strip_prefix("zip://")
        .and_then(|s| s.split_once('!'))?;

    let text = read_zip_entry_text(Path::new(archive_path), entry_path)?;
    let line_text = text
        .lines()
        .nth(loc.line.saturating_sub(1))
        .unwrap_or(word)
        .trim()
        .trim_end_matches('{')
        .trim();
    let doc = extract_doc_comment_above(&text, loc.line);
    let file_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
    let lib_name = if archive_path.contains("src.zip") {
        "JDK"
    } else if archive_path.contains("kotlin-stdlib") {
        "kotlin-stdlib"
    } else {
        "外部依赖"
    };

    Some(LspHover {
        contents: format_hover_payload(
            line_text,
            doc.as_deref(),
            &format!("{lib_name} · {file_name}:{}", loc.line),
        ),
        range_line: Some(loc.line),
    })
}

pub fn find_sibling_sources_jar(class_jar_path: &str) -> Option<PathBuf> {
    let jar = Path::new(class_jar_path);
    let fname = jar.file_name()?.to_str()?;
    let sources_name = fname.strip_suffix(".jar")?.to_string() + "-sources.jar";
    let direct = jar.parent()?.join(&sources_name);
    if direct.is_file() {
        return Some(direct);
    }
    // Gradle cache stores binary jar and sources jar in sibling hash directories under version dir
    if let Some(version_dir) = jar.parent()?.parent() {
        return find_first_matching_file(version_dir, "-sources.jar", 3);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace;

    #[test]
    fn test_kotlin_stdlib_jump_foreach_and_string() {
        if find_kotlin_stdlib_sources_jar().is_none() {
            return;
        }
        let foreach_loc = resolve_library_definition("fun main() { listOf(1).forEach {} }", "forEach")
            .expect("should resolve forEach in kotlin-stdlib-sources.jar");
        assert!(foreach_loc.path.starts_with("zip://"));
        assert!(foreach_loc.path.contains("_Collections.kt"));

        let loaded = workspace::read_file_content(foreach_loc.path.clone()).unwrap();
        assert!(loaded.is_readonly);
        assert_eq!(loaded.library_label.as_deref(), Some("kotlin-stdlib"));
        assert!(loaded.content.contains("forEach"));

        let string_loc = resolve_library_definition("val s: String = \"hi\"", "String")
            .expect("should resolve String in kotlin-stdlib-sources.jar");
        assert!(string_loc.path.contains("String.kt"));
    }

    #[test]
    fn test_jdk_src_zip_and_javap_fallback() {
        if find_jdk_src_zip().is_none() {
            return;
        }
        let src = "import java.time.Instant\nval now = Instant.now()";
        let loc = resolve_library_definition(src, "Instant")
            .expect("should resolve Instant in JDK src.zip");
        assert!(loc.path.starts_with("zip://"));
        assert!(loc.path.contains("java.base/java/time/Instant.java"));

        let loaded = workspace::read_file_content(loc.path.clone()).unwrap();
        assert!(loaded.is_readonly);
        assert!(loaded.content.contains("public final class Instant"));

        // Verify hover includes KDoc/Javadoc comments (not just signature)
        let hover_instant = resolve_library_hover(src, "Instant").expect("hover Instant");
        assert!(
            hover_instant.contents.contains("---"),
            "expected structured hover with doc comment: {}",
            hover_instant.contents
        );
        assert!(
            hover_instant.contents.len() > 80,
            "expected Javadoc text in hover, got: {}",
            hover_instant.contents
        );

        let hover_foreach = resolve_library_hover("listOf(1).forEach {}", "forEach")
            .expect("hover forEach");
        assert!(
            hover_foreach.contents.contains("action") || hover_foreach.contents.contains("Performs"),
            "expected KDoc text for forEach, got: {}",
            hover_foreach.contents
        );

        // Verify hover directly inside a read-only system library file
        let in_lib_hover = resolve_hover_in_source(&loc.path, &loaded.content, loc.line, 25, "Instant")
            .expect("hover inside Instant.java");
        assert!(in_lib_hover.contents.contains("JDK"));
        assert!(in_lib_hover.contents.len() > 80);

        // Verify javap:// read-only fallback
        let javap_loaded = workspace::read_file_content("javap://jrt!java/lang/String.class".into()).unwrap();
        assert!(javap_loaded.is_readonly);
        assert!(javap_loaded.content.contains("class java.lang.String"));
        assert_eq!(javap_loaded.library_label.as_deref(), Some("Bytecode (javap)"));
    }
}
