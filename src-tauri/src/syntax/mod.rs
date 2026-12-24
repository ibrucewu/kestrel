use std::time::Instant;

use serde::Serialize;
use tree_sitter::{Node, Parser};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SymbolKind {
    Package,
    Class,
    Interface,
    Object,
    Enum,
    CompanionObject,
    Function,
    Property,
    TypeAlias,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: SymbolKind,
    pub detail: Option<String>,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub children: Vec<DocumentSymbol>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParseOutlineResult {
    pub symbols: Vec<DocumentSymbol>,
    pub parse_time_us: u64,
    pub has_syntax_errors: bool,
    pub error_lines: Vec<usize>,
}

fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

fn find_first_identifier(node: Node<'_>, source: &str) -> Option<String> {
    if let Some(name_node) = node.child_by_field_name("name") {
        let text = node_text(name_node, source).trim();
        if !text.is_empty() {
            return Some(text.to_string());
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "type_identifier" | "simple_identifier" | "identifier" => {
                let text = node_text(child, source).trim();
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
            "variable_declaration" => {
                if let Some(found) = find_first_identifier(child, source) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_modifiers(node: Node<'_>, source: &str) -> Vec<String> {
    let mut mods = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "modifiers" {
            let mut mod_cursor = child.walk();
            for m in child.children(&mut mod_cursor) {
                let kind = m.kind();
                if kind == "class_modifier"
                    || kind == "inheritance_modifier"
                    || kind == "function_modifier"
                    || kind == "visibility_modifier"
                {
                    let text = node_text(m, source).trim();
                    if !text.is_empty() {
                        mods.push(text.to_string());
                    }
                }
            }
        }
    }
    mods
}

fn has_keyword_token(node: Node<'_>, keyword: &str, source: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == keyword || (!child.is_named() && node_text(child, source) == keyword) {
            return true;
        }
    }
    false
}

fn extract_compact_signature(node: Node<'_>, source: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "function_value_parameters" => {
                let raw = node_text(child, source).split_whitespace().collect::<Vec<_>>().join(" ");
                if !raw.is_empty() {
                    let char_count = raw.chars().count();
                    parts.push(if char_count > 160 {
                        let truncated: String = raw.chars().take(156).collect();
                        format!("{truncated}...)")
                    } else {
                        raw
                    });
                }
            }
            "user_type" | "nullable_type" | "function_type" => {
                let ret = node_text(child, source).trim();
                if !ret.is_empty() && !parts.is_empty() {
                    parts.push(format!(": {ret}"));
                    break;
                }
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(""))
    }
}

fn extract_property_detail(node: Node<'_>, source: &str) -> Option<String> {
    let binding = if has_keyword_token(node, "var", source) {
        "var"
    } else {
        "val"
    };
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "variable_declaration" {
            let mut inner = child.walk();
            for item in child.children(&mut inner) {
                if item.kind() == "user_type" || item.kind() == "nullable_type" || item.kind() == "function_type" {
                    let ty = node_text(item, source).trim();
                    if !ty.is_empty() {
                        return Some(format!("{binding} : {ty}"));
                    }
                }
            }
        }
    }
    Some(binding.to_string())
}

fn collect_body_symbols(node: Node<'_>, source: &str, out: &mut Vec<DocumentSymbol>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "class_body" || child.kind() == "enum_class_body" {
            let mut body_cursor = child.walk();
            for member in child.children(&mut body_cursor) {
                collect_symbols(member, source, out);
            }
        }
    }
}

