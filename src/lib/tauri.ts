import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BreakpointSpec,
  ContentSearchResult,
  DebugStateEvent,
  DebugStoppedEvent,
  DebugVariable,
  FileContent,
  FileEntry,
  FileGitDiff,
  FileSearchResult,
  GitCommitFile,
  GitCommitSummary,
  GitStatusSummary,
  ImportCandidate,
  LoadedPlugin,
  LspCompletionItem,
  LspDiagnosticsEvent,
  LspHover,
  LspLocation,
  LspProgressEvent,
  LspStatusInfo,
  ParseOutlineResult,
  ProjectRunInfo,
  RunnerFinishedEvent,
  RunnerOutputEvent,
  SavedTab,
  SessionState,
  StdioPluginResponse,
  TerminalExitEvent,
  TerminalOutputEvent,
} from "../types/ide";

export async function pickWorkspaceFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "打开 Kotlin 项目文件夹",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickSingleFile(): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    title: "打开文件",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickNewFilePath(defaultDir: string | null): Promise<string | null> {
  const selected = await save({
    defaultPath: defaultDir ? `${defaultDir}/Untitled.kt` : "Untitled.kt",
    title: "新建文件",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export function rebuildAppMenu(lang: string): Promise<void> {
  return invoke<void>("rebuild_app_menu", { lang });
}

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Window close button / Cmd+W. The handler receives `prevent` and must
 * call it synchronously to stop the window from closing (used to show
 * the unsaved-changes prompt first).
 */
export function onWindowCloseRequested(
  handler: (prevent: () => void) => void
): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => {});
  return getCurrentWindow().onCloseRequested((event) => {
    handler(() => event.preventDefault());
  });
}

/**
 * App quit (Cmd+Q / menu Quit), held back by the Rust side until the
 * frontend confirms via `confirmExit`.
 */
export function onExitRequested(handler: () => void): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => {});
  return listen("exit-requested", () => handler());
}

export function confirmExit(): Promise<void> {
  if (!isTauri) return Promise.resolve();
  return invoke<void>("confirm_exit");
}

export function onMenuAction(
  handler: (actionId: string) => void
): Promise<UnlistenFn> {
  return listen<string>("menu-action", (e) => handler(e.payload));
}

export function readDirEntries(path: string): Promise<FileEntry[]> {
  return invoke<FileEntry[]>("read_dir_entries", { path });
}

export function readFileContent(path: string): Promise<FileContent> {
  return invoke<FileContent>("read_file_content", { path });
}

export function writeFileContent(path: string, content: string): Promise<void> {
  return invoke<void>("write_file_content", { path, content });
}

export function createEntry(
  parentDir: string,
  name: string,
  isDir: boolean
): Promise<FileEntry> {
  return invoke<FileEntry>("create_entry", { parentDir, name, isDir });
}

export function deleteEntry(path: string): Promise<void> {
  return invoke<void>("delete_entry", { path });
}

export function renameEntry(oldPath: string, newName: string): Promise<FileEntry> {
  return invoke<FileEntry>("rename_entry", { oldPath, newName });
}

export function getSampleProjectPath(): Promise<string | null> {
  return invoke<string | null>("get_sample_project_path");
}

export function parseKotlinOutline(source: string): Promise<ParseOutlineResult> {
  return invoke<ParseOutlineResult>("parse_kotlin_outline", { source });
}

// Phase 2: Search
export function searchFiles(
  root: string,
  query: string,
  limit = 50
): Promise<FileSearchResult> {
  return invoke<FileSearchResult>("search_files", { root, query, limit });
}

export function searchContent(
  root: string,
  query: string,
  caseSensitive: boolean,
  useRegex: boolean,
  fileGlob: string | null = null,
  maxResults = 500
): Promise<ContentSearchResult> {
  return invoke<ContentSearchResult>("search_content", {
    root,
    query,
    caseSensitive,
    useRegex,
    fileGlob,
    maxResults,
  });
}

// Phase 2: Terminal
export function spawnTerminal(
  cwd: string | null,
  cols: number,
  rows: number
): Promise<string> {
  return invoke<string>("spawn_terminal", { cwd, cols, rows });
}

export function writeTerminal(id: string, data: string): Promise<void> {
  return invoke<void>("write_terminal", { id, data });
}

export function resizeTerminal(
  id: string,
  cols: number,
  rows: number
): Promise<void> {
  return invoke<void>("resize_terminal", { id, cols, rows });
}

export function killTerminal(id: string): Promise<void> {
  return invoke<void>("kill_terminal", { id });
}

export function onTerminalOutput(
  handler: (event: TerminalOutputEvent) => void
): Promise<UnlistenFn> {
  return listen<TerminalOutputEvent>("terminal-output", (e) => handler(e.payload));
}

export function onTerminalExit(
  handler: (event: TerminalExitEvent) => void
): Promise<UnlistenFn> {
  return listen<TerminalExitEvent>("terminal-exit", (e) => handler(e.payload));
}

