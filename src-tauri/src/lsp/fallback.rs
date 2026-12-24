use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use ignore::WalkBuilder;

use crate::lsp::libraries;
use crate::lsp::{ImportCandidate, LspCompletionItem, LspHover, LspLocation};
use crate::syntax::{self, DocumentSymbol, SymbolKind};

/// Curated high-frequency JVM / Kotlin auto-import catalog: (symbol, fqcn, kind, source_label)
const AUTO_IMPORT_CATALOG: &[(&str, &str, &str, &str)] = &[
    // java.util collections & helpers
    ("List", "java.util.List", "interface", "JDK · java.util"),
    ("ArrayList", "java.util.ArrayList", "class", "JDK · java.util"),
    ("LinkedList", "java.util.LinkedList", "class", "JDK · java.util"),
    ("Map", "java.util.Map", "interface", "JDK · java.util"),
    ("HashMap", "java.util.HashMap", "class", "JDK · java.util"),
    ("LinkedHashMap", "java.util.LinkedHashMap", "class", "JDK · java.util"),
    ("TreeMap", "java.util.TreeMap", "class", "JDK · java.util"),
    ("Set", "java.util.Set", "interface", "JDK · java.util"),
    ("HashSet", "java.util.HashSet", "class", "JDK · java.util"),
    ("LinkedHashSet", "java.util.LinkedHashSet", "class", "JDK · java.util"),
    ("TreeSet", "java.util.TreeSet", "class", "JDK · java.util"),
    ("Queue", "java.util.Queue", "interface", "JDK · java.util"),
    ("Deque", "java.util.Deque", "interface", "JDK · java.util"),
    ("ArrayDeque", "java.util.ArrayDeque", "class", "JDK · java.util"),
    ("PriorityQueue", "java.util.PriorityQueue", "class", "JDK · java.util"),
    ("Collections", "java.util.Collections", "class", "JDK · java.util"),
    ("Arrays", "java.util.Arrays", "class", "JDK · java.util"),
    ("Objects", "java.util.Objects", "class", "JDK · java.util"),
    ("Optional", "java.util.Optional", "class", "JDK · java.util"),
    ("UUID", "java.util.UUID", "class", "JDK · java.util"),
    ("Date", "java.util.Date", "class", "JDK · java.util"),
    ("Calendar", "java.util.Calendar", "class", "JDK · java.util"),
    ("Locale", "java.util.Locale", "class", "JDK · java.util"),
    ("Properties", "java.util.Properties", "class", "JDK · java.util"),
    ("Scanner", "java.util.Scanner", "class", "JDK · java.util"),
    ("Base64", "java.util.Base64", "class", "JDK · java.util"),
    ("Random", "java.util.Random", "class", "JDK · java.util"),
    ("Timer", "java.util.Timer", "class", "JDK · java.util"),
    ("TimerTask", "java.util.TimerTask", "class", "JDK · java.util"),
    ("StringJoiner", "java.util.StringJoiner", "class", "JDK · java.util"),
    ("BitSet", "java.util.BitSet", "class", "JDK · java.util"),
    ("EnumMap", "java.util.EnumMap", "class", "JDK · java.util"),
    ("EnumSet", "java.util.EnumSet", "class", "JDK · java.util"),
    // java.util.concurrent
    ("ConcurrentHashMap", "java.util.concurrent.ConcurrentHashMap", "class", "JDK · java.util.concurrent"),
    ("CopyOnWriteArrayList", "java.util.concurrent.CopyOnWriteArrayList", "class", "JDK · java.util.concurrent"),
    ("CompletableFuture", "java.util.concurrent.CompletableFuture", "class", "JDK · java.util.concurrent"),
    ("Executors", "java.util.concurrent.Executors", "class", "JDK · java.util.concurrent"),
    ("ExecutorService", "java.util.concurrent.ExecutorService", "interface", "JDK · java.util.concurrent"),
    ("CountDownLatch", "java.util.concurrent.CountDownLatch", "class", "JDK · java.util.concurrent"),
    ("Semaphore", "java.util.concurrent.Semaphore", "class", "JDK · java.util.concurrent"),
    ("TimeUnit", "java.util.concurrent.TimeUnit", "enum", "JDK · java.util.concurrent"),
    ("AtomicInteger", "java.util.concurrent.atomic.AtomicInteger", "class", "JDK · atomic"),
    ("AtomicLong", "java.util.concurrent.atomic.AtomicLong", "class", "JDK · atomic"),
    ("AtomicBoolean", "java.util.concurrent.atomic.AtomicBoolean", "class", "JDK · atomic"),
    ("AtomicReference", "java.util.concurrent.atomic.AtomicReference", "class", "JDK · atomic"),
    ("ReentrantLock", "java.util.concurrent.locks.ReentrantLock", "class", "JDK · locks"),
    // java.time
    ("LocalDate", "java.time.LocalDate", "class", "JDK · java.time"),
    ("LocalTime", "java.time.LocalTime", "class", "JDK · java.time"),
    ("LocalDateTime", "java.time.LocalDateTime", "class", "JDK · java.time"),
    ("ZonedDateTime", "java.time.ZonedDateTime", "class", "JDK · java.time"),
    ("OffsetDateTime", "java.time.OffsetDateTime", "class", "JDK · java.time"),
    ("Instant", "java.time.Instant", "class", "JDK · java.time"),
    ("Duration", "java.time.Duration", "class", "JDK · java.time"),
    ("Period", "java.time.Period", "class", "JDK · java.time"),
    ("ZoneId", "java.time.ZoneId", "class", "JDK · java.time"),
    ("DateTimeFormatter", "java.time.format.DateTimeFormatter", "class", "JDK · java.time.format"),
    // java.io & java.nio
    ("File", "java.io.File", "class", "JDK · java.io"),
    ("InputStream", "java.io.InputStream", "class", "JDK · java.io"),
    ("OutputStream", "java.io.OutputStream", "class", "JDK · java.io"),
    ("FileInputStream", "java.io.FileInputStream", "class", "JDK · java.io"),
    ("FileOutputStream", "java.io.FileOutputStream", "class", "JDK · java.io"),
    ("ByteArrayInputStream", "java.io.ByteArrayInputStream", "class", "JDK · java.io"),
    ("ByteArrayOutputStream", "java.io.ByteArrayOutputStream", "class", "JDK · java.io"),
    ("BufferedReader", "java.io.BufferedReader", "class", "JDK · java.io"),
    ("BufferedWriter", "java.io.BufferedWriter", "class", "JDK · java.io"),
    ("InputStreamReader", "java.io.InputStreamReader", "class", "JDK · java.io"),
    ("OutputStreamWriter", "java.io.OutputStreamWriter", "class", "JDK · java.io"),
    ("PrintWriter", "java.io.PrintWriter", "class", "JDK · java.io"),
    ("IOException", "java.io.IOException", "class", "JDK · java.io"),
    ("Serializable", "java.io.Serializable", "interface", "JDK · java.io"),
    ("Closeable", "java.io.Closeable", "interface", "JDK · java.io"),
    ("Path", "java.nio.file.Path", "interface", "JDK · java.nio.file"),
    ("Paths", "java.nio.file.Paths", "class", "JDK · java.nio.file"),
    ("Files", "java.nio.file.Files", "class", "JDK · java.nio.file"),
    ("StandardOpenOption", "java.nio.file.StandardOpenOption", "enum", "JDK · java.nio.file"),
    ("Charset", "java.nio.charset.Charset", "class", "JDK · java.nio.charset"),
    ("StandardCharsets", "java.nio.charset.StandardCharsets", "class", "JDK · java.nio.charset"),
    ("ByteBuffer", "java.nio.ByteBuffer", "class", "JDK · java.nio"),
    // java.math / java.net / java.util.regex
    ("BigDecimal", "java.math.BigDecimal", "class", "JDK · java.math"),
    ("BigInteger", "java.math.BigInteger", "class", "JDK · java.math"),
    ("RoundingMode", "java.math.RoundingMode", "enum", "JDK · java.math"),
    ("URI", "java.net.URI", "class", "JDK · java.net"),
    ("URL", "java.net.URL", "class", "JDK · java.net"),
    ("URLEncoder", "java.net.URLEncoder", "class", "JDK · java.net"),
    ("URLDecoder", "java.net.URLDecoder", "class", "JDK · java.net"),
    ("HttpClient", "java.net.http.HttpClient", "class", "JDK · java.net.http"),
    ("HttpRequest", "java.net.http.HttpRequest", "class", "JDK · java.net.http"),
    ("HttpResponse", "java.net.http.HttpResponse", "interface", "JDK · java.net.http"),
    ("Pattern", "java.util.regex.Pattern", "class", "JDK · java.util.regex"),
    ("Matcher", "java.util.regex.Matcher", "class", "JDK · java.util.regex"),
    // Kotlin stdlib (non-default imports)
    ("thread", "kotlin.concurrent.thread", "function", "kotlin.concurrent"),
    ("measureTimeMillis", "kotlin.system.measureTimeMillis", "function", "kotlin.system"),
    ("measureNanoTime", "kotlin.system.measureNanoTime", "function", "kotlin.system"),
    ("exitProcess", "kotlin.system.exitProcess", "function", "kotlin.system"),
    ("Random", "kotlin.random.Random", "class", "kotlin.random"),
    ("Duration", "kotlin.time.Duration", "class", "kotlin.time"),
    ("DurationUnit", "kotlin.time.DurationUnit", "enum", "kotlin.time"),
    ("measureTime", "kotlin.time.measureTime", "function", "kotlin.time"),
    ("max", "kotlin.math.max", "function", "kotlin.math"),
    ("min", "kotlin.math.min", "function", "kotlin.math"),
    ("abs", "kotlin.math.abs", "function", "kotlin.math"),
    ("sqrt", "kotlin.math.sqrt", "function", "kotlin.math"),
    ("pow", "kotlin.math.pow", "function", "kotlin.math"),
    ("roundToInt", "kotlin.math.roundToInt", "function", "kotlin.math"),
    ("ceil", "kotlin.math.ceil", "function", "kotlin.math"),
    ("floor", "kotlin.math.floor", "function", "kotlin.math"),
    ("ReadOnlyProperty", "kotlin.properties.ReadOnlyProperty", "interface", "kotlin.properties"),
    ("Delegates", "kotlin.properties.Delegates", "class", "kotlin.properties"),
    ("KClass", "kotlin.reflect.KClass", "interface", "kotlin.reflect"),
    ("KProperty", "kotlin.reflect.KProperty", "interface", "kotlin.reflect"),
    ("WeakReference", "java.lang.ref.WeakReference", "class", "JDK · java.lang.ref"),
];

static JDK_CLASS_INDEX: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();

fn jdk_class_index() -> &'static HashMap<String, Vec<String>> {
    JDK_CLASS_INDEX.get_or_init(|| {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        let Some(src_zip) = libraries::find_jdk_src_zip() else {
            return map;
        };
        let Ok(file) = fs::File::open(&src_zip) else {
            return map;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            return map;
        };
        for i in 0..archive.len() {
            let Ok(entry) = archive.by_index(i) else {
                continue;
            };
            let name = entry.name().to_string();
            drop(entry);
            if !name.ends_with(".java") {
                continue;
            }
            // Entry format in JDK 9+: `<module>/java/util/List.java`
            let rel = match name.split_once('/') {
                Some((_, r)) => r,
                None => &name,
            };
            if !(rel.starts_with("java/") || rel.starts_with("javax/")) {
                continue;
            }
            let without_ext = &rel[..rel.len() - 5];
            let Some((_, class_name)) = without_ext.rsplit_once('/') else {
                continue;
            };
            if class_name.is_empty()
                || class_name == "package-info"
                || class_name == "module-info"
                || !class_name.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)
            {
                continue;
            }
            let fqcn = without_ext.replace('/', ".");
            if fqcn.starts_with("java.lang.") && fqcn.matches('.').count() == 2 {
                // `java.lang.*` is auto-imported by Kotlin/JVM
                continue;
            }
            let list = map.entry(class_name.to_string()).or_default();
            if !list.contains(&fqcn) {
                list.push(fqcn);
            }
        }
        for list in map.values_mut() {
            list.sort();
        }
        map
    })
}

fn extract_package_name(source: &str) -> Option<String> {
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') || trimmed.starts_with("@file:") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("package ") {
            let pkg = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches(';');
            if !pkg.is_empty() {
                return Some(pkg.to_string());
            }
        }
        if trimmed.starts_with("import ") || trimmed.starts_with("class ") || trimmed.starts_with("fun ") {
            break;
        }
    }
    None
}

fn is_already_imported(source: &str, fqcn: &str) -> bool {
    let pkg = fqcn.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
    if !pkg.is_empty() {
        if let Some(file_pkg) = extract_package_name(source) {
            if file_pkg == pkg {
                return true;
            }
        }
    }
    let exact = format!("import {fqcn}");
    let wildcard = if pkg.is_empty() {
        String::new()
    } else {
        format!("import {pkg}.*")
    };
    for line in source.lines() {
        let trimmed = line.trim().trim_end_matches(';');
        if trimmed == exact || trimmed.starts_with(&format!("{exact} as ")) {
            return true;
        }
        if !wildcard.is_empty() && trimmed == wildcard {
            return true;
        }
    }
    false
}

/// Resolve all unimported candidates for a symbol name (workspace classes, curated stdlib/JDK, full JDK src.zip).
pub fn resolve_import_candidates(
    workspace_path: &str,
    current_file: &str,
    source: &str,
    symbol: &str,
) -> Vec<ImportCandidate> {
    let sym = symbol.trim();
    if sym.is_empty() {
        return Vec::new();
    }

    let mut seen_fqcn = HashSet::new();
    let mut out = Vec::new();

    let mut push_cand = |fqcn: String, kind: &str, source_label: String| {
        if fqcn.is_empty() || !fqcn.contains('.') {
            return;
        }
        if is_already_imported(source, &fqcn) || !seen_fqcn.insert(fqcn.clone()) {
            return;
        }
        let package_name = fqcn
            .rsplit_once('.')
            .map(|(p, _)| p.to_string())
            .unwrap_or_default();
        out.push(ImportCandidate {
            symbol: sym.to_string(),
            fqcn,
            package_name,
            kind: kind.to_string(),
            source_label,
        });
    };

    // 1. Workspace cross-package top-level symbols
    if !workspace_path.is_empty() {
        for file_idx in get_workspace_cached_files(workspace_path, current_file) {
            if let Some(ref pkg) = file_idx.package_name {
                for s in &file_idx.top_symbols {
                    if s.is_top_level && s.name == sym {
                        let fqcn = format!("{pkg}.{}", s.name);
                        push_cand(fqcn, s.kind, format!("项目 · {pkg}"));
                    }
                }
            }
        }
    }

    // 2. Curated high-frequency JDK / Kotlin catalog
    for (name, fqcn, kind, src_label) in AUTO_IMPORT_CATALOG {
        if *name == sym {
            push_cand((*fqcn).to_string(), kind, (*src_label).to_string());
        }
    }

    // 3. Full JDK src.zip index
    if let Some(fqcns) = jdk_class_index().get(sym) {
        for fqcn in fqcns {
            let pkg = fqcn.rsplit_once('.').map(|(p, _)| p).unwrap_or("JDK");
            push_cand(fqcn.clone(), "class", format!("JDK · {pkg}"));
        }
    }

    out.truncate(16);
    out
}

const KOTLIN_KEYWORDS: &[&str] = &[
    "fun", "val", "var", "class", "data", "sealed", "interface", "object",
    "companion", "enum", "override", "open", "abstract", "private", "protected",
    "internal", "public", "inline", "suspend", "return", "if", "else", "when",
    "for", "while", "try", "catch", "finally", "throw", "null", "true", "false",
    "is", "as", "in", "by", "this", "super", "import", "package", "typealias",
    "init", "constructor", "const", "lateinit", "lazy", "reified", "vararg",
];

const KOTLIN_STDLIB: &[(&str, &str)] = &[
    ("println", "fun println(message: Any?)"),
    ("print", "fun print(message: Any?)"),
    ("readln", "fun readln(): String"),
    ("readlnOrNull", "fun readlnOrNull(): String?"),
    ("listOf", "fun <T> listOf(vararg elements: T): List<T>"),
    ("mutableListOf", "fun <T> mutableListOf(vararg elements: T): MutableList<T>"),
    ("setOf", "fun <T> setOf(vararg elements: T): Set<T>"),
    ("mutableSetOf", "fun <T> mutableSetOf(vararg elements: T): MutableSet<T>"),
    ("mapOf", "fun <K, V> mapOf(vararg pairs: Pair<K, V>): Map<K, V>"),
    ("mutableMapOf", "fun <K, V> mutableMapOf(vararg pairs: Pair<K, V>): MutableMap<K, V>"),
    ("emptyList", "fun <T> emptyList(): List<T>"),
    ("emptySet", "fun <T> emptySet(): Set<T>"),
    ("emptyMap", "fun <K, V> emptyMap(): Map<K, V>"),
    ("buildString", "inline fun buildString(builderAction: StringBuilder.() -> Unit): String"),
    ("buildList", "inline fun <E> buildList(builderAction: MutableList<E>.() -> Unit): List<E>"),
    ("buildSet", "inline fun <E> buildSet(builderAction: MutableSet<E>.() -> Unit): Set<E>"),
    ("buildMap", "inline fun <K, V> buildMap(builderAction: MutableMap<K, V>.() -> Unit): Map<K, V>"),
    ("require", "fun require(value: Boolean, lazyMessage: () -> Any)"),
    ("check", "fun check(value: Boolean, lazyMessage: () -> Any)"),
    ("error", "fun error(message: Any): Nothing"),
    ("TODO", "fun TODO(reason: String): Nothing"),
    ("repeat", "inline fun repeat(times: Int, action: (Int) -> Unit)"),
    ("let", "inline fun <T, R> T.let(block: (T) -> R): R"),
    ("apply", "inline fun <T> T.apply(block: T.() -> Unit): T"),
    ("also", "inline fun <T> T.also(block: (T) -> Unit): T"),
    ("run", "inline fun <T, R> T.run(block: T.() -> R): R"),
    ("with", "inline fun <T, R> with(receiver: T, block: T.() -> R): R"),
    ("forEach", "inline fun <T> Iterable<T>.forEach(action: (T) -> Unit)"),
    ("map", "inline fun <T, R> Iterable<T>.map(transform: (T) -> R): List<R>"),
    ("filter", "inline fun <T> Iterable<T>.filter(predicate: (T) -> Boolean): List<T>"),
    ("firstOrNull", "fun <T> Iterable<T>.firstOrNull(predicate: (T) -> Boolean): T?"),
    ("sortedBy", "inline fun <T, R : Comparable<R>> Iterable<T>.sortedBy(selector: (T) -> R?): List<T>"),
    ("sortedByDescending", "inline fun <T, R : Comparable<R>> Iterable<T>.sortedByDescending(selector: (T) -> R?): List<T>"),
];

