import React, { useEffect, useRef, useState } from "react";
import {
  EditorState,
  Compartment,
  Prec,
  RangeSet,
  RangeSetBuilder,
  StateEffect,
  StateField,
} from "@codemirror/state";
import {
  EditorView,
  Decoration,
  GutterMarker,
  WidgetType,
  gutter,
  hoverTooltip,
  type DecorationSet,
  keymap,
  lineNumbers,
  highlightActiveLine,
  highlightActiveLineGutter,
  drawSelection,
  dropCursor,
  highlightSpecialChars,
} from "@codemirror/view";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  indentOnInput,
  indentUnit,
} from "@codemirror/language";
import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
  completionStatus,
  startCompletion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { setDiagnostics, type Diagnostic } from "@codemirror/lint";
import { searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import type {
  GutterDiffMark,
  ImportCandidate,
  LspDiagnostic,
  OpenTab,
  PendingEditorOp,
  PendingJump,
  ThemeMode,
} from "../types/ide";
import { Lock, PackagePlus } from "lucide-react";
import {
  formatVirtualPathHint,
  getLanguageExtension,
  isKotlinFile,
} from "../lib/kotlinLang";
import { getEditorThemeExtensions } from "../lib/editorTheme";
import { pluginHost } from "../lib/pluginHost";
import {
  lspCompletion,
  lspDefinition,
  lspHover,
  lspResolveImports,
} from "../lib/tauri";
import {
  computeKotlinImportEdit,
  extractIdentifierAtPos,
  isKotlinBuiltinDefaultType,
} from "../lib/autoImport";
import {
  analyzeCallArgs,
  isTypePositionContext,
  parseCompletionSignature,
  type ParsedParam,
} from "../lib/completionSignature";

interface EditorSettingsProp {
  fontSize: number;
  lineHeight: number;
  tabSize: 2 | 4;
  wordWrap: boolean;
  fontLigatures: boolean;
}

interface EditorPaneProps {
  workspacePath: string | null;
  tab: OpenTab;
  theme: ThemeMode;
  editorSettings: EditorSettingsProp;
  openTabPaths: string[];
  focusNonce: number;
  pendingJump: PendingJump | null;
  pendingEditorOp: PendingEditorOp | null;
  diagnostics: LspDiagnostic[];
  gitGutterMarks: GutterDiffMark[];
  breakpoints: number[];
  debugActiveLine: number | null;
  onToggleBreakpoint: (path: string, line: number) => void;
  onContentChange: (path: string, content: string) => void;
  onMarkDirty?: (path: string) => void;
  onCursorChange: (path: string, line: number, col: number) => void;
  onSave: (path: string) => void;
  onJumpConsumed: () => void;
  onEditorOpConsumed: () => void;
  onJumpToLocation: (path: string, line: number, col: number) => void;
  onNotify?: (kind: "info" | "success" | "error", text: string) => void;
  liveContentGetterRef?: React.MutableRefObject<((path: string) => string | null) | null>;
}

function buildEditorConfigExtension(cfg: EditorSettingsProp) {
  return [
    EditorView.theme({
      "&": {
        fontSize: `${cfg.fontSize}px`,
      },
      ".cm-scroller": {
        lineHeight: String(cfg.lineHeight),
        fontVariantLigatures: cfg.fontLigatures ? "contextual" : "none",
      },
    }),
    EditorState.tabSize.of(cfg.tabSize),
    indentUnit.of(" ".repeat(cfg.tabSize)),
    cfg.wordWrap ? EditorView.lineWrapping : [],
  ];
}

const setJumpLineEffect = StateEffect.define<number | null>();
const setGitMarksEffect = StateEffect.define<GutterDiffMark[]>();
const setBreakpointsEffect = StateEffect.define<{
  lines: number[];
  activeLine: number | null;
}>();

interface ParamHintSession {
  openParenPos: number;
  closeParenPos: number;
  params: ParsedParam[];
}

const setParamHintEffect = StateEffect.define<ParamHintSession>();
const clearParamHintEffect = StateEffect.define<null>();

function formatParamHint(p: ParsedParam): string {
  return p.isVararg ? p.defaultValue : `${p.name} = ${p.defaultValue}`;
}

class ParamHintWidget extends WidgetType {
  activeText: string;
  restText: string;
  showTabKey: boolean;

  constructor(activeText: string, restText: string, showTabKey: boolean) {
    super();
    this.activeText = activeText;
    this.restText = restText;
    this.showTabKey = showTabKey;
  }

  eq(other: ParamHintWidget) {
    return (
      other.activeText === this.activeText &&
      other.restText === this.restText &&
      other.showTabKey === this.showTabKey
    );
  }

  toDOM() {
    const wrap = document.createElement("span");
    wrap.className = "cm-kestrel-param-hint";

    if (this.activeText) {
      const act = document.createElement("span");
      act.className = "cm-kestrel-param-hint-active";
      act.textContent = this.activeText;
      wrap.appendChild(act);
    }

    if (this.restText) {
      const rest = document.createElement("span");
      rest.className = "cm-kestrel-param-hint-rest";
      rest.textContent = this.restText;
      wrap.appendChild(rest);
    }

    if (this.showTabKey) {
      const kbd = document.createElement("span");
      kbd.className = "cm-kestrel-param-hint-key";
      kbd.textContent = "Tab";
      wrap.appendChild(kbd);
    }

    return wrap;
  }

  ignoreEvent() {
    return true;
  }
}

function buildParamHintDecorations(
  state: EditorState,
  session: ParamHintSession | null
): DecorationSet {
  if (!session || session.params.length === 0) return Decoration.none;
  const sel = state.selection.main;
  if (!sel.empty) return Decoration.none;
  const head = sel.head;
  if (head <= session.openParenPos || head > session.closeParenPos) {
    return Decoration.none;
  }

  const textBefore = state.doc.sliceString(session.openParenPos + 1, head);
  const { argIndex, currentArgText } = analyzeCallArgs(textBefore);
  if (argIndex >= session.params.length) return Decoration.none;

  const isCurrentEmpty = currentArgText.length === 0;
  if (isCurrentEmpty) {
    const activeText = formatParamHint(session.params[argIndex]);
    const restParams = session.params.slice(argIndex + 1).map(formatParamHint);
    const restText = restParams.length > 0 ? `, ${restParams.join(", ")}` : "";
    return Decoration.set([
      Decoration.widget({
        widget: new ParamHintWidget(activeText, restText, true),
        side: 1,
      }).range(head),
    ]);
  }

  // Current slot already has user input — show remaining parameters before `)`
  const restParams = session.params.slice(argIndex + 1).map(formatParamHint);
  if (restParams.length === 0) return Decoration.none;
  return Decoration.set([
    Decoration.widget({
      widget: new ParamHintWidget("", `, ${restParams.join(", ")}`, true),
      side: -1,
    }).range(session.closeParenPos),
  ]);
}

const paramHintField = StateField.define<{
  session: ParamHintSession | null;
  deco: DecorationSet;
}>({
  create() {
    return { session: null, deco: Decoration.none };
  },
  update(value, tr) {
    let session = value.session;
    let changed = false;

    for (const effect of tr.effects) {
      if (effect.is(setParamHintEffect)) {
        session = effect.value;
        changed = true;
      } else if (effect.is(clearParamHintEffect)) {
        session = null;
        changed = true;
      }
    }

    if (session && tr.docChanged) {
      const nextOpen = tr.changes.mapPos(session.openParenPos, -1);
      const nextClose = tr.changes.mapPos(session.closeParenPos, 1);
      if (
        nextOpen < 0 ||
        nextClose <= nextOpen ||
        tr.newDoc.sliceString(nextOpen, nextOpen + 1) !== "(" ||
        tr.newDoc.sliceString(nextClose, nextClose + 1) !== ")"
      ) {
        session = null;
      } else {
        session = { ...session, openParenPos: nextOpen, closeParenPos: nextClose };
      }
      changed = true;
    }

    if (session && (tr.selection || changed)) {
      const head = tr.state.selection.main.head;
      if (
        !tr.state.selection.main.empty ||
        head <= session.openParenPos ||
        head > session.closeParenPos
      ) {
        session = null;
        changed = true;
      }
    }

    if (!changed && !tr.selection) {
      return value;
    }
    return {
      session,
      deco: buildParamHintDecorations(tr.state, session),
    };
  },
  provide: (field) => EditorView.decorations.from(field, (v) => v.deco),
});

function handleParamHintTab(view: EditorView): boolean {
  if (completionStatus(view.state) === "active") return false;
  const { session } = view.state.field(paramHintField);
  if (!session) return false;
  const sel = view.state.selection.main;
  if (!sel.empty) return false;

  const head = sel.head;
  if (head <= session.openParenPos || head > session.closeParenPos) return false;

  const textBefore = view.state.doc.sliceString(session.openParenPos + 1, head);
  const { argIndex, currentArgText } = analyzeCallArgs(textBefore);

  if (argIndex >= session.params.length) {
    view.dispatch({
      selection: { anchor: session.closeParenPos + 1 },
      effects: clearParamHintEffect.of(null),
    });
    return true;
  }

  const param = session.params[argIndex];
  const hasMore = argIndex + 1 < session.params.length;

  // Case 1: Current slot is empty -> fill the hint (`name = defaultValue` or raw vararg default)
  if (currentArgText.length === 0) {
    const insertVal = formatParamHint(param);
    if (hasMore) {
      const insertText = `${insertVal}, `;
      view.dispatch({
        changes: { from: head, to: head, insert: insertText },
        selection: { anchor: head + insertText.length },
      });
      return true;
    }
    // Last parameter: place cursor inside empty `""` or `{ }` when non-explicit so user can type right away
    if (!param.hasExplicitDefault && param.defaultValue === '""') {
      const innerOffset = insertVal.length - 1;
      view.dispatch({
        changes: { from: head, to: head, insert: insertVal },
        selection: { anchor: head + innerOffset },
      });
      return true;
    }
    if (!param.hasExplicitDefault && param.defaultValue === "{ }") {
      const innerOffset = insertVal.length - 2;
      view.dispatch({
        changes: { from: head, to: head, insert: insertVal },
        selection: { anchor: head + innerOffset },
      });
      return true;
    }
    view.dispatch({
      changes: { from: head, to: head, insert: insertVal },
      selection: { anchor: session.closeParenPos + 1 + insertVal.length },
      effects: clearParamHintEffect.of(null),
    });
    return true;
  }

  // Case 2: Current slot has input & more parameters remain -> jump past closing quote/bracket & insert `, `
  if (hasMore) {
    let insertPos = head;
    const afterHead = view.state.doc.sliceString(head, session.closeParenPos);
    const closerMatch = afterHead.match(/^["'}\]]+/);
    if (closerMatch) {
      insertPos = head + closerMatch[0].length;
    }
    view.dispatch({
      changes: { from: insertPos, to: insertPos, insert: ", " },
      selection: { anchor: insertPos + 2 },
    });
    return true;
  }

  // Case 3: Last parameter already filled -> jump outside closing `)` and clear hint
  view.dispatch({
    selection: { anchor: session.closeParenPos + 1 },
    effects: clearParamHintEffect.of(null),
  });
  return true;
}

function handleParamHintEscape(view: EditorView): boolean {
  if (completionStatus(view.state) === "active") return false;
  const { session } = view.state.field(paramHintField);
  if (!session) return false;
  view.dispatch({ effects: clearParamHintEffect.of(null) });
  return true;
}

class BreakpointMarker extends GutterMarker {
  isExec: boolean;
  constructor(isExec: boolean) {
    super();
    this.isExec = isExec;
  }
  eq(other: BreakpointMarker) {
    return other.isExec === this.isExec;
  }
  toDOM() {
    const el = document.createElement("div");
    el.className = this.isExec ? "cm-bp-exec-arrow" : "cm-bp-dot";
    return el;
  }
}

const breakpointField = StateField.define<RangeSet<GutterMarker>>({
  create() {
    return RangeSet.empty;
  },
  update(markers, tr) {
    markers = markers.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setBreakpointsEffect)) {
        const { lines, activeLine } = effect.value;
        const map = new Map<number, boolean>();
        for (const l of lines) map.set(l, false);
        if (activeLine !== null) map.set(activeLine, true);
        const sorted = [...map.entries()].sort((a, b) => a[0] - b[0]);
        const builder = new RangeSetBuilder<GutterMarker>();
        const maxLine = tr.state.doc.lines;
        for (const [lineNum, isExec] of sorted) {
          const clamped = Math.max(1, Math.min(lineNum, maxLine));
          const info = tr.state.doc.line(clamped);
          builder.add(info.from, info.from, new BreakpointMarker(isExec));
        }
        return builder.finish();
      }
    }
    return markers;
  },
});

