export interface ParsedParam {
  name: string;
  type: string;
  defaultValue: string;
  hasExplicitDefault: boolean;
  isVararg: boolean;
  isLambda: boolean;
}

function findMatchingParen(s: string, openIdx: number): number {
  let depth = 0;
  let inStr = false;
  let inChar = false;
  let escaped = false;
  for (let i = openIdx; i < s.length; i++) {
    const ch = s[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") escaped = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (inChar) {
      if (ch === "\\") escaped = true;
      else if (ch === "'") inChar = false;
      continue;
    }
    if (ch === '"') inStr = true;
    else if (ch === "'") inChar = true;
    else if (ch === "(") depth++;
    else if (ch === ")") {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

function splitTopLevel(s: string, delimiter: string): string[] {
  const parts: string[] = [];
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let angle = 0;
  let inStr = false;
  let inChar = false;
  let escaped = false;
  let start = 0;

  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") escaped = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (inChar) {
      if (ch === "\\") escaped = true;
      else if (ch === "'") inChar = false;
      continue;
    }
    if (ch === '"') {
      inStr = true;
      continue;
    }
    if (ch === "'") {
      inChar = true;
      continue;
    }
    if (ch === "(") paren++;
    else if (ch === ")") paren = Math.max(0, paren - 1);
    else if (ch === "[") bracket++;
    else if (ch === "]") bracket = Math.max(0, bracket - 1);
    else if (ch === "{") brace++;
    else if (ch === "}") brace = Math.max(0, brace - 1);
    else if (ch === "<") angle++;
    else if (ch === ">" && i > 0 && s[i - 1] !== "-") angle = Math.max(0, angle - 1);
    else if (
      ch === delimiter &&
      paren === 0 &&
      bracket === 0 &&
      brace === 0 &&
      angle === 0
    ) {
      parts.push(s.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(s.slice(start));
  return parts;
}

function findTopLevelChar(s: string, target: string): number {
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let angle = 0;
  let inStr = false;
  let inChar = false;
  let escaped = false;

  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") escaped = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (inChar) {
      if (ch === "\\") escaped = true;
      else if (ch === "'") inChar = false;
      continue;
    }
    if (ch === '"') inStr = true;
    else if (ch === "'") inChar = true;
    else if (ch === "(") paren++;
    else if (ch === ")") paren = Math.max(0, paren - 1);
    else if (ch === "[") bracket++;
    else if (ch === "]") bracket = Math.max(0, bracket - 1);
    else if (ch === "{") brace++;
    else if (ch === "}") brace = Math.max(0, brace - 1);
    else if (ch === "<") angle++;
    else if (ch === ">" && i > 0 && s[i - 1] !== "-") angle = Math.max(0, angle - 1);
    else if (
      ch === target &&
      paren === 0 &&
      bracket === 0 &&
      brace === 0 &&
      angle === 0
    ) {
      return i;
    }
  }
  return -1;
}

function inferDefaultValue(type: string, isLambda: boolean): string {
  if (isLambda) return "{ }";
  const t = type.trim();
  if (!t) return '""';
  if (t === "Any?") return '""';
  if (t.endsWith("?")) return "null";

  const base = t.split("<")[0].trim();
  switch (base) {
    case "String":
    case "CharSequence":
    case "Any":
      return '""';
    case "Char":
      return "' '";
    case "Boolean":
      return "false";
    case "Int":
    case "Short":
    case "Byte":
      return "0";
    case "Long":
      return "0L";
    case "Double":
      return "0.0";
    case "Float":
      return "0.0f";
    case "MutableList":
      return "mutableListOf()";
    case "List":
    case "Collection":
    case "Iterable":
      return "emptyList()";
    case "MutableSet":
      return "mutableSetOf()";
    case "Set":
      return "emptySet()";
    case "MutableMap":
      return "mutableMapOf()";
    case "Map":
      return "emptyMap()";
    case "Regex":
      return 'Regex("")';
    case "IntRange":
      return "0..0";
    default:
      return "TODO()";
  }
}

/**
 * Parse a Kotlin function / constructor signature detail string into structured parameters.
 * Returns:
 * - `null` when the signature does not contain a parameter list `(...)`
 * - `[]` when it represents a 0-parameter call like `trim()`
 * - `ParsedParam[]` when it has 1 or more parameters
 */
export function parseCompletionSignature(
  detail?: string | null
): ParsedParam[] | null {
  if (!detail) return null;
  const openIdx = detail.indexOf("(");
  if (openIdx === -1) return null;
  const closeIdx = findMatchingParen(detail, openIdx);
  if (closeIdx === -1) return null;

  const inner = detail.slice(openIdx + 1, closeIdx).trim();
  if (!inner) return [];

  const parts = splitTopLevel(inner, ",");
  const params: ParsedParam[] = [];

  for (const rawPart of parts) {
    let part = rawPart.trim();
    if (!part || part === "...") continue;

    // Strip annotations like @NotNull
    while (part.startsWith("@")) {
      const ws = part.search(/\s/);
      if (ws === -1) break;
      part = part.slice(ws).trim();
    }

    let isVararg = false;
    while (true) {
      if (part.startsWith("vararg ")) {
        isVararg = true;
        part = part.slice(7).trim();
      } else if (part.startsWith("noinline ")) {
        part = part.slice(9).trim();
      } else if (part.startsWith("crossinline ")) {
        part = part.slice(12).trim();
      } else if (part.startsWith("val ")) {
        part = part.slice(4).trim();
      } else if (part.startsWith("var ")) {
        part = part.slice(4).trim();
      } else {
        break;
      }
    }

    const eqIdx = findTopLevelChar(part, "=");
    const lhs = eqIdx === -1 ? part : part.slice(0, eqIdx).trim();
    const explicitDefault = eqIdx === -1 ? null : part.slice(eqIdx + 1).trim();

    const colonIdx = findTopLevelChar(lhs, ":");
    if (colonIdx === -1) {
      // Fallback for parameter without explicit type (rare)
      const nameOnly = lhs.replace(/\.\.\.$/, "").trim();
      if (/^[a-zA-Z_]\w*$/.test(nameOnly)) {
        params.push({
          name: nameOnly,
          type: "",
          defaultValue: explicitDefault ?? '""',
          hasExplicitDefault: explicitDefault !== null && explicitDefault.length > 0,
          isVararg,
          isLambda: false,
        });
      }
      continue;
    }

    const name = lhs.slice(0, colonIdx).trim();
    const type = lhs.slice(colonIdx + 1).trim();
    if (!/^[a-zA-Z_]\w*$/.test(name)) continue;

    const isLambda = type.includes("->");
    const hasExplicitDefault =
      explicitDefault !== null && explicitDefault.length > 0;
    const defaultValue = hasExplicitDefault
      ? explicitDefault!
      : inferDefaultValue(type, isLambda);

    params.push({
      name,
      type,
      defaultValue,
      hasExplicitDefault,
      isVararg,
      isLambda,
    });
  }

  return params;
}

/**
 * Determine which argument slot the cursor is currently inside based on the text
 * between the opening `(` and the cursor head.
 */
export function analyzeCallArgs(textBeforeCursor: string): {
  argIndex: number;
  currentArgText: string;
} {
  let argIndex = 0;
  let lastCommaEnd = 0;
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let angle = 0;
  let inStr = false;
  let inChar = false;
  let escaped = false;

  for (let i = 0; i < textBeforeCursor.length; i++) {
    const ch = textBeforeCursor[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") escaped = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (inChar) {
      if (ch === "\\") escaped = true;
      else if (ch === "'") inChar = false;
      continue;
    }
    if (ch === '"') inStr = true;
    else if (ch === "'") inChar = true;
    else if (ch === "(") paren++;
    else if (ch === ")") paren = Math.max(0, paren - 1);
    else if (ch === "[") bracket++;
    else if (ch === "]") bracket = Math.max(0, bracket - 1);
    else if (ch === "{") brace++;
    else if (ch === "}") brace = Math.max(0, brace - 1);
    else if (ch === "<") angle++;
    else if (ch === ">" && i > 0 && textBeforeCursor[i - 1] !== "-")
      angle = Math.max(0, angle - 1);
    else if (
      ch === "," &&
      paren === 0 &&
      bracket === 0 &&
      brace === 0 &&
      angle === 0
    ) {
      argIndex++;
      lastCommaEnd = i + 1;
    }
  }

  return {
    argIndex,
    currentArgText: textBeforeCursor.slice(lastCommaEnd).trim(),
  };
}

/**
 * Returns true if the cursor sits in a Kotlin type-annotation position where class
 * completions should NOT automatically append `()`.
 */
export function isTypePositionContext(lineTextBeforeFrom: string): boolean {
  if (/^\s*(import|package)\s+/.test(lineTextBeforeFrom)) return true;
  if (/:\s*$/.test(lineTextBeforeFrom)) return true;
  if (/\b(?:is|!is|as|as\?)\s+$/.test(lineTextBeforeFrom)) return true;
  if (/<[^>;]*$/.test(lineTextBeforeFrom)) return true;
  if (/\b(?:class|interface|object)\s+\w+\s*:\s*[^=({]*$/.test(lineTextBeforeFrom))
    return true;
  return false;
}