fn collect_symbols(node: Node<'_>, source: &str, out: &mut Vec<DocumentSymbol>) {
    let start = node.start_position();
    let end = node.end_position();

    match node.kind() {
        "package_header" => {
            let mut name = String::new();
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "qualified_identifier" || child.kind() == "identifier" {
                    name = node_text(child, source).trim().to_string();
                    break;
                }
            }
            if !name.is_empty() {
                out.push(DocumentSymbol {
                    name,
                    kind: SymbolKind::Package,
                    detail: Some("package".to_string()),
                    line: start.row + 1,
                    column: start.column + 1,
                    end_line: end.row + 1,
                    children: Vec::new(),
                });
            }
        }
        "class_declaration" => {
            let modifiers = collect_modifiers(node, source);
            let is_interface = has_keyword_token(node, "interface", source);
            let is_enum = modifiers.iter().any(|m| m == "enum") || has_keyword_token(node, "enum", source);
            let kind = if is_interface {
                SymbolKind::Interface
            } else if is_enum {
                SymbolKind::Enum
            } else {
                SymbolKind::Class
            };
            let base = if is_interface {
                "interface"
            } else if is_enum {
                "enum class"
            } else {
                "class"
            };
            let prefix_mods: Vec<&str> = modifiers
                .iter()
                .map(String::as_str)
                .filter(|m| *m != "enum" && *m != "public")
                .collect();
            let detail = if prefix_mods.is_empty() {
                base.to_string()
            } else {
                format!("{} {base}", prefix_mods.join(" "))
            };
            let name = find_first_identifier(node, source).unwrap_or_else(|| "<anonymous>".to_string());
            let mut children = Vec::new();
            collect_body_symbols(node, source, &mut children);
            out.push(DocumentSymbol {
                name,
                kind,
                detail: Some(detail),
                line: start.row + 1,
                column: start.column + 1,
                end_line: end.row + 1,
                children,
            });
        }
        "object_declaration" => {
            let name = find_first_identifier(node, source).unwrap_or_else(|| "<object>".to_string());
            let mut children = Vec::new();
            collect_body_symbols(node, source, &mut children);
            out.push(DocumentSymbol {
                name,
                kind: SymbolKind::Object,
                detail: Some("object".to_string()),
                line: start.row + 1,
                column: start.column + 1,
                end_line: end.row + 1,
                children,
            });
        }
        "companion_object" => {
            let name = find_first_identifier(node, source).unwrap_or_else(|| "Companion".to_string());
            let mut children = Vec::new();
            collect_body_symbols(node, source, &mut children);
            out.push(DocumentSymbol {
                name,
                kind: SymbolKind::CompanionObject,
                detail: Some("companion object".to_string()),
                line: start.row + 1,
                column: start.column + 1,
                end_line: end.row + 1,
                children,
            });
        }
        "function_declaration" => {
            let name = find_first_identifier(node, source).unwrap_or_else(|| "<fun>".to_string());
            let detail = extract_compact_signature(node, source);
            out.push(DocumentSymbol {
                name,
                kind: SymbolKind::Function,
                detail,
                line: start.row + 1,
                column: start.column + 1,
                end_line: end.row + 1,
                children: Vec::new(),
            });
        }
        "property_declaration" => {
            if let Some(name) = find_first_identifier(node, source) {
                let detail = extract_property_detail(node, source);
                out.push(DocumentSymbol {
                    name,
                    kind: SymbolKind::Property,
                    detail,
                    line: start.row + 1,
                    column: start.column + 1,
                    end_line: end.row + 1,
                    children: Vec::new(),
                });
            }
        }
        "type_alias" => {
            if let Some(name) = find_first_identifier(node, source) {
                out.push(DocumentSymbol {
                    name,
                    kind: SymbolKind::TypeAlias,
                    detail: Some("typealias".to_string()),
                    line: start.row + 1,
                    column: start.column + 1,
                    end_line: end.row + 1,
                    children: Vec::new(),
                });
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect_symbols(child, source, out);
            }
        }
    }
}