const debugActiveLineField = StateField.define<DecorationSet>({
  create() {
    return Decoration.none;
  },
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setBreakpointsEffect)) {
        if (effect.value.activeLine === null) {
          return Decoration.none;
        }
        const clamped = Math.max(1, Math.min(effect.value.activeLine, tr.state.doc.lines));
        const info = tr.state.doc.line(clamped);
        return Decoration.set([
          Decoration.line({ class: "cm-kestrel-debug-line" }).range(info.from),
        ]);
      }
    }
    return deco;
  },
  provide: (field) => EditorView.decorations.from(field),
});

const jumpLineField = StateField.define<DecorationSet>({
  create() {
    return Decoration.none;
  },
  update(decorations, tr) {
    decorations = decorations.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setJumpLineEffect)) {
        if (effect.value === null) {
          return Decoration.none;
        }
        const lineCount = tr.state.doc.lines;
        const clamped = Math.max(1, Math.min(effect.value, lineCount));
        const line = tr.state.doc.line(clamped);
        return Decoration.set([
          Decoration.line({ class: "cm-kestrel-jump-line" }).range(line.from),
        ]);
      }
    }
    return decorations;
  },
  provide: (field) => EditorView.decorations.from(field),
});

class GitBarMarker extends GutterMarker {
  kind: string;
  constructor(kind: string) {
    super();
    this.kind = kind;
  }
  eq(other: GitBarMarker) {
    return other.kind === this.kind;
  }
  toDOM() {
    const el = document.createElement("div");
    el.className =
      this.kind === "added"
        ? "cm-git-bar-added"
        : this.kind === "deleted"
        ? "cm-git-bar-deleted"
        : "cm-git-bar-modified";
    return el;
  }
}

