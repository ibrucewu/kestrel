export interface FileEntry {
  name: string;
  path: string;
  is_dir: boolean;
  extension: string | null;
  size: number;
  has_children: boolean;
}

export interface FileContent {
  path: string;
  content: string;
  size_bytes: number;
  line_count: number;
  is_binary: boolean;
  is_readonly: boolean;
  library_label: string | null;
}

export type SymbolKind =
  | "package"
  | "class"
  | "interface"
  | "object"
  | "enum"
  | "companionObject"
  | "function"
  | "property"
  | "typeAlias";

export interface DocumentSymbol {
  name: string;
  kind: SymbolKind;
  detail: string | null;
  line: number;
  column: number;
  end_line: number;
  children: DocumentSymbol[];
}

export interface ParseOutlineResult {
  symbols: DocumentSymbol[];
  parse_time_us: number;
  has_syntax_errors: boolean;
  error_lines: number[];
}

export interface OpenTab {
  path: string;
  name: string;
  extension: string | null;
  content: string;
  savedContent: string;
  isDirty: boolean;
  isPreview: boolean;
  isBinary: boolean;
  isReadOnly: boolean;
  libraryLabel: string | null;
  cursorLine: number;
  cursorCol: number;
}

export type SidebarTab = "files" | "search" | "outline" | "git" | "debug" | "plugins";
export type BottomTab = "output" | "terminal" | "problems";
export type ThemeMode = "dark" | "light";

export interface PendingJump {
  path: string;
  line: number;
  col: number;
  nonce: number;
}

export interface ToastMessage {
  id: number;
  kind: "info" | "success" | "error";
  text: string;
}

// Phase 2: Search
export interface FileMatch {
  name: string;
  path: string;
  relative_path: string;
  extension: string | null;
  score: number;
  match_indices: number[];
}

export interface FileSearchResult {
  matches: FileMatch[];
  total_scanned: number;
  duration_us: number;
}

export interface ContentMatchLine {
  line_number: number;
  column: number;
  match_len: number;
  line_text: string;
}

export interface FileContentMatches {
  path: string;
  relative_path: string;
  name: string;
  extension: string | null;
  matches: ContentMatchLine[];
}

export interface ContentSearchResult {
  files: FileContentMatches[];
  total_matches: number;
  truncated: boolean;
  duration_us: number;
}

// Phase 2: Runner & Diagnostics
export type ProjectKind = "gradle" | "maven" | "kotlinStandalone";

export interface RunTarget {
  id: string;
  label: string;
  kind: ProjectKind;
  description: string;
  command_preview: string;
}

export interface ProjectRunInfo {
  project_kind: ProjectKind;
  targets: RunTarget[];
  default_target_id: string | null;
  kotlinc_available: boolean;
  gradle_available: boolean;
  java_home: string | null;
}

export interface BuildDiagnostic {
  file: string;
  line: number;
  column: number;
  severity: "error" | "warning" | string;
  message: string;
}

export interface RunnerOutputEvent {
  run_id: number;
  stream: "stdout" | "stderr" | "system";
  text: string;
  diagnostic: BuildDiagnostic | null;
}

export interface RunnerFinishedEvent {
  run_id: number;
  exit_code: number;
  duration_ms: number;
  success: boolean;
  diagnostics: BuildDiagnostic[];
}

export interface RunLogEntry {
  id: number;
  stream: "stdout" | "stderr" | "system";
  text: string;
  diagnostic: BuildDiagnostic | null;
}

// Phase 2: Terminal
export interface TerminalOutputEvent {
  id: string;
  data: string;
}

export interface TerminalExitEvent {
  id: string;
}

// Phase 3: Git
export interface GitFileChange {
  path: string;
  relative_path: string;
  name: string;
  extension: string | null;
  status: string;
}

export interface GitStatusSummary {
  is_repo: boolean;
  repo_root: string | null;
  branch: string | null;
  staged: GitFileChange[];
  unstaged: GitFileChange[];
  untracked: GitFileChange[];
  status_map: Record<string, string>;
}

export interface GutterDiffMark {
  line: number;
  kind: "added" | "modified" | "deleted" | string;
}

export interface UnifiedDiffLine {
  kind: "hunk" | "context" | "add" | "delete" | string;
  old_line: number | null;
  new_line: number | null;
  content: string;
}

export interface FileGitDiff {
  path: string;
  relative_path: string;
  gutter_marks: GutterDiffMark[];
  lines: UnifiedDiffLine[];
  additions: number;
  deletions: number;
}

// Phase 3: LSP
export interface LspStatusInfo {
  mode: "external" | "builtin" | "starting" | "error" | string;
  server_name: string | null;
  server_path: string | null;
  message: string;
}

export interface LspCompletionItem {
  label: string;
  kind: string;
  detail: string | null;
  insert_text: string | null;
  documentation: string | null;
  auto_import?: string | null;
}

export interface ImportCandidate {
  symbol: string;
  fqcn: string;
  package_name: string;
  kind: string;
  source_label: string;
}

export interface LspLocation {
  path: string;
  line: number;
  column: number;
  end_line: number;
  end_column: number;
}

export interface LspHover {
  contents: string;
  range_line: number | null;
}