// Phase 2: Runner
export function detectProjectTargets(
  workspacePath: string,
  activeFile: string | null
): Promise<ProjectRunInfo> {
  return invoke<ProjectRunInfo>("detect_project_targets", {
    workspacePath,
    activeFile,
  });
}

export function runTarget(
  workspacePath: string,
  targetId: string,
  activeFile: string | null
): Promise<number> {
  return invoke<number>("run_target", {
    workspacePath,
    targetId,
    activeFile,
  });
}

export function stopRun(): Promise<void> {
  return invoke<void>("stop_run");
}

export function onRunnerOutput(
  handler: (event: RunnerOutputEvent) => void
): Promise<UnlistenFn> {
  return listen<RunnerOutputEvent>("runner-output", (e) => handler(e.payload));
}

export function onRunnerFinished(
  handler: (event: RunnerFinishedEvent) => void
): Promise<UnlistenFn> {
  return listen<RunnerFinishedEvent>("runner-finished", (e) => handler(e.payload));
}

// Phase 3: Git
export function getGitStatus(workspacePath: string): Promise<GitStatusSummary> {
  return invoke<GitStatusSummary>("get_git_status", { workspacePath });
}

export function getFileGitDiff(
  workspacePath: string,
  filePath: string
): Promise<FileGitDiff> {
  return invoke<FileGitDiff>("get_file_git_diff", { workspacePath, filePath });
}

export function gitStageFile(
  workspacePath: string,
  filePath: string
): Promise<void> {
  return invoke<void>("git_stage_file", { workspacePath, filePath });
}

export function gitUnstageFile(
  workspacePath: string,
  filePath: string
): Promise<void> {
  return invoke<void>("git_unstage_file", { workspacePath, filePath });
}

export function gitDiscardFile(
  workspacePath: string,
  filePath: string
): Promise<void> {
  return invoke<void>("git_discard_file", { workspacePath, filePath });
}

export function gitCommit(
  workspacePath: string,
  message: string
): Promise<string> {
  return invoke<string>("git_commit", { workspacePath, message });
}

export function getGitLog(
  workspacePath: string,
  limit = 50
): Promise<GitCommitSummary[]> {
  return invoke<GitCommitSummary[]>("get_git_log", { workspacePath, limit });
}

export function getCommitFiles(
  workspacePath: string,
  commitHash: string
): Promise<GitCommitFile[]> {
  return invoke<GitCommitFile[]>("get_commit_files", {
    workspacePath,
    commitHash,
  });
}

export function getCommitFileDiff(
  workspacePath: string,
  commitHash: string,
  relativePath: string
): Promise<FileGitDiff> {
  return invoke<FileGitDiff>("get_commit_file_diff", {
    workspacePath,
    commitHash,
    relativePath,
  });
}

// Phase 3: LSP
export function lspStart(
  workspacePath: string,
  customServerPath: string | null = null
): Promise<LspStatusInfo> {
  return invoke<LspStatusInfo>("lsp_start", { workspacePath, customServerPath });
}

export function lspStop(): Promise<void> {
  return invoke<void>("lsp_stop");
}

export function lspStatus(): Promise<LspStatusInfo> {
  return invoke<LspStatusInfo>("lsp_status");
}

export function lspDidOpen(filePath: string, content: string): Promise<void> {
  return invoke<void>("lsp_did_open", { filePath, content });
}

export function lspDidChange(
  filePath: string,
  version: number,
  content: string
): Promise<void> {
  return invoke<void>("lsp_did_change", { filePath, version, content });
}

export function lspDidSave(filePath: string, content: string): Promise<void> {
  return invoke<void>("lsp_did_save", { filePath, content });
}

export function lspDidClose(filePath: string): Promise<void> {
  return invoke<void>("lsp_did_close", { filePath });
}

export function lspCompletion(
  workspacePath: string,
  filePath: string,
  content: string,
  line: number,
  column: number
): Promise<LspCompletionItem[]> {
  return invoke<LspCompletionItem[]>("lsp_completion", {
    workspacePath,
    filePath,
    content,
    line,
    column,
  });
}

export function lspDefinition(
  workspacePath: string,
  filePath: string,
  content: string,
  line: number,
  column: number
): Promise<LspLocation[]> {
  return invoke<LspLocation[]>("lsp_definition", {
    workspacePath,
    filePath,
    content,
    line,
    column,
  });
}

export function lspHover(
  workspacePath: string,
  filePath: string,
  content: string,
  line: number,
  column: number
): Promise<LspHover | null> {
  return invoke<LspHover | null>("lsp_hover", {
    workspacePath,
    filePath,
    content,
    line,
    column,
  });
}

export function lspResolveImports(
  workspacePath: string,
  filePath: string,
  content: string,
  symbol: string
): Promise<ImportCandidate[]> {
  return invoke<ImportCandidate[]>("lsp_resolve_imports", {
    workspacePath,
    filePath,
    content,
    symbol,
  });
}