const gitGutterField = StateField.define<RangeSet<GutterMarker>>({
  create() {
    return RangeSet.empty;
  },
  update(markers, tr) {
    markers = markers.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setGitMarksEffect)) {
        const sorted = [...effect.value].sort((a, b) => a.line - b.line);
        const builder = new RangeSetBuilder<GutterMarker>();
        const maxLine = tr.state.doc.lines;
        let lastLine = -1;
        for (const m of sorted) {
          const lineNum = Math.max(1, Math.min(m.line, maxLine));
          if (lineNum === lastLine) continue;
          lastLine = lineNum;
          const lineInfo = tr.state.doc.line(lineNum);
          builder.add(lineInfo.from, lineInfo.from, new GitBarMarker(m.kind));
        }
        return builder.finish();
      }
    }
    return markers;
  },
});

const gitDiffGutter = gutter({
  class: "cm-kestrel-git-gutter",
  markers: (view) => view.state.field(gitGutterField),
});

function extractKotlinParamsFromLine(line: string): string[] {
  const m = line.match(/\bfun\s+(?:<[^>]+>\s*)?[\w.]+\s*\(([^)]*)\)/);
  if (!m || !m[1].trim()) return [];
  const params: string[] = [];
  for (const raw of m[1].split(",")) {
    const cleaned = raw.trim().replace(/^(?:vararg|noinline|crossinline)\s+/, "");
    const name = cleaned.split(":")[0]?.trim();
    if (name && /^[a-zA-Z_]\w*$/.test(name)) {
      params.push(name);
    }
  }
  return params;
}

function handleCommentEnter(view: EditorView): boolean {
  // Never hijack Enter when an autocomplete dropdown is open
  if (completionStatus(view.state) === "active") return false;

  const { state } = view;
  const sel = state.selection.main;
  if (!sel.empty) return false;

  const line = state.doc.lineAt(sel.head);
  const before = line.text.slice(0, sel.head - line.from);
  const after = line.text.slice(sel.head - line.from);

  // Case 1: /** -> auto-close KDoc/Javadoc (with @param stubs if a fun is right below)
  const kdocMatch = before.match(/^(\s*)\/\*\*$/);
  if (kdocMatch && after.trim() === "") {
    const indent = kdocMatch[1];
    let params: string[] = [];
    for (let ln = line.number + 1; ln <= Math.min(line.number + 3, state.doc.lines); ln++) {
      const nextText = state.doc.line(ln).text.trim();
      if (!nextText || nextText.startsWith("@")) continue;
      params = extractKotlinParamsFromLine(nextText);
      break;
    }
    const paramLines =
      params.length > 0
        ? `\n${indent} *\n${params.map((p) => `${indent} * @param ${p}`).join("\n")}`
        : "";
    const insert = `\n${indent} * ${paramLines}\n${indent} */`;
    const cursorPos = sel.head + `\n${indent} * `.length;
    view.dispatch({
      changes: { from: sel.head, to: sel.head, insert },
      selection: { anchor: cursorPos },
    });
    return true;
  }

  // Case 2: /* -> auto-close block comment
  const blockMatch = before.match(/^(\s*)\/\*$/);
  if (blockMatch && after.trim() === "") {
    const indent = blockMatch[1];
    const insert = `\n${indent} * \n${indent} */`;
    const cursorPos = sel.head + `\n${indent} * `.length;
    view.dispatch({
      changes: { from: sel.head, to: sel.head, insert },
      selection: { anchor: cursorPos },
    });
    return true;
  }

  // Case 3: Inside existing block/KDoc comment line starting with `*` -> continue `* `
  const contMatch = before.match(/^(\s*)\*(?!\/)/);
  if (contMatch) {
    const indent = contMatch[1];
    const insert = `\n${indent}* `;
    view.dispatch({
      changes: { from: sel.head, to: sel.head, insert },
      selection: { anchor: sel.head + insert.length },
    });
    return true;
  }

  return false;
}

