import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";
import type { ThemeMode } from "../types/ide";

const baseEditorStyles = {
  "&": {
    height: "100%",
    fontSize: "13.5px",
    fontFamily:
      '"JetBrains Mono", "SF Mono", "Fira Code", Menlo, Monaco, Consolas, monospace',
  },
  ".cm-scroller": {
    overflow: "auto",
    lineHeight: "1.68",
    paddingTop: "8px",
    paddingBottom: "48px",
    fontVariantLigatures: "contextual",
  },
  ".cm-content": {
    padding: "0 12px 0 4px",
  },
  ".cm-gutters": {
    border: "none",
    paddingLeft: "8px",
    paddingRight: "10px",
    minWidth: "46px",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    padding: "0 6px 0 4px",
    minWidth: "28px",
    fontSize: "12px",
  },
  ".cm-foldGutter .cm-gutterElement": {
    padding: "0 2px",
    fontSize: "11px",
  },
  ".cm-cursor, .cm-dropCursor": {
    borderLeftWidth: "1.8px",
  },
  ".cm-line": {
    paddingLeft: "6px",
  },
  ".cm-searchMatch": {
    borderRadius: "3px",
  },
  ".cm-panels": {
    borderBottom: "1px solid var(--border-subtle)",
  },
  ".cm-textfield": {
    borderRadius: "5px",
    fontSize: "12px",
    padding: "3px 8px",
  },
  ".cm-button": {
    borderRadius: "5px",
    fontSize: "12px",
    padding: "2px 8px",
    backgroundImage: "none",
  },
};

const darkTheme = EditorView.theme(
  {
    ...baseEditorStyles,
    "&": {
      ...baseEditorStyles["&"],
      backgroundColor: "#13161f",
      color: "#d8dee9",
    },
    ".cm-gutters": {
      ...baseEditorStyles[".cm-gutters"],
      backgroundColor: "#13161f",
      color: "#4c556a",
    },
    ".cm-activeLineGutter": {
      backgroundColor: "transparent",
      color: "#a78bfa",
    },
    ".cm-activeLine": {
      backgroundColor: "rgba(139, 92, 246, 0.055)",
    },
    ".cm-cursor, .cm-dropCursor": {
      ...baseEditorStyles[".cm-cursor, .cm-dropCursor"],
      borderLeftColor: "#a78bfa",
    },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
      {
        backgroundColor: "rgba(139, 92, 246, 0.28)",
      },
    ".cm-matchingBracket": {
      backgroundColor: "rgba(167, 139, 250, 0.2)",
      outline: "1px solid rgba(167, 139, 250, 0.45)",
      borderRadius: "2px",
    },
    ".cm-panels": {
      backgroundColor: "#0e1016",
      color: "#d8dee9",
      borderBottom: "1px solid rgba(255,255,255,0.07)",
    },
    ".cm-textfield": {
      ...baseEditorStyles[".cm-textfield"],
      backgroundColor: "#191d29",
      color: "#e6eaf2",
      border: "1px solid rgba(255,255,255,0.1)",
    },
    ".cm-button": {
      ...baseEditorStyles[".cm-button"],
      backgroundColor: "#232838",
      color: "#e6eaf2",
      border: "1px solid rgba(255,255,255,0.09)",
    },
    ".cm-searchMatch": {
      ...baseEditorStyles[".cm-searchMatch"],
      backgroundColor: "rgba(250, 204, 21, 0.2)",
      outline: "1px solid rgba(250, 204, 21, 0.4)",
    },
  },
  { dark: true }
);

const darkHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.controlKeyword, t.modifier, t.operatorKeyword], color: "#c084fc" },
  { tag: [t.typeName, t.className, t.namespace], color: "#7dd3fc" },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.labelName], color: "#93c5fd" },
  { tag: [t.definition(t.variableName), t.definition(t.propertyName)], color: "#e6eaf2" },
  { tag: [t.variableName], color: "#d8dee9" },
  { tag: [t.propertyName], color: "#cbd5e1" },
  { tag: [t.string, t.special(t.string), t.character], color: "#86efac" },
  { tag: [t.number, t.integer, t.float], color: "#fdba74" },
  { tag: [t.bool, t.null, t.atom], color: "#f9a8d4" },
  { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: "#5c667d", fontStyle: "italic" },
  { tag: [t.meta, t.annotation], color: "#fde047" },
  { tag: [t.operator, t.punctuation, t.separator], color: "#94a3b8" },
  { tag: [t.bracket, t.paren, t.brace], color: "#9aa5bc" },
  { tag: [t.invalid], color: "#f87171", textDecoration: "underline wavy" },
]);

const lightTheme = EditorView.theme(
  {
    ...baseEditorStyles,
    "&": {
      ...baseEditorStyles["&"],
      backgroundColor: "#ffffff",
      color: "#1e293b",
    },
    ".cm-gutters": {
      ...baseEditorStyles[".cm-gutters"],
      backgroundColor: "#ffffff",
      color: "#94a3b8",
    },
    ".cm-activeLineGutter": {
      backgroundColor: "transparent",
      color: "#7c3aed",
    },
    ".cm-activeLine": {
      backgroundColor: "rgba(124, 58, 237, 0.045)",
    },
    ".cm-cursor, .cm-dropCursor": {
      ...baseEditorStyles[".cm-cursor, .cm-dropCursor"],
      borderLeftColor: "#7c3aed",
    },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
      {
        backgroundColor: "rgba(124, 58, 237, 0.16)",
      },
    ".cm-matchingBracket": {
      backgroundColor: "rgba(124, 58, 237, 0.12)",
      outline: "1px solid rgba(124, 58, 237, 0.35)",
      borderRadius: "2px",
    },
    ".cm-panels": {
      backgroundColor: "#f8fafc",
      color: "#1e293b",
      borderBottom: "1px solid rgba(15,23,42,0.08)",
    },
    ".cm-textfield": {
      ...baseEditorStyles[".cm-textfield"],
      backgroundColor: "#ffffff",
      color: "#0f172a",
      border: "1px solid rgba(15,23,42,0.14)",
    },
    ".cm-button": {
      ...baseEditorStyles[".cm-button"],
      backgroundColor: "#eef2f7",
      color: "#0f172a",
      border: "1px solid rgba(15,23,42,0.1)",
    },
    ".cm-searchMatch": {
      ...baseEditorStyles[".cm-searchMatch"],
      backgroundColor: "rgba(234, 179, 8, 0.25)",
      outline: "1px solid rgba(202, 138, 4, 0.45)",
    },
  },
  { dark: false }
);

const lightHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.controlKeyword, t.modifier, t.operatorKeyword], color: "#7c3aed" },
  { tag: [t.typeName, t.className, t.namespace], color: "#0369a1" },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.labelName], color: "#1d4ed8" },
  { tag: [t.definition(t.variableName), t.definition(t.propertyName)], color: "#0f172a" },
  { tag: [t.variableName], color: "#1e293b" },
  { tag: [t.propertyName], color: "#334155" },
  { tag: [t.string, t.special(t.string), t.character], color: "#15803d" },
  { tag: [t.number, t.integer, t.float], color: "#c2410c" },
  { tag: [t.bool, t.null, t.atom], color: "#be185d" },
  { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: "#94a3b8", fontStyle: "italic" },
  { tag: [t.meta, t.annotation], color: "#a16207" },
  { tag: [t.operator, t.punctuation, t.separator], color: "#64748b" },
  { tag: [t.bracket, t.paren, t.brace], color: "#64748b" },
  { tag: [t.invalid], color: "#dc2626", textDecoration: "underline wavy" },
]);

export function getEditorThemeExtensions(mode: ThemeMode): Extension[] {
  return mode === "dark"
    ? [darkTheme, syntaxHighlighting(darkHighlight)]
    : [lightTheme, syntaxHighlighting(lightHighlight)];
}
