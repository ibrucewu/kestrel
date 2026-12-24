import type { Extension } from "@codemirror/state";
import { StreamLanguage } from "@codemirror/language";
import { kotlin } from "@codemirror/legacy-modes/mode/clike";
import { java } from "@codemirror/lang-java";
import { json } from "@codemirror/lang-json";
import { xml } from "@codemirror/lang-xml";
import { markdown } from "@codemirror/lang-markdown";

export function isKotlinFile(extension: string | null): boolean {
  if (!extension) return false;
  const lower = extension.toLowerCase();
  return lower === "kt" || lower === "kts";
}

export function getLanguageExtension(extension: string | null): Extension {
  switch (extension?.toLowerCase()) {
    case "kt":
    case "kts":
      return StreamLanguage.define(kotlin);
    case "java":
      return java();
    case "json":
      return json();
    case "xml":
    case "svg":
      return xml();
    case "md":
    case "markdown":
      return markdown();
    default:
      return [];
  }
}

export function getLanguageLabel(name: string, extension: string | null): string {
  const lowerName = name.toLowerCase();
  if (lowerName.endsWith(".gradle.kts")) return "Gradle Kotlin DSL";
  switch (extension?.toLowerCase()) {
    case "kt":
      return "Kotlin";
    case "kts":
      return "Kotlin Script";
    case "java":
      return "Java";
    case "json":
      return "JSON";
    case "xml":
      return "XML";
    case "md":
      return "Markdown";
    case "toml":
      return "TOML";
    case "yaml":
    case "yml":
      return "YAML";
    case "properties":
      return "Properties";
    case "sh":
      return "Shell";
    case "rs":
      return "Rust";
    default:
      return "Plain Text";
  }
}

export function getFileExtension(name: string): string | null {
  const idx = name.lastIndexOf(".");
  if (idx <= 0 || idx === name.length - 1) return null;
  return name.slice(idx + 1).toLowerCase();
}

export function isVirtualPath(path: string): boolean {
  return path.startsWith("zip://") || path.startsWith("javap://");
}

export function formatVirtualPathHint(path: string): string {
  const bangIdx = path.indexOf("!");
  if (bangIdx !== -1) {
    return path.slice(bangIdx + 1);
  }
  return path;
}

export function getBaseName(path: string): string {
  const target = isVirtualPath(path) ? formatVirtualPathHint(path) : path;
  const parts = target.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}