function buildHoverDom(rawContents: string): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-kestrel-hover";

  const sections = rawContents.includes("\n---\n")
    ? rawContents.split("\n---\n")
    : parseMarkdownHoverSections(rawContents);

  const sig = sections[0]?.trim() ?? "";
  if (sig) {
    const sigEl = document.createElement("div");
    sigEl.className = "cm-kestrel-hover-sig";
    sigEl.textContent = sig;
    dom.appendChild(sigEl);
  }

  if (sections.length >= 3) {
    const docEl = document.createElement("div");
    docEl.className = "cm-kestrel-hover-doc";
    docEl.textContent = sections[1].trim();
    dom.appendChild(docEl);

    const metaEl = document.createElement("div");
    metaEl.className = "cm-kestrel-hover-meta";
    metaEl.textContent = sections.slice(2).join(" · ").trim();
    dom.appendChild(metaEl);
  } else if (sections.length === 2) {
    const second = sections[1].trim();
    const isShortMeta = !second.includes("\n") && (second.includes("·") || second.includes(":"));
    const el = document.createElement("div");
    el.className = isShortMeta ? "cm-kestrel-hover-meta" : "cm-kestrel-hover-doc";
    el.textContent = second;
    dom.appendChild(el);
  }

  return dom;
}

function parseMarkdownHoverSections(raw: string): string[] {
  const fenceMatch = raw.match(/^```[a-zA-Z]*\n([\s\S]*?)\n```\s*([\s\S]*)$/);
  if (fenceMatch) {
    const sig = fenceMatch[1].trim();
    const rest = fenceMatch[2].replace(/^---\s*/m, "").trim();
    return rest ? [sig, rest] : [sig];
  }
  const lines = raw.split("\n");
  if (lines.length <= 1) return [raw];
  return [lines[0], lines.slice(1).join("\n").trim()];
}

function toCmDiagnostics(
  state: EditorState,
  items: LspDiagnostic[]
): Diagnostic[] {
  const doc = state.doc;
  const maxLine = doc.lines;
  const result: Diagnostic[] = [];

  for (const d of items) {
    const startLineNum = Math.max(1, Math.min(d.line, maxLine));
    const startLine = doc.line(startLineNum);
    const from = Math.min(
      startLine.to,
      startLine.from + Math.max(0, d.column - 1)
    );

    const endLineNum = Math.max(startLineNum, Math.min(d.end_line, maxLine));
    const endLine = doc.line(endLineNum);
    let to = Math.min(endLine.to, endLine.from + Math.max(0, d.end_column - 1));
    if (to <= from) {
      to = Math.min(startLine.to, from + 1);
    }

    const severity: Diagnostic["severity"] =
      d.severity === "warning"
        ? "warning"
        : d.severity === "info" || d.severity === "hint"
        ? "info"
        : "error";

    result.push({
      from,
      to,
      severity,
      message: d.message,
      source: d.source,
    });
  }
  return result;
}