const LIST_MEMBERS: &[(&str, &str, &str)] = &[
    ("size", "property", "val size: Int"),
    ("indices", "property", "val indices: IntRange"),
    ("lastIndex", "property", "kotlin.collections 扩展 · val List<T>.lastIndex: Int"),
    ("forEach", "function", "kotlin.collections 扩展 · inline fun forEach(action: (T) -> Unit)"),
    ("forEachIndexed", "function", "kotlin.collections 扩展 · inline fun forEachIndexed(action: (Int, T) -> Unit)"),
    ("map", "function", "kotlin.collections 扩展 · inline fun <R> map(transform: (T) -> R): List<R>"),
    ("mapIndexed", "function", "kotlin.collections 扩展 · inline fun <R> mapIndexed(transform: (Int, T) -> R): List<R>"),
    ("mapNotNull", "function", "kotlin.collections 扩展 · inline fun <R> mapNotNull(transform: (T) -> R?): List<R>"),
    ("flatMap", "function", "kotlin.collections 扩展 · inline fun <R> flatMap(transform: (T) -> Iterable<R>): List<R>"),
    ("filter", "function", "kotlin.collections 扩展 · inline fun filter(predicate: (T) -> Boolean): List<T>"),
    ("filterNot", "function", "kotlin.collections 扩展 · inline fun filterNot(predicate: (T) -> Boolean): List<T>"),
    ("filterNotNull", "function", "kotlin.collections 扩展 · fun filterNotNull(): List<T>"),
    ("find", "function", "kotlin.collections 扩展 · inline fun find(predicate: (T) -> Boolean): T?"),
    ("findLast", "function", "kotlin.collections 扩展 · inline fun findLast(predicate: (T) -> Boolean): T?"),
    ("first", "function", "kotlin.collections 扩展 · fun first(): T"),
    ("firstOrNull", "function", "kotlin.collections 扩展 · fun firstOrNull(predicate: (T) -> Boolean): T?"),
    ("last", "function", "kotlin.collections 扩展 · fun last(): T"),
    ("lastOrNull", "function", "kotlin.collections 扩展 · fun lastOrNull(): T?"),
    ("get", "function", "operator fun get(index: Int): T"),
    ("getOrNull", "function", "kotlin.collections 扩展 · fun getOrNull(index: Int): T?"),
    ("any", "function", "kotlin.collections 扩展 · inline fun any(predicate: (T) -> Boolean): Boolean"),
    ("all", "function", "kotlin.collections 扩展 · inline fun all(predicate: (T) -> Boolean): Boolean"),
    ("none", "function", "kotlin.collections 扩展 · inline fun none(predicate: (T) -> Boolean): Boolean"),
    ("count", "function", "kotlin.collections 扩展 · inline fun count(predicate: (T) -> Boolean): Int"),
    ("take", "function", "kotlin.collections 扩展 · fun take(n: Int): List<T>"),
    ("takeLast", "function", "kotlin.collections 扩展 · fun takeLast(n: Int): List<T>"),
    ("drop", "function", "kotlin.collections 扩展 · fun drop(n: Int): List<T>"),
    ("dropLast", "function", "kotlin.collections 扩展 · fun dropLast(n: Int): List<T>"),
    ("reversed", "function", "kotlin.collections 扩展 · fun reversed(): List<T>"),
    ("sorted", "function", "kotlin.collections 扩展 · fun sorted(): List<T>"),
    ("sortedBy", "function", "kotlin.collections 扩展 · inline fun <R> sortedBy(selector: (T) -> R?): List<T>"),
    ("sortedByDescending", "function", "kotlin.collections 扩展 · inline fun <R> sortedByDescending(selector: (T) -> R?): List<T>"),
    ("distinct", "function", "kotlin.collections 扩展 · fun distinct(): List<T>"),
    ("distinctBy", "function", "kotlin.collections 扩展 · inline fun <K> distinctBy(selector: (T) -> K): List<T>"),
    ("groupBy", "function", "kotlin.collections 扩展 · inline fun <K> groupBy(keySelector: (T) -> K): Map<K, List<T>>"),
    ("associateBy", "function", "kotlin.collections 扩展 · inline fun <K> associateBy(keySelector: (T) -> K): Map<K, T>"),
    ("chunked", "function", "kotlin.collections 扩展 · fun chunked(size: Int): List<List<T>>"),
    ("joinToString", "function", "kotlin.collections 扩展 · fun joinToString(separator: CharSequence = \", \"): String"),
    ("fold", "function", "kotlin.collections 扩展 · inline fun <R> fold(initial: R, operation: (acc: R, T) -> R): R"),
    ("reduce", "function", "kotlin.collections 扩展 · inline fun reduce(operation: (acc: S, T) -> S): S"),
    ("isEmpty", "function", "fun isEmpty(): Boolean"),
    ("isNotEmpty", "function", "kotlin.collections 扩展 · fun isNotEmpty(): Boolean"),
    ("contains", "function", "operator fun contains(element: T): Boolean"),
    ("indexOf", "function", "fun indexOf(element: T): Int"),
    ("lastIndexOf", "function", "fun lastIndexOf(element: T): Int"),
    ("plus", "function", "kotlin.collections 扩展 · operator fun plus(element: T): List<T>"),
    ("minus", "function", "kotlin.collections 扩展 · operator fun minus(element: T): List<T>"),
    ("toList", "function", "kotlin.collections 扩展 · fun toList(): List<T>"),
    ("toMutableList", "function", "kotlin.collections 扩展 · fun toMutableList(): MutableList<T>"),
    ("toSet", "function", "kotlin.collections 扩展 · fun toSet(): Set<T>"),
    ("toMutableSet", "function", "kotlin.collections 扩展 · fun toMutableSet(): MutableSet<T>"),
];

const MUTABLE_LIST_EXTRA: &[(&str, &str, &str)] = &[
    ("add", "function", "fun add(element: E): Boolean"),
    ("addAll", "function", "fun addAll(elements: Collection<E>): Boolean"),
    ("remove", "function", "fun remove(element: E): Boolean"),
    ("removeAt", "function", "fun removeAt(index: Int): E"),
    ("removeIf", "function", "fun removeIf(filter: Predicate<E>): Boolean"),
    ("clear", "function", "fun clear()"),
    ("set", "function", "operator fun set(index: Int, element: E): E"),
    ("sort", "function", "kotlin.collections 扩展 · fun sort()"),
    ("sortBy", "function", "kotlin.collections 扩展 · inline fun <R> sortBy(selector: (T) -> R?)"),
];

const MAP_MEMBERS: &[(&str, &str, &str)] = &[
    ("size", "property", "val size: Int"),
    ("keys", "property", "val keys: Set<K>"),
    ("values", "property", "val values: Collection<V>"),
    ("entries", "property", "val entries: Set<Map.Entry<K, V>>"),
    ("get", "function", "operator fun get(key: K): V?"),
    ("getOrDefault", "function", "fun getOrDefault(key: K, defaultValue: V): V"),
    ("getOrElse", "function", "kotlin.collections 扩展 · inline fun getOrElse(key: K, defaultValue: () -> V): V"),
    ("containsKey", "function", "fun containsKey(key: K): Boolean"),
    ("containsValue", "function", "fun containsValue(value: V): Boolean"),
    ("isEmpty", "function", "fun isEmpty(): Boolean"),
    ("isNotEmpty", "function", "kotlin.collections 扩展 · fun isNotEmpty(): Boolean"),
    ("forEach", "function", "kotlin.collections 扩展 · inline fun forEach(action: (Map.Entry<K, V>) -> Unit)"),
    ("map", "function", "kotlin.collections 扩展 · inline fun <R> map(transform: (Map.Entry<K, V>) -> R): List<R>"),
    ("mapValues", "function", "kotlin.collections 扩展 · inline fun <R> mapValues(transform: (Map.Entry<K, V>) -> R): Map<K, R>"),
    ("mapKeys", "function", "kotlin.collections 扩展 · inline fun <R> mapKeys(transform: (Map.Entry<K, V>) -> R): Map<R, V>"),
    ("filter", "function", "kotlin.collections 扩展 · inline fun filter(predicate: (Map.Entry<K, V>) -> Boolean): Map<K, V>"),
    ("filterKeys", "function", "kotlin.collections 扩展 · inline fun filterKeys(predicate: (K) -> Boolean): Map<K, V>"),
    ("filterValues", "function", "kotlin.collections 扩展 · inline fun filterValues(predicate: (V) -> Boolean): Map<K, V>"),
    ("any", "function", "kotlin.collections 扩展 · inline fun any(predicate: (Map.Entry<K, V>) -> Boolean): Boolean"),
    ("all", "function", "kotlin.collections 扩展 · inline fun all(predicate: (Map.Entry<K, V>) -> Boolean): Boolean"),
    ("count", "function", "kotlin.collections 扩展 · inline fun count(predicate: (Map.Entry<K, V>) -> Boolean): Int"),
    ("toMap", "function", "kotlin.collections 扩展 · fun toMap(): Map<K, V>"),
    ("toMutableMap", "function", "kotlin.collections 扩展 · fun toMutableMap(): MutableMap<K, V>"),
    ("toList", "function", "kotlin.collections 扩展 · fun toList(): List<Pair<K, V>>"),
    ("orEmpty", "function", "kotlin.collections 扩展 · fun Map<K, V>?.orEmpty(): Map<K, V>"),
    ("plus", "function", "kotlin.collections 扩展 · operator fun plus(pair: Pair<K, V>): Map<K, V>"),
    ("minus", "function", "kotlin.collections 扩展 · operator fun minus(key: K): Map<K, V>"),
];

const MUTABLE_MAP_EXTRA: &[(&str, &str, &str)] = &[
    ("put", "function", "fun put(key: K, value: V): V?"),
    ("putAll", "function", "fun putAll(from: Map<K, V>)"),
    ("getOrPut", "function", "kotlin.collections 扩展 · inline fun getOrPut(key: K, defaultValue: () -> V): V"),
    ("remove", "function", "fun remove(key: K): V?"),
    ("clear", "function", "fun clear()"),
    ("set", "function", "kotlin.collections 扩展 · operator fun set(key: K, value: V)"),
];