export interface LspDiagnostic {
  file: string;
  line: number;
  column: number;
  end_line: number;
  end_column: number;
  severity: "error" | "warning" | "info" | "hint" | string;
  message: string;
  source: string;
}

export interface LspDiagnosticsEvent {
  file: string;
  diagnostics: LspDiagnostic[];
}

export interface LspProgressEvent {
  token: string;
  kind: "begin" | "report" | "end" | string;
  title: string | null;
  message: string | null;
  percentage: number | null;
}

export interface BackgroundProgressTask {
  id: string;
  title: string;
  message?: string;
  percentage?: number | null;
}

// Git History
export interface GitCommitSummary {
  hash: string;
  short_hash: string;
  summary: string;
  body: string | null;
  author: string;
  timestamp: number;
}

export interface GitCommitFile {
  path: string;
  relative_path: string;
  name: string;
  extension: string | null;
  status: string;
}

// Phase 4: JDWP Debugger
export interface BreakpointSpec {
  file: string;
  line: number;
}

export interface DebugStackFrame {
  frame_id: number;
  thread_id: number;
  class_name: string;
  method_name: string;
  source_name: string | null;
  file_path: string | null;
  line: number;
}

export interface DebugVariable {
  name: string;
  type_name: string;
  value: string;
  object_id: number | null;
  expandable: boolean;
}

export interface DebugStoppedEvent {
  reason: string;
  thread_id: number;
  frames: DebugStackFrame[];
  variables: DebugVariable[];
}

export interface DebugStateEvent {
  state: "starting" | "running" | "paused" | "stopped" | string;
  message: string;
}

// Settings & Appearance & i18n
export type ThemePreference = "dark" | "light" | "system";
export type AccentColor = "violet" | "blue" | "emerald" | "amber" | "rose";
export type UiLanguage = "zh-CN" | "en-US";
export type SettingsSection = "appearance" | "editor" | "language" | "lsp";

export interface IdeSettings {
  themePreference: ThemePreference;
  accentColor: AccentColor;
  language: UiLanguage;
  fontSize: number;
  lineHeight: number;
  tabSize: 2 | 4;
  wordWrap: boolean;
  fontLigatures: boolean;
  autoSave: boolean;
}

export const DEFAULT_IDE_SETTINGS: IdeSettings = {
  themePreference: "dark",
  accentColor: "violet",
  language: "zh-CN",
  fontSize: 13.5,
  lineHeight: 1.68,
  tabSize: 4,
  wordWrap: false,
  fontLigatures: true,
  autoSave: false,
};

// Session & Recent History
export interface SavedTab {
  path: string;
  is_preview: boolean;
  cursor_line: number;
  cursor_col: number;
}

export interface WorkspaceSession {
  open_tabs: SavedTab[];
  active_tab_path: string | null;
  expanded_dirs: string[];
}

export interface SessionState {
  last_workspace: string | null;
  open_tabs: SavedTab[];
  active_tab_path: string | null;
  expanded_dirs: string[];
  workspace_sessions: Record<string, WorkspaceSession>;
  recent_projects: string[];
  recent_files: string[];
}

// Plugin System (kestrel.plugin/v1)
export type PluginRuntime = "js" | "stdio";

export type PluginPermission =
  | "editor:read"
  | "editor:write"
  | "workspace:read"
  | "ui:command"
  | "ui:statusbar"
  | "ui:panel"
  | "ui:toast"
  | "completion:provide"
  | "process:exec";

export interface PluginCommandContribution {
  id: string;
  title: string;
  description?: string | null;
  shortcut?: string | null;
}

export interface PluginSnippetContribution {
  prefix: string;
  label: string;
  body: string;
  detail?: string | null;
}

export interface PluginContributes {
  commands: PluginCommandContribution[];
  snippets: PluginSnippetContribution[];
}

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  protocolVersion: string;
  description: string;
  author: string;
  runtime: PluginRuntime | string;
  entry?: string | null;
  executable: string[];
  permissions: string[];
  contributes: PluginContributes;
}

export interface LoadedPlugin {
  manifest: PluginManifest;
  scope: "global" | "workspace" | string;
  plugin_dir: string;
  entry_path: string | null;
  entry_code: string | null;
  enabled: boolean;
  load_error: string | null;
}

export interface PluginCommandEntry {
  id: string;
  pluginId: string;
  pluginName: string;
  title: string;
  description?: string;
  shortcut?: string;
}

export interface PluginStatusBarItem {
  key: string;
  pluginId: string;
  id: string;
  text: string;
  tooltip?: string;
  command?: string;
}

export interface PluginPanelItem {
  label: string;
  detail?: string | null;
  path?: string | null;
  line?: number | null;
  column?: number | null;
}

export interface PluginPanelData {
  pluginId: string;
  pluginName: string;
  title: string;
  items: PluginPanelItem[];
}

export interface StdioPluginResponse {
  ok: boolean;
  error?: string | null;
  toast?: string | null;
  toastKind?: "info" | "success" | "error" | string | null;
  replaceContent?: string | null;
  insertText?: string | null;
  panelTitle?: string | null;
  panelItems?: PluginPanelItem[] | null;
  statusBar?: {
    id: string;
    text: string;
    tooltip?: string | null;
    command?: string | null;
  } | null;
}

export interface PendingEditorOp {
  nonce: number;
  kind: "replace" | "insert";
  text: string;
}