fn collect_errors(node: Node<'_>, error_lines: &mut Vec<usize>) {
    if node.is_error() || node.is_missing() {
        let line = node.start_position().row + 1;
        if !error_lines.contains(&line) {
            error_lines.push(line);
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_errors(child, error_lines);
    }
}

pub fn parse_kotlin_outline_sync(source: &str) -> Result<ParseOutlineResult, AppError> {
    let start = Instant::now();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .map_err(|err| AppError::ParseError(format!("无法加载 Kotlin 语法: {err}")))?;

    let tree = parser
        .parse(source, None)
        .ok_or_else(|| AppError::ParseError("Tree-sitter 解析失败".to_string()))?;

    let root = tree.root_node();
    let mut symbols = Vec::new();
    collect_symbols(root, source, &mut symbols);

    let mut error_lines = Vec::new();
    if root.has_error() {
        collect_errors(root, &mut error_lines);
        error_lines.sort_unstable();
    }

    let parse_time_us = start.elapsed().as_micros() as u64;

    Ok(ParseOutlineResult {
        symbols,
        parse_time_us,
        has_syntax_errors: !error_lines.is_empty(),
        error_lines,
    })
}

#[tauri::command]
pub async fn parse_kotlin_outline(source: String) -> Result<ParseOutlineResult, AppError> {
    tauri::async_runtime::spawn_blocking(move || parse_kotlin_outline_sync(&source))
        .await
        .map_err(|e| AppError::ParseError(format!("语法解析线程异常: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_symbol<'a>(symbols: &'a [DocumentSymbol], name: &str) -> Option<&'a DocumentSymbol> {
        for sym in symbols {
            if sym.name == name {
                return Some(sym);
            }
            if let Some(child) = find_symbol(&sym.children, name) {
                return Some(child);
            }
        }
        None
    }

    #[test]
    fn test_parse_rich_kotlin_outline() {
        let sample = r#"
package com.kestrel.demo

typealias TaskFilter = (Task) -> Boolean

enum class Priority(val level: Int) {
    LOW(1),
    HIGH(3)
}

sealed interface TaskResult<out T> {
    data class Success<T>(val value: T) : TaskResult<T>
    data class Failure(val reason: String) : TaskResult<Nothing>
}

data class Task(val id: String, val title: String) {
    companion object {
        fun quick(id: String): Task = Task(id, id)
    }
}

object TaskRegistry {
    private val items = mutableListOf<Task>()
    fun register(task: Task): Task = task
}

fun main() {
    println("ready")
}
"#;

        let result = parse_kotlin_outline_sync(sample).expect("parse should succeed");
        assert!(!result.has_syntax_errors, "unexpected errors: {:?}", result.error_lines);

        let pkg = find_symbol(&result.symbols, "com.kestrel.demo");
        assert_eq!(pkg.map(|s| s.kind), Some(SymbolKind::Package));

        assert_eq!(find_symbol(&result.symbols, "TaskFilter").map(|s| s.kind), Some(SymbolKind::TypeAlias));
        assert_eq!(find_symbol(&result.symbols, "Priority").map(|s| s.kind), Some(SymbolKind::Enum));
        assert_eq!(find_symbol(&result.symbols, "TaskResult").map(|s| s.kind), Some(SymbolKind::Interface));
        assert_eq!(find_symbol(&result.symbols, "Success").map(|s| s.kind), Some(SymbolKind::Class));
        assert_eq!(find_symbol(&result.symbols, "Task").map(|s| s.kind), Some(SymbolKind::Class));
        assert_eq!(find_symbol(&result.symbols, "Companion").map(|s| s.kind), Some(SymbolKind::CompanionObject));
        assert_eq!(find_symbol(&result.symbols, "quick").map(|s| s.kind), Some(SymbolKind::Function));
        assert_eq!(find_symbol(&result.symbols, "TaskRegistry").map(|s| s.kind), Some(SymbolKind::Object));
        assert_eq!(find_symbol(&result.symbols, "items").map(|s| s.kind), Some(SymbolKind::Property));
        assert_eq!(find_symbol(&result.symbols, "register").map(|s| s.kind), Some(SymbolKind::Function));
        assert_eq!(find_symbol(&result.symbols, "main").map(|s| s.kind), Some(SymbolKind::Function));
    }

    #[test]
    fn test_parse_detects_syntax_errors() {
        let broken = r#"
fun broken( {
    val x = 1 +
}
"#;
        let result = parse_kotlin_outline_sync(broken).expect("parse should return result");
        assert!(result.has_syntax_errors);
        assert!(!result.error_lines.is_empty());
    }
}