const STRING_MEMBERS: &[(&str, &str, &str)] = &[
    // Core String / CharSequence properties & methods
    ("length", "property", "val length: Int"),
    ("indices", "property", "kotlin.text 扩展 · val CharSequence.indices: IntRange"),
    ("lastIndex", "property", "kotlin.text 扩展 · val CharSequence.lastIndex: Int"),
    ("get", "function", "operator fun get(index: Int): Char"),
    ("compareTo", "function", "operator fun compareTo(other: String): Int"),
    ("plus", "function", "operator fun plus(other: Any?): String"),
    ("subSequence", "function", "fun subSequence(startIndex: Int, endIndex: Int): CharSequence"),
    // Blank / Empty checks & defaults
    ("isEmpty", "function", "kotlin.text 扩展 · fun CharSequence.isEmpty(): Boolean"),
    ("isNotEmpty", "function", "kotlin.text 扩展 · fun CharSequence.isNotEmpty(): Boolean"),
    ("isBlank", "function", "kotlin.text 扩展 · fun CharSequence.isBlank(): Boolean"),
    ("isNotBlank", "function", "kotlin.text 扩展 · fun CharSequence.isNotBlank(): Boolean"),
    ("isNullOrEmpty", "function", "kotlin.text 扩展 · fun CharSequence?.isNullOrEmpty(): Boolean"),
    ("isNullOrBlank", "function", "kotlin.text 扩展 · fun CharSequence?.isNullOrBlank(): Boolean"),
    ("orEmpty", "function", "kotlin.text 扩展 · fun String?.orEmpty(): String"),
    ("ifEmpty", "function", "kotlin.text 扩展 · inline fun ifEmpty(defaultValue: () -> String): String"),
    ("ifBlank", "function", "kotlin.text 扩展 · inline fun ifBlank(defaultValue: () -> String): String"),
    // Trim / Padding / Indent
    ("trim", "function", "kotlin.text 扩展 · fun String.trim(): String"),
    ("trimStart", "function", "kotlin.text 扩展 · fun String.trimStart(): String"),
    ("trimEnd", "function", "kotlin.text 扩展 · fun String.trimEnd(): String"),
    ("trimIndent", "function", "kotlin.text 扩展 · fun String.trimIndent(): String"),
    ("trimMargin", "function", "kotlin.text 扩展 · fun String.trimMargin(marginPrefix: String = \"|\"): String"),
    ("padStart", "function", "kotlin.text 扩展 · fun String.padStart(length: Int, padChar: Char = ' '): String"),
    ("padEnd", "function", "kotlin.text 扩展 · fun String.padEnd(length: Int, padChar: Char = ' '): String"),
    // Substring / Slicing / Take / Drop
    ("substring", "function", "fun substring(startIndex: Int, endIndex: Int = length): String"),
    ("substringBefore", "function", "kotlin.text 扩展 · fun String.substringBefore(delimiter: String): String"),
    ("substringBeforeLast", "function", "kotlin.text 扩展 · fun String.substringBeforeLast(delimiter: String): String"),
    ("substringAfter", "function", "kotlin.text 扩展 · fun String.substringAfter(delimiter: String): String"),
    ("substringAfterLast", "function", "kotlin.text 扩展 · fun String.substringAfterLast(delimiter: String): String"),
    ("slice", "function", "kotlin.text 扩展 · fun String.slice(indices: IntRange): String"),
    ("take", "function", "kotlin.text 扩展 · fun String.take(n: Int): String"),
    ("takeLast", "function", "kotlin.text 扩展 · fun String.takeLast(n: Int): String"),
    ("takeWhile", "function", "kotlin.text 扩展 · inline fun String.takeWhile(predicate: (Char) -> Boolean): String"),
    ("takeLastWhile", "function", "kotlin.text 扩展 · inline fun String.takeLastWhile(predicate: (Char) -> Boolean): String"),
    ("drop", "function", "kotlin.text 扩展 · fun String.drop(n: Int): String"),
    ("dropLast", "function", "kotlin.text 扩展 · fun String.dropLast(n: Int): String"),
    ("dropWhile", "function", "kotlin.text 扩展 · inline fun String.dropWhile(predicate: (Char) -> Boolean): String"),
    ("dropLastWhile", "function", "kotlin.text 扩展 · inline fun String.dropLastWhile(predicate: (Char) -> Boolean): String"),
    // Remove / Prefix / Suffix
    ("removePrefix", "function", "kotlin.text 扩展 · fun String.removePrefix(prefix: CharSequence): String"),
    ("removeSuffix", "function", "kotlin.text 扩展 · fun String.removeSuffix(suffix: CharSequence): String"),
    ("removeSurrounding", "function", "kotlin.text 扩展 · fun String.removeSurrounding(delimiter: CharSequence): String"),
    ("removeRange", "function", "kotlin.text 扩展 · fun String.removeRange(startIndex: Int, endIndex: Int): String"),
    ("commonPrefixWith", "function", "kotlin.text 扩展 · fun CharSequence.commonPrefixWith(other: CharSequence): String"),
    ("commonSuffixWith", "function", "kotlin.text 扩展 · fun CharSequence.commonSuffixWith(other: CharSequence): String"),
    // Search & Match
    ("contains", "function", "kotlin.text 扩展 · fun CharSequence.contains(other: CharSequence, ignoreCase: Boolean = false): Boolean"),
    ("startsWith", "function", "kotlin.text 扩展 · fun CharSequence.startsWith(prefix: CharSequence, ignoreCase: Boolean = false): Boolean"),
    ("endsWith", "function", "kotlin.text 扩展 · fun CharSequence.endsWith(suffix: CharSequence, ignoreCase: Boolean = false): Boolean"),
    ("indexOf", "function", "kotlin.text 扩展 · fun CharSequence.indexOf(string: String, startIndex: Int = 0): Int"),
    ("lastIndexOf", "function", "kotlin.text 扩展 · fun CharSequence.lastIndexOf(string: String, startIndex: Int = lastIndex): Int"),
    ("indexOfAny", "function", "kotlin.text 扩展 · fun CharSequence.indexOfAny(strings: Collection<String>): Int"),
    ("indexOfFirst", "function", "kotlin.text 扩展 · inline fun CharSequence.indexOfFirst(predicate: (Char) -> Boolean): Int"),
    ("indexOfLast", "function", "kotlin.text 扩展 · inline fun CharSequence.indexOfLast(predicate: (Char) -> Boolean): Int"),
    ("matches", "function", "kotlin.text 扩展 · fun CharSequence.matches(regex: Regex): Boolean"),
    ("contentEquals", "function", "kotlin.text 扩展 · fun CharSequence?.contentEquals(other: CharSequence?): Boolean"),
    ("equals", "function", "fun equals(other: String?, ignoreCase: Boolean = false): Boolean"),
    // Replace
    ("replace", "function", "kotlin.text 扩展 · fun String.replace(oldValue: String, newValue: String): String"),
    ("replaceFirst", "function", "kotlin.text 扩展 · fun String.replaceFirst(oldValue: String, newValue: String): String"),
    ("replaceBefore", "function", "kotlin.text 扩展 · fun String.replaceBefore(delimiter: String, replacement: String): String"),
    ("replaceAfter", "function", "kotlin.text 扩展 · fun String.replaceAfter(delimiter: String, replacement: String): String"),
    ("replaceRange", "function", "kotlin.text 扩展 · fun String.replaceRange(startIndex: Int, endIndex: Int, replacement: CharSequence): String"),
    ("replaceFirstChar", "function", "kotlin.text 扩展 · inline fun String.replaceFirstChar(transform: (Char) -> CharSequence): String"),
    // Split / Lines / Case / Transform
    ("split", "function", "kotlin.text 扩展 · fun CharSequence.split(vararg delimiters: String): List<String>"),
    ("splitToSequence", "function", "kotlin.text 扩展 · fun CharSequence.splitToSequence(vararg delimiters: String): Sequence<String>"),
    ("lines", "function", "kotlin.text 扩展 · fun CharSequence.lines(): List<String>"),
    ("lineSequence", "function", "kotlin.text 扩展 · fun CharSequence.lineSequence(): Sequence<String>"),
    ("lowercase", "function", "kotlin.text 扩展 · fun String.lowercase(): String"),
    ("uppercase", "function", "kotlin.text 扩展 · fun String.uppercase(): String"),
    ("reversed", "function", "kotlin.text 扩展 · fun String.reversed(): String"),
    ("repeat", "function", "kotlin.text 扩展 · fun CharSequence.repeat(n: Int): String"),
    ("chunked", "function", "kotlin.text 扩展 · fun CharSequence.chunked(size: Int): List<String>"),
    ("windowed", "function", "kotlin.text 扩展 · fun CharSequence.windowed(size: Int, step: Int = 1): List<String>"),
    ("format", "function", "kotlin.text 扩展 · fun String.format(vararg args: Any?): String"),
    ("prependIndent", "function", "kotlin.text 扩展 · fun String.prependIndent(indent: String = \"    \"): String"),
    ("toRegex", "function", "kotlin.text 扩展 · fun String.toRegex(): Regex"),
    ("toCharArray", "function", "fun toCharArray(): CharArray"),
    ("toByteArray", "function", "kotlin.text 扩展 · fun String.toByteArray(charset: Charset = UTF_8): ByteArray"),
    ("encodeToByteArray", "function", "kotlin.text 扩展 · fun String.encodeToByteArray(): ByteArray"),
    // CharSequence collection-style extensions (_Strings.kt)
    ("forEach", "function", "kotlin.text 扩展 · inline fun CharSequence.forEach(action: (Char) -> Unit)"),
    ("forEachIndexed", "function", "kotlin.text 扩展 · inline fun CharSequence.forEachIndexed(action: (Int, Char) -> Unit)"),
    ("map", "function", "kotlin.text 扩展 · inline fun <R> CharSequence.map(transform: (Char) -> R): List<R>"),
    ("mapIndexed", "function", "kotlin.text 扩展 · inline fun <R> CharSequence.mapIndexed(transform: (Int, Char) -> R): List<R>"),
    ("mapNotNull", "function", "kotlin.text 扩展 · inline fun <R> CharSequence.mapNotNull(transform: (Char) -> R?): List<R>"),
    ("flatMap", "function", "kotlin.text 扩展 · inline fun <R> CharSequence.flatMap(transform: (Char) -> Iterable<R>): List<R>"),
    ("filter", "function", "kotlin.text 扩展 · inline fun String.filter(predicate: (Char) -> Boolean): String"),
    ("filterNot", "function", "kotlin.text 扩展 · inline fun String.filterNot(predicate: (Char) -> Boolean): String"),
    ("any", "function", "kotlin.text 扩展 · inline fun CharSequence.any(predicate: (Char) -> Boolean): Boolean"),
    ("all", "function", "kotlin.text 扩展 · inline fun CharSequence.all(predicate: (Char) -> Boolean): Boolean"),
    ("none", "function", "kotlin.text 扩展 · inline fun CharSequence.none(predicate: (Char) -> Boolean): Boolean"),
    ("count", "function", "kotlin.text 扩展 · inline fun CharSequence.count(predicate: (Char) -> Boolean): Int"),
    ("find", "function", "kotlin.text 扩展 · inline fun CharSequence.find(predicate: (Char) -> Boolean): Char?"),
    ("findLast", "function", "kotlin.text 扩展 · inline fun CharSequence.findLast(predicate: (Char) -> Boolean): Char?"),
    ("first", "function", "kotlin.text 扩展 · fun CharSequence.first(): Char"),
    ("firstOrNull", "function", "kotlin.text 扩展 · fun CharSequence.firstOrNull(): Char?"),
    ("last", "function", "kotlin.text 扩展 · fun CharSequence.last(): Char"),
    ("lastOrNull", "function", "kotlin.text 扩展 · fun CharSequence.lastOrNull(): Char?"),
    ("toList", "function", "kotlin.text 扩展 · fun CharSequence.toList(): List<Char>"),
    ("toSet", "function", "kotlin.text 扩展 · fun CharSequence.toSet(): Set<Char>"),
    // Numeric & boolean conversions
    ("toInt", "function", "kotlin.text 扩展 · fun String.toInt(): Int"),
    ("toIntOrNull", "function", "kotlin.text 扩展 · fun String.toIntOrNull(): Int?"),
    ("toLong", "function", "kotlin.text 扩展 · fun String.toLong(): Long"),
    ("toLongOrNull", "function", "kotlin.text 扩展 · fun String.toLongOrNull(): Long?"),
    ("toDouble", "function", "kotlin.text 扩展 · fun String.toDouble(): Double"),
    ("toDoubleOrNull", "function", "kotlin.text 扩展 · fun String.toDoubleOrNull(): Double?"),
    ("toFloat", "function", "kotlin.text 扩展 · fun String.toFloat(): Float"),
    ("toFloatOrNull", "function", "kotlin.text 扩展 · fun String.toFloatOrNull(): Float?"),
    ("toBoolean", "function", "kotlin.text 扩展 · fun String.toBoolean(): Boolean"),
    ("toBooleanStrictOrNull", "function", "kotlin.text 扩展 · fun String.toBooleanStrictOrNull(): Boolean?"),
];

const CHAR_MEMBERS: &[(&str, &str, &str)] = &[
    ("code", "property", "val code: Int"),
    ("isDigit", "function", "kotlin.text 扩展 · fun Char.isDigit(): Boolean"),
    ("isLetter", "function", "kotlin.text 扩展 · fun Char.isLetter(): Boolean"),
    ("isLetterOrDigit", "function", "kotlin.text 扩展 · fun Char.isLetterOrDigit(): Boolean"),
    ("isWhitespace", "function", "kotlin.text 扩展 · fun Char.isWhitespace(): Boolean"),
    ("isUpperCase", "function", "kotlin.text 扩展 · fun Char.isUpperCase(): Boolean"),
    ("isLowerCase", "function", "kotlin.text 扩展 · fun Char.isLowerCase(): Boolean"),
    ("lowercase", "function", "kotlin.text 扩展 · fun Char.lowercase(): String"),
    ("uppercase", "function", "kotlin.text 扩展 · fun Char.uppercase(): String"),
    ("lowercaseChar", "function", "kotlin.text 扩展 · fun Char.lowercaseChar(): Char"),
    ("uppercaseChar", "function", "kotlin.text 扩展 · fun Char.uppercaseChar(): Char"),
    ("digitToInt", "function", "kotlin.text 扩展 · fun Char.digitToInt(): Int"),
    ("digitToIntOrNull", "function", "kotlin.text 扩展 · fun Char.digitToIntOrNull(): Int?"),
    ("repeat", "function", "kotlin.text 扩展 · fun Char.repeat(n: Int): String"),
];

const NUMBER_MEMBERS: &[(&str, &str, &str)] = &[
    ("toInt", "function", "fun toInt(): Int"),
    ("toLong", "function", "fun toLong(): Long"),
    ("toDouble", "function", "fun toDouble(): Double"),
    ("toFloat", "function", "fun toFloat(): Float"),
    ("toShort", "function", "fun toShort(): Short"),
    ("toByte", "function", "fun toByte(): Byte"),
    ("toChar", "function", "fun toChar(): Char"),
    ("coerceIn", "function", "kotlin.ranges 扩展 · fun coerceIn(minimumValue: T, maximumValue: T): T"),
    ("coerceAtLeast", "function", "kotlin.ranges 扩展 · fun coerceAtLeast(minimumValue: T): T"),
    ("coerceAtMost", "function", "kotlin.ranges 扩展 · fun coerceAtMost(maximumValue: T): T"),
    ("downTo", "function", "infix fun downTo(to: Int): IntProgression"),
    ("until", "function", "infix fun until(to: Int): IntRange"),
    ("rangeTo", "function", "operator fun rangeTo(other: Int): IntRange"),
    ("compareTo", "function", "operator fun compareTo(other: Number): Int"),
];

const BOOLEAN_MEMBERS: &[(&str, &str, &str)] = &[
    ("not", "function", "operator fun not(): Boolean"),
    ("and", "function", "infix fun and(other: Boolean): Boolean"),
    ("or", "function", "infix fun or(other: Boolean): Boolean"),
    ("xor", "function", "infix fun xor(other: Boolean): Boolean"),
    ("compareTo", "function", "operator fun compareTo(other: Boolean): Int"),
];

const STRING_BUILDER_MEMBERS: &[(&str, &str, &str)] = &[
    ("length", "property", "val length: Int"),
    ("append", "function", "fun append(value: Any?): StringBuilder"),
    ("appendLine", "function", "kotlin.text 扩展 · fun StringBuilder.appendLine(value: Any?): StringBuilder"),
    ("insert", "function", "fun insert(index: Int, value: Any?): StringBuilder"),
    ("delete", "function", "fun delete(start: Int, end: Int): StringBuilder"),
    ("deleteAt", "function", "kotlin.text 扩展 · fun StringBuilder.deleteAt(index: Int): StringBuilder"),
    ("clear", "function", "kotlin.text 扩展 · fun StringBuilder.clear(): StringBuilder"),
    ("reverse", "function", "fun reverse(): StringBuilder"),
    ("replace", "function", "fun replace(start: Int, end: Int, str: String): StringBuilder"),
    ("setLength", "function", "fun setLength(newLength: Int)"),
    ("isEmpty", "function", "kotlin.text 扩展 · fun CharSequence.isEmpty(): Boolean"),
    ("isNotEmpty", "function", "kotlin.text 扩展 · fun CharSequence.isNotEmpty(): Boolean"),
    ("substring", "function", "fun substring(startIndex: Int, endIndex: Int = length): String"),
];

const REGEX_MEMBERS: &[(&str, &str, &str)] = &[
    ("pattern", "property", "val pattern: String"),
    ("options", "property", "val options: Set<RegexOption>"),
    ("matches", "function", "fun matches(input: CharSequence): Boolean"),
    ("containsMatchIn", "function", "fun containsMatchIn(input: CharSequence): Boolean"),
    ("find", "function", "fun find(input: CharSequence, startIndex: Int = 0): MatchResult?"),
    ("findAll", "function", "fun findAll(input: CharSequence, startIndex: Int = 0): Sequence<MatchResult>"),
    ("matchEntire", "function", "fun matchEntire(input: CharSequence): MatchResult?"),
    ("replace", "function", "fun replace(input: CharSequence, replacement: String): String"),
    ("replaceFirst", "function", "fun replaceFirst(input: CharSequence, replacement: String): String"),
    ("split", "function", "fun split(input: CharSequence, limit: Int = 0): List<String>"),
];

const SCOPE_FUNCTIONS: &[(&str, &str, &str)] = &[
    ("let", "function", "kotlin 作用域 · inline fun <R> let(block: (T) -> R): R"),
    ("apply", "function", "kotlin 作用域 · inline fun apply(block: T.() -> Unit): T"),
    ("also", "function", "kotlin 作用域 · inline fun also(block: (T) -> Unit): T"),
    ("run", "function", "kotlin 作用域 · inline fun <R> run(block: T.() -> R): R"),
    ("takeIf", "function", "kotlin 作用域 · inline fun takeIf(predicate: (T) -> Boolean): T?"),
    ("takeUnless", "function", "kotlin 作用域 · inline fun takeUnless(predicate: (T) -> Boolean): T?"),
    ("toString", "function", "fun toString(): String"),
    ("equals", "function", "fun equals(other: Any?): Boolean"),
    ("hashCode", "function", "fun hashCode(): Int"),
];

fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

pub fn extract_word_at_position(source: &str, line: usize, col: usize) -> Option<String> {
    let target_line = source.lines().nth(line.saturating_sub(1))?;
    let chars: Vec<char> = target_line.chars().collect();
    if chars.is_empty() {
        return None;
    }

    let mut idx = col.saturating_sub(1).min(chars.len());
    if idx == chars.len() || !is_ident_char(chars[idx]) {
        if idx > 0 && is_ident_char(chars[idx - 1]) {
            idx -= 1;
        } else {
            return None;
        }
    }

    let mut start = idx;
    while start > 0 && is_ident_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_ident_char(chars[end]) {
        end += 1;
    }

    let word: String = chars[start..end].iter().collect();
    if word.is_empty() {
        None
    } else {
        Some(word)
    }
}

pub fn extract_prefix_at_position(source: &str, line: usize, col: usize) -> String {
    let Some(target_line) = source.lines().nth(line.saturating_sub(1)) else {
        return String::new();
    };
    let chars: Vec<char> = target_line.chars().collect();
    let end = col.saturating_sub(1).min(chars.len());
    let mut start = end;
    while start > 0 && is_ident_char(chars[start - 1]) {
        start -= 1;
    }
    chars[start..end].iter().collect()
}

/// Convert 1-based (line, col in chars) into a char index into `chars`.
fn line_col_to_char_offset(source_chars: &[char], line: usize, col: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }
    let mut cur_line = 1usize;
    let mut i = 0usize;
    while cur_line < line {
        if i >= source_chars.len() {
            return None;
        }
        if source_chars[i] == '\n' {
            cur_line += 1;
        }
        i += 1;
    }
    let line_start = i;
    let mut line_end = line_start;
    while line_end < source_chars.len() && source_chars[line_end] != '\n' {
        line_end += 1;
    }
    let col_offset = col.saturating_sub(1).min(line_end - line_start);
    Some(line_start + col_offset)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LexState {
    Code,
    StringLit,
    RawStringLit,
    CharLit,
    LineComment,
    BlockComment,
}