export function onLspDiagnostics(
  handler: (event: LspDiagnosticsEvent) => void
): Promise<UnlistenFn> {
  return listen<LspDiagnosticsEvent>("lsp-diagnostics", (e) => handler(e.payload));
}

export function onLspStatus(
  handler: (event: LspStatusInfo) => void
): Promise<UnlistenFn> {
  return listen<LspStatusInfo>("lsp-status", (e) => handler(e.payload));
}

export function onLspProgress(
  handler: (event: LspProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<LspProgressEvent>("lsp-progress", (e) => handler(e.payload));
}

// Phase 4: JDWP Debugger
export function debugStartKotlin(
  workspacePath: string,
  targetId: string | null,
  activeFile: string | null,
  breakpoints: BreakpointSpec[]
): Promise<void> {
  return invoke<void>("debug_start_kotlin", {
    workspacePath,
    targetId,
    activeFile,
    breakpoints,
  });
}

export function debugAttachJdwp(
  workspacePath: string,
  host: string,
  port: number,
  breakpoints: BreakpointSpec[]
): Promise<void> {
  return invoke<void>("debug_attach_jdwp", {
    workspacePath,
    host,
    port,
    breakpoints,
  });
}

export function debugSetBreakpoints(breakpoints: BreakpointSpec[]): Promise<void> {
  return invoke<void>("debug_set_breakpoints", { breakpoints });
}

export function debugContinue(): Promise<void> {
  return invoke<void>("debug_continue");
}

export function debugStepOver(): Promise<void> {
  return invoke<void>("debug_step_over");
}

export function debugStepInto(): Promise<void> {
  return invoke<void>("debug_step_into");
}

export function debugStepOut(): Promise<void> {
  return invoke<void>("debug_step_out");
}

export function debugStop(): Promise<void> {
  return invoke<void>("debug_stop");
}

export function debugGetFrameVariables(
  threadId: number,
  frameId: number
): Promise<DebugVariable[]> {
  return invoke<DebugVariable[]>("debug_get_frame_variables", {
    threadId,
    frameId,
  });
}

export function debugGetObjectFields(objectId: number): Promise<DebugVariable[]> {
  return invoke<DebugVariable[]>("debug_get_object_fields", { objectId });
}

export function onDebugStopped(
  handler: (event: DebugStoppedEvent) => void
): Promise<UnlistenFn> {
  return listen<DebugStoppedEvent>("debug-stopped", (e) => handler(e.payload));
}

export function onDebugState(
  handler: (event: DebugStateEvent) => void
): Promise<UnlistenFn> {
  return listen<DebugStateEvent>("debug-state", (e) => handler(e.payload));
}

// Session & Recent History
export function loadSessionState(): Promise<SessionState> {
  return invoke<SessionState>("load_session_state");
}

export function saveSessionState(
  workspacePath: string | null,
  openTabs: SavedTab[],
  activeTabPath: string | null,
  expandedDirs: string[]
): Promise<void> {
  return invoke<void>("save_session_state", {
    workspacePath,
    openTabs,
    activeTabPath,
    expandedDirs,
  });
}

export function recordRecentProject(path: string): Promise<SessionState> {
  return invoke<SessionState>("record_recent_project", { path });
}

export function recordRecentFile(path: string): Promise<SessionState> {
  return invoke<SessionState>("record_recent_file", { path });
}

export function clearRecentHistory(): Promise<SessionState> {
  return invoke<SessionState>("clear_recent_history");
}

// Plugin System (kestrel.plugin/v1)
export async function pickPluginFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "选择包含 plugin.json 的插件目录",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export function listPlugins(workspacePath: string | null): Promise<LoadedPlugin[]> {
  return invoke<LoadedPlugin[]>("list_plugins", { workspacePath });
}

export function setPluginEnabled(pluginId: string, enabled: boolean): Promise<void> {
  return invoke<void>("set_plugin_enabled", { pluginId, enabled });
}

export function createPluginTemplate(name: string): Promise<LoadedPlugin> {
  return invoke<LoadedPlugin>("create_plugin_template", { name });
}

export function installPluginFromDir(sourceDir: string): Promise<LoadedPlugin> {
  return invoke<LoadedPlugin>("install_plugin_from_dir", { sourceDir });
}

export function uninstallPlugin(pluginId: string): Promise<void> {
  return invoke<void>("uninstall_plugin", { pluginId });
}

export function runStdioPluginCommand(
  pluginId: string,
  workspacePath: string | null,
  commandId: string,
  payload: unknown
): Promise<StdioPluginResponse> {
  return invoke<StdioPluginResponse>("run_stdio_plugin_command", {
    pluginId,
    workspacePath,
    commandId,
    payload,
  });
}

export function getPluginsDir(): Promise<string> {
  return invoke<string>("get_plugins_dir");
}

export function getPluginProtocolDocPath(): Promise<string | null> {
  return invoke<string | null>("get_plugin_protocol_doc_path");
}
