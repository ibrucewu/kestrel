use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn augmented_path() -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let push_unique = |item: String, parts: &mut Vec<String>, seen: &mut HashSet<String>| {
        if !item.is_empty() && seen.insert(item.clone()) {
            parts.push(item);
        }
    };

    if let Ok(existing) = std::env::var("PATH") {
        for seg in existing.split(':') {
            push_unique(seg.to_string(), &mut parts, &mut seen);
        }
    }

    for extra in ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"] {
        push_unique(extra.to_string(), &mut parts, &mut seen);
    }

    if let Ok(home) = std::env::var("HOME") {
        push_unique(format!("{home}/.cargo/bin"), &mut parts, &mut seen);
    }

    parts.join(":")
}

pub fn find_executable(name: &str) -> Option<PathBuf> {
    let path_env = augmented_path();
    for dir in path_env.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn is_valid_java_home(dir: &Path) -> bool {
    dir.join("bin").join("java").is_file()
}

pub fn detect_java_home() -> Option<String> {
    if let Ok(env_java) = std::env::var("JAVA_HOME") {
        let path = PathBuf::from(&env_java);
        if is_valid_java_home(&path) {
            return Some(env_java);
        }
    }

    let fixed_candidates = [
        "/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home",
        "/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home",
        "/opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home",
        "/usr/local/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home",
    ];
    for candidate in fixed_candidates {
        let path = Path::new(candidate);
        if is_valid_java_home(path) {
            return Some(candidate.to_string());
        }
    }

    let cellar_jdk21 = Path::new("/opt/homebrew/Cellar/openjdk@21");
    if let Ok(entries) = std::fs::read_dir(cellar_jdk21) {
        for entry in entries.filter_map(Result::ok) {
            let candidate = entry.path().join("libexec/openjdk.jdk/Contents/Home");
            if is_valid_java_home(&candidate) {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }

    if let Ok(output) = Command::new("/usr/libexec/java_home").output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !stdout.is_empty() && is_valid_java_home(Path::new(&stdout)) {
                return Some(stdout);
            }
        }
    }

    None
}
