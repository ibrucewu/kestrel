use std::io::{self, BufRead, Write};

use serde_json::Value;

pub fn write_lsp_message(writer: &mut impl Write, payload: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(payload)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

pub fn read_lsp_message(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();

    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<usize>().ok();
            }
        }
    }

    let Some(len) = content_length else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "LSP message missing Content-Length header",
        ));
    };

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let value: Value = serde_json::from_slice(&body)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(Some(value))
}

pub fn path_to_file_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 8);
    encoded.push_str("file://");
    if !normalized.starts_with('/') {
        encoded.push('/');
    }
    for byte in normalized.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(byte as char);
            }
            _ => {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    encoded
}

pub fn file_uri_to_path(uri: &str) -> String {
    let raw = uri.strip_prefix("file://").unwrap_or(uri);
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    decoded.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).to_string()
}

/// Converts LSP URIs (file://, jar://, kls://, jrt:/) into Kestrel virtual/local paths.
pub fn lsp_uri_to_kestrel_path(uri: &str) -> String {
    if let Some(rest) = uri
        .strip_prefix("jar:")
        .or_else(|| uri.strip_prefix("kls:"))
    {
        if let Some((archive_uri, entry)) = rest.split_once("!/") {
            let archive_path = file_uri_to_path(archive_uri);
            let clean_entry = entry.trim_start_matches('/');
            if clean_entry.ends_with(".class") {
                if let Some(src_jar) = crate::lsp::libraries::find_sibling_sources_jar(&archive_path) {
                    let stem = clean_entry.trim_end_matches(".class");
                    for ext in [".kt", ".java"] {
                        let candidate = format!("{stem}{ext}");
                        if let Ok(f) = std::fs::File::open(&src_jar) {
                            if let Ok(mut z) = zip::ZipArchive::new(f) {
                                if z.by_name(&candidate).is_ok() {
                                    return format!("zip://{}!{candidate}", src_jar.to_string_lossy());
                                }
                            }
                        }
                    }
                }
                return format!("javap://{archive_path}!{clean_entry}");
            }
            return format!("zip://{archive_path}!{clean_entry}");
        }
    }

    if let Some(rest) = uri.strip_prefix("jrt:/") {
        let clean = rest.trim_start_matches('/');
        if let Some(src_zip) = crate::lsp::libraries::find_jdk_src_zip() {
            let java_entry = clean.trim_end_matches(".class").to_string() + ".java";
            return format!("zip://{}!{java_entry}", src_zip.to_string_lossy());
        }
        let class_only = clean
            .split_once('/')
            .map(|(_, p)| p)
            .unwrap_or(clean);
        return format!("javap://jrt!{class_only}");
    }

    file_uri_to_path(uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    #[test]
    fn test_framing_roundtrip_utf8() {
        let msg = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "textDocument/hover",
            "params": { "note": "中文 UTF-8 字节长度校验" }
        });
        let mut buf = Vec::new();
        write_lsp_message(&mut buf, &msg).unwrap();

        let mut cursor = Cursor::new(buf);
        let decoded = read_lsp_message(&mut cursor).unwrap().unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn test_uri_roundtrip() {
        let path = "/Users/dev/My Kotlin Project/Main.kt";
        let uri = path_to_file_uri(path);
        assert!(uri.starts_with("file:///Users/dev/My%20Kotlin%20Project/Main.kt"));
        assert_eq!(file_uri_to_path(&uri), path);

        let jar_uri = "jar:file:///opt/kotlin/kotlin-stdlib-sources.jar!/commonMain/kotlin/String.kt";
        assert_eq!(
            lsp_uri_to_kestrel_path(jar_uri),
            "zip:///opt/kotlin/kotlin-stdlib-sources.jar!commonMain/kotlin/String.kt"
        );
    }
}