export const EditorPane: React.FC<EditorPaneProps> = ({
  workspacePath,
  tab,
  theme,
  editorSettings,
  openTabPaths,
  focusNonce,
  pendingJump,
  pendingEditorOp,
  diagnostics,
  gitGutterMarks,
  breakpoints,
  debugActiveLine,
  onToggleBreakpoint,
  onContentChange,
  onMarkDirty,
  onCursorChange,
  onSave,
  onJumpConsumed,
  onEditorOpConsumed,
  onJumpToLocation,
  onNotify,
  liveContentGetterRef,
}) => {
  const [importHint, setImportHint] = useState<{
    symbol: string;
    candidates: ImportCandidate[];
  } | null>(null);
  const [importPicker, setImportPicker] = useState<{
    symbol: string;
    candidates: ImportCandidate[];
    selectedIdx: number;
  } | null>(null);

  const containerRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const stateCacheRef = useRef<Map<string, EditorState>>(new Map());
  const themeCompartmentRef = useRef(new Compartment());
  const editorConfigCompartmentRef = useRef(new Compartment());
  const activePathRef = useRef<string>(tab.path);
  const activeExtRef = useRef<string | null>(tab.extension);
  const workspaceRef = useRef<string | null>(workspacePath);
  const contentTimerRef = useRef<number | null>(null);
  const cursorTimerRef = useRef<number | null>(null);
  const importHintTimerRef = useRef<number | null>(null);
  const importCheckSeqRef = useRef(0);
  const pendingContentPathRef = useRef<string | null>(null);
  const pendingCursorRef = useRef<{ path: string; line: number; col: number } | null>(null);
  const callbacksRef = useRef({
    onContentChange,
    onMarkDirty,
    onCursorChange,
    onSave,
    onJumpToLocation,
    onToggleBreakpoint,
    onNotify,
  });

  callbacksRef.current = {
    onContentChange,
    onMarkDirty,
    onCursorChange,
    onSave,
    onJumpToLocation,
    onToggleBreakpoint,
    onNotify,
  };
  activePathRef.current = tab.path;
  activeExtRef.current = tab.extension;
  workspaceRef.current = workspacePath;

  const applyImportFqcn = (view: EditorView, fqcn: string): boolean => {
    const edit = computeKotlinImportEdit(view.state.doc.toString(), fqcn);
    if (!edit) return false;
    const sel = view.state.selection.main;
    const delta = edit.insert.length - (edit.to - edit.from);
    const mapPos = (pos: number) => (pos >= edit.from ? pos + delta : pos);
    view.dispatch({
      changes: edit,
      selection: { anchor: mapPos(sel.anchor), head: mapPos(sel.head) },
    });
    setImportHint(null);
    setImportPicker(null);
    callbacksRef.current.onNotify?.("success", `已自动导入 ${fqcn}`);
    view.focus();
    return true;
  };

  const triggerQuickImport = async (view: EditorView) => {
    if (!isKotlinFile(activeExtRef.current)) return;
    const sel = view.state.selection.main;
    const lineInfo = view.state.doc.lineAt(sel.head);
    const sym = extractIdentifierAtPos(lineInfo.text, sel.head - lineInfo.from);
    if (!sym) {
      callbacksRef.current.onNotify?.("info", "请将光标放在需要导包的类名或符号上");
      return;
    }
    try {
      const cands = await lspResolveImports(
        workspaceRef.current ?? "",
        activePathRef.current,
        view.state.doc.toString(),
        sym
      );
      if (cands.length === 0) {
        callbacksRef.current.onNotify?.("info", `${sym} 无需导包或未找到候选包`);
      } else if (cands.length === 1) {
        applyImportFqcn(view, cands[0].fqcn);
      } else {
        setImportPicker({ symbol: sym, candidates: cands, selectedIdx: 0 });
      }
    } catch {
      // ignore
    }
  };

  const flushPendingContent = () => {
    if (contentTimerRef.current !== null) {
      window.clearTimeout(contentTimerRef.current);
      contentTimerRef.current = null;
    }
    const pendingPath = pendingContentPathRef.current;
    if (!pendingPath) return;
    pendingContentPathRef.current = null;
    const state =
      pendingPath === activePathRef.current && viewRef.current
        ? viewRef.current.state
        : stateCacheRef.current.get(pendingPath);
    if (state) {
      callbacksRef.current.onContentChange(pendingPath, state.doc.toString());
    }
  };

  if (liveContentGetterRef) {
    liveContentGetterRef.current = (targetPath: string) => {
      if (targetPath === activePathRef.current && viewRef.current) {
        return viewRef.current.state.doc.toString();
      }
      const cached = stateCacheRef.current.get(targetPath);
      return cached ? cached.doc.toString() : null;
    };
  }

  const triggerDefinitionAtPos = async (view: EditorView, pos: number) => {
    const ext = activeExtRef.current?.toLowerCase();
    const supportsNav = isKotlinFile(ext ?? null) || ext === "java";
    if (!supportsNav || !workspaceRef.current) return;
    const lineInfo = view.state.doc.lineAt(pos);
    const line = lineInfo.number;
    const col = pos - lineInfo.from + 1;
    try {
      const locs = await lspDefinition(
        workspaceRef.current,
        activePathRef.current,
        view.state.doc.toString(),
        line,
        col
      );
      if (locs.length > 0) {
        callbacksRef.current.onJumpToLocation(
          locs[0].path,
          locs[0].line,
          locs[0].column
        );
      }
    } catch {
      // ignore
    }
  };

  const createEditorState = (target: OpenTab): EditorState => {
    const isKt = isKotlinFile(target.extension);
    const supportsNav = isKt || target.extension?.toLowerCase() === "java";

    const kotlinCompletionSource = async (
      context: CompletionContext
    ): Promise<CompletionResult | null> => {
      if (!isKt) return null;
      const word = context.matchBefore(/[\w]+/);
      const dotMatch = context.matchBefore(/\.\w*$/);
      if (!word && !dotMatch && !context.explicit) return null;

      const pos = context.pos;
      const lineInfo = context.state.doc.lineAt(pos);
      const docText = context.state.doc.toString();
      const lineNum = lineInfo.number;
      const colNum = pos - lineInfo.from + 1;
      try {
        const items = await lspCompletion(
          workspaceRef.current ?? "",
          activePathRef.current,
          docText,
          lineNum,
          colNum
        );
        if (context.aborted) return null;
        const pluginItems = dotMatch
          ? []
          : pluginHost.getCompletions(
              "kotlin",
              word?.text ?? "",
              docText,
              lineNum,
              colNum
            );
        const seen = new Set<string>();
        const merged = [...pluginItems, ...items].filter((it) => {
          const key = `${it.label}::${it.detail ?? ""}`;
          if (seen.has(key)) return false;
          seen.add(key);
          return true;
        });
        if (merged.length === 0) return null;
        return {
          from: word ? word.from : pos,
          options: merged.map((item) => {
            const hasCustomSnippet =
              item.insert_text !== null &&
              item.insert_text !== undefined &&
              item.insert_text !== item.label;
            const parsedParams = !hasCustomSnippet
              ? parseCompletionSignature(item.detail)
              : null;
            const isCallableKind =
              item.kind === "function" || item.kind === "method";
            const isClassCtor = item.kind === "class";

            const shouldAutoParen =
              !hasCustomSnippet &&
              parsedParams !== null &&
              (isCallableKind || (isClassCtor && parsedParams.length > 0));
            const autoImportFqcn = item.auto_import ?? null;

            if (!shouldAutoParen && !autoImportFqcn) {
              return {
                label: item.label,
                type: item.kind,
                detail: item.detail ?? undefined,
                info: item.documentation ?? undefined,
                apply: item.insert_text ?? item.label,
              };
            }

            return {
              label: item.label,
              type: item.kind,
              detail: item.detail ?? undefined,
              info: item.documentation ?? undefined,
              apply: (view: EditorView, _completion, from: number, to: number) => {
                const docTextNow = view.state.doc.toString();
                const rawImportEdit = autoImportFqcn
                  ? computeKotlinImportEdit(docTextNow, autoImportFqcn)
                  : null;
                const importEdit =
                  rawImportEdit && rawImportEdit.to <= from ? rawImportEdit : null;
                const importDelta = importEdit
                  ? importEdit.insert.length - (importEdit.to - importEdit.from)
                  : 0;

                const makeChanges = (insert: string) =>
                  importEdit
                    ? [importEdit, { from, to, insert }]
                    : { from, to, insert };

                const notifyImported = () => {
                  if (importEdit && autoImportFqcn) {
                    callbacksRef.current.onNotify?.(
                      "info",
                      `已自动导入 ${autoImportFqcn}`
                    );
                  }
                };

                // Simple auto-import without auto-parens (non-callable or snippet)
                if (!shouldAutoParen) {
                  const insert = item.insert_text ?? item.label;
                  view.dispatch({
                    changes: makeChanges(insert),
                    selection: { anchor: from + insert.length + importDelta },
                  });
                  notifyImported();
                  return;
                }

                const lineAtFrom = view.state.doc.lineAt(from);
                const textBeforeFrom = lineAtFrom.text.slice(
                  0,
                  from - lineAtFrom.from
                );
                const nextChar = view.state.doc.sliceString(to, to + 1);

                // In type position for a class, or if `(` already follows, only insert the identifier
                if (
                  (isClassCtor && isTypePositionContext(textBeforeFrom)) ||
                  nextChar === "("
                ) {
                  view.dispatch({
                    changes: makeChanges(item.label),
                    selection: { anchor: from + item.label.length + importDelta },
                  });
                  notifyImported();
                  return;
                }

                const insert = `${item.label}()`;
                const openParenPos = from + item.label.length + importDelta;
                const closeParenPos = openParenPos + 1;

                if (parsedParams!.length === 0) {
                  view.dispatch({
                    changes: makeChanges(insert),
                    selection: { anchor: closeParenPos + 1 },
                    effects: clearParamHintEffect.of(null),
                  });
                  notifyImported();
                  return;
                }

                view.dispatch({
                  changes: makeChanges(insert),
                  selection: { anchor: openParenPos + 1 },
                  effects: setParamHintEffect.of({
                    openParenPos,
                    closeParenPos,
                    params: parsedParams!,
                  }),
                });
                notifyImported();
              },
            };
          }),
          validFor: /^\w*$/,
        };
      } catch {
        return null;
      }
    };

    const kotlinHoverExtension = hoverTooltip(async (view, pos) => {
      if (!supportsNav || !workspaceRef.current) return null;
      const word = view.state.doc.lineAt(pos);
      const col = pos - word.from + 1;
      try {
        const hover = await lspHover(
          workspaceRef.current,
          activePathRef.current,
          view.state.doc.toString(),
          word.number,
          col
        );
        if (!hover) return null;
        return {
          pos,
          above: true,
          create() {
            return { dom: buildHoverDom(hover.contents) };
          },
        };
      } catch {
        return null;
      }
    });

    const cmdClickDefHandler = EditorView.domEventHandlers({
      mousedown(event, view) {
        if ((event.metaKey || event.ctrlKey) && event.button === 0 && supportsNav) {
          const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
          if (pos !== null) {
            void triggerDefinitionAtPos(view, pos);
          }
        }
        return false;
      },
    });

    const updateListener = EditorView.updateListener.of((update) => {
      const currentPath = activePathRef.current;
      if (update.docChanged) {
        // Keep stateCache fresh in O(1) without serializing doc.toString() on every keystroke
        stateCacheRef.current.set(currentPath, update.state);
        callbacksRef.current.onMarkDirty?.(currentPath);
        pendingContentPathRef.current = currentPath;
        if (contentTimerRef.current !== null) {
          window.clearTimeout(contentTimerRef.current);
        }
        contentTimerRef.current = window.setTimeout(() => {
          contentTimerRef.current = null;
          const p = pendingContentPathRef.current;
          if (!p) return;
          pendingContentPathRef.current = null;
          const st =
            p === activePathRef.current && viewRef.current
              ? viewRef.current.state
              : stateCacheRef.current.get(p);
          if (st) {
            callbacksRef.current.onContentChange(p, st.doc.toString());
          }
        }, 120);

        if (
          !target.isReadOnly &&
          isKt &&
          update.transactions.some((tr) => tr.isUserEvent("input.type"))
        ) {
          const sel = update.state.selection.main;
          if (sel.empty && sel.head > 0) {
            const prevChar = update.state.doc.sliceString(sel.head - 1, sel.head);
            if (prevChar === "." && completionStatus(update.state) !== "active") {
              queueMicrotask(() => {
                if (viewRef.current) {
                  startCompletion(viewRef.current);
                }
              });
            }
          }
        }
      }
      if (update.selectionSet || update.docChanged) {
        const pos = update.state.selection.main.head;
        const line = update.state.doc.lineAt(pos);
        pendingCursorRef.current = {
          path: currentPath,
          line: line.number,
          col: pos - line.from + 1,
        };
        if (cursorTimerRef.current !== null) {
          window.clearTimeout(cursorTimerRef.current);
        }
        cursorTimerRef.current = window.setTimeout(() => {
          cursorTimerRef.current = null;
          const c = pendingCursorRef.current;
          if (c) {
            pendingCursorRef.current = null;
            callbacksRef.current.onCursorChange(c.path, c.line, c.col);
          }
        }, 80);

        // Passive auto-import hint pill for unimported UpperCase identifiers
        if (importHintTimerRef.current !== null) {
          window.clearTimeout(importHintTimerRef.current);
          importHintTimerRef.current = null;
        }
        const trimmedLine = line.text.trim();
        const skipLine =
          trimmedLine.startsWith("package ") ||
          trimmedLine.startsWith("import ") ||
          trimmedLine.startsWith("//") ||
          trimmedLine.startsWith("/*") ||
          trimmedLine.startsWith("*");
        const symAtCursor =
          !target.isReadOnly && isKt && !skipLine && update.state.selection.main.empty
            ? extractIdentifierAtPos(line.text, pos - line.from)
            : null;
        if (
          symAtCursor &&
          symAtCursor.length >= 2 &&
          /^[A-Z]/.test(symAtCursor) &&
          !isKotlinBuiltinDefaultType(symAtCursor)
        ) {
          const seq = ++importCheckSeqRef.current;
          importHintTimerRef.current = window.setTimeout(() => {
            importHintTimerRef.current = null;
            const liveView = viewRef.current;
            if (!liveView) return;
            void lspResolveImports(
              workspaceRef.current ?? "",
              currentPath,
              liveView.state.doc.toString(),
              symAtCursor
            )
              .then((cands) => {
                if (seq !== importCheckSeqRef.current) return;
                if (cands.length > 0) {
                  setImportHint({ symbol: symAtCursor, candidates: cands });
                } else {
                  setImportHint(null);
                }
              })
              .catch(() => {});
          }, 350);
        } else {
          importCheckSeqRef.current++;
          setImportHint(null);
        }
      }
    });

    const breakpointGutter = gutter({
      class: "cm-kestrel-bp-gutter",
      markers: (view) => view.state.field(breakpointField),
      domEventHandlers: {
        mousedown(view, line) {
          if (!isKt) return false;
          const lineNum = view.state.doc.lineAt(line.from).number;
          callbacksRef.current.onToggleBreakpoint(activePathRef.current, lineNum);
          return true;
        },
      },
    });

    return EditorState.create({
      doc: target.content,
      extensions: [
        breakpointField,
        debugActiveLineField,
        paramHintField,
        breakpointGutter,
        lineNumbers(),
        gitGutterField,
        gitDiffGutter,
        highlightActiveLineGutter(),
        highlightSpecialChars(),
        history(),
        foldGutter({
          openText: "▾",
          closedText: "▸",
        }),
        drawSelection(),
        dropCursor(),
        indentOnInput(),
        indentUnit.of("    "),
        bracketMatching(),
        closeBrackets(),
        autocompletion({
          override: isKt ? [kotlinCompletionSource] : undefined,
          activateOnTyping: true,
          activateOnTypingDelay: 90,
          maxRenderedOptions: 100,
          icons: true,
        }),
        highlightActiveLine(),
        highlightSelectionMatches(),
        kotlinHoverExtension,
        cmdClickDefHandler,
        Prec.high(
          keymap.of([
            {
              key: "Alt-Enter",
              run: (view) => {
                if (!isKt || target.isReadOnly) return false;
                void triggerQuickImport(view);
                return true;
              },
            },
            {
              key: "Tab",
              run: (view) =>
                isKt && !target.isReadOnly ? handleParamHintTab(view) : false,
            },
            {
              key: "Escape",
              run: (view) =>
                isKt && !target.isReadOnly ? handleParamHintEscape(view) : false,
            },
            {
              key: "Enter",
              run: (view) =>
                supportsNav && !target.isReadOnly ? handleCommentEnter(view) : false,
            },
          ])
        ),
        keymap.of([
          {
            key: "Mod-s",
            run: () => {
              flushPendingContent();
              callbacksRef.current.onSave(activePathRef.current);
              return true;
            },
          },
          {
            key: "F12",
            run: (view) => {
              void triggerDefinitionAtPos(view, view.state.selection.main.head);
              return true;
            },
          },
          ...completionKeymap,
          ...closeBracketsKeymap,
          ...defaultKeymap,
          ...searchKeymap,
          ...historyKeymap,
          ...foldKeymap,
          indentWithTab,
        ]),
        getLanguageExtension(target.extension),
        themeCompartmentRef.current.of(getEditorThemeExtensions(theme)),
        editorConfigCompartmentRef.current.of(buildEditorConfigExtension(editorSettings)),
        EditorState.readOnly.of(target.isReadOnly),
        EditorView.editable.of(!target.isReadOnly),
        jumpLineField,
        updateListener,
        EditorState.tabSize.of(4),
      ],
    });
  };

  // Mount CodeMirror view once
  useEffect(() => {
    if (!containerRef.current) return;
    const initialState = createEditorState(tab);
    stateCacheRef.current.set(tab.path, initialState);

    const view = new EditorView({
      state: initialState,
      parent: containerRef.current,
    });
    viewRef.current = view;

    return () => {
      flushPendingContent();
      if (contentTimerRef.current !== null) {
        window.clearTimeout(contentTimerRef.current);
      }
      if (cursorTimerRef.current !== null) {
        window.clearTimeout(cursorTimerRef.current);
      }
      if (importHintTimerRef.current !== null) {
        window.clearTimeout(importHintTimerRef.current);
      }
      if (liveContentGetterRef) {
        liveContentGetterRef.current = null;
      }
      stateCacheRef.current.clear();
      view.destroy();
      viewRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Switch EditorState smoothly when active tab changes
  useEffect(() => {
    flushPendingContent();
    setImportHint(null);
    setImportPicker(null);
    const view = viewRef.current;
    if (!view) return;

    let cached = stateCacheRef.current.get(tab.path);
    if (!cached) {
      cached = createEditorState(tab);
      stateCacheRef.current.set(tab.path, cached);
    }

    if (view.state !== cached) {
      view.setState(cached);
      view.dispatch({
        effects: [
          themeCompartmentRef.current.reconfigure(getEditorThemeExtensions(theme)),
          editorConfigCompartmentRef.current.reconfigure(
            buildEditorConfigExtension(editorSettings)
          ),
        ],
      });
    }

    const pos = view.state.selection.main.head;
    const line = view.state.doc.lineAt(pos);
    callbacksRef.current.onCursorChange(
      tab.path,
      line.number,
      pos - line.from + 1
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab.path]);

  // Keep cached state fresh for undo stack persistence
  useEffect(() => {
    const view = viewRef.current;
    if (view) {
      stateCacheRef.current.set(tab.path, view.state);
    }
  });

  // Evict cached EditorStates for closed or replaced preview tabs
  useEffect(() => {
    const openSet = new Set(openTabPaths);
    for (const key of stateCacheRef.current.keys()) {
      if (!openSet.has(key)) {
        stateCacheRef.current.delete(key);
      }
    }
  }, [openTabPaths]);

  // Update inline diagnostic squiggles
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const cmDiags = toCmDiagnostics(view.state, diagnostics);
    view.dispatch(setDiagnostics(view.state, cmDiags));
  }, [diagnostics, tab.path]);

  // Update Git gutter marks
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({ effects: setGitMarksEffect.of(gitGutterMarks) });
  }, [gitGutterMarks, tab.path]);

  // Update breakpoint dots & active execution line highlight
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: setBreakpointsEffect.of({
        lines: breakpoints,
        activeLine: debugActiveLine,
      }),
    });
  }, [breakpoints, debugActiveLine, tab.path]);

  // Focus editor when requested
  useEffect(() => {
    if (focusNonce > 0) {
      viewRef.current?.focus();
    }
  }, [focusNonce, tab.path]);

  // Dynamically reconfigure theme without resetting editor state
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: themeCompartmentRef.current.reconfigure(
        getEditorThemeExtensions(theme)
      ),
    });
  }, [theme]);

  // Dynamically apply editor settings (font size, line height, tab size, word wrap, ligatures)
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: editorConfigCompartmentRef.current.reconfigure(
        buildEditorConfigExtension(editorSettings)
      ),
    });
  }, [
    editorSettings.fontSize,
    editorSettings.lineHeight,
    editorSettings.tabSize,
    editorSettings.wordWrap,
    editorSettings.fontLigatures,
  ]);

  // Handle jump-to-line requests
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !pendingJump || pendingJump.path !== tab.path) return;

    const lineCount = view.state.doc.lines;
    const targetLine = Math.max(1, Math.min(pendingJump.line, lineCount));
    const lineInfo = view.state.doc.line(targetLine);
    const colOffset = Math.max(0, Math.min(pendingJump.col - 1, lineInfo.length));
    const pos = lineInfo.from + colOffset;

    view.dispatch({
      selection: { anchor: pos },
      effects: [
        EditorView.scrollIntoView(pos, { y: "center" }),
        setJumpLineEffect.of(targetLine),
      ],
    });
    view.focus();
    onJumpConsumed();

    const timer = window.setTimeout(() => {
      if (viewRef.current) {
        viewRef.current.dispatch({ effects: setJumpLineEffect.of(null) });
      }
    }, 950);
    return () => window.clearTimeout(timer);
  }, [pendingJump, tab.path, onJumpConsumed]);

  // Execute plugin-requested editor edits cleanly through CodeMirror (preserving undo stack)
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !pendingEditorOp || tab.isReadOnly) return;
    if (pendingEditorOp.kind === "replace") {
      view.dispatch({
        changes: {
          from: 0,
          to: view.state.doc.length,
          insert: pendingEditorOp.text,
        },
      });
    } else {
      const sel = view.state.selection.main;
      view.dispatch({
        changes: {
          from: sel.from,
          to: sel.to,
          insert: pendingEditorOp.text,
        },
        selection: { anchor: sel.from + pendingEditorOp.text.length },
      });
    }
    view.focus();
    onEditorOpConsumed();
  }, [pendingEditorOp, tab.isReadOnly, onEditorOpConsumed]);

  if (tab.isBinary) {
    return (
      <div
        className="flex items-center justify-center h-full text-[13px]"
        style={{
          backgroundColor: "var(--bg-editor)",
          color: "var(--text-muted)",
        }}
      >
        二进制文件无法以文本方式编辑：{tab.name}
      </div>
    );
  }

  return (
    <div
      className="flex flex-col w-full h-full overflow-hidden"
      style={{ backgroundColor: "var(--bg-editor)" }}
    >
      {tab.isReadOnly && (
        <div
          className="select-none-ui flex items-center gap-2 px-3 shrink-0 text-[11px]"
          style={{
            height: 26,
            backgroundColor: "var(--bg-surface)",
            borderBottom: "1px solid var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          <Lock size={11} style={{ color: "var(--accent-soft)" }} className="shrink-0" />
          <span style={{ color: "var(--text-secondary)" }} className="font-medium shrink-0">
            只读库源码{tab.libraryLabel ? ` · ${tab.libraryLabel}` : ""}
          </span>
          <span className="truncate font-mono-code text-[10.5px]">
            {formatVirtualPathHint(tab.path)}
          </span>
        </div>
      )}
      <div className="relative flex-1 min-h-0 w-full overflow-hidden">
        <div
          ref={containerRef}
          className="w-full h-full overflow-hidden"
          style={{ backgroundColor: "var(--bg-editor)" }}
        />

        {importHint && !importPicker && !tab.isReadOnly && (
          <button
            type="button"
            onClick={() => {
              const view = viewRef.current;
              if (!view) return;
              if (importHint.candidates.length === 1) {
                applyImportFqcn(view, importHint.candidates[0].fqcn);
              } else {
                setImportPicker({
                  symbol: importHint.symbol,
                  candidates: importHint.candidates,
                  selectedIdx: 0,
                });
              }
            }}
            className="select-none-ui absolute top-2.5 right-4 z-20 flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer transition-opacity hover:opacity-95 animate-fade-in"
            style={{
              backgroundColor: "var(--bg-surface)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-strong)",
              boxShadow: "var(--shadow-popover)",
            }}
          >
            <PackagePlus size={12} style={{ color: "var(--accent-soft)" }} />
            <span className="font-mono-code">
              {importHint.candidates.length === 1
                ? `导入 ${importHint.candidates[0].fqcn}`
                : `导入 ${importHint.symbol} (${importHint.candidates.length} 个候选)`}
            </span>
            <kbd
              className="text-[9.5px] font-mono-code px-1 rounded"
              style={{
                backgroundColor: "var(--bg-editor)",
                color: "var(--text-muted)",
                border: "1px solid var(--border-subtle)",
              }}
            >
              ⌥↩
            </kbd>
          </button>
        )}

        {importPicker && (
          <div
            className="absolute top-10 left-1/2 -translate-x-1/2 z-30 w-[440px] max-w-[92%] rounded-xl overflow-hidden animate-fade-in"
            style={{
              backgroundColor: "var(--bg-surface)",
              border: "1px solid var(--border-strong)",
              boxShadow: "var(--shadow-popover)",
            }}
            tabIndex={-1}
            ref={(el) => el?.focus()}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                setImportPicker(null);
                viewRef.current?.focus();
              } else if (e.key === "ArrowDown") {
                e.preventDefault();
                setImportPicker((prev) =>
                  prev
                    ? {
                        ...prev,
                        selectedIdx: (prev.selectedIdx + 1) % prev.candidates.length,
                      }
                    : null
                );
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setImportPicker((prev) =>
                  prev
                    ? {
                        ...prev,
                        selectedIdx:
                          (prev.selectedIdx - 1 + prev.candidates.length) %
                          prev.candidates.length,
                      }
                    : null
                );
              } else if (e.key === "Enter") {
                e.preventDefault();
                const chosen = importPicker.candidates[importPicker.selectedIdx];
                if (chosen && viewRef.current) {
                  applyImportFqcn(viewRef.current, chosen.fqcn);
                }
              }
            }}
            onBlur={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                setImportPicker(null);
              }
            }}
          >
            <div
              className="px-3 py-1.5 text-[11px] font-medium flex items-center justify-between"
              style={{
                borderBottom: "1px solid var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <span>选择要导入的包：{importPicker.symbol}</span>
              <span className="font-mono-code text-[10px]" style={{ color: "var(--text-muted)" }}>
                ↑↓ / Enter / Esc
              </span>
            </div>
            <div className="max-h-[220px] overflow-y-auto p-1">
              {importPicker.candidates.map((cand, idx) => (
                <button
                  key={cand.fqcn}
                  type="button"
                  onMouseEnter={() =>
                    setImportPicker((prev) =>
                      prev ? { ...prev, selectedIdx: idx } : null
                    )
                  }
                  onMouseDown={(e) => {
                    e.preventDefault();
                    if (viewRef.current) {
                      applyImportFqcn(viewRef.current, cand.fqcn);
                    }
                  }}
                  className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-md text-left cursor-pointer"
                  style={{
                    backgroundColor:
                      idx === importPicker.selectedIdx
                        ? "var(--bg-active)"
                        : "transparent",
                  }}
                >
                  <span
                    className="font-mono-code text-[12px] truncate"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {cand.fqcn}
                  </span>
                  <span
                    className="text-[10px] shrink-0"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {cand.source_label}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