/// Returns true iff `target_idx` in `chars` sits in active Kotlin code (not inside a
/// string literal, raw string literal, char literal, line comment, or block comment).
/// Correctly handles `${ ... }` template expressions inside strings.
fn is_offset_in_code(chars: &[char], target_idx: usize) -> bool {
    let mut state = LexState::Code;
    let mut template_depths: Vec<usize> = Vec::new();
    let mut i = 0usize;
    let limit = target_idx.min(chars.len());

    while i < limit {
        match state {
            LexState::Code => {
                if chars[i] == '/' && i + 1 < limit && chars[i + 1] == '/' {
                    state = LexState::LineComment;
                    i += 2;
                } else if chars[i] == '/' && i + 1 < limit && chars[i + 1] == '*' {
                    state = LexState::BlockComment;
                    i += 2;
                } else if chars[i] == '"'
                    && i + 2 < chars.len()
                    && chars[i + 1] == '"'
                    && chars[i + 2] == '"'
                {
                    if i + 3 > limit {
                        return false;
                    }
                    state = LexState::RawStringLit;
                    i += 3;
                } else if chars[i] == '"' {
                    state = LexState::StringLit;
                    i += 1;
                } else if chars[i] == '\'' {
                    state = LexState::CharLit;
                    i += 1;
                } else if chars[i] == '{' {
                    if let Some(depth) = template_depths.last_mut() {
                        *depth += 1;
                    }
                    i += 1;
                } else if chars[i] == '}' {
                    if let Some(depth) = template_depths.last_mut() {
                        if *depth == 0 {
                            template_depths.pop();
                            // Determine whether we returned to a raw string or normal string?
                            // We can track the enclosing string state via a parallel stack if needed,
                            // for simplicity treat normal StringLit unless rare nested raw.
                            state = LexState::StringLit;
                        } else {
                            *depth -= 1;
                        }
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
            LexState::StringLit => {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '$' && i + 1 < limit && chars[i + 1] == '{' {
                    template_depths.push(0);
                    state = LexState::Code;
                    i += 2;
                } else if chars[i] == '"' {
                    state = LexState::Code;
                    i += 1;
                } else if chars[i] == '\n' {
                    state = LexState::Code;
                    i += 1;
                } else {
                    i += 1;
                }
            }
            LexState::RawStringLit => {
                if chars[i] == '$' && i + 1 < limit && chars[i + 1] == '{' {
                    template_depths.push(0);
                    state = LexState::Code;
                    i += 2;
                } else if chars[i] == '"'
                    && i + 2 < chars.len()
                    && chars[i + 1] == '"'
                    && chars[i + 2] == '"'
                {
                    // Consume runs of >3 quotes so closing quote aligns at end
                    let mut run_end = i + 3;
                    while run_end < chars.len() && chars[run_end] == '"' {
                        run_end += 1;
                    }
                    if run_end > limit {
                        return false;
                    }
                    state = LexState::Code;
                    i = run_end;
                } else {
                    i += 1;
                }
            }
            LexState::CharLit => {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '\'' || chars[i] == '\n' {
                    state = LexState::Code;
                    i += 1;
                } else {
                    i += 1;
                }
            }
            LexState::LineComment => {
                if chars[i] == '\n' {
                    state = LexState::Code;
                }
                i += 1;
            }
            LexState::BlockComment => {
                if chars[i] == '*' && i + 1 < limit && chars[i + 1] == '/' {
                    state = LexState::Code;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }

    state == LexState::Code
}

/// Skip backward past a double-quoted or triple-quoted string ending at `end_inclusive`.
fn skip_string_backward(chars: &[char], end_inclusive: usize) -> Option<usize> {
    if chars.get(end_inclusive) != Some(&'"') {
        return None;
    }

    // Raw triple-quoted string `"""..."""`
    if end_inclusive >= 2
        && chars[end_inclusive - 1] == '"'
        && chars[end_inclusive - 2] == '"'
    {
        let mut i = end_inclusive - 2;
        while i >= 3 {
            if chars[i - 1] == '"' && chars[i - 2] == '"' && chars[i - 3] == '"' {
                let mut start = i - 3;
                // Handle leading extra quotes inside raw string boundary? Stop at opening triple.
                if start > 0 && chars[start - 1] == '"' {
                    while start > 0 && chars[start - 1] == '"' {
                        start -= 1;
                    }
                }
                return Some(start);
            }
            i -= 1;
        }
        return None;
    }

    // Normal string `"..."` (single line)
    if end_inclusive == 0 {
        return None;
    }
    let mut i = end_inclusive - 1;
    loop {
        if chars[i] == '\n' {
            return None;
        }
        if chars[i] == '"' {
            // Count preceding backslashes to distinguish `\"` vs `\\"`
            let mut bs = 0usize;
            let mut k = i;
            while k > 0 && chars[k - 1] == '\\' {
                bs += 1;
                k -= 1;
            }
            if bs % 2 == 0 {
                return Some(i);
            }
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// Skip backward past a char literal `'a'` ending at `end_inclusive`.
fn skip_char_backward(chars: &[char], end_inclusive: usize) -> Option<usize> {
    if chars.get(end_inclusive) != Some(&'\'') || end_inclusive == 0 {
        return None;
    }
    let mut i = end_inclusive - 1;
    loop {
        if chars[i] == '\n' {
            return None;
        }
        if chars[i] == '\'' {
            let mut bs = 0usize;
            let mut k = i;
            while k > 0 && chars[k - 1] == '\\' {
                bs += 1;
                k -= 1;
            }
            if bs % 2 == 0 {
                return Some(i);
            }
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// Skip backward past a balanced delimiter pair `(open, close)` ending at `end_inclusive`.
fn skip_balanced_backward(
    chars: &[char],
    end_inclusive: usize,
    open: char,
    close: char,
) -> Option<usize> {
    if chars.get(end_inclusive) != Some(&close) {
        return None;
    }
    let mut depth = 0i32;
    let mut i = end_inclusive;
    loop {
        let ch = chars[i];
        if ch == '"' {
            if let Some(str_start) = skip_string_backward(chars, i) {
                if str_start == 0 {
                    return None;
                }
                i = str_start - 1;
                continue;
            }
        } else if ch == '\'' {
            if let Some(ch_start) = skip_char_backward(chars, i) {
                if ch_start == 0 {
                    return None;
                }
                i = ch_start - 1;
                continue;
            }
        } else if ch == close {
            depth += 1;
        } else if ch == open {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// Walk backward from `recv_end` (exclusive index right before `.` / `?.` / `!!.`)
/// to locate the start char index of the full postfix receiver expression.
fn find_receiver_chain_start(chars: &[char], mut recv_end: usize) -> Option<usize> {
    // Allow horizontal whitespace immediately before dot (rare multiline chain)
    while recv_end > 0 && (chars[recv_end - 1] == ' ' || chars[recv_end - 1] == '\t') {
        recv_end -= 1;
    }
    if recv_end == 0 {
        return None;
    }

    let mut pos = recv_end;
    let mut chain_start = pos;

    loop {
        if pos == 0 {
            break;
        }
        let last = chars[pos - 1];
        let seg_start = if last == '"' {
            skip_string_backward(chars, pos - 1)?
        } else if last == '\'' {
            skip_char_backward(chars, pos - 1)?
        } else if last == ')' {
            let paren_start = skip_balanced_backward(chars, pos - 1, '(', ')')?;
            // Include optional callee identifier and generic args `foo<String>(...)`
            let mut before = paren_start;
            while before > 0 && (chars[before - 1] == ' ' || chars[before - 1] == '\t') {
                before -= 1;
            }
            if before > 0 && chars[before - 1] == '>' {
                if let Some(gt_start) = skip_balanced_backward(chars, before - 1, '<', '>') {
                    before = gt_start;
                }
            }
            let mut id_start = before;
            while id_start > 0 && is_ident_char(chars[id_start - 1]) {
                id_start -= 1;
            }
            if id_start < before {
                id_start
            } else {
                paren_start
            }
        } else if last == ']' {
            let br_start = skip_balanced_backward(chars, pos - 1, '[', ']')?;
            // Keep scanning left because `[idx]` is always a suffix on another expression
            chain_start = br_start;
            pos = br_start;
            continue;
        } else if is_ident_char(last) {
            let mut id_start = pos;
            while id_start > 0 && is_ident_char(chars[id_start - 1]) {
                id_start -= 1;
            }
            // Handle numeric literal with decimal point like `3.14` or `3.14f`
            if id_start > 0
                && chars[id_start - 1] == '.'
                && chars[id_start..pos]
                    .iter()
                    .all(|c| c.is_ascii_digit() || *c == 'f' || *c == 'F' || *c == 'd' || *c == 'D' || *c == '_')
            {
                let mut num_start = id_start - 1;
                while num_start > 0 && (chars[num_start - 1].is_ascii_digit() || chars[num_start - 1] == '_') {
                    num_start -= 1;
                }
                if num_start < id_start - 1 {
                    id_start = num_start;
                }
            }
            id_start
        } else {
            break;
        };

        chain_start = seg_start;
        pos = seg_start;

        // Check if preceded by a dot chain operator (`.`, `?.`, `!!.`)
        let mut p = pos;
        while p > 0 && (chars[p - 1] == ' ' || chars[p - 1] == '\t') {
            p -= 1;
        }
        if p > 0 && chars[p - 1] == '.' && (p < 2 || chars[p - 2] != '.') {
            p -= 1;
            if p > 0 && chars[p - 1] == '?' {
                p -= 1;
            } else if p >= 2 && chars[p - 1] == '!' && chars[p - 2] == '!' {
                p -= 2;
            }
            pos = p;
            continue;
        }
        break;
    }

    if chain_start < recv_end {
        Some(chain_start)
    } else {
        None
    }
}

fn is_numeric_literal(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    let first = t.chars().next().unwrap();
    if !first.is_ascii_digit() {
        return false;
    }
    t.chars().all(|c| {
        c.is_ascii_hexdigit()
            || matches!(c, '_' | '.' | 'L' | 'l' | 'f' | 'F' | 'd' | 'D' | 'x' | 'X' | 'b' | 'B')
    })
}

fn extract_dot_receiver(source: &str, line: usize, col: usize) -> Option<(String, String)> {
    let chars: Vec<char> = source.chars().collect();
    let end = line_col_to_char_offset(&chars, line, col)?;

    let mut prefix_start = end;
    while prefix_start > 0 && chars[prefix_start - 1] != '\n' && is_ident_char(chars[prefix_start - 1]) {
        prefix_start -= 1;
    }
    let prefix: String = chars[prefix_start..end].iter().collect();

    if prefix_start == 0 || chars[prefix_start - 1] != '.' {
        return None;
    }
    let dot_idx = prefix_start - 1;

    // Ignore range operators (`..` or `...`)
    if (dot_idx > 0 && chars[dot_idx - 1] == '.') || (dot_idx + 1 < chars.len() && chars[dot_idx + 1] == '.') {
        return None;
    }

    // Ignore dots inside strings, chars, or comments
    if !is_offset_in_code(&chars, dot_idx) {
        return None;
    }

    let mut recv_end = dot_idx;
    if recv_end > 0 && chars[recv_end - 1] == '?' {
        recv_end -= 1;
    } else if recv_end >= 2 && chars[recv_end - 1] == '!' && chars[recv_end - 2] == '!' {
        recv_end -= 2;
    }

    let recv_start = find_receiver_chain_start(&chars, recv_end)?;
    let receiver: String = chars[recv_start..recv_end].iter().collect();
    let receiver_trimmed = receiver.trim().to_string();
    if receiver_trimmed.is_empty() {
        return None;
    }

    // Typing decimal digits of a floating-point literal like `3.14` is not member completion
    if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) && is_numeric_literal(&receiver_trimmed) {
        return None;
    }

    Some((receiver_trimmed, prefix))
}

/// Public helper for `lsp/mod.rs` to detect dot-member completion context accurately.
pub fn is_dot_completion(source: &str, line: usize, col: usize) -> bool {
    extract_dot_receiver(source, line, col).is_some()
}

fn kind_to_str(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Package => "module",
        SymbolKind::Class => "class",
        SymbolKind::Interface => "interface",
        SymbolKind::Object | SymbolKind::CompanionObject => "class",
        SymbolKind::Enum => "enum",
        SymbolKind::Function => "function",
        SymbolKind::Property => "property",
        SymbolKind::TypeAlias => "type",
    }
}

fn collect_workspace_kt_files(root: &str, exclude: &str) -> Vec<PathBuf> {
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

    let exclude_path = Path::new(exclude);
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        if path == exclude_path {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str());
        if matches!(ext, Some("kt") | Some("kts")) {
            files.push(path.to_path_buf());
        }
        if files.len() >= 150 {
            break;
        }
    }
    files
}

fn flatten_symbols<'a>(symbols: &'a [DocumentSymbol], out: &mut Vec<&'a DocumentSymbol>) {
    for sym in symbols {
        out.push(sym);
        flatten_symbols(&sym.children, out);
    }
}

fn format_symbol_detail(sym: &DocumentSymbol) -> String {
    match (&sym.detail, sym.kind) {
        (Some(detail), SymbolKind::Function) => format!("fun {}{}", sym.name, detail),
        (Some(detail), SymbolKind::Property) => format!("{} ({detail})", sym.name),
        (Some(detail), _) => format!("{detail} {}", sym.name),
        (None, _) => sym.name.clone(),
    }
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut n = needle.chars();
    let Some(mut cur) = n.next() else { return true };
    for ch in haystack.chars() {
        if ch == cur {
            match n.next() {
                Some(next) => cur = next,
                None => return true,
            }
        }
    }
    false
}

fn matches_prefix(label: &str, prefix_lower: &str) -> Option<u8> {
    if prefix_lower.is_empty() {
        return Some(1);
    }
    let lower = label.to_lowercase();
    if lower.starts_with(prefix_lower) {
        Some(0)
    } else if lower.contains(prefix_lower) {
        Some(1)
    } else if is_subsequence(prefix_lower, &lower) {
        Some(2)
    } else {
        None
    }
}

/// Split a generic type string like `MutableList<String>?` into `("MutableList", Some("String"))`.
fn split_generic_type(raw: &str) -> (String, Option<String>) {
    let cleaned = raw.trim().trim_end_matches('?').trim();
    if let Some(lt) = cleaned.find('<') {
        let base = cleaned[..lt].trim().to_string();
        if let Some(gt) = cleaned.rfind('>') {
            if gt > lt + 1 {
                let inner = cleaned[lt + 1..gt].trim().to_string();
                return (base, Some(inner));
            }
        }
        (base, None)
    } else {
        (cleaned.to_string(), None)
    }
}

/// Split top-level comma-separated items (ignoring commas inside `<...>`, `(...)`, `[...]`, strings).
fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut angle = 0i32;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_str = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut start = 0usize;

    for (idx, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if in_char {
            if ch == '\\' {
                escaped = true;
            } else if ch == '\'' {
                in_char = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '\'' => in_char = true,
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            ',' if angle == 0 && paren == 0 && bracket == 0 => {
                parts.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start <= s.len() {
        let tail = &s[start..];
        if !tail.trim().is_empty() {
            parts.push(tail);
        }
    }
    parts
}

/// Clean a type annotation substring up to whitespace/delimiter that terminates it.
fn parse_type_annotation(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut angle = 0i32;
    let mut paren = 0i32;
    let mut end = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '<' => {
                angle += 1;
                end = idx + ch.len_utf8();
            }
            '>' => {
                if angle == 0 {
                    break;
                }
                angle -= 1;
                end = idx + ch.len_utf8();
            }
            '(' => {
                paren += 1;
                end = idx + ch.len_utf8();
            }
            ')' => {
                if paren == 0 {
                    break;
                }
                paren -= 1;
                end = idx + ch.len_utf8();
            }
            ',' | '=' | '{' | '}' | ';' | '\n' if angle == 0 && paren == 0 => break,
            c if (c.is_whitespace() && angle == 0 && paren == 0) => break,
            _ => {
                end = idx + ch.len_utf8();
            }
        }
    }
    let ty = trimmed[..end].trim();
    if ty.is_empty() {
        None
    } else {
        Some(ty.to_string())
    }
}

/// Find the balanced closing `)` matching the `(` at `open_byte`.
fn find_matching_paren_byte(s: &str, open_byte: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut in_char = false;
    let mut escaped = false;
    for (idx, ch) in s[open_byte..].char_indices() {
        let abs = open_byte + idx;
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if in_char {
            if ch == '\\' {
                escaped = true;
            } else if ch == '\'' {
                in_char = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '\'' => in_char = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(abs);
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Debug, Clone)]
struct Binding {
    name: String,
    ty: Option<String>,
    line: usize,
}

fn find_enclosing_type(source: &str, cursor_line: usize) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for (idx, line) in source.lines().enumerate() {
        let ln = idx + 1;
        if ln > cursor_line {
            break;
        }
        let trimmed = line.trim();
        for kw in ["data class ", "sealed class ", "abstract class ", "open class ", "enum class ", "class ", "object ", "interface "] {
            if let Some(rest) = trimmed.strip_prefix(kw) {
                let name: String = rest.chars().take_while(|c| is_ident_char(*c)).collect();
                if !name.is_empty() {
                    best = Some((ln, name));
                }
                break;
            }
        }
    }
    best.map(|(_, name)| name)
}

/// Extract a clean primary constructor signature like `(id: String, title: String, priority: Priority = Priority.MEDIUM)`
/// for a class declaration so instantiation completions can display parameter hints.
fn extract_primary_ctor_signature(source: &str, class_name: &str) -> Option<String> {
    let pattern = format!("class {class_name}");
    let mut search_from = 0usize;
    while let Some(pos) = source[search_from..].find(&pattern) {
        let abs = search_from + pos;
        let after_name = abs + pattern.len();
        search_from = after_name;

        if let Some(next_ch) = source[after_name..].chars().next() {
            if is_ident_char(next_ch) {
                continue;
            }
        }
        let mut cursor = after_name;
        let rest_bytes = &source[cursor..];
        cursor += rest_bytes.len() - rest_bytes.trim_start().len();

        if source[cursor..].starts_with('<') {
            let mut angle = 0i32;
            let mut found = None;
            for (rel, ch) in source[cursor..].char_indices() {
                if ch == '<' {
                    angle += 1;
                } else if ch == '>' {
                    angle -= 1;
                    if angle == 0 {
                        found = Some(cursor + rel + 1);
                        break;
                    }
                }
            }
            if let Some(after_angle) = found {
                cursor = after_angle;
            }
        }

        let mut rest = source[cursor..].trim_start();
        if let Some(after_ctor) = rest.strip_prefix("constructor") {
            rest = after_ctor.trim_start();
        }
        if !rest.starts_with('(') {
            continue;
        }
        let open_byte = source.len() - rest.len();
        let Some(close_byte) = find_matching_paren_byte(source, open_byte) else {
            continue;
        };
        let params_str = &source[open_byte + 1..close_byte];
        let mut cleaned_params = Vec::new();
        for raw in split_top_level_commas(params_str) {
            let mut p = raw.trim();
            while p.starts_with('@') {
                if let Some(ws) = p.find(char::is_whitespace) {
                    p = p[ws..].trim_start();
                } else {
                    break;
                }
            }
            for modifier in ["private ", "protected ", "internal ", "public ", "override ", "open "] {
                while let Some(after) = p.strip_prefix(modifier) {
                    p = after.trim_start();
                }
            }
            if let Some(after_kw) = p.strip_prefix("val ").or_else(|| p.strip_prefix("var ")) {
                p = after_kw.trim_start();
            }
            let normalized = p.split_whitespace().collect::<Vec<_>>().join(" ");
            if !normalized.is_empty() {
                cleaned_params.push(normalized);
            }
        }
        return Some(format!("({})", cleaned_params.join(", ")));
    }
    None
}

/// Extract primary constructor `val`/`var` properties for a class declaration.
fn collect_primary_ctor_properties(source: &str, class_name: &str) -> Vec<(String, String)> {
    let mut props = Vec::new();
    let patterns = [
        format!("class {class_name}"),
        format!("class {class_name}<"),
    ];
    let mut search_from = 0usize;
    while let Some(pos) = source[search_from..].find(&patterns[0]) {
        let abs = search_from + pos;
        let after_name = abs + patterns[0].len();
        search_from = after_name;

        // Verify exact identifier boundary after `class_name`
        if let Some(next_ch) = source[after_name..].chars().next() {
            if is_ident_char(next_ch) {
                continue;
            }
        }
        // Skip optional generic `<...>` before `(`
        let mut cursor = after_name;
        let rest_bytes = &source[cursor..];
        let trimmed_offset = rest_bytes.len() - rest_bytes.trim_start().len();
        cursor += trimmed_offset;

        if source[cursor..].starts_with('<') {
            let mut angle = 0i32;
            let mut found = None;
            for (rel, ch) in source[cursor..].char_indices() {
                if ch == '<' {
                    angle += 1;
                } else if ch == '>' {
                    angle -= 1;
                    if angle == 0 {
                        found = Some(cursor + rel + 1);
                        break;
                    }
                }
            }
            if let Some(after_angle) = found {
                cursor = after_angle;
            }
        }

        // Skip optional `constructor` keyword & whitespace
        let mut rest = source[cursor..].trim_start();
        if let Some(after_ctor) = rest.strip_prefix("constructor") {
            rest = after_ctor.trim_start();
        }
        if !rest.starts_with('(') {
            continue;
        }
        let open_byte = source.len() - rest.len();
        let Some(close_byte) = find_matching_paren_byte(source, open_byte) else {
            continue;
        };
        let params_str = &source[open_byte + 1..close_byte];
        for raw in split_top_level_commas(params_str) {
            let mut p = raw.trim();
            // Strip leading annotations/modifiers
            while p.starts_with('@') {
                if let Some(ws) = p.find(char::is_whitespace) {
                    p = p[ws..].trim_start();
                } else {
                    break;
                }
            }
            for modifier in ["private ", "protected ", "internal ", "public ", "override ", "open "] {
                if let Some(after) = p.strip_prefix(modifier) {
                    p = after.trim_start();
                }
            }
            if let Some(after_kw) = p.strip_prefix("val ").or_else(|| p.strip_prefix("var ")) {
                let name: String = after_kw
                    .trim_start()
                    .chars()
                    .take_while(|c| is_ident_char(*c))
                    .collect();
                if let Some(colon_idx) = after_kw.find(':') {
                    if let Some(ty) = parse_type_annotation(&after_kw[colon_idx + 1..]) {
                        if !name.is_empty() {
                            props.push((name, ty));
                        }
                    }
                }
            }
        }
        break;
    }
    props
}

/// Extract function parameters & primary ctor properties declared in `source` (with line numbers).
fn extract_param_bindings(source: &str) -> Vec<Binding> {
    let mut out = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut line_starts: Vec<usize> = Vec::with_capacity(lines.len());
    let mut off = 0usize;
    for l in &lines {
        line_starts.push(off);
        off += l.len() + 1;
    }

    let line_of = |byte_idx: usize| -> usize {
        match line_starts.binary_search(&byte_idx) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    };

    // Function parameters: `fun ... (params)`
    let mut search = 0usize;
    while let Some(rel) = source[search..].find("fun ") {
        let abs = search + rel;
        search = abs + 4;

        // Check word boundary before `fun`
        if abs > 0 {
            if let Some(prev) = source[..abs].chars().next_back() {
                if is_ident_char(prev) {
                    continue;
                }
            }
        }

        let after_fun = &source[abs + 4..];
        let Some(open_rel) = after_fun.find('(') else {
            continue;
        };
        // Ensure there's no `{`, `=`, or `;` before `(`
        let header = &after_fun[..open_rel];
        if header.contains('{') || header.contains('=') || header.contains(';') {
            continue;
        }
        let open_byte = abs + 4 + open_rel;
        let Some(close_byte) = find_matching_paren_byte(source, open_byte) else {
            continue;
        };
        let ln = line_of(abs);
        let params_str = &source[open_byte + 1..close_byte];
        for raw in split_top_level_commas(params_str) {
            let mut p = raw.trim();
            for m in ["vararg ", "noinline ", "crossinline "] {
                if let Some(a) = p.strip_prefix(m) {
                    p = a.trim_start();
                }
            }
            let name: String = p.chars().take_while(|c| is_ident_char(*c)).collect();
            if name.is_empty() || !name.chars().next().map(is_ident_start).unwrap_or(false) {
                continue;
            }
            let after_name = p[name.len()..].trim_start();
            if let Some(after_colon) = after_name.strip_prefix(':') {
                if let Some(ty) = parse_type_annotation(after_colon) {
                    out.push(Binding {
                        name,
                        ty: Some(ty),
                        line: ln,
                    });
                }
            }
        }
    }

    // Class primary constructor properties
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        for kw in ["data class ", "sealed class ", "abstract class ", "open class ", "class "] {
            if let Some(rest) = trimmed.strip_prefix(kw) {
                let cname: String = rest.chars().take_while(|c| is_ident_char(*c)).collect();
                if !cname.is_empty() {
                    for (pname, pty) in collect_primary_ctor_properties(source, &cname) {
                        out.push(Binding {
                            name: pname,
                            ty: Some(pty),
                            line: idx + 1,
                        });
                    }
                }
                break;
            }
        }
    }

    out
}

/// Extract local `val`/`var`, `for (x in expr)`, function params, and primary ctor bindings.
fn extract_bindings(source: &str, all_sources: &[String], cursor_line: usize) -> Vec<Binding> {
    let mut out = extract_param_bindings(source);

    // Note: pass 1 extracts declarations with explicit types or simple literal/factory types
    // so later bindings can reference earlier ones cleanly.
    for (idx, line) in source.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();

        // `for (item in expr)`
        if let Some(after_for) = trimmed.strip_prefix("for") {
            let after_for = after_for.trim_start();
            if let Some(after_paren) = after_for.strip_prefix('(') {
                if let Some(close) = after_paren.find(')') {
                    let inner = &after_paren[..close];
                    if let Some(in_idx) = inner.find(" in ") {
                        let var_name = inner[..in_idx].trim();
                        let iter_expr = inner[in_idx + 4..].trim();
                        if !var_name.is_empty() && var_name.chars().all(is_ident_char) {
                            let elem_ty = infer_iterable_element_type(iter_expr, source, all_sources, ln, &out);
                            out.push(Binding {
                                name: var_name.to_string(),
                                ty: elem_ty,
                                line: ln,
                            });
                        }
                    }
                }
            }
        }

        // `val` / `var` (allowing visibility/override modifiers)
        let mut s = trimmed;
        for m in ["private ", "protected ", "internal ", "public ", "override ", "const ", "lateinit ", "open "] {
            if let Some(a) = s.strip_prefix(m) {
                s = a.trim_start();
            }
        }
        if let Some(rest) = s.strip_prefix("val ").or_else(|| s.strip_prefix("var ")) {
            let name: String = rest
                .chars()
                .take_while(|c| is_ident_char(*c))
                .collect();
            if !name.is_empty() && name.chars().next().map(is_ident_start).unwrap_or(false) {
                let after_name = rest[name.len()..].trim_start();
                let ty = if let Some(t_rest) = after_name.strip_prefix(':') {
                    parse_type_annotation(t_rest)
                } else if let Some(eq_rest) = after_name.strip_prefix('=') {
                    let expr = eq_rest.trim().trim_end_matches(';').trim();
                    infer_expr_type_with_bindings(expr, source, all_sources, ln, &out)
                } else {
                    None
                };
                out.push(Binding {
                    name,
                    ty,
                    line: ln,
                });
            }
        }

        // Simple lambda parameter on single line: `tasks.forEach { task ->`
        if let Some(arrow_pos) = trimmed.find("->") {
            let before_arrow = trimmed[..arrow_pos].trim_end();
            if let Some(brace_pos) = before_arrow.rfind('{') {
                let param_part = before_arrow[brace_pos + 1..].trim();
                let recv_part = trimmed[..brace_pos].trim_end();
                if !param_part.is_empty()
                    && param_part.chars().all(is_ident_char)
                    && recv_part.contains('.')
                {
                    if let Some(dot_pos) = recv_part.rfind('.') {
                        let container_expr = recv_part[..dot_pos].trim().trim_end_matches('?').trim_end_matches("!!");
                        let elem_ty = infer_iterable_element_type(container_expr, source, all_sources, ln, &out);
                        out.push(Binding {
                            name: param_part.to_string(),
                            ty: elem_ty,
                            line: ln,
                        });
                    }
                }
            }
        }
    }

    // Also sort lookup preference later by cursor_line
    let _ = cursor_line;
    out
}

fn infer_iterable_element_type(
    iter_expr: &str,
    source: &str,
    all_sources: &[String],
    cursor_line: usize,
    bindings: &[Binding],
) -> Option<String> {
    let ty = infer_expr_type_with_bindings(iter_expr, source, all_sources, cursor_line, bindings)?;
    let (base, arg) = split_generic_type(&ty);
    match base.as_str() {
        "String" | "CharSequence" => Some("Char".to_string()),
        "List" | "MutableList" | "Set" | "MutableSet" | "Collection" | "Iterable" | "Sequence" | "Array" => arg,
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct ChainSegment {
    head: String,
    is_call: bool,
    call_args: Option<String>,
    index_count: usize,
}

/// Split a postfix expression like `task.summary().trim()[0]` into segments at top-level `.`/`?.`/`!!.`.
fn split_postfix_chain(expr: &str) -> Vec<ChainSegment> {
    let chars: Vec<char> = expr.trim().chars().collect();
    let mut raw_parts: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut start = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut angle = 0i32;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' {
            // Skip raw or regular string literal
            if i + 2 < chars.len() && chars[i + 1] == '"' && chars[i + 2] == '"' {
                i += 3;
                while i + 2 < chars.len() {
                    if chars[i] == '"' && chars[i + 1] == '"' && chars[i + 2] == '"' {
                        i += 3;
                        while i < chars.len() && chars[i] == '"' {
                            i += 1;
                        }
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if ch == '\'' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '\'' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        match ch {
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '.' if paren == 0 && bracket == 0 && angle == 0 => {
                // Keep decimal point inside numeric literal (e.g. `3.14`)
                let left: String = chars[start..i].iter().collect();
                if is_numeric_literal(&left)
                    && i + 1 < chars.len()
                    && chars[i + 1].is_ascii_digit()
                {
                    i += 1;
                    continue;
                }
                let seg = left.trim_end_matches('?').trim_end_matches("!!").trim().to_string();
                if !seg.is_empty() {
                    raw_parts.push(seg);
                }
                i += 1;
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }

    let tail: String = chars[start..]
        .iter()
        .collect::<String>()
        .trim_end_matches('?')
        .trim_end_matches("!!")
        .trim()
        .to_string();
    if !tail.is_empty() {
        raw_parts.push(tail);
    }

    raw_parts.into_iter().map(|part| parse_chain_segment(&part)).collect()
}

fn parse_chain_segment(raw: &str) -> ChainSegment {
    let mut s = raw.trim().to_string();
    let mut index_count = 0usize;

    // Strip trailing `[...]` subscripts
    while s.ends_with(']') {
        let chars: Vec<char> = s.chars().collect();
        if let Some(open) = skip_balanced_backward(&chars, chars.len() - 1, '[', ']') {
            index_count += 1;
            s = chars[..open].iter().collect::<String>().trim_end().to_string();
        } else {
            break;
        }
    }

    // Check trailing `(...)` call (only when there's a callee head before `(`, not pure grouped expr)
    if s.ends_with(')') {
        let chars: Vec<char> = s.chars().collect();
        if let Some(open) = skip_balanced_backward(&chars, chars.len() - 1, '(', ')') {
            let head: String = chars[..open].iter().collect::<String>().trim().to_string();
            if !head.is_empty() {
                let args: String = chars[open + 1..chars.len() - 1].iter().collect();
                // Strip generic args on callee `foo<String>`
                let clean_head = head.split('<').next().unwrap_or(&head).trim().to_string();
                return ChainSegment {
                    head: clean_head,
                    is_call: true,
                    call_args: Some(args),
                    index_count,
                };
            }
        }
    }

    ChainSegment {
        head: s,
        is_call: false,
        call_args: None,
        index_count,
    }
}

fn apply_index_deref(ty: &str, index_count: usize) -> Option<String> {
    let mut cur = ty.to_string();
    for _ in 0..index_count {
        let (base, arg) = split_generic_type(&cur);
        cur = match base.as_str() {
            "String" | "CharSequence" => "Char".to_string(),
            "List" | "MutableList" | "Array" => arg.unwrap_or_else(|| "Any".to_string()),
            "Map" | "MutableMap" => {
                if let Some(inner) = arg {
                    let parts = split_top_level_commas(&inner);
                    if parts.len() >= 2 {
                        parts[1].trim().to_string()
                    } else {
                        "Any".to_string()
                    }
                } else {
                    "Any".to_string()
                }
            }
            _ => return None,
        };
    }
    Some(cur)
}

fn strip_outer_parens(expr: &str) -> &str {
    let mut s = expr.trim();
    while s.starts_with('(') && s.ends_with(')') {
        if let Some(close) = find_matching_paren_byte(s, 0) {
            if close == s.len() - 1 {
                s = s[1..s.len() - 1].trim();
                continue;
            }
        }
        break;
    }
    s
}

fn infer_type_arg_from_args(
    args: Option<&str>,
    source: &str,
    all_sources: &[String],
    cursor_line: usize,
    bindings: &[Binding],
) -> Option<String> {
    let args_str = args?.trim();
    if args_str.is_empty() {
        return None;
    }
    let first = split_top_level_commas(args_str).into_iter().next()?.trim();
    infer_expr_type_with_bindings(first, source, all_sources, cursor_line, bindings)
}

fn find_lookup_binding<'a>(bindings: &'a [Binding], name: &str, cursor_line: usize) -> Option<&'a str> {
    // Prefer closest binding with `ty.is_some()` at or above `cursor_line`, then any after.
    let before = bindings
        .iter()
        .filter(|b| b.name == name && b.line <= cursor_line && b.ty.is_some())
        .max_by_key(|b| b.line);
    if let Some(b) = before {
        return b.ty.as_deref();
    }
    bindings
        .iter()
        .find(|b| b.name == name && b.ty.is_some())
        .and_then(|b| b.ty.as_deref())
}

#[derive(Debug, Clone)]
struct CachedTopSymbol {
    name: String,
    kind: &'static str,
    detail: String,
    is_top_level: bool,
}

#[derive(Debug, Clone)]
struct CachedClassMember {
    name: String,
    kind: &'static str,
    detail: Option<String>,
}

#[derive(Debug, Clone)]
struct CachedClassInfo {
    is_enum: bool,
    enum_entries: Vec<String>,
    members: Vec<CachedClassMember>,
}

#[derive(Debug)]
struct CachedFileIndex {
    path: String,
    #[allow(dead_code)]
    file_name: String,
    package_name: Option<String>,
    mtime: Option<SystemTime>,
    file_len: u64,
    raw_source: String,
    top_symbols: Vec<CachedTopSymbol>,
    classes: HashMap<String, CachedClassInfo>,
}

struct WorkspaceCache {
    last_scan: Instant,
    files: HashMap<String, Arc<CachedFileIndex>>,
}

static WORKSPACE_CACHE: OnceLock<Mutex<HashMap<String, WorkspaceCache>>> = OnceLock::new();
const WORKSPACE_SCAN_TTL: Duration = Duration::from_secs(3);

fn workspace_cache() -> &'static Mutex<HashMap<String, WorkspaceCache>> {
    WORKSPACE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn build_cached_file_index(path: &Path, mtime: Option<SystemTime>, file_len: u64) -> Option<Arc<CachedFileIndex>> {
    let raw_source = fs::read_to_string(path).ok()?;
    let path_str = path.to_string_lossy().to_string();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("workspace")
        .to_string();

    let mut top_symbols = Vec::new();
    let mut classes: HashMap<String, CachedClassInfo> = HashMap::new();
    let package_name = extract_package_name(&raw_source);

    if let Ok(parsed) = syntax::parse_kotlin_outline_sync(&raw_source) {
        let top_level_names: HashSet<String> = parsed
            .symbols
            .iter()
            .filter(|s| s.kind != SymbolKind::Package && !s.name.starts_with('<'))
            .map(|s| s.name.clone())
            .collect();
        let mut flat = Vec::new();
        flatten_symbols(&parsed.symbols, &mut flat);

        for sym in flat {
            if sym.kind == SymbolKind::Package || sym.name.starts_with('<') {
                continue;
            }
            let detail = if sym.kind == SymbolKind::Class {
                if let Some(ctor_sig) = extract_primary_ctor_signature(&raw_source, &sym.name) {
                    format!("class {}{}", sym.name, ctor_sig)
                } else {
                    sym.detail.clone().unwrap_or_else(|| file_name.clone())
                }
            } else {
                sym.detail.clone().unwrap_or_else(|| file_name.clone())
            };
            let is_top_level = top_level_names.contains(&sym.name);
            top_symbols.push(CachedTopSymbol {
                name: sym.name.clone(),
                kind: kind_to_str(sym.kind),
                detail,
                is_top_level,
            });

            if matches!(
                sym.kind,
                SymbolKind::Class | SymbolKind::Interface | SymbolKind::Object | SymbolKind::Enum
            ) {
                let mut members = Vec::new();
                for (pname, pty) in collect_primary_ctor_properties(&raw_source, &sym.name) {
                    members.push(CachedClassMember {
                        name: pname,
                        kind: "property",
                        detail: Some(format!("val : {pty}")),
                    });
                }
                for child in &sym.children {
                    if child.kind == SymbolKind::CompanionObject {
                        for m in &child.children {
                            members.push(CachedClassMember {
                                name: m.name.clone(),
                                kind: kind_to_str(m.kind),
                                detail: m.detail.clone(),
                            });
                        }
                    } else {
                        members.push(CachedClassMember {
                            name: child.name.clone(),
                            kind: kind_to_str(child.kind),
                            detail: child.detail.clone(),
                        });
                    }
                }
                let is_enum = sym.kind == SymbolKind::Enum;
                let enum_entries = if is_enum {
                    collect_enum_entries(&raw_source, &sym.name)
                } else {
                    Vec::new()
                };
                let entry = classes.entry(sym.name.clone()).or_insert_with(|| CachedClassInfo {
                    is_enum,
                    enum_entries: Vec::new(),
                    members: Vec::new(),
                });
                if is_enum {
                    entry.is_enum = true;
                    entry.enum_entries.extend(enum_entries);
                }
                entry.members.extend(members);
            }
        }
    }

    Some(Arc::new(CachedFileIndex {
        path: path_str,
        file_name,
        package_name,
        mtime,
        file_len,
        raw_source,
        top_symbols,
        classes,
    }))
}

/// Return cached workspace Kotlin file indices. Uses a 3s directory-scan TTL and
/// incremental `(mtime, file_len)` validation so typing triggers zero disk I/O
/// and zero redundant Tree-sitter parses.
fn get_workspace_cached_files(workspace_path: &str, exclude: &str) -> Vec<Arc<CachedFileIndex>> {
    if workspace_path.is_empty() {
        return Vec::new();
    }

    {
        if let Ok(map) = workspace_cache().lock() {
            if let Some(ws) = map.get(workspace_path) {
                if ws.last_scan.elapsed() < WORKSPACE_SCAN_TTL {
                    return ws
                        .files
                        .values()
                        .filter(|f| f.path != exclude)
                        .cloned()
                        .collect();
                }
            }
        }
    }

    let disk_paths = collect_workspace_kt_files(workspace_path, "");
    let existing_snapshot: HashMap<String, Arc<CachedFileIndex>> = workspace_cache()
        .lock()
        .ok()
        .and_then(|m| m.get(workspace_path).map(|ws| ws.files.clone()))
        .unwrap_or_default();

    let mut next_files: HashMap<String, Arc<CachedFileIndex>> = HashMap::with_capacity(disk_paths.len());
    for path in disk_paths {
        let path_str = path.to_string_lossy().to_string();
        let meta = fs::metadata(&path).ok();
        let mtime = meta.as_ref().and_then(|m| m.modified().ok());
        let file_len = meta.as_ref().map(|m| m.len()).unwrap_or(0);

        if let Some(cached) = existing_snapshot.get(&path_str) {
            if cached.mtime == mtime && cached.file_len == file_len {
                next_files.insert(path_str, Arc::clone(cached));
                continue;
            }
        }
        if let Some(built) = build_cached_file_index(&path, mtime, file_len) {
            next_files.insert(path_str, built);
        }
    }

    let result: Vec<Arc<CachedFileIndex>> = next_files
        .values()
        .filter(|f| f.path != exclude)
        .cloned()
        .collect();

    if let Ok(mut map) = workspace_cache().lock() {
        map.insert(
            workspace_path.to_string(),
            WorkspaceCache {
                last_scan: Instant::now(),
                files: next_files,
            },
        );
    }

    result
}

/// Immediately invalidate a saved/modified file in the workspace symbol cache.
pub fn invalidate_workspace_file_cache(file_path: &str) {
    if let Ok(mut map) = workspace_cache().lock() {
        for ws in map.values_mut() {
            if ws.files.remove(file_path).is_some() {
                ws.last_scan = Instant::now() - WORKSPACE_SCAN_TTL - Duration::from_secs(1);
            }
        }
    }
}

fn find_decl_return_type(
    all_sources: &[String],
    owner_type: Option<&str>,
    member_name: &str,
    is_call: bool,
) -> Option<String> {
    for text in all_sources {
        // 1. Primary constructor properties when searching inside a class
        if let Some(owner) = owner_type {
            if !is_call {
                for (pname, pty) in collect_primary_ctor_properties(text, owner) {
                    if pname == member_name {
                        return Some(pty);
                    }
                }
            }
        }

        // 2. Tree-sitter symbol outline for class/top-level properties & methods
        if let Ok(parsed) = syntax::parse_kotlin_outline_sync(text) {
            let mut flat = Vec::new();
            flatten_symbols(&parsed.symbols, &mut flat);

            if let Some(owner) = owner_type {
                for sym in &flat {
                    if sym.name == owner {
                        for child in &sym.children {
                            let candidates: Vec<&DocumentSymbol> = if child.kind == SymbolKind::CompanionObject {
                                child.children.iter().collect()
                            } else {
                                vec![child]
                            };
                            for c in candidates {
                                if c.name == member_name {
                                    if is_call && c.kind == SymbolKind::Function {
                                        if let Some(ret) = extract_ret_type_from_detail(c.detail.as_deref()) {
                                            return Some(ret);
                                        }
                                    } else if !is_call && c.kind == SymbolKind::Property {
                                        if let Some(ret) = extract_prop_type_from_source_line(text, c.line, &c.name) {
                                            return Some(ret);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                for sym in &flat {
                    if sym.name == member_name {
                        if is_call && sym.kind == SymbolKind::Function {
                            if let Some(ret) = extract_ret_type_from_detail(sym.detail.as_deref()) {
                                return Some(ret);
                            }
                        } else if !is_call && sym.kind == SymbolKind::Property {
                            if let Some(ret) = extract_prop_type_from_source_line(text, sym.line, &sym.name) {
                                return Some(ret);
                            }
                        }
                    }
                }
            }
        }

        // 3. Extension function return type lookup
        if let Some(owner) = owner_type {
            if is_call {
                for (ext_name, ext_sig) in collect_extension_functions_raw(text, owner) {
                    if ext_name == member_name {
                        if let Some(ret) = extract_ret_type_from_detail(Some(&ext_sig)) {
                            return Some(ret);
                        }
                    }
                }
            }
        }
    }
    None
}

fn extract_ret_type_from_detail(detail: Option<&str>) -> Option<String> {
    let d = detail?;
    // Find the closing `)` of the parameter list and read `: ReturnType`
    if let Some(open) = d.find('(') {
        if let Some(close) = find_matching_paren_byte(d, open) {
            let after = d[close + 1..].trim_start();
            if let Some(after_colon) = after.strip_prefix(':') {
                return parse_type_annotation(after_colon);
            }
        }
    }
    None
}

fn extract_prop_type_from_source_line(source: &str, line: usize, prop_name: &str) -> Option<String> {
    let text = source.lines().nth(line.saturating_sub(1))?;
    let idx = text.find(prop_name)?;
    let after = text[idx + prop_name.len()..].trim_start();
    if let Some(after_colon) = after.strip_prefix(':') {
        return parse_type_annotation(after_colon);
    }
    if let Some(after_eq) = after.strip_prefix('=') {
        let expr = after_eq.trim();
        if expr.starts_with('"') {
            return Some("String".to_string());
        }
        if expr.starts_with('\'') {
            return Some("Char".to_string());
        }
        if expr == "true" || expr == "false" {
            return Some("Boolean".to_string());
        }
        if expr.starts_with("mutableListOf") {
            return Some("MutableList".to_string());
        }
        if expr.starts_with("listOf") || expr.starts_with("emptyList") {
            return Some("List".to_string());
        }
        if expr.starts_with("mutableMapOf") {
            return Some("MutableMap".to_string());
        }
        if expr.starts_with("mapOf") || expr.starts_with("emptyMap") {
            return Some("Map".to_string());
        }
        if expr.starts_with("setOf") || expr.starts_with("mutableSetOf") {
            return Some("Set".to_string());
        }
        let ctor: String = expr.chars().take_while(|c| is_ident_char(*c)).collect();
        if ctor.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
            return Some(ctor);
        }
    }
    None
}

fn infer_base_type(
    seg: &ChainSegment,
    source: &str,
    all_sources: &[String],
    cursor_line: usize,
    bindings: &[Binding],
) -> Option<String> {
    let head = seg.head.trim();
    if head.is_empty() {
        return None;
    }

    // String / Raw string literals
    if head.starts_with("\"\"\"") || head.starts_with('"') {
        return Some("String".to_string());
    }
    // Char literal
    if head.starts_with('\'') {
        return Some("Char".to_string());
    }
    // Boolean literal
    if head == "true" || head == "false" {
        return Some("Boolean".to_string());
    }
    // `this`
    if head == "this" {
        return find_enclosing_type(source, cursor_line);
    }
    // Numeric literal
    if is_numeric_literal(head) {
        if head.ends_with('L') || head.ends_with('l') {
            return Some("Long".to_string());
        }
        if head.ends_with('f') || head.ends_with('F') {
            return Some("Float".to_string());
        }
        if head.contains('.') || head.ends_with('d') || head.ends_with('D') {
            return Some("Double".to_string());
        }
        return Some("Int".to_string());
    }

    if seg.is_call {
        let arg_ty = infer_type_arg_from_args(seg.call_args.as_deref(), source, all_sources, cursor_line, bindings);
        match head {
            "mutableListOf" | "arrayListOf" => {
                return Some(arg_ty.map(|t| format!("MutableList<{t}>")).unwrap_or_else(|| "MutableList".into()));
            }
            "listOf" | "listOfNotNull" | "emptyList" | "buildList" => {
                return Some(arg_ty.map(|t| format!("List<{t}>")).unwrap_or_else(|| "List".into()));
            }
            "mutableSetOf" | "hashSetOf" | "linkedSetOf" => {
                return Some(arg_ty.map(|t| format!("MutableSet<{t}>")).unwrap_or_else(|| "MutableSet".into()));
            }
            "setOf" | "emptySet" | "buildSet" => {
                return Some(arg_ty.map(|t| format!("Set<{t}>")).unwrap_or_else(|| "Set".into()));
            }
            "mutableMapOf" | "hashMapOf" | "linkedMapOf" => {
                return Some("MutableMap".into());
            }
            "mapOf" | "emptyMap" | "buildMap" => {
                return Some("Map".into());
            }
            "arrayOf" => {
                return Some(arg_ty.map(|t| format!("Array<{t}>")).unwrap_or_else(|| "Array".into()));
            }
            "buildString" | "readln" | "readlnOrNull" | "readLine" => {
                return Some("String".into());
            }
            "StringBuilder" | "Regex" => {
                return Some(head.to_string());
            }
            _ => {
                if head.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                    return Some(head.to_string());
                }
                return find_decl_return_type(all_sources, None, head, true);
            }
        }
    }

    // Identifier: check local/parameter/ctor bindings first
    if let Some(ty) = find_lookup_binding(bindings, head, cursor_line) {
        return Some(ty.to_string());
    }
    // Companion/object/enum/class reference
    if head.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        return Some(head.to_string());
    }
    // Top-level property
    find_decl_return_type(all_sources, None, head, false)
}

fn resolve_member_return_type(
    recv_ty: &str,
    seg: &ChainSegment,
    all_sources: &[String],
) -> Option<String> {
    let name = seg.head.as_str();
    let (base, _generic_arg) = split_generic_type(recv_ty);

    // Universal scope & Any methods
    if seg.is_call {
        match name {
            "apply" | "also" | "takeIf" | "takeUnless" => return Some(recv_ty.to_string()),
            "toString" => return Some("String".to_string()),
            "hashCode" => return Some("Int".to_string()),
            "equals" => return Some("Boolean".to_string()),
            _ => {}
        }
    }

    match base.as_str() {
        "String" | "CharSequence" => match name {
            "length" | "lastIndex" | "indexOf" | "lastIndexOf" | "indexOfAny" | "indexOfFirst" | "indexOfLast" | "count" => {
                return Some("Int".to_string());
            }
            "indices" => return Some("IntRange".to_string()),
            "get" | "first" | "firstOrNull" | "last" | "lastOrNull" | "find" | "findLast" => {
                return Some("Char".to_string());
            }
            "split" | "lines" | "chunked" | "windowed" => {
                return Some("List<String>".to_string());
            }
            "toList" => return Some("List<Char>".to_string()),
            "toSet" => return Some("Set<Char>".to_string()),
            "toRegex" => return Some("Regex".to_string()),
            "toInt" | "toIntOrNull" => return Some("Int".to_string()),
            "toLong" | "toLongOrNull" => return Some("Long".to_string()),
            "toDouble" | "toDoubleOrNull" => return Some("Double".to_string()),
            "toFloat" | "toFloatOrNull" => return Some("Float".to_string()),
            "isEmpty" | "isNotEmpty" | "isBlank" | "isNotBlank" | "isNullOrEmpty" | "isNullOrBlank"
            | "contains" | "startsWith" | "endsWith" | "matches" | "contentEquals"
            | "any" | "all" | "none" | "toBoolean" | "toBooleanStrictOrNull" => {
                return Some("Boolean".to_string());
            }
            "trim" | "trimStart" | "trimEnd" | "trimIndent" | "trimMargin"
            | "padStart" | "padEnd" | "substring" | "substringBefore" | "substringBeforeLast"
            | "substringAfter" | "substringAfterLast" | "slice" | "take" | "takeLast"
            | "takeWhile" | "takeLastWhile" | "drop" | "dropLast" | "dropWhile" | "dropLastWhile"
            | "removePrefix" | "removeSuffix" | "removeSurrounding" | "removeRange"
            | "commonPrefixWith" | "commonSuffixWith" | "replace" | "replaceFirst"
            | "replaceBefore" | "replaceAfter" | "replaceRange" | "replaceFirstChar"
            | "lowercase" | "uppercase" | "reversed" | "repeat" | "format" | "prependIndent"
            | "orEmpty" | "ifEmpty" | "ifBlank" | "filter" | "filterNot" | "plus" => {
                return Some("String".to_string());
            }
            _ => {}
        },
        "List" | "MutableList" | "Set" | "MutableSet" | "Collection" | "Iterable" => match name {
            "size" | "lastIndex" | "count" | "indexOf" | "lastIndexOf" => return Some("Int".to_string()),
            "indices" => return Some("IntRange".to_string()),
            "joinToString" => return Some("String".to_string()),
            "isEmpty" | "isNotEmpty" | "contains" | "any" | "all" | "none" | "add" | "addAll" | "remove" => {
                return Some("Boolean".to_string());
            }
            "filter" | "filterNot" | "filterNotNull" | "take" | "takeLast" | "drop" | "dropLast"
            | "reversed" | "sorted" | "sortedBy" | "sortedByDescending" | "distinct" | "distinctBy"
            | "toList" | "plus" | "minus" => {
                return Some(recv_ty.to_string());
            }
            "toMutableList" => {
                return Some(
                    _generic_arg
                        .as_deref()
                        .map(|t| format!("MutableList<{t}>"))
                        .unwrap_or_else(|| "MutableList".to_string()),
                );
            }
            "toSet" => {
                return Some(
                    _generic_arg
                        .as_deref()
                        .map(|t| format!("Set<{t}>"))
                        .unwrap_or_else(|| "Set".to_string()),
                );
            }
            "first" | "firstOrNull" | "last" | "lastOrNull" | "find" | "findLast" | "get" | "getOrNull" => {
                return _generic_arg;
            }
            _ => {}
        },
        "Map" | "MutableMap" => match name {
            "size" | "count" => return Some("Int".to_string()),
            "isEmpty" | "isNotEmpty" | "containsKey" | "containsValue" | "any" | "all" => {
                return Some("Boolean".to_string());
            }
            "toMap" | "filter" | "filterKeys" | "filterValues" | "orEmpty" => {
                return Some("Map".to_string());
            }
            "toMutableMap" => return Some("MutableMap".to_string()),
            "toList" => return Some("List".to_string()),
            _ => {}
        },
        "StringBuilder" => match name {
            "append" | "appendLine" | "insert" | "delete" | "deleteAt" | "clear" | "reverse" | "replace" => {
                return Some("StringBuilder".to_string());
            }
            "substring" => return Some("String".to_string()),
            "length" => return Some("Int".to_string()),
            "isEmpty" | "isNotEmpty" => return Some("Boolean".to_string()),
            _ => {}
        },
        "Char" => match name {
            "code" | "digitToInt" | "digitToIntOrNull" => return Some("Int".to_string()),
            "lowercase" | "uppercase" | "repeat" => return Some("String".to_string()),
            "lowercaseChar" | "uppercaseChar" => return Some("Char".to_string()),
            "isDigit" | "isLetter" | "isLetterOrDigit" | "isWhitespace" | "isUpperCase" | "isLowerCase" => {
                return Some("Boolean".to_string());
            }
            _ => {}
        },
        "Regex" => match name {
            "pattern" | "replace" | "replaceFirst" => return Some("String".to_string()),
            "matches" | "containsMatchIn" => return Some("Boolean".to_string()),
            "split" => return Some("List<String>".to_string()),
            _ => {}
        },
        "Int" | "Long" | "Double" | "Float" | "Short" | "Byte" => match name {
            "toInt" => return Some("Int".to_string()),
            "toLong" => return Some("Long".to_string()),
            "toDouble" => return Some("Double".to_string()),
            "toFloat" => return Some("Float".to_string()),
            "toChar" => return Some("Char".to_string()),
            "coerceIn" | "coerceAtLeast" | "coerceAtMost" => return Some(base),
            _ => {}
        },
        "Boolean" => match name {
            "not" | "and" | "or" | "xor" => return Some("Boolean".to_string()),
            _ => {}
        },
        _ => {}
    }

    find_decl_return_type(all_sources, Some(&base), name, seg.is_call)
}

fn infer_expr_type_with_bindings(
    raw_expr: &str,
    source: &str,
    all_sources: &[String],
    cursor_line: usize,
    bindings: &[Binding],
) -> Option<String> {
    let expr = strip_outer_parens(raw_expr);
    if expr.is_empty() {
        return None;
    }

    // Handle explicit cast `x as Type` / `x as? Type`
    for op in [" as? ", " as "] {
        if let Some(idx) = expr.rfind(op) {
            if let Some(ty) = parse_type_annotation(&expr[idx + op.len()..]) {
                return Some(ty);
            }
        }
    }

    // Handle Elvis operator `a ?: b`
    if let Some(idx) = expr.find("?:") {
        let lhs = expr[..idx].trim();
        let rhs = expr[idx + 2..].trim();
        if let Some(lt) = infer_expr_type_with_bindings(lhs, source, all_sources, cursor_line, bindings) {
            return Some(lt.trim_end_matches('?').to_string());
        }
        return infer_expr_type_with_bindings(rhs, source, all_sources, cursor_line, bindings);
    }

    let segments = split_postfix_chain(expr);
    let first = segments.first()?;
    let mut cur_ty = infer_base_type(first, source, all_sources, cursor_line, bindings)?;
    if first.index_count > 0 {
        cur_ty = apply_index_deref(&cur_ty, first.index_count)?;
    }

    for seg in &segments[1..] {
        cur_ty = resolve_member_return_type(&cur_ty, seg, all_sources)?;
        if seg.index_count > 0 {
            cur_ty = apply_index_deref(&cur_ty, seg.index_count)?;
        }
    }

    Some(cur_ty)
}

/// Match user-defined extension functions declared as `fun (<...> )?ReceiverType.extName(...)`.
fn collect_extension_functions_raw(source: &str, recv_base_type: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let acceptable: Vec<&str> = match recv_base_type {
        "String" => vec!["String", "CharSequence", "Any"],
        "CharSequence" => vec!["CharSequence", "Any"],
        "MutableList" => vec!["MutableList", "List", "MutableCollection", "Collection", "MutableIterable", "Iterable"],
        "List" => vec!["List", "Collection", "Iterable"],
        "MutableSet" => vec!["MutableSet", "Set", "MutableCollection", "Collection", "Iterable"],
        "Set" => vec!["Set", "Collection", "Iterable"],
        "MutableMap" => vec!["MutableMap", "Map"],
        other => vec![other],
    };

    for line in source.lines() {
        let mut s = line.trim();
        for m in ["private ", "protected ", "internal ", "public ", "inline ", "suspend ", "tailrec ", "operator ", "infix "] {
            while let Some(a) = s.strip_prefix(m) {
                s = a.trim_start();
            }
        }
        let Some(after_fun) = s.strip_prefix("fun ") else {
            continue;
        };
        let mut rest = after_fun.trim_start();
        // Skip optional type parameters `<T, R>`
        if rest.starts_with('<') {
            let mut angle = 0i32;
            let mut end_idx = None;
            for (idx, ch) in rest.char_indices() {
                if ch == '<' {
                    angle += 1;
                } else if ch == '>' {
                    angle -= 1;
                    if angle == 0 {
                        end_idx = Some(idx + 1);
                        break;
                    }
                }
            }
            if let Some(e) = end_idx {
                rest = rest[e..].trim_start();
            }
        }
        let Some(dot_idx) = rest.find('.') else {
            continue;
        };
        let recv_raw = rest[..dot_idx].trim();
        // Guard against `=` or `(` appearing before `.`
        if recv_raw.contains('(') || recv_raw.contains('=') || recv_raw.is_empty() {
            continue;
        }
        let (ext_recv_base, _) = split_generic_type(recv_raw);
        if !acceptable.iter().any(|a| *a == ext_recv_base) {
            continue;
        }
        let after_dot = &rest[dot_idx + 1..];
        let ext_name: String = after_dot
            .chars()
            .take_while(|c| is_ident_char(*c))
            .collect();
        if ext_name.is_empty() {
            continue;
        }
        let sig_tail = after_dot[ext_name.len()..]
            .split('{')
            .next()
            .unwrap_or("")
            .split('=')
            .next()
            .unwrap_or("")
            .trim();
        let detail = format!("扩展 · fun {recv_raw}.{ext_name}{sig_tail}");
        out.push((ext_name, detail));
    }

    out
}

fn collect_enum_entries(source: &str, enum_name: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut inside = false;
    let mut depth = 0i32;

    for line in source.lines() {
        let trimmed = line.trim();
        if !inside {
            if trimmed.contains(&format!("enum class {enum_name}")) {
                inside = true;
                depth += trimmed.matches('{').count() as i32;
                depth -= trimmed.matches('}').count() as i32;
            }
            continue;
        }
        if depth <= 1 {
            let ident: String = trimmed
                .chars()
                .take_while(|c| is_ident_char(*c))
                .collect();
            if !ident.is_empty()
                && ident.chars().all(|c| c.is_uppercase() || c.is_numeric() || c == '_')
            {
                entries.push(ident);
            }
        }
        depth += trimmed.matches('{').count() as i32;
        depth -= trimmed.matches('}').count() as i32;
        if depth <= 0 {
            break;
        }
    }
    entries
}

pub fn fallback_definition(
    workspace_path: &str,
    current_file: &str,
    source: &str,
    line: usize,
    col: usize,
) -> Vec<LspLocation> {
    let Some(target) = extract_word_at_position(source, line, col) else {
        return Vec::new();
    };

    let mut locations = Vec::new();

    let search_in_source = |file_path: &str, text: &str, out: &mut Vec<LspLocation>| {
        if let Ok(parsed) = syntax::parse_kotlin_outline_sync(text) {
            let mut flat = Vec::new();
            flatten_symbols(&parsed.symbols, &mut flat);
            for sym in flat {
                if sym.name == target && sym.kind != SymbolKind::Package {
                    out.push(LspLocation {
                        path: file_path.to_string(),
                        line: sym.line,
                        column: sym.column,
                        end_line: sym.line,
                        end_column: sym.column + sym.name.len(),
                    });
                }
            }
        }
    };

    search_in_source(current_file, source, &mut locations);
    if locations.is_empty() && !workspace_path.is_empty() {
        for kt_file in collect_workspace_kt_files(workspace_path, current_file) {
            if let Ok(text) = fs::read_to_string(&kt_file) {
                search_in_source(&kt_file.to_string_lossy(), &text, &mut locations);
            }
        }
    }

    if locations.is_empty() {
        if let Some(lib_loc) = libraries::resolve_library_definition(source, &target) {
            locations.push(lib_loc);
        }
    }

    locations
}

pub fn fallback_hover(
    workspace_path: &str,
    current_file: &str,
    source: &str,
    line: usize,
    col: usize,
) -> Option<LspHover> {
    let target = extract_word_at_position(source, line, col)?;

    // 1. Inside a read-only system/third-party library file or Java file -> extract doc comment directly
    if current_file.starts_with("zip://")
        || current_file.starts_with("javap://")
        || current_file.to_lowercase().ends_with(".java")
    {
        if let Some(h) = libraries::resolve_hover_in_source(current_file, source, line, col, &target) {
            return Some(h);
        }
    }

    // 2. Check workspace Kotlin declarations (with KDoc comments attached!)
    let find_in = |file_path: &str, text: &str| -> Option<LspHover> {
        let parsed = syntax::parse_kotlin_outline_sync(text).ok()?;
        let mut flat = Vec::new();
        flatten_symbols(&parsed.symbols, &mut flat);
        let sym = flat
            .into_iter()
            .find(|s| s.name == target && s.kind != SymbolKind::Package)?;
        let file_name = Path::new(file_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(file_path);
        let sig = format_symbol_detail(sym);
        let doc = libraries::extract_doc_comment_above(text, sym.line);
        let contents = match doc {
            Some(d) => format!("{sig}\n---\n{d}\n---\n{file_name}:{}", sym.line),
            None => format!("{sig}\n---\n{file_name}:{}", sym.line),
        };
        Some(LspHover {
            contents,
            range_line: Some(line),
        })
    };

    if let Some(hit) = find_in(current_file, source) {
        return Some(hit);
    }

    if !workspace_path.is_empty() {
        for kt_file in collect_workspace_kt_files(workspace_path, current_file) {
            if let Ok(text) = fs::read_to_string(&kt_file) {
                if let Some(hit) = find_in(&kt_file.to_string_lossy(), &text) {
                    return Some(hit);
                }
            }
        }
    }

    // 3. System / third-party library hover with full KDoc / Javadoc
    if let Some(lib_hover) = libraries::resolve_library_hover(source, &target) {
        return Some(lib_hover);
    }

    if let Some((_, sig)) = KOTLIN_STDLIB.iter().find(|(name, _)| *name == target) {
        return Some(LspHover {
            contents: format!("{sig}\n---\nKotlin 标准库"),
            range_line: Some(line),
        });
    }

    None
}

pub fn fallback_completion(
    workspace_path: &str,
    current_file: &str,
    source: &str,
    line: usize,
    col: usize,
) -> Vec<LspCompletionItem> {
    let mut seen: HashSet<(String, Option<String>)> = HashSet::new();
    let mut ranked: Vec<(u8, usize, LspCompletionItem)> = Vec::new();
    let mut order_seq = 0usize;

    let mut push_ranked_imp = |label: String, kind: &str, detail: Option<String>, auto_import: Option<String>, prefix_lower: &str, priority_boost: u8| {
        let Some(score) = matches_prefix(&label, prefix_lower) else {
            return;
        };
        if seen.insert((label.clone(), auto_import.clone())) {
            let seq = order_seq;
            order_seq += 1;
            ranked.push((
                score.saturating_mul(2).saturating_add(priority_boost),
                seq,
                LspCompletionItem {
                    label,
                    kind: kind.to_string(),
                    detail,
                    insert_text: None,
                    documentation: None,
                    auto_import,
                },
            ));
        }
    };

    let mut push_ranked = |label: String, kind: &str, detail: Option<String>, prefix_lower: &str, priority_boost: u8| {
        push_ranked_imp(label, kind, detail, None, prefix_lower, priority_boost);
    };

    // Dot-member completion (`"hello".`, `runner.`, `tasks.`, `task.title.`, `TaskRegistry.`, `Priority.`)
    if let Some((receiver_expr, prefix)) = extract_dot_receiver(source, line, col) {
        let prefix_lower = prefix.to_lowercase();
        let cached_files = get_workspace_cached_files(workspace_path, current_file);

        let mut all_sources = Vec::with_capacity(cached_files.len() + 1);
        all_sources.push(source.to_string());
        for f in &cached_files {
            all_sources.push(f.raw_source.clone());
        }

        let bindings = extract_bindings(source, &all_sources, line);
        let recv_type = infer_expr_type_with_bindings(&receiver_expr, source, &all_sources, line, &bindings);

        if let Some(ref ty) = recv_type {
            let (base_ty, _) = split_generic_type(ty);

            // 1. User-defined extension functions on receiver type (highest priority right after prefix match)
            for text in &all_sources {
                for (ext_name, ext_detail) in collect_extension_functions_raw(text, &base_ty) {
                    push_ranked(ext_name, "function", Some(ext_detail), &prefix_lower, 0);
                }
            }

            // 2. Built-in / stdlib member & extension tables
            match base_ty.as_str() {
                "List" | "MutableList" | "Set" | "MutableSet" | "Collection" | "Iterable" => {
                    if base_ty.starts_with("Mutable") {
                        for (name, kind, detail) in MUTABLE_LIST_EXTRA {
                            push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                        }
                    }
                    for (name, kind, detail) in LIST_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "Map" | "MutableMap" => {
                    if base_ty.starts_with("Mutable") {
                        for (name, kind, detail) in MUTABLE_MAP_EXTRA {
                            push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                        }
                    }
                    for (name, kind, detail) in MAP_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "String" | "CharSequence" => {
                    for (name, kind, detail) in STRING_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "Char" => {
                    for (name, kind, detail) in CHAR_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "Int" | "Long" | "Double" | "Float" | "Short" | "Byte" => {
                    for (name, kind, detail) in NUMBER_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "Boolean" => {
                    for (name, kind, detail) in BOOLEAN_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "StringBuilder" => {
                    for (name, kind, detail) in STRING_BUILDER_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                "Regex" => {
                    for (name, kind, detail) in REGEX_MEMBERS {
                        push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 0);
                    }
                }
                _ => {
                    // Check current buffer live (unsaved changes)
                    for (pname, pty) in collect_primary_ctor_properties(source, &base_ty) {
                        push_ranked(pname, "property", Some(format!("val : {pty}")), &prefix_lower, 0);
                    }
                    if let Ok(parsed) = syntax::parse_kotlin_outline_sync(source) {
                        let mut flat = Vec::new();
                        flatten_symbols(&parsed.symbols, &mut flat);
                        for sym in flat {
                            if sym.name == base_ty {
                                if sym.kind == SymbolKind::Enum {
                                    for e in collect_enum_entries(source, &base_ty) {
                                        push_ranked(e, "enum", Some(base_ty.clone()), &prefix_lower, 0);
                                    }
                                    push_ranked("entries".into(), "property", Some(format!("EnumEntries<{base_ty}>")), &prefix_lower, 0);
                                    push_ranked("valueOf".into(), "function", Some(format!("fun valueOf(value: String): {base_ty}")), &prefix_lower, 0);
                                }
                                for child in &sym.children {
                                    if child.kind == SymbolKind::CompanionObject {
                                        for m in &child.children {
                                            push_ranked(m.name.clone(), kind_to_str(m.kind), m.detail.clone(), &prefix_lower, 0);
                                        }
                                    } else {
                                        push_ranked(child.name.clone(), kind_to_str(child.kind), child.detail.clone(), &prefix_lower, 0);
                                    }
                                }
                            }
                        }
                    }

                    // Check cached workspace files (zero disk I/O / zero Tree-sitter re-parse)
                    for file_idx in &cached_files {
                        if let Some(info) = file_idx.classes.get(&base_ty) {
                            if info.is_enum {
                                for e in &info.enum_entries {
                                    push_ranked(e.clone(), "enum", Some(base_ty.clone()), &prefix_lower, 0);
                                }
                                push_ranked("entries".into(), "property", Some(format!("EnumEntries<{base_ty}>")), &prefix_lower, 0);
                                push_ranked("valueOf".into(), "function", Some(format!("fun valueOf(value: String): {base_ty}")), &prefix_lower, 0);
                            }
                            for m in &info.members {
                                push_ranked(m.name.clone(), m.kind, m.detail.clone(), &prefix_lower, 0);
                            }
                        }
                    }
                }
            }
        }

        // Scope functions always available on any receiver
        for (name, kind, detail) in SCOPE_FUNCTIONS {
            push_ranked((*name).into(), kind, Some((*detail).into()), &prefix_lower, 1);
        }

        ranked.sort_by_key(|(s, seq, _)| (*s, *seq));
        return ranked.into_iter().take(120).map(|(_, _, item)| item).collect();
    }

    // Normal identifier completion (ultra-fast: only parses current buffer; workspace comes from cache)
    let prefix_lower = extract_prefix_at_position(source, line, col).to_lowercase();

    let all_sources_min = vec![source.to_string()];
    let mut seen_binding = HashSet::new();
    for b in extract_bindings(source, &all_sources_min, line) {
        if seen_binding.insert(b.name.clone()) {
            push_ranked(
                b.name,
                "variable",
                b.ty.or_else(|| Some("局部变量".into())),
                &prefix_lower,
                0,
            );
        }
    }

    if let Ok(parsed) = syntax::parse_kotlin_outline_sync(source) {
        let mut flat = Vec::new();
        flatten_symbols(&parsed.symbols, &mut flat);
        for sym in flat {
            if sym.kind == SymbolKind::Package || sym.name.starts_with('<') {
                continue;
            }
            let detail = if sym.kind == SymbolKind::Class {
                if let Some(ctor_sig) = extract_primary_ctor_signature(source, &sym.name) {
                    format!("class {}{}", sym.name, ctor_sig)
                } else {
                    sym.detail.clone().unwrap_or_else(|| "当前文件".to_string())
                }
            } else {
                sym.detail.clone().unwrap_or_else(|| "当前文件".to_string())
            };
            push_ranked(sym.name.clone(), kind_to_str(sym.kind), Some(detail), &prefix_lower, 0);
        }
    }

    if !workspace_path.is_empty() {
        for file_idx in get_workspace_cached_files(workspace_path, current_file) {
            for sym in &file_idx.top_symbols {
                let (detail, auto_import) = if sym.is_top_level {
                    if let Some(ref pkg) = file_idx.package_name {
                        let fqcn = format!("{pkg}.{}", sym.name);
                        if !is_already_imported(source, &fqcn) {
                            (format!("{pkg} · {}", sym.detail), Some(fqcn))
                        } else {
                            (sym.detail.clone(), None)
                        }
                    } else {
                        (sym.detail.clone(), None)
                    }
                } else {
                    (sym.detail.clone(), None)
                };
                push_ranked_imp(
                    sym.name.clone(),
                    sym.kind,
                    Some(detail),
                    auto_import,
                    &prefix_lower,
                    0,
                );
            }
        }
    }

    // Curated high-frequency JDK / Kotlin auto-import suggestions (e.g. `List`, `File`, `LocalDateTime`)
    for (name, fqcn, kind, src_label) in AUTO_IMPORT_CATALOG {
        if matches_prefix(name, &prefix_lower).is_none() {
            continue;
        }
        let already = is_already_imported(source, fqcn);
        let auto_import = if already {
            None
        } else {
            Some((*fqcn).to_string())
        };
        let detail = if already {
            format!("{src_label} (已导入)")
        } else {
            format!("自动导入 {fqcn}")
        };
        push_ranked_imp((*name).to_string(), kind, Some(detail), auto_import, &prefix_lower, 1);
    }

    // Full JDK src.zip index for prefixes >= 2 chars (covers `HttpClient`, `StringBuffer`, etc.)
    if prefix_lower.len() >= 2 {
        let mut extra_jdk = 0usize;
        for (name, fqcns) in jdk_class_index() {
            if !name.to_lowercase().starts_with(&prefix_lower) {
                continue;
            }
            for fqcn in fqcns.iter().take(2) {
                let already = is_already_imported(source, fqcn);
                let auto_import = if already { None } else { Some(fqcn.clone()) };
                let detail = if already {
                    fqcn.clone()
                } else {
                    format!("自动导入 {fqcn}")
                };
                push_ranked_imp(name.clone(), "class", Some(detail), auto_import, &prefix_lower, 2);
                extra_jdk += 1;
                if extra_jdk >= 24 {
                    break;
                }
            }
            if extra_jdk >= 24 {
                break;
            }
        }
    }

    for (name, sig) in KOTLIN_STDLIB {
        push_ranked_imp((*name).to_string(), "function", Some((*sig).to_string()), None, &prefix_lower, 1);
    }
    for kw in KOTLIN_KEYWORDS {
        push_ranked_imp((*kw).to_string(), "keyword", Some("keyword".to_string()), None, &prefix_lower, 1);
    }

    ranked.sort_by_key(|(s, seq, _)| (*s, *seq));
    ranked.into_iter().take(60).map(|(_, _, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fallback_cross_file_definition_hover_and_completion() {
        let sample_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("sample-kotlin-project");
        let main_path = sample_dir.join("src/main/kotlin/com/kestrel/demo/Main.kt");
        let main_src = fs::read_to_string(&main_path).unwrap();

        let (runner_line_idx, runner_line) = main_src
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("val runner = TaskRunner"))
            .unwrap();
        let runner_col = runner_line.find("TaskRunner").unwrap() + 2;

        let defs = fallback_definition(
            &sample_dir.to_string_lossy(),
            &main_path.to_string_lossy(),
            &main_src,
            runner_line_idx + 1,
            runner_col,
        );
        assert!(!defs.is_empty(), "should jump to TaskRunner across files");
        assert!(defs[0].path.ends_with("TaskRunner.kt"));

        let hover = fallback_hover(
            &sample_dir.to_string_lossy(),
            &main_path.to_string_lossy(),
            &main_src,
            runner_line_idx + 1,
            runner_col,
        );
        assert!(hover.is_some());
        assert!(hover.unwrap().contents.contains("TaskRunner"));

        // Local variable completion
        let local_comps = fallback_completion(
            &sample_dir.to_string_lossy(),
            &main_path.to_string_lossy(),
            &main_src,
            19,
            1,
        );
        assert!(local_comps.iter().any(|c| c.label == "urgentCount"));

        // Dot member completion on TaskRunner instance
        let dot_src = format!("{main_src}\nfun demo() {{ val runner = TaskRunner(\"x\"); runner. }}");
        let last_line = dot_src.lines().count();
        let dot_col = dot_src.lines().last().unwrap().find('.').unwrap() + 2;
        let runner_comps = fallback_completion(
            &sample_dir.to_string_lossy(),
            &main_path.to_string_lossy(),
            &dot_src,
            last_line,
            dot_col,
        );
        assert!(runner_comps.iter().any(|c| c.label == "runBatch"));
        assert!(runner_comps.iter().any(|c| c.label == "execute"));

        // Dot member completion on listOf()
        let list_src = "fun demo() {\n    val tasks = listOf(1, 2)\n    tasks.\n}";
        let list_comps = fallback_completion("", "", list_src, 3, 11);
        assert!(list_comps.iter().any(|c| c.label == "forEach"));
        assert!(list_comps.iter().any(|c| c.label == "filter"));
        assert!(list_comps.iter().any(|c| c.label == "size"));

        // Dot member completion on object TaskRegistry
        let reg_src = "fun demo() { TaskRegistry. }";
        let reg_comps = fallback_completion(
            &sample_dir.to_string_lossy(),
            &main_path.to_string_lossy(),
            reg_src,
            1,
            27,
        );
        assert!(reg_comps.iter().any(|c| c.label == "register"));
        assert!(reg_comps.iter().any(|c| c.label == "findById"));
    }

    #[test]
    fn test_string_literal_dot_completion_and_extensions() {
        // Basic ASCII string literal
        let src = "fun demo() {\n    \"hello\".\n}";
        let comps = fallback_completion("", "", src, 2, 13);
        for expected in ["length", "trim", "substring", "substringBefore", "removePrefix", "split", "forEach", "let"] {
            assert!(comps.iter().any(|c| c.label == expected), "missing {expected} for string literal");
        }

        // Chinese UTF-8 string literal safety & completion
        let zh_src = "fun demo() {\n    \"你好世界\".\n}";
        let zh_col = "    \"你好世界\".".chars().count() + 1;
        let zh_comps = fallback_completion("", "", zh_src, 2, zh_col);
        assert!(zh_comps.iter().any(|c| c.label == "length"));
        assert!(zh_comps.iter().any(|c| c.label == "trim"));

        // Single-line and multi-line triple-quoted raw strings
        let raw_single = "fun demo() {\n    \"\"\"hello\"\"\".\n}";
        let raw_single_col = "    \"\"\"hello\"\"\".".chars().count() + 1;
        let rs_comps = fallback_completion("", "", raw_single, 2, raw_single_col);
        assert!(rs_comps.iter().any(|c| c.label == "trimIndent"));
        assert!(rs_comps.iter().any(|c| c.label == "lines"));

        let raw_multi = "fun demo() {\n    \"\"\"\n    line1\n    line2\n    \"\"\".\n}";
        let raw_multi_col = "    \"\"\".".chars().count() + 1;
        let rm_comps = fallback_completion("", "", raw_multi, 5, raw_multi_col);
        assert!(rm_comps.iter().any(|c| c.label == "trimIndent"));
        assert!(rm_comps.iter().any(|c| c.label == "substringAfter"));
    }

    #[test]
    fn test_string_context_and_template_expression() {
        // Dot inside a regular string should NOT trigger dot completion
        let inside_str = "fun demo() { val s = \"hello.\" }";
        let inside_col = inside_str.find('.').unwrap() + 2;
        assert!(!is_dot_completion(inside_str, 1, inside_col));

        // Dot inside a `${ ... }` template expression SHOULD trigger String completion
        let template_src = "fun demo() { val s = \"hi ${\"abc\".}\" }";
        let tmpl_col = template_src.find('.').unwrap() + 2;
        assert!(is_dot_completion(template_src, 1, tmpl_col));
        let comps = fallback_completion("", "", template_src, 1, tmpl_col);
        assert!(comps.iter().any(|c| c.label == "uppercase"));
    }

    #[test]
    fn test_chained_calls_and_subscripts() {
        let src1 = "fun demo() {\n    \"hello\".trim().\n}";
        let comps1 = fallback_completion("", "", src1, 2, "    \"hello\".trim().".chars().count() + 1);
        assert!(comps1.iter().any(|c| c.label == "lowercase"));
        assert!(comps1.iter().any(|c| c.label == "substringAfter"));

        let src2 = "fun demo() {\n    \"a,b\".split(\",\").\n}";
        let comps2 = fallback_completion("", "", src2, 2, "    \"a,b\".split(\",\").".chars().count() + 1);
        assert!(comps2.iter().any(|c| c.label == "joinToString"));
        assert!(comps2.iter().any(|c| c.label == "filter"));

        let src3 = "fun demo() {\n    \"a,b\".split(\",\")[0].\n}";
        let comps3 = fallback_completion("", "", src3, 2, "    \"a,b\".split(\",\")[0].".chars().count() + 1);
        assert!(comps3.iter().any(|c| c.label == "removePrefix"));
        assert!(comps3.iter().any(|c| c.label == "trim"));
    }

    #[test]
    fn test_param_and_primary_ctor_and_chained_property_inference() {
        let param_src = "fun greet(msg: String) {\n    msg.\n}";
        let p_comps = fallback_completion("", "", param_src, 2, 9);
        assert!(p_comps.iter().any(|c| c.label == "startsWith"));
        assert!(p_comps.iter().any(|c| c.label == "isBlank"));

        let user_src = "data class User(val name: String, val age: Int)\nfun demo(user: User) {\n    user.name.\n}";
        let u_comps = fallback_completion("", "", user_src, 3, 15);
        assert!(u_comps.iter().any(|c| c.label == "substring"));
        assert!(u_comps.iter().any(|c| c.label == "uppercase"));

        let user_self = "data class User(val name: String, val age: Int)\nfun demo(user: User) {\n    user.\n}";
        let self_comps = fallback_completion("", "", user_self, 3, 10);
        assert!(self_comps.iter().any(|c| c.label == "name"));
        assert!(self_comps.iter().any(|c| c.label == "age"));
    }

    #[test]
    fn test_user_extension_and_other_builtins() {
        let ext_src = "fun String.toSlug(): String = lowercase().replace(\" \", \"-\")\nfun demo() {\n    \"Hello\".\n}";
        let ext_comps = fallback_completion("", "", ext_src, 3, 13);
        assert!(ext_comps.iter().any(|c| c.label == "toSlug"));

        let map_src = "fun demo() { mapOf(\"a\" to 1). }";
        let map_comps = fallback_completion("", "", map_src, 1, map_src.find('.').unwrap() + 2);
        assert!(map_comps.iter().any(|c| c.label == "containsKey"));
        assert!(map_comps.iter().any(|c| c.label == "entries"));

        let sb_src = "fun demo() { StringBuilder(). }";
        let sb_comps = fallback_completion("", "", sb_src, 1, sb_src.find('.').unwrap() + 2);
        assert!(sb_comps.iter().any(|c| c.label == "append"));
        assert!(sb_comps.iter().any(|c| c.label == "appendLine"));

        let ch_src = "fun demo() { 'a'. }";
        let ch_comps = fallback_completion("", "", ch_src, 1, ch_src.find('.').unwrap() + 2);
        assert!(ch_comps.iter().any(|c| c.label == "isDigit"));
        assert!(ch_comps.iter().any(|c| c.label == "uppercaseChar"));

        let safe_src = "fun demo(str: String?) { str?. }";
        let safe_comps = fallback_completion("", "", safe_src, 1, safe_src.find('.').unwrap() + 2);
        assert!(safe_comps.iter().any(|c| c.label == "orEmpty"));

        let bang_src = "fun demo(str: String?) { str!!. }";
        let bang_comps = fallback_completion("", "", bang_src, 1, bang_src.find('.').unwrap() + 2);
        assert!(bang_comps.iter().any(|c| c.label == "trim"));

        // Numeric literal typing `3.14` should NOT trigger dot completion
        let num_src = "val x = 3.14";
        assert!(!is_dot_completion(num_src, 1, num_src.len() + 1));
    }

    #[test]
    fn test_constructor_and_long_function_signatures_for_param_hints() {
        let src = r#"
data class TaskItem(val id: String, val title: String = "未命名任务", val priority: Int = 1)
fun sendNotice(recipient: String, subject: String, body: String = "默认内容", retryCount: Int = 3): Boolean = true
fun demo() {
    Ta
}
"#;
        let comps = fallback_completion("", "", src, 5, 7);
        let task = comps.iter().find(|c| c.label == "TaskItem").expect("missing TaskItem");
        let task_detail = task.detail.as_deref().unwrap_or("");
        assert!(task_detail.contains("id: String"), "unexpected detail: {task_detail}");
        assert!(task_detail.contains("title: String = \"未命名任务\""), "unexpected detail: {task_detail}");
        assert!(task_detail.contains("priority: Int = 1"), "unexpected detail: {task_detail}");

        let fn_comps = fallback_completion("", "", "fun demo() { send }\nfun sendNotice(recipient: String, subject: String, body: String = \"默认内容\", retryCount: Int = 3): Boolean = true", 1, 18);
        let send = fn_comps.iter().find(|c| c.label == "sendNotice").expect("missing sendNotice");
        let send_detail = send.detail.as_deref().unwrap_or("");
        assert!(send_detail.contains("retryCount: Int = 3"), "signature was truncated: {send_detail}");
    }

    #[test]
    fn test_workspace_symbol_cache_and_invalidation() {
        let nanos = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!("kestrel_cache_test_{nanos}"));
        fs::create_dir_all(&tmp).unwrap();
        let helper = tmp.join("Helper.kt");
        fs::write(&helper, "fun valueOne() = 1").unwrap();

        let ws_str = tmp.to_string_lossy().to_string();
        let c1 = fallback_completion(&ws_str, "", "val", 1, 4);
        assert!(c1.iter().any(|i| i.label == "valueOne"));

        // Overwrite file and explicitly invalidate cache -> new symbol must appear immediately
        fs::write(&helper, "fun valueTwoExtended() = 2").unwrap();
        invalidate_workspace_file_cache(&helper.to_string_lossy());
        let c2 = fallback_completion(&ws_str, "", "val", 1, 4);
        assert!(c2.iter().any(|i| i.label == "valueTwoExtended"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_auto_import_completion_and_candidates() {
        // 1. Standard JDK catalog in completion (`List`, `File`, `LocalDateTime`)
        let list_comps = fallback_completion("", "", "List", 1, 5);
        assert!(
            list_comps.iter().any(|c| c.label == "List" && c.auto_import.as_deref() == Some("java.util.List")),
            "expected java.util.List auto_import"
        );

        let file_comps = fallback_completion("", "", "File", 1, 5);
        assert!(
            file_comps.iter().any(|c| c.label == "File" && c.auto_import.as_deref() == Some("java.io.File")),
            "expected java.io.File auto_import"
        );

        let ldt_comps = fallback_completion("", "", "LocalDate", 1, 10);
        assert!(
            ldt_comps.iter().any(|c| c.label == "LocalDateTime" && c.auto_import.as_deref() == Some("java.time.LocalDateTime")),
            "expected java.time.LocalDateTime auto_import"
        );

        // 2. Already imported -> no duplicate auto_import
        let imported_src = "import java.io.File\nval f = File";
        let imp_cands = resolve_import_candidates("", "", imported_src, "File");
        assert!(!imp_cands.iter().any(|c| c.fqcn == "java.io.File"));

        // 3. JDK src.zip index resolution (`HttpClient` -> `java.net.http.HttpClient`)
        let http_cands = resolve_import_candidates("", "", "fun main() {}", "HttpClient");
        assert!(
            http_cands.iter().any(|c| c.fqcn == "java.net.http.HttpClient"),
            "expected java.net.http.HttpClient in {:?}",
            http_cands
        );

        // 4. Workspace cross-package auto-import & same-package suppression
        let nanos = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!("kestrel_autoimp_test_{nanos}"));
        fs::create_dir_all(&tmp).unwrap();
        let model_file = tmp.join("OrderModel.kt");
        fs::write(&model_file, "package com.demo.model\n\ndata class OrderModel(val id: String)").unwrap();

        let ws_str = tmp.to_string_lossy().to_string();
        let diff_pkg_src = "package com.demo.app\nfun demo() { Order }";
        let comps = fallback_completion(&ws_str, "", diff_pkg_src, 2, 19);
        assert!(comps.iter().any(|c| c.label == "OrderModel" && c.auto_import.as_deref() == Some("com.demo.model.OrderModel")));

        let cands_diff = resolve_import_candidates(&ws_str, "", diff_pkg_src, "OrderModel");
        assert!(cands_diff.iter().any(|c| c.fqcn == "com.demo.model.OrderModel"));

        let same_pkg_src = "package com.demo.model\nfun demo() { OrderModel }";
        let cands_same = resolve_import_candidates(&ws_str, "", same_pkg_src, "OrderModel");
        assert!(!cands_same.iter().any(|c| c.fqcn == "com.demo.model.OrderModel"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
