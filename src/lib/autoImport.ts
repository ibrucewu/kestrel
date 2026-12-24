export interface ImportTextEdit {
  from: number;
  to: number;
  insert: string;
}

const KOTLIN_DEFAULT_BUILTINS = new Set<string>([
  "Any",
  "Boolean",
  "Byte",
  "Char",
  "CharSequence",
  "Comparable",
  "Double",
  "Enum",
  "Float",
  "Int",
  "Long",
  "Nothing",
  "Number",
  "Short",
  "String",
  "StringBuilder",
  "Throwable",
  "Exception",
  "RuntimeException",
  "IllegalArgumentException",
  "IllegalStateException",
  "NullPointerException",
  "IndexOutOfBoundsException",
  "Unit",
  "Array",
  "BooleanArray",
  "ByteArray",
  "CharArray",
  "DoubleArray",
  "FloatArray",
  "IntArray",
  "LongArray",
  "ShortArray",
  "Collection",
  "Iterable",
  "Iterator",
  "List",
  "Map",
  "MutableCollection",
  "MutableIterable",
  "MutableIterator",
  "MutableList",
  "MutableMap",
  "MutableSet",
  "Pair",
  "Triple",
  "Result",
  "Sequence",
  "Set",
  "Regex",
  "MatchResult",
  "IntRange",
  "LongRange",
  "CharRange",
  "Lazy",
  "TODO",
  "Companion",
  "Override",
  "Suppress",
  "Deprecated",
]);

export function isKotlinBuiltinDefaultType(name: string): boolean {
  return KOTLIN_DEFAULT_BUILTINS.has(name);
}

/**
 * Extract the Kotlin identifier surrounding `colOffset` (0-based char offset in line).
 */
export function extractIdentifierAtPos(
  lineText: string,
  colOffset: number
): string | null {
  if (!lineText) return null;
  const isIdent = (ch: string) => /[a-zA-Z0-9_]/.test(ch);
  let idx = Math.min(Math.max(0, colOffset), lineText.length);
  if (idx === lineText.length || !isIdent(lineText[idx])) {
    if (idx > 0 && isIdent(lineText[idx - 1])) {
      idx -= 1;
    } else {
      return null;
    }
  }
  let start = idx;
  while (start > 0 && isIdent(lineText[start - 1])) start -= 1;
  let end = idx + 1;
  while (end < lineText.length && isIdent(lineText[end])) end += 1;
  const word = lineText.slice(start, end);
  return word.length > 0 ? word : null;
}

/**
 * Compute a minimal, idempotent CodeMirror text edit that inserts `import <fqcn>`
 * into a Kotlin source file in sorted order.
 * Returns `null` if the symbol is already imported or belongs to the file's own package.
 */
export function computeKotlinImportEdit(
  docText: string,
  fqcn: string
): ImportTextEdit | null {
  const cleanFqcn = fqcn.trim().replace(/;$/, "");
  if (!cleanFqcn || !cleanFqcn.includes(".")) return null;

  const pkgEnd = cleanFqcn.lastIndexOf(".");
  const pkg = cleanFqcn.slice(0, pkgEnd);
  const importStatement = `import ${cleanFqcn}`;

  const lines = docText.split("\n");
  const offsets: number[] = [];
  let cursor = 0;
  for (const line of lines) {
    offsets.push(cursor);
    cursor += line.length + 1;
  }

  let packageLineIdx = -1;
  let firstImportIdx = -1;
  let lastImportIdx = -1;
  let lastHeaderIdx = -1; // @file: annotations or leading block comment
  let inBlockComment = false;
  let seenCode = false;
  const imports: Array<{ idx: number; fqcn: string }> = [];

  for (let i = 0; i < lines.length; i++) {
    const trimmed = lines[i].trim();

    if (inBlockComment) {
      if (!seenCode) lastHeaderIdx = i;
      if (trimmed.includes("*/")) inBlockComment = false;
      continue;
    }

    if (!seenCode && (trimmed.startsWith("/*") || trimmed.startsWith("//"))) {
      lastHeaderIdx = i;
      if (trimmed.startsWith("/*") && !trimmed.includes("*/")) {
        inBlockComment = true;
      }
      continue;
    }

    if (!trimmed) {
      continue;
    }

    if (!seenCode && trimmed.startsWith("@file:")) {
      lastHeaderIdx = i;
      continue;
    }

    if (trimmed.startsWith("package ")) {
      const filePkg = trimmed.slice(8).trim().split(/\s+/)[0]?.replace(/;$/, "");
      if (filePkg === pkg) {
        return null; // Already in the same package
      }
      packageLineIdx = i;
      continue;
    }

    if (trimmed.startsWith("import ")) {
      const existingFqcn = trimmed.slice(7).trim().split(/\s+/)[0]?.replace(/;$/, "");
      if (existingFqcn === cleanFqcn || existingFqcn === `${pkg}.*`) {
        return null; // Already imported
      }
      if (firstImportIdx === -1) firstImportIdx = i;
      lastImportIdx = i;
      imports.push({ idx: i, fqcn: existingFqcn });
      continue;
    }

    // Reached first code declaration
    seenCode = true;
    break;
  }

  // Case 1: Existing import block -> insert alphabetically
  if (imports.length > 0) {
    const insertBefore = imports.find((it) => it.fqcn.localeCompare(cleanFqcn) > 0);
    if (insertBefore) {
      const pos = offsets[insertBefore.idx];
      return { from: pos, to: pos, insert: `${importStatement}\n` };
    }
    const afterLastPos = offsets[lastImportIdx] + lines[lastImportIdx].length;
    return { from: afterLastPos, to: afterLastPos, insert: `\n${importStatement}` };
  }

  // Case 2: Only `package` line exists
  if (packageLineIdx !== -1) {
    const afterPkgPos = offsets[packageLineIdx] + lines[packageLineIdx].length;
    return { from: afterPkgPos, to: afterPkgPos, insert: `\n\n${importStatement}` };
  }

  // Case 3: Neither `package` nor `import` exists
  if (lastHeaderIdx !== -1) {
    const afterHeaderPos = offsets[lastHeaderIdx] + lines[lastHeaderIdx].length;
    return { from: afterHeaderPos, to: afterHeaderPos, insert: `\n\n${importStatement}` };
  }

  return { from: 0, to: 0, insert: `${importStatement}\n\n` };
}
