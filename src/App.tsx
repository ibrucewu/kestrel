import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { TitleBar } from "./components/TitleBar";
import { ActivityRail } from "./components/ActivityRail";
import { FileTree } from "./components/FileTree";
import { SearchPanel } from "./components/SearchPanel";
import { OutlinePanel } from "./components/OutlinePanel";
import { GitPanel } from "./components/GitPanel";
import { DebugPanel } from "./components/DebugPanel";
import { PluginsPanel } from "./components/PluginsPanel";
import { DiffModal } from "./components/DiffModal";
import { SettingsModal } from "./components/SettingsModal";
import { AboutModal } from "./components/AboutModal";
import {
  ConfirmModal,
  type ConfirmDialogState,
} from "./components/ConfirmModal";
import { TabBar } from "./components/TabBar";
import { EditorPane } from "./components/EditorPane";
import { WelcomeView } from "./components/WelcomeView";
import { SplashScreen } from "./components/SplashScreen";
import { BottomPanel } from "./components/BottomPanel";
import { StatusBar } from "./components/StatusBar";
import { SplitResizer } from "./components/SplitResizer";
import { QuickOpenModal } from "./components/QuickOpenModal";
import {
  CommandPaletteModal,
  type PaletteCommand,
} from "./components/CommandPaletteModal";
import { pluginHost, type PluginHostSnapshot } from "./lib/pluginHost";
import {
  DEFAULT_IDE_SETTINGS,
  type BackgroundProgressTask,
  type BottomTab,
  type BreakpointSpec,
  type BuildDiagnostic,
  type DebugStackFrame,
  type DebugVariable,
  type DocumentSymbol,
  type FileEntry,
  type FileGitDiff,
  type GitCommitFile,
  type GitCommitSummary,
  type GitFileChange,
  type GitStatusSummary,
  type GutterDiffMark,
  type IdeSettings,
  type LspDiagnostic,
  type LspStatusInfo,
  type OpenTab,
  type ParseOutlineResult,
  type PendingEditorOp,
  type PendingJump,
  type RunLogEntry,
  type RunTarget,
  type SavedTab,
  type SettingsSection,
  type SidebarTab,
  type ThemeMode,
  type ToastMessage,
  type WorkspaceSession,
} from "./types/ide";
import {
  clearRecentHistory,
  createEntry,
  createPluginTemplate,
  debugAttachJdwp,
  debugContinue,
  debugGetFrameVariables,
  debugSetBreakpoints,
  debugStartKotlin,
  debugStepInto,
  debugStepOut,
  debugStepOver,
  debugStop,
  deleteEntry,
  detectProjectTargets,
  getCommitFileDiff,
  getFileGitDiff,
  getGitStatus,
  getPluginProtocolDocPath,
  getSampleProjectPath,
  gitCommit,
  gitDiscardFile,
  gitStageFile,
  gitUnstageFile,
  installPluginFromDir,
  loadSessionState,
  lspDidChange,
  lspDidClose,
  lspDidOpen,
  lspDidSave,
  lspStart,
  lspStop,
  onDebugState,
  onDebugStopped,
  onLspDiagnostics,
  onLspProgress,
  onLspStatus,
  confirmExit,
  onExitRequested,
  onMenuAction,
  onWindowCloseRequested,
  onRunnerFinished,
  onRunnerOutput,
  parseKotlinOutline,
  pickNewFilePath,
  pickPluginFolder,
  pickSingleFile,
  pickWorkspaceFolder,
  readDirEntries,
  readFileContent,
  rebuildAppMenu,
  recordRecentFile,
  recordRecentProject,
  renameEntry,
  runTarget,
  saveSessionState,
  setPluginEnabled,
  stopRun,
  uninstallPlugin,
  writeFileContent,
} from "./lib/tauri";
import {
  getBaseName,
  getFileExtension,
  isKotlinFile,
  isVirtualPath,
} from "./lib/kotlinLang";
import { getMessages } from "./lib/i18n";

const SETTINGS_STORAGE_KEY = "kestrel-settings";
const LEGACY_THEME_KEY = "kestrel-theme";

function loadInitialSettings(): IdeSettings {
  try {
    const raw = window.localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (raw) {
      return { ...DEFAULT_IDE_SETTINGS, ...JSON.parse(raw) };
    }
    const legacyTheme = window.localStorage.getItem(LEGACY_THEME_KEY);
    if (legacyTheme === "light" || legacyTheme === "dark") {
      return { ...DEFAULT_IDE_SETTINGS, themePreference: legacyTheme };
    }
  } catch {
    // ignore storage errors
  }
  return DEFAULT_IDE_SETTINGS;
}

function getSystemDark(): boolean {
  try {
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  } catch {
    return true;
  }
}

export const App: React.FC = () => {
  const [settings, setSettings] = useState<IdeSettings>(loadInitialSettings);
  const [systemDark, setSystemDark] = useState<boolean>(getSystemDark);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSection, setSettingsSection] = useState<SettingsSection>("appearance");
  const [aboutMode, setAboutMode] = useState<"about" | "shortcuts" | null>(null);

  const [workspacePath, setWorkspacePath] = useState<string | null>(null);
  const [samplePath, setSamplePath] = useState<string | null>(null);
  const [treeCache, setTreeCache] = useState<Record<string, FileEntry[]>>({});
  const [expandedDirs, setExpandedDirs] = useState<Set<string>>(() => new Set());

  const [tabs, setTabs] = useState<OpenTab[]>([]);
  const [activeTabPath, setActiveTabPath] = useState<string | null>(null);
  const [outline, setOutline] = useState<ParseOutlineResult | null>(null);
  const [pendingJump, setPendingJump] = useState<PendingJump | null>(null);

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [sidebarTab, setSidebarTab] = useState<SidebarTab>("files");
  const [sidebarWidth, setSidebarWidth] = useState(264);
  const [searchFocusTrigger, setSearchFocusTrigger] = useState(0);

  const [bottomOpen, setBottomOpen] = useState(false);
  const [bottomTab, setBottomTab] = useState<BottomTab>("output");
  const [bottomHeight, setBottomHeight] = useState(235);

  const [targets, setTargets] = useState<RunTarget[]>([]);
  const [selectedTargetId, setSelectedTargetId] = useState<string | null>(null);
  const [isRunning, setIsRunning] = useState(false);
  const [runLogs, setRunLogs] = useState<RunLogEntry[]>([]);
  const [lastRunStatus, setLastRunStatus] = useState<{
    success: boolean;
    exitCode: number;
    durationMs: number;
  } | null>(null);
  const [diagnostics, setDiagnostics] = useState<BuildDiagnostic[]>([]);

  const [gitStatus, setGitStatus] = useState<GitStatusSummary | null>(null);
  const [gitGutterMarks, setGitGutterMarks] = useState<GutterDiffMark[]>([]);
  const [activeDiff, setActiveDiff] = useState<FileGitDiff | null>(null);
  const [activeDiffSubtitle, setActiveDiffSubtitle] = useState<string | undefined>(undefined);

  const [lspStatusInfo, setLspStatusInfo] = useState<LspStatusInfo | null>(null);
  const [lspDiagMap, setLspDiagMap] = useState<Record<string, LspDiagnostic[]>>({});

  const [breakpointsByFile, setBreakpointsByFile] = useState<Record<string, number[]>>({});
  const [debugState, setDebugState] = useState<string>("stopped");
  const [debugMessage, setDebugMessage] = useState<string>("");
  const [debugFrames, setDebugFrames] = useState<DebugStackFrame[]>([]);
  const [selectedFrameId, setSelectedFrameId] = useState<number | null>(null);
  const [debugVars, setDebugVars] = useState<DebugVariable[]>([]);
  const [debugExecLoc, setDebugExecLoc] = useState<{ file: string; line: number } | null>(null);

  const [quickOpenVisible, setQuickOpenVisible] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [recentProjects, setRecentProjects] = useState<string[]>([]);
  const [recentFiles, setRecentFiles] = useState<string[]>([]);
  const [sessionReady, setSessionReady] = useState(false);
  const [bootMessage, setBootMessage] = useState<string>(() =>
    getMessages(loadInitialSettings().language).bootLoadingSession
  );
  const [bootProgress, setBootProgress] = useState(15);
  const [lspProgressMap, setLspProgressMap] = useState<
    Record<string, BackgroundProgressTask>
  >({});
  const [isReloadingPlugins, setIsReloadingPlugins] = useState(false);
  const [pluginSnap, setPluginSnap] = useState<PluginHostSnapshot>(() =>
    pluginHost.getSnapshot()
  );
  const [pendingEditorOp, setPendingEditorOp] = useState<PendingEditorOp | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const [confirmDialog, setConfirmDialog] = useState<ConfirmDialogState | null>(null);
  const [focusNonce, setFocusNonce] = useState(0);

  const toastIdRef = useRef(0);
  const toastTimerRef = useRef<number | null>(null);
  const jumpNonceRef = useRef(0);
  const editorOpNonceRef = useRef(0);
  const outlineTimerRef = useRef<number | null>(null);
  const lspChangeTimerRef = useRef<number | null>(null);
  const autoSaveTimerRef = useRef<number | null>(null);
  const sessionSaveTimerRef = useRef<number | null>(null);
  const hasRestoredSessionRef = useRef(false);
  const workspaceSessionsRef = useRef<Record<string, WorkspaceSession>>({});
  const docVersionRef = useRef<Record<string, number>>({});
  const latestPreviewReqRef = useRef(0);
  const logIdRef = useRef(0);
  const activeRunIdRef = useRef<number | null>(null);
  const tabsRef = useRef<OpenTab[]>([]);
  tabsRef.current = tabs;
  const liveContentGetterRef = useRef<((path: string) => string | null) | null>(null);
  const workspacePathRef = useRef<string | null>(workspacePath);
  workspacePathRef.current = workspacePath;
  const activeTabPathRef = useRef<string | null>(activeTabPath);
  activeTabPathRef.current = activeTabPath;
  const langRef = useRef(settings.language);
  langRef.current = settings.language;

  const updateSettings = useCallback((patch: Partial<IdeSettings>) => {
    setSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  // Listen to macOS system dark/light preference changes
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  const effectiveTheme: ThemeMode =
    settings.themePreference === "system"
      ? systemDark
        ? "dark"
        : "light"
      : settings.themePreference;

  // Apply theme, accent color, persist settings & rebuild native menu language
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", effectiveTheme);
    document.documentElement.setAttribute("data-accent", settings.accentColor);
    try {
      window.localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // ignore
    }
  }, [effectiveTheme, settings]);

  useEffect(() => {
    void rebuildAppMenu(settings.language).catch(() => {});
  }, [settings.language]);

  const editorSettingsProp = useMemo(
    () => ({
      fontSize: settings.fontSize,
      lineHeight: settings.lineHeight,
      tabSize: settings.tabSize,
      wordWrap: settings.wordWrap,
      fontLigatures: settings.fontLigatures,
    }),
    [
      settings.fontSize,
      settings.lineHeight,
      settings.tabSize,
      settings.wordWrap,
      settings.fontLigatures,
    ]
  );

  const syncOpenTabsToLsp = useCallback(() => {
    for (const t of tabsRef.current) {
      if (isKotlinFile(t.extension) && !t.isBinary && !isVirtualPath(t.path)) {
        docVersionRef.current[t.path] = 1;
        void lspDidOpen(t.path, t.content).catch(() => {});
      }
    }
  }, []);

  const requestEditorFocus = useCallback(() => {
    setFocusNonce((n) => n + 1);
  }, []);

  const showToast = useCallback((kind: ToastMessage["kind"], text: string) => {
    const id = ++toastIdRef.current;
    setToast({ id, kind, text });
    if (toastTimerRef.current) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast((curr) => (curr?.id === id ? null : curr));
    }, 2600);
  }, []);

  // Bilingual copy for confirmation dialogs (follows the UI language setting)
  const ct = useCallback(
    (zh: string, en: string) => (langRef.current === "en-US" ? en : zh),
    []
  );

  useEffect(() => {
    getSampleProjectPath()
      .then((found) => setSamplePath(found))
      .catch(() => setSamplePath(null));
  }, []);

  const allBreakpoints = useMemo<BreakpointSpec[]>(() => {
    const list: BreakpointSpec[] = [];
    for (const [file, lines] of Object.entries(breakpointsByFile)) {
      for (const line of lines) {
        list.push({ file, line });
      }
    }
    return list.sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line);
  }, [breakpointsByFile]);

  const workspaceName = useMemo(
    () => (workspacePath ? getBaseName(workspacePath) : null),
    [workspacePath]
  );

  const activeTab = useMemo(
    () => tabs.find((t) => t.path === activeTabPath) ?? null,
    [tabs, activeTabPath]
  );

  const activeIsKotlin = activeTab ? isKotlinFile(activeTab.extension) : false;
  const openTabPaths = useMemo(() => tabs.map((t) => t.path), [tabs]);
  const allLspDiagnostics = useMemo(
    () => Object.values(lspDiagMap).flat(),
    [lspDiagMap]
  );

  const activeEditorDiagnostics = useMemo<LspDiagnostic[]>(() => {
    if (!activeTab) return [];
    const items: LspDiagnostic[] = [...(lspDiagMap[activeTab.path] ?? [])];
    for (const d of diagnostics) {
      if (d.file === activeTab.path) {
        items.push({
          file: d.file,
          line: d.line,
          column: d.column,
          end_line: d.line,
          end_column: d.column + 1,
          severity: d.severity,
          message: d.message,
          source: "kotlinc",
        });
      }
    }
    if (activeIsKotlin && outline?.has_syntax_errors && items.length === 0) {
      for (const line of outline.error_lines) {
        items.push({
          file: activeTab.path,
          line,
          column: 1,
          end_line: line,
          end_column: 2,
          severity: "error",
          message: "Kotlin 语法错误",
          source: "tree-sitter",
        });
      }
    }
    return items;
  }, [activeTab, lspDiagMap, diagnostics, activeIsKotlin, outline]);

  const gitChangeCount = useMemo(() => {
    if (!gitStatus?.is_repo) return 0;
    return (
      gitStatus.staged.length +
      gitStatus.unstaged.length +
      gitStatus.untracked.length
    );
  }, [gitStatus]);

  const refreshGitStatus = useCallback(async (ws: string | null) => {
    if (!ws) {
      setGitStatus(null);
      return;
    }
    try {
      const summary = await getGitStatus(ws);
      setGitStatus(summary);
    } catch {
      setGitStatus(null);
    }
  }, []);

  const refreshActiveGitGutter = useCallback(
    async (ws: string | null, filePath: string | null, isRepo: boolean) => {
      if (!ws || !filePath || !isRepo || isVirtualPath(filePath)) {
        setGitGutterMarks([]);
        return;
      }
      try {
        const diff = await getFileGitDiff(ws, filePath);
        setGitGutterMarks(diff.gutter_marks);
      } catch {
        setGitGutterMarks([]);
      }
    },
    []
  );

  useEffect(() => {
    void refreshActiveGitGutter(
      workspacePath,
      activeTabPath,
      Boolean(gitStatus?.is_repo)
    );
  }, [workspacePath, activeTabPath, gitStatus?.is_repo, refreshActiveGitGutter]);

  useEffect(() => {
    if (!workspacePath) {
      setTargets([]);
      setSelectedTargetId(null);
      return;
    }
    detectProjectTargets(workspacePath, activeTabPath)
      .then((info) => {
        setTargets(info.targets);
        setSelectedTargetId((curr) => {
          if (curr && info.targets.some((t) => t.id === curr)) return curr;
          return info.default_target_id ?? info.targets[0]?.id ?? null;
        });
      })
      .catch(() => setTargets([]));
  }, [workspacePath, activeTabPath]);

  const loadDirectory = useCallback(
    async (dirPath: string): Promise<FileEntry[]> => {
      try {
        const entries = await readDirEntries(dirPath);
        setTreeCache((prev) => ({ ...prev, [dirPath]: entries }));
        return entries;
      } catch (err) {
        showToast("error", `读取目录失败：${String(err)}`);
        return [];
      }
    },
    [showToast]
  );

  const openWorkspace = useCallback(
    async (
      targetPath: string,
      autoExpandKotlinSrc = false,
      restore?: {
        openTabs: SavedTab[];
        activeTabPath: string | null;
        expandedDirs: string[];
      }
    ) => {
      const effectiveRestore =
        restore ??
        (!autoExpandKotlinSrc
          ? (() => {
              const saved = workspaceSessionsRef.current[targetPath];
              return saved
                ? {
                    openTabs: saved.open_tabs,
                    activeTabPath: saved.active_tab_path,
                    expandedDirs: saved.expanded_dirs,
                  }
                : undefined;
            })()
          : undefined);

      setWorkspacePath(targetPath);
      setTreeCache({});
      const nextExpanded = new Set<string>([targetPath]);
      setTabs([]);
      setActiveTabPath(null);
      setOutline(null);
      setRunLogs([]);
      setDiagnostics([]);
      setLspDiagMap({});
      setLastRunStatus(null);
      setGitGutterMarks([]);
      setBreakpointsByFile({});
      setLspProgressMap({});
      setDebugFrames([]);
      setDebugVars([]);
      setDebugExecLoc(null);
      setSidebarOpen(true);
      setSidebarTab("files");

      void recordRecentProject(targetPath)
        .then((s) => {
          setRecentProjects(s.recent_projects);
          setRecentFiles(s.recent_files);
          void rebuildAppMenu(langRef.current).catch(() => {});
        })
        .catch(() => {});

      void refreshGitStatus(targetPath);
      void lspStart(targetPath, null)
        .then((info) => {
          setLspStatusInfo(info);
          if (info.mode === "external") {
            syncOpenTabsToLsp();
          }
        })
        .catch(() => {});

      const rootEntries = await loadDirectory(targetPath);

      if (effectiveRestore) {
        for (const dir of effectiveRestore.expandedDirs) {
          if (dir && dir !== targetPath && dir.startsWith(targetPath)) {
            nextExpanded.add(dir);
            void loadDirectory(dir);
          }
        }
        setExpandedDirs(nextExpanded);

        const loadedTabs: OpenTab[] = [];
        for (const savedTab of effectiveRestore.openTabs) {
          try {
            const loaded = await readFileContent(savedTab.path);
            const name = getBaseName(savedTab.path);
            const ext = getFileExtension(name);
            loadedTabs.push({
              path: savedTab.path,
              name,
              extension: ext,
              content: loaded.content,
              savedContent: loaded.content,
              isDirty: false,
              isPreview: Boolean(savedTab.is_preview),
              isBinary: loaded.is_binary,
              isReadOnly: loaded.is_readonly,
              libraryLabel: loaded.library_label,
              cursorLine: Math.max(1, savedTab.cursor_line || 1),
              cursorCol: Math.max(1, savedTab.cursor_col || 1),
            });
          } catch {
            // Skip files removed from disk
          }
        }
        if (loadedTabs.length > 0) {
          setTabs(loadedTabs);
          const nextActive =
            effectiveRestore.activeTabPath &&
            loadedTabs.some((t) => t.path === effectiveRestore.activeTabPath)
              ? effectiveRestore.activeTabPath
              : loadedTabs[0].path;
          setActiveTabPath(nextActive);
          const activeSaved = loadedTabs.find((t) => t.path === nextActive);
          if (
            activeSaved &&
            (activeSaved.cursorLine > 1 || activeSaved.cursorCol > 1)
          ) {
            setPendingJump({
              path: activeSaved.path,
              line: activeSaved.cursorLine,
              col: activeSaved.cursorCol,
              nonce: ++jumpNonceRef.current,
            });
          }
          for (const t of loadedTabs) {
            if (isKotlinFile(t.extension) && !t.isBinary && !isVirtualPath(t.path)) {
              docVersionRef.current[t.path] = 1;
              void lspDidOpen(t.path, t.content).catch(() => {});
            }
          }
        }
        return;
      }

      if (autoExpandKotlinSrc) {
        let currentEntries = rootEntries;
        let mainFile: FileEntry | null = null;
        for (let depth = 0; depth < 7; depth++) {
          const preferredDir =
            currentEntries.find(
              (e) =>
                e.is_dir &&
                ["src", "main", "kotlin", "com", "kestrel", "demo"].includes(e.name)
            ) ?? currentEntries.find((e) => e.is_dir);

          if (!preferredDir) break;
          nextExpanded.add(preferredDir.path);
          currentEntries = await loadDirectory(preferredDir.path);
          const candidateMain = currentEntries.find(
            (e) => !e.is_dir && e.name === "Main.kt"
          );
          if (candidateMain) {
            mainFile = candidateMain;
            break;
          }
        }
        setExpandedDirs(nextExpanded);

        if (mainFile) {
          try {
            const loaded = await readFileContent(mainFile.path);
            const tab: OpenTab = {
              path: mainFile.path,
              name: mainFile.name,
              extension: mainFile.extension,
              content: loaded.content,
              savedContent: loaded.content,
              isDirty: false,
              isPreview: false,
              isBinary: loaded.is_binary,
              isReadOnly: loaded.is_readonly,
              libraryLabel: loaded.library_label,
              cursorLine: 1,
              cursorCol: 1,
            };
            setTabs([tab]);
            setActiveTabPath(tab.path);
            docVersionRef.current[tab.path] = 1;
            void lspDidOpen(tab.path, tab.content).catch(() => {});
          } catch (err) {
            showToast("error", `打开示例文件失败：${String(err)}`);
          }
        }
      } else {
        setExpandedDirs(nextExpanded);
      }
    },
    [loadDirectory, refreshGitStatus, syncOpenTabsToLsp, showToast]
  );

  const handleOpenFolder = useCallback(async () => {
    try {
      const selected = await pickWorkspaceFolder();
      if (selected) {
        await openWorkspace(selected, false);
      }
    } catch (err) {
      showToast("error", `打开目录失败：${String(err)}`);
    }
  }, [openWorkspace, showToast]);

  const handleOpenSample = useCallback(async () => {
    if (!samplePath) {
      showToast("error", "未找到内置示例项目 sample-kotlin-project");
      return;
    }
    await openWorkspace(samplePath, true);
  }, [samplePath, openWorkspace, showToast]);

  const handleToggleDir = useCallback(
    async (dirPath: string) => {
      const isExpanded = expandedDirs.has(dirPath);
      if (isExpanded) {
        setExpandedDirs((prev) => {
          const next = new Set(prev);
          next.delete(dirPath);
          return next;
        });
      } else {
        if (!treeCache[dirPath]) {
          await loadDirectory(dirPath);
        }
        setExpandedDirs((prev) => {
          const next = new Set(prev);
          next.add(dirPath);
          return next;
        });
      }
    },
    [expandedDirs, treeCache, loadDirectory]
  );

  const handleOpenFile = useCallback(
    async (
      entry: FileEntry,
      options?: { preview?: boolean; focusEditor?: boolean }
    ) => {
      if (entry.is_dir) return;
      const preview = options?.preview ?? false;
      const focusEditor = options?.focusEditor ?? !preview;

      const existing = tabs.find((t) => t.path === entry.path);
      if (existing) {
        setActiveTabPath(existing.path);
        if (!preview && existing.isPreview) {
          setTabs((prev) =>
            prev.map((t) =>
              t.path === entry.path ? { ...t, isPreview: false } : t
            )
          );
        }
        if (focusEditor) requestEditorFocus();
        return;
      }

      const reqId = preview ? ++latestPreviewReqRef.current : 0;
      try {
        const result = await readFileContent(entry.path);
        if (preview && reqId !== latestPreviewReqRef.current) return;
        const ext = entry.extension ?? getFileExtension(entry.name);
        const newTab: OpenTab = {
          path: entry.path,
          name: entry.name,
          extension: ext,
          content: result.content,
          savedContent: result.content,
          isDirty: false,
          isPreview: preview,
          isBinary: result.is_binary,
          isReadOnly: result.is_readonly,
          libraryLabel: result.library_label,
          cursorLine: 1,
          cursorCol: 1,
        };
        setTabs((prev) => {
          const alreadyOpen = prev.findIndex((t) => t.path === entry.path);
          if (alreadyOpen !== -1) {
            if (!preview && prev[alreadyOpen].isPreview) {
              return prev.map((t, idx) =>
                idx === alreadyOpen ? { ...t, isPreview: false } : t
              );
            }
            return prev;
          }
          if (preview) {
            const previewIdx = prev.findIndex((t) => t.isPreview && !t.isDirty);
            if (previewIdx !== -1) {
              const replacedPath = prev[previewIdx].path;
              void lspDidClose(replacedPath).catch(() => {});
              return prev.map((t, idx) => (idx === previewIdx ? newTab : t));
            }
          }
          return [...prev, newTab];
        });
        setActiveTabPath(newTab.path);
        if (isKotlinFile(ext) && !result.is_binary && !isVirtualPath(newTab.path)) {
          docVersionRef.current[newTab.path] = 1;
          void lspDidOpen(newTab.path, result.content).catch(() => {});
        }
        if (!isVirtualPath(newTab.path) && !result.is_readonly) {
          void recordRecentFile(newTab.path)
            .then((s) => {
              setRecentProjects(s.recent_projects);
              setRecentFiles(s.recent_files);
              void rebuildAppMenu(langRef.current).catch(() => {});
            })
            .catch(() => {});
        }
        if (focusEditor) requestEditorFocus();
      } catch (err) {
        showToast("error", `读取文件失败：${String(err)}`);
      }
    },
    [tabs, showToast, requestEditorFocus]
  );

  const handleOpenSingleFile = useCallback(async () => {
    try {
      const selected = await pickSingleFile();
      if (selected) {
        const name = getBaseName(selected);
        await handleOpenFile(
          {
            name,
            path: selected,
            is_dir: false,
            extension: getFileExtension(name),
            size: 0,
            has_children: false,
          },
          { preview: false, focusEditor: true }
        );
      }
    } catch (err) {
      showToast("error", `打开文件失败：${String(err)}`);
    }
  }, [handleOpenFile, showToast]);

  const handleNewFile = useCallback(async () => {
    try {
      const targetPath = await pickNewFilePath(workspacePath);
      if (!targetPath) return;
      await writeFileContent(targetPath, "");
      const name = getBaseName(targetPath);
      const parentDir = targetPath.slice(0, targetPath.lastIndexOf("/"));
      if (workspacePath && parentDir.startsWith(workspacePath)) {
        await loadDirectory(parentDir);
      }
      await handleOpenFile(
        {
          name,
          path: targetPath,
          is_dir: false,
          extension: getFileExtension(name),
          size: 0,
          has_children: false,
        },
        { preview: false, focusEditor: true }
      );
      showToast("success", `已创建 ${name}`);
    } catch (err) {
      showToast("error", `新建文件失败：${String(err)}`);
    }
  }, [workspacePath, loadDirectory, handleOpenFile, showToast]);

  const openFileAtLocation = useCallback(
    async (filePath: string, line: number, col: number, preview = false) => {
      const name = getBaseName(filePath);
      await handleOpenFile(
        {
          name,
          path: filePath,
          is_dir: false,
          extension: getFileExtension(name),
          size: 0,
          has_children: false,
        },
        { preview, focusEditor: !preview }
      );
      setPendingJump({
        path: filePath,
        line,
        col,
        nonce: ++jumpNonceRef.current,
      });
    },
    [handleOpenFile]
  );

  const openFileAtLocationRef = useRef(openFileAtLocation);
  openFileAtLocationRef.current = openFileAtLocation;

  const handlePinTab = useCallback(
    (path: string) => {
      setTabs((prev) =>
        prev.map((t) => (t.path === path ? { ...t, isPreview: false } : t))
      );
      requestEditorFocus();
    },
    [requestEditorFocus]
  );

  const handleSaveTab = useCallback(
    async (path: string): Promise<boolean> => {
      const target = tabsRef.current.find((t) => t.path === path);
      if (!target || target.isBinary) return false;
      if (target.isReadOnly) {
        showToast("info", "外部库源码为只读文件，无法保存修改");
        return false;
      }
      const liveContent = liveContentGetterRef.current?.(path) ?? target.content;
      try {
        await writeFileContent(target.path, liveContent);
        setTabs((prev) =>
          prev.map((t) =>
            t.path === path
              ? { ...t, content: liveContent, savedContent: liveContent, isDirty: false }
              : t
          )
        );
        if (isKotlinFile(target.extension)) {
          void lspDidSave(target.path, liveContent).catch(() => {});
        }
        pluginHost.notifyDidSave({
          path: target.path,
          name: target.name,
          extension: target.extension,
          content: liveContent,
          cursorLine: target.cursorLine,
          cursorCol: target.cursorCol,
          isReadOnly: target.isReadOnly,
        });
        void refreshGitStatus(workspacePath);
        if (gitStatus?.is_repo) {
          void refreshActiveGitGutter(workspacePath, target.path, true);
        }
        showToast("success", `已保存 ${target.name}`);
        return true;
      } catch (err) {
        showToast("error", `保存失败：${String(err)}`);
        return false;
      }
    },
    [workspacePath, gitStatus?.is_repo, refreshGitStatus, refreshActiveGitGutter, showToast]
  );

  const handleSaveAllTabs = useCallback(async (): Promise<boolean> => {
    const dirtyTabs = tabsRef.current.filter((t) => t.isDirty && !t.isReadOnly && !t.isBinary);
    let allSaved = true;
    for (const tab of dirtyTabs) {
      if (!(await handleSaveTab(tab.path))) allSaved = false;
    }
    if (dirtyTabs.length === 0) {
      showToast("info", "所有文件均已保存");
    }
    return allSaved;
  }, [handleSaveTab, showToast]);

  const closeTabNow = useCallback((path: string) => {
    void lspDidClose(path).catch(() => {});
    setTabs((prev) => {
      const idx = prev.findIndex((t) => t.path === path);
      if (idx === -1) return prev;
      const next = prev.filter((t) => t.path !== path);
      setActiveTabPath((curr) => {
        if (curr !== path) return curr;
        if (next.length === 0) return null;
        return next[Math.max(0, idx - 1)].path;
      });
      return next;
    });
  }, []);

  const handleCloseTab = useCallback(
    (path: string) => {
      const tab = tabsRef.current.find((t) => t.path === path);
      if (tab?.isDirty && !tab.isReadOnly && !tab.isBinary) {
        setConfirmDialog({
          title: ct(
            `要保存对「${tab.name}」的更改吗？`,
            `Save changes to "${tab.name}"?`
          ),
          message: ct(
            "该文件有未保存的修改，关闭后修改将丢失。",
            "This file has unsaved changes that will be lost if you close it."
          ),
          actions: [
            {
              label: ct("取消", "Cancel"),
              kind: "default",
              onClick: () => setConfirmDialog(null),
            },
            {
              label: ct("不保存", "Don't Save"),
              kind: "danger",
              onClick: () => {
                setConfirmDialog(null);
                closeTabNow(path);
              },
            },
            {
              label: ct("保存", "Save"),
              kind: "primary",
              onClick: async () => {
                if (await handleSaveTab(path)) {
                  setConfirmDialog(null);
                  closeTabNow(path);
                }
              },
            },
          ],
        });
        return;
      }
      closeTabNow(path);
    },
    [closeTabNow, handleSaveTab, ct]
  );

  const closeAllTabsNow = useCallback(() => {
    for (const t of tabsRef.current) {
      void lspDidClose(t.path).catch(() => {});
    }
    setTabs([]);
    setActiveTabPath(null);
    setOutline(null);
  }, []);

  // Guard shared by "close all tabs" and "close workspace": when dirty tabs
  // exist, ask first; `proceed` runs only after save-all or discard.
  const guardDirtyTabs = useCallback(
    (proceed: () => void) => {
      const dirtyTabs = tabsRef.current.filter(
        (t) => t.isDirty && !t.isReadOnly && !t.isBinary
      );
      if (dirtyTabs.length === 0) {
        proceed();
        return;
      }
      const names = dirtyTabs.map((t) => t.name).join("、");
      setConfirmDialog({
        title: ct(
          `有 ${dirtyTabs.length} 个文件尚未保存`,
          `${dirtyTabs.length} file(s) have unsaved changes`
        ),
        message: ct(
          `${names}\n关闭后这些修改将丢失。`,
          `${names}\nThese changes will be lost if you close them.`
        ),
        actions: [
          {
            label: ct("取消", "Cancel"),
            kind: "default",
            onClick: () => setConfirmDialog(null),
          },
          {
            label: ct("不保存", "Don't Save"),
            kind: "danger",
            onClick: () => {
              setConfirmDialog(null);
              proceed();
            },
          },
          {
            label: ct("全部保存", "Save All"),
            kind: "primary",
            onClick: async () => {
              if (await handleSaveAllTabs()) {
                setConfirmDialog(null);
                proceed();
              }
            },
          },
        ],
      });
    },
    [handleSaveAllTabs, ct]
  );

  const handleCloseAllTabs = useCallback(() => {
    guardDirtyTabs(closeAllTabsNow);
  }, [guardDirtyTabs, closeAllTabsNow]);

  const closeWorkspaceNow = useCallback(() => {
    closeAllTabsNow();
    setWorkspacePath(null);
    setTreeCache({});
    setExpandedDirs(new Set());
    setGitStatus(null);
    setGitGutterMarks([]);
    setTargets([]);
    setSelectedTargetId(null);
    setLspDiagMap({});
    setLspProgressMap({});
    void lspStop().catch(() => {});
    if (hasRestoredSessionRef.current) {
      void saveSessionState(null, [], null, []).catch(() => {});
    }
  }, [closeAllTabsNow]);

  const handleCloseWorkspace = useCallback(() => {
    guardDirtyTabs(closeWorkspaceNow);
  }, [guardDirtyTabs, closeWorkspaceNow]);

  // Closing the window or quitting the app must not silently drop
  // unsaved changes: intercept both and reuse the dirty-tabs prompt.
  // Proceeding quits the app (the app has no window-reopen handling,
  // so leaving a windowless process behind would strand the user).
  useEffect(() => {
    const hasDirtyTabs = () =>
      tabsRef.current.some((t) => t.isDirty && !t.isReadOnly && !t.isBinary);
    const proceedExit = () => {
      void confirmExit();
    };
    let unlistenClose: (() => void) | null = null;
    let unlistenExit: (() => void) | null = null;
    void onWindowCloseRequested((prevent) => {
      if (!hasDirtyTabs()) return;
      prevent();
      guardDirtyTabs(proceedExit);
    }).then((fn) => (unlistenClose = fn));
    void onExitRequested(() => {
      guardDirtyTabs(proceedExit);
    }).then((fn) => (unlistenExit = fn));
    return () => {
      unlistenClose?.();
      unlistenExit?.();
    };
  }, [guardDirtyTabs]);

  const handleMarkDirty = useCallback((path: string) => {
    setTabs((prev) => {
      const idx = prev.findIndex((t) => t.path === path);
      if (idx === -1) return prev;
      const cur = prev[idx];
      if (cur.isDirty && !cur.isPreview) return prev;
      const copy = [...prev];
      copy[idx] = { ...cur, isDirty: true, isPreview: false };
      return copy;
    });
  }, []);

  const handleContentChange = useCallback(
    (path: string, content: string) => {
      setTabs((prev) =>
        prev.map((t) =>
          t.path === path
            ? {
                ...t,
                content,
                isDirty: content !== t.savedContent,
                isPreview: false,
              }
            : t
        )
      );
      if (isKotlinFile(getFileExtension(getBaseName(path))) && !isVirtualPath(path)) {
        if (lspChangeTimerRef.current) {
          window.clearTimeout(lspChangeTimerRef.current);
        }
        lspChangeTimerRef.current = window.setTimeout(() => {
          const nextVer = (docVersionRef.current[path] ?? 1) + 1;
          docVersionRef.current[path] = nextVer;
          void lspDidChange(path, nextVer, content).catch(() => {});
        }, 160);
      }
      if (settings.autoSave && !isVirtualPath(path)) {
        if (autoSaveTimerRef.current) {
          window.clearTimeout(autoSaveTimerRef.current);
        }
        autoSaveTimerRef.current = window.setTimeout(() => {
          void handleSaveTab(path);
        }, 1500);
      }
    },
    [settings.autoSave, handleSaveTab]
  );

  const handleCursorChange = useCallback(
    (path: string, line: number, col: number) => {
      setTabs((prev) =>
        prev.map((t) =>
          t.path === path && (t.cursorLine !== line || t.cursorCol !== col)
            ? { ...t, cursorLine: line, cursorCol: col }
            : t
        )
      );
    },
    []
  );

  const handleRun = useCallback(async () => {
    if (!workspacePath || !selectedTargetId) {
      showToast("info", "当前项目暂无可运行的 Kotlin/Gradle 目标");
      return;
    }
    setBottomOpen(true);
    setBottomTab("output");
    setRunLogs([]);
    setDiagnostics([]);
    setLastRunStatus(null);
    setIsRunning(true);
    try {
      const runId = await runTarget(workspacePath, selectedTargetId, activeTabPath);
      activeRunIdRef.current = runId;
    } catch (err) {
      setIsRunning(false);
      showToast("error", `启动运行失败：${String(err)}`);
    }
  }, [workspacePath, selectedTargetId, activeTabPath, showToast]);

  const handleStopRun = useCallback(async () => {
    try {
      await stopRun();
    } catch (err) {
      showToast("error", `终止失败：${String(err)}`);
    }
  }, [showToast]);

  const handleStartDebug = useCallback(async () => {
    if (!workspacePath) {
      showToast("info", "请先打开 Kotlin 项目");
      return;
    }
    setSidebarOpen(true);
    setSidebarTab("debug");
    setBottomOpen(true);
    setBottomTab("output");
    setRunLogs([]);
    setDiagnostics([]);
    setLastRunStatus(null);
    try {
      await debugStartKotlin(
        workspacePath,
        selectedTargetId,
        activeTabPath,
        allBreakpoints
      );
    } catch (err) {
      showToast("error", `启动调试失败：${String(err)}`);
    }
  }, [workspacePath, selectedTargetId, activeTabPath, allBreakpoints, showToast]);

  const handleAttachJdwp = useCallback(
    async (host: string, port: number) => {
      if (!workspacePath) return;
      try {
        await debugAttachJdwp(workspacePath, host, port, allBreakpoints);
        showToast("success", `已附加到 ${host}:${port}`);
      } catch (err) {
        showToast("error", `附加失败：${String(err)}`);
      }
    },
    [workspacePath, allBreakpoints, showToast]
  );

  const handleSelectFrame = useCallback(
    async (frame: DebugStackFrame) => {
      setSelectedFrameId(frame.frame_id);
      if (frame.file_path) {
        setDebugExecLoc({ file: frame.file_path, line: frame.line });
        await openFileAtLocation(frame.file_path, frame.line, 1, false);
      }
      try {
        const vars = await debugGetFrameVariables(frame.thread_id, frame.frame_id);
        setDebugVars(vars);
      } catch {
        setDebugVars([]);
      }
    },
    [openFileAtLocation]
  );

  const handleToggleBreakpoint = useCallback((filePath: string, line: number) => {
    setBreakpointsByFile((prev) => {
      const existing = prev[filePath] ?? [];
      const next = existing.includes(line)
        ? existing.filter((l) => l !== line)
        : [...existing, line].sort((a, b) => a - b);
      const copy = { ...prev };
      if (next.length === 0) delete copy[filePath];
      else copy[filePath] = next;
      return copy;
    });
  }, []);

  // Subscribe to runner, LSP & debugger events
  useEffect(() => {
    let unlistenOut: (() => void) | null = null;
    let unlistenDone: (() => void) | null = null;
    let unlistenLspDiag: (() => void) | null = null;
    let unlistenLspStatus: (() => void) | null = null;
    let unlistenLspProgress: (() => void) | null = null;
    let unlistenDbgStopped: (() => void) | null = null;
    let unlistenDbgState: (() => void) | null = null;

    void onRunnerOutput((evt) => {
      if (evt.run_id !== 0 && activeRunIdRef.current !== null && evt.run_id !== activeRunIdRef.current) {
        return;
      }
      setRunLogs((prev) => [
        ...prev,
        {
          id: ++logIdRef.current,
          stream: evt.stream,
          text: evt.text,
          diagnostic: evt.diagnostic,
        },
      ]);
      if (evt.diagnostic) {
        setDiagnostics((prev) => [...prev, evt.diagnostic!]);
      }
    }).then((fn) => (unlistenOut = fn));

    void onRunnerFinished((evt) => {
      if (activeRunIdRef.current !== null && evt.run_id !== activeRunIdRef.current) {
        return;
      }
      setIsRunning(false);
      setLastRunStatus({
        success: evt.success,
        exitCode: evt.exit_code,
        durationMs: evt.duration_ms,
      });
      setDiagnostics(evt.diagnostics);
    }).then((fn) => (unlistenDone = fn));

    void onLspDiagnostics((evt) => {
      setLspDiagMap((prev) => ({
        ...prev,
        [evt.file]: evt.diagnostics,
      }));
    }).then((fn) => (unlistenLspDiag = fn));

    void onLspStatus((info) => {
      setLspStatusInfo(info);
      if (info.mode === "external") {
        syncOpenTabsToLsp();
      } else if (info.mode === "builtin" || info.mode === "error") {
        setLspProgressMap((prev) => {
          if (!prev["kestrel-lsp-boot"]) return prev;
          const copy = { ...prev };
          delete copy["kestrel-lsp-boot"];
          return copy;
        });
      }
    }).then((fn) => (unlistenLspStatus = fn));

    void onLspProgress((evt) => {
      setLspProgressMap((prev) => {
        if (evt.kind === "end") {
          if (!prev[evt.token]) return prev;
          const copy = { ...prev };
          delete copy[evt.token];
          return copy;
        }
        const existing = prev[evt.token];
        return {
          ...prev,
          [evt.token]: {
            id: evt.token,
            title: evt.title ?? existing?.title ?? getMessages(langRef.current).bgIndexing,
            message: evt.message ?? existing?.message,
            percentage: evt.percentage ?? existing?.percentage ?? null,
          },
        };
      });
    }).then((fn) => (unlistenLspProgress = fn));

    void onDebugState((evt) => {
      setDebugState(evt.state);
      setDebugMessage(evt.message);
      if (evt.state === "running" || evt.state === "stopped") {
        setDebugExecLoc(null);
      }
      if (evt.state === "stopped") {
        setDebugFrames([]);
        setSelectedFrameId(null);
        setDebugVars([]);
      }
    }).then((fn) => (unlistenDbgState = fn));

    void onDebugStopped((evt) => {
      setDebugState("paused");
      setDebugFrames(evt.frames);
      setDebugVars(evt.variables);
      const top = evt.frames[0];
      if (top) {
        setSelectedFrameId(top.frame_id);
        if (top.file_path) {
          setDebugExecLoc({ file: top.file_path, line: top.line });
          void openFileAtLocationRef.current(top.file_path, top.line, 1, false);
        }
      }
      setSidebarOpen(true);
      setSidebarTab("debug");
    }).then((fn) => (unlistenDbgStopped = fn));

    return () => {
      unlistenOut?.();
      unlistenDone?.();
      unlistenLspDiag?.();
      unlistenLspStatus?.();
      unlistenLspProgress?.();
      unlistenDbgStopped?.();
      unlistenDbgState?.();
    };
  }, [syncOpenTabsToLsp]);

  // Configure PluginHost bridge and subscribe to snapshots
  useEffect(() => {
    pluginHost.configureBridge({
      getWorkspacePath: () => workspacePathRef.current,
      getActiveDocument: () => {
        const cur = tabsRef.current.find((t) => t.path === activeTabPathRef.current);
        if (!cur || cur.isBinary) return null;
        return {
          path: cur.path,
          name: cur.name,
          extension: cur.extension,
          content: liveContentGetterRef.current?.(cur.path) ?? cur.content,
          cursorLine: cur.cursorLine,
          cursorCol: cur.cursorCol,
          isReadOnly: cur.isReadOnly,
        };
      },
      replaceActiveContent: (text) => {
        const cur = tabsRef.current.find((t) => t.path === activeTabPathRef.current);
        if (!cur || cur.isReadOnly) return;
        setPendingEditorOp({
          nonce: ++editorOpNonceRef.current,
          kind: "replace",
          text,
        });
      },
      insertActiveText: (text) => {
        const cur = tabsRef.current.find((t) => t.path === activeTabPathRef.current);
        if (!cur || cur.isReadOnly) return;
        setPendingEditorOp({
          nonce: ++editorOpNonceRef.current,
          kind: "insert",
          text,
        });
      },
      jumpToLocation: (path, line, col) => {
        void openFileAtLocationRef.current(path, line, col, false);
      },
      showToast: (kind, text) => showToast(kind, text),
    });
    return pluginHost.subscribe(setPluginSnap);
  }, [showToast]);

  // Restore last opened workspace & tabs once on startup
  useEffect(() => {
    if (hasRestoredSessionRef.current) return;
    let cancelled = false;
    const bootMsgs = getMessages(langRef.current);
    setBootMessage(bootMsgs.bootLoadingSession);
    setBootProgress(20);
    loadSessionState()
      .then(async (session) => {
        if (cancelled) return;
        workspaceSessionsRef.current = session.workspace_sessions ?? {};
        setRecentProjects(session.recent_projects ?? []);
        setRecentFiles(session.recent_files ?? []);
        void rebuildAppMenu(langRef.current).catch(() => {});

        if (session.last_workspace) {
          setBootMessage(
            bootMsgs.bootOpeningProject(getBaseName(session.last_workspace))
          );
          setBootProgress(55);
          await openWorkspace(session.last_workspace, false, {
            openTabs: session.open_tabs ?? [],
            activeTabPath: session.active_tab_path ?? null,
            expandedDirs: session.expanded_dirs ?? [],
          });
          setBootProgress(100);
        } else if ((session.open_tabs ?? []).length > 0) {
          setBootMessage(bootMsgs.bootRestoringTabs);
          setBootProgress(60);
          const loadedTabs: OpenTab[] = [];
          for (const savedTab of session.open_tabs) {
            try {
              const loaded = await readFileContent(savedTab.path);
              const name = getBaseName(savedTab.path);
              const ext = getFileExtension(name);
              loadedTabs.push({
                path: savedTab.path,
                name,
                extension: ext,
                content: loaded.content,
                savedContent: loaded.content,
                isDirty: false,
                isPreview: Boolean(savedTab.is_preview),
                isBinary: loaded.is_binary,
                isReadOnly: loaded.is_readonly,
                libraryLabel: loaded.library_label,
                cursorLine: Math.max(1, savedTab.cursor_line || 1),
                cursorCol: Math.max(1, savedTab.cursor_col || 1),
              });
            } catch {
              // ignore missing file
            }
          }
          if (loadedTabs.length > 0) {
            setTabs(loadedTabs);
            const nextActive =
              session.active_tab_path &&
              loadedTabs.some((t) => t.path === session.active_tab_path)
                ? session.active_tab_path
                : loadedTabs[0].path;
            setActiveTabPath(nextActive);
          }
          setBootProgress(100);
        } else {
          setBootProgress(100);
        }
      })
      .catch(() => {})
      .finally(() => {
        hasRestoredSessionRef.current = true;
        setSessionReady(true);
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Load/reload plugins after session restore and whenever workspace changes
  useEffect(() => {
    if (!sessionReady) return;
    setIsReloadingPlugins(true);
    void pluginHost.reload(workspacePath).finally(() => {
      setIsReloadingPlugins(false);
    });
  }, [sessionReady, workspacePath]);

  // Notify plugins when active document switches
  useEffect(() => {
    const cur = tabsRef.current.find((t) => t.path === activeTabPath) ?? null;
    pluginHost.notifyActiveDocumentChanged(
      cur && !cur.isBinary
        ? {
            path: cur.path,
            name: cur.name,
            extension: cur.extension,
            content: cur.content,
            cursorLine: cur.cursorLine,
            cursorCol: cur.cursorCol,
            isReadOnly: cur.isReadOnly,
          }
        : null
    );
  }, [activeTabPath]);

  // Persist session state (workspace, open tabs, active tab, expanded dirs) with debounce
  useEffect(() => {
    if (!hasRestoredSessionRef.current) return;
    if (sessionSaveTimerRef.current) {
      window.clearTimeout(sessionSaveTimerRef.current);
    }
    sessionSaveTimerRef.current = window.setTimeout(() => {
      const savedTabs: SavedTab[] = tabs
        .filter((t) => !isVirtualPath(t.path) && !t.isReadOnly)
        .map((t) => ({
          path: t.path,
          is_preview: t.isPreview,
          cursor_line: t.cursorLine,
          cursor_col: t.cursorCol,
        }));
      const expanded = Array.from(expandedDirs);
      if (workspacePath) {
        workspaceSessionsRef.current[workspacePath] = {
          open_tabs: savedTabs,
          active_tab_path: activeTabPath,
          expanded_dirs: expanded,
        };
      }
      void saveSessionState(workspacePath, savedTabs, activeTabPath, expanded).catch(
        () => {}
      );
    }, 300);
    return () => {
      if (sessionSaveTimerRef.current) {
        window.clearTimeout(sessionSaveTimerRef.current);
      }
    };
  }, [workspacePath, tabs, activeTabPath, expandedDirs]);

  const handleOpenRecentProject = useCallback(
    (path: string) => {
      void openWorkspace(path, false);
    },
    [openWorkspace]
  );

  const handleOpenRecentFile = useCallback(
    (path: string) => {
      const name = getBaseName(path);
      void handleOpenFile(
        {
          name,
          path,
          is_dir: false,
          extension: getFileExtension(name),
          size: 0,
          has_children: false,
        },
        { preview: false, focusEditor: true }
      );
    },
    [handleOpenFile]
  );

  const handleClearRecent = useCallback(() => {
    setConfirmDialog({
      title: ct("清除最近打开记录？", "Clear recent history?"),
      message: ct(
        "最近打开的项目和文件记录将被清除，此操作无法撤销。",
        "The list of recently opened projects and files will be cleared. This cannot be undone."
      ),
      autoFocusIndex: 0,
      actions: [
        {
          label: ct("取消", "Cancel"),
          kind: "default",
          onClick: () => setConfirmDialog(null),
        },
        {
          label: ct("清除", "Clear"),
          kind: "danger",
          onClick: () => {
            setConfirmDialog(null);
            clearRecentNow();
          },
        },
      ],
    });
  }, [ct]);

  const clearRecentNow = useCallback(() => {
    void clearRecentHistory()
      .then((s) => {
        setRecentProjects(s.recent_projects);
        setRecentFiles(s.recent_files);
        void rebuildAppMenu(langRef.current).catch(() => {});
        showToast("info", "已清除最近打开记录");
      })
      .catch(() => {});
  }, [showToast]);

  const handleOpenProtocolDoc = useCallback(async () => {
    try {
      const docPath = await getPluginProtocolDocPath();
      if (!docPath) {
        showToast("error", "未找到 docs/PLUGIN_PROTOCOL.md");
        return;
      }
      handleOpenRecentFile(docPath);
    } catch (err) {
      showToast("error", `打开协议文档失败：${String(err)}`);
    }
  }, [handleOpenRecentFile, showToast]);

  const handleTogglePluginEnabled = useCallback(
    async (pluginId: string, enabled: boolean) => {
      try {
        await setPluginEnabled(pluginId, enabled);
        await pluginHost.reload(workspacePath);
        showToast("info", enabled ? "已启用插件" : "已禁用插件");
      } catch (err) {
        showToast("error", `切换插件状态失败：${String(err)}`);
      }
    },
    [workspacePath, showToast]
  );

  const handleCreatePluginTemplate = useCallback(
    async (name: string) => {
      try {
        const created = await createPluginTemplate(name);
        await pluginHost.reload(workspacePath);
        if (created.entry_path) {
          handleOpenRecentFile(created.entry_path);
        }
        showToast("success", `已创建插件模板 ${created.manifest.name}`);
      } catch (err) {
        showToast("error", `创建插件失败：${String(err)}`);
      }
    },
    [workspacePath, handleOpenRecentFile, showToast]
  );

  const handleInstallPluginFromFolder = useCallback(async () => {
    try {
      const folder = await pickPluginFolder();
      if (!folder) return;
      const installed = await installPluginFromDir(folder);
      await pluginHost.reload(workspacePath);
      showToast("success", `已安装插件 ${installed.manifest.name}`);
    } catch (err) {
      showToast("error", `安装插件失败：${String(err)}`);
    }
  }, [workspacePath, showToast]);

  const handleUninstallPlugin = useCallback(
    (pluginId: string) => {
      const plugin = pluginHost
        .getSnapshot()
        .plugins.find((pl) => pl.manifest.id === pluginId);
      const name = plugin?.manifest.name ?? pluginId;
      setConfirmDialog({
        title: ct(`卸载插件「${name}」？`, `Uninstall plugin "${name}"?`),
        message: ct(
          "插件文件将被删除，此操作无法撤销。",
          "The plugin files will be deleted. This cannot be undone."
        ),
        autoFocusIndex: 0,
        actions: [
          {
            label: ct("取消", "Cancel"),
            kind: "default",
            onClick: () => setConfirmDialog(null),
          },
          {
            label: ct("卸载", "Uninstall"),
            kind: "danger",
            onClick: () => {
              setConfirmDialog(null);
              void uninstallPluginNow(pluginId);
            },
          },
        ],
      });
    },
    [ct]
  );

  const uninstallPluginNow = useCallback(
    async (pluginId: string) => {
      try {
        await uninstallPlugin(pluginId);
        await pluginHost.reload(workspacePath);
        showToast("info", "已卸载插件");
      } catch (err) {
        showToast("error", `卸载插件失败：${String(err)}`);
      }
    },
    [workspacePath, showToast]
  );

  // Menu event dispatcher
  const menuActionsRef = useRef<(id: string) => void>(() => {});
  menuActionsRef.current = (id: string) => {
    if (id.startsWith("recent_project::")) {
      handleOpenRecentProject(id.slice("recent_project::".length));
      return;
    }
    if (id.startsWith("recent_file::")) {
      handleOpenRecentFile(id.slice("recent_file::".length));
      return;
    }
    switch (id) {
      case "clear_recent":
        handleClearRecent();
        break;
      case "command_palette":
        setCommandPaletteOpen(true);
        break;
      case "view_plugins":
        setSidebarOpen(true);
        setSidebarTab("plugins");
        break;
      case "about":
        setAboutMode("about");
        break;
      case "show_shortcuts":
        setAboutMode("shortcuts");
        break;
      case "settings":
      case "settings_appearance":
        setSettingsSection("appearance");
        setSettingsOpen(true);
        break;
      case "settings_language":
        setSettingsSection("language");
        setSettingsOpen(true);
        break;
      case "settings_lsp":
        setSettingsSection("lsp");
        setSettingsOpen(true);
        break;
      case "new_file":
        void handleNewFile();
        break;
      case "open_file":
        void handleOpenSingleFile();
        break;
      case "open_folder":
        void handleOpenFolder();
        break;
      case "open_sample":
        void handleOpenSample();
        break;
      case "save_file":
        if (activeTabPath) void handleSaveTab(activeTabPath);
        break;
      case "save_all":
        void handleSaveAllTabs();
        break;
      case "close_tab":
        if (activeTabPath) handleCloseTab(activeTabPath);
        break;
      case "close_all_tabs":
        handleCloseAllTabs();
        break;
      case "close_workspace":
        handleCloseWorkspace();
        break;
      case "quick_open":
        setQuickOpenVisible(true);
        break;
      case "global_search":
        setSidebarOpen(true);
        setSidebarTab("search");
        setSearchFocusTrigger((n) => n + 1);
        break;
      case "theme_dark":
        updateSettings({ themePreference: "dark" });
        break;
      case "theme_light":
        updateSettings({ themePreference: "light" });
        break;
      case "theme_system":
        updateSettings({ themePreference: "system" });
        break;
      case "font_zoom_in":
        updateSettings({ fontSize: Math.min(22, settings.fontSize + 1) });
        break;
      case "font_zoom_out":
        updateSettings({ fontSize: Math.max(11, settings.fontSize - 1) });
        break;
      case "font_zoom_reset":
        updateSettings({ fontSize: DEFAULT_IDE_SETTINGS.fontSize });
        break;
      case "lang_zh":
        updateSettings({ language: "zh-CN" });
        break;
      case "lang_en":
        updateSettings({ language: "en-US" });
        break;
      case "toggle_sidebar":
        setSidebarOpen((v) => !v);
        break;
      case "toggle_bottom":
        setBottomOpen((v) => !v);
        break;
      case "view_files":
        setSidebarOpen(true);
        setSidebarTab("files");
        break;
      case "view_search":
        setSidebarOpen(true);
        setSidebarTab("search");
        setSearchFocusTrigger((n) => n + 1);
        break;
      case "view_outline":
        setSidebarOpen(true);
        setSidebarTab("outline");
        break;
      case "view_git":
        setSidebarOpen(true);
        setSidebarTab("git");
        void refreshGitStatus(workspacePath);
        break;
      case "view_debug":
        setSidebarOpen(true);
        setSidebarTab("debug");
        break;
      case "view_terminal":
        setBottomOpen(true);
        setBottomTab("terminal");
        break;
      case "view_problems":
        setBottomOpen(true);
        setBottomTab("problems");
        break;
      case "run_project":
        void handleRun();
        break;
      case "stop_run":
        void handleStopRun();
        break;
      case "debug_start":
        void handleStartDebug();
        break;
      case "debug_continue":
        void debugContinue();
        break;
      case "debug_step_over":
        void debugStepOver();
        break;
      case "debug_step_into":
        void debugStepInto();
        break;
      case "debug_step_out":
        void debugStepOut();
        break;
      case "debug_stop":
        void debugStop();
        break;
      default:
        break;
    }
  };

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void onMenuAction((actionId) => menuActionsRef.current(actionId)).then(
      (fn) => (unlisten = fn)
    );
    return () => unlisten?.();
  }, []);

  useEffect(() => {
    if (
      debugState === "running" ||
      debugState === "paused" ||
      debugState === "starting"
    ) {
      void debugSetBreakpoints(allBreakpoints).catch(() => {});
    }
  }, [allBreakpoints, debugState]);

  useEffect(() => {
    if (outlineTimerRef.current) {
      window.clearTimeout(outlineTimerRef.current);
      outlineTimerRef.current = null;
    }
    if (!activeTab || !activeIsKotlin || activeTab.isBinary || isVirtualPath(activeTab.path)) {
      setOutline(null);
      return;
    }
    const source = activeTab.content;
    outlineTimerRef.current = window.setTimeout(() => {
      parseKotlinOutline(source)
        .then((res) => setOutline(res))
        .catch(() => setOutline(null));
    }, 100);
    return () => {
      if (outlineTimerRef.current) window.clearTimeout(outlineTimerRef.current);
    };
  }, [activeTab?.path, activeTab?.content, activeIsKotlin, activeTab?.isBinary]);

  // Git actions
  const handleGitStage = useCallback(
    async (filePath: string) => {
      if (!workspacePath) return;
      try {
        await gitStageFile(workspacePath, filePath);
        await refreshGitStatus(workspacePath);
      } catch (err) {
        showToast("error", `暂存失败：${String(err)}`);
      }
    },
    [workspacePath, refreshGitStatus, showToast]
  );

  const handleGitUnstage = useCallback(
    async (filePath: string) => {
      if (!workspacePath) return;
      try {
        await gitUnstageFile(workspacePath, filePath);
        await refreshGitStatus(workspacePath);
      } catch (err) {
        showToast("error", `取消暂存失败：${String(err)}`);
      }
    },
    [workspacePath, refreshGitStatus, showToast]
  );

  const handleGitDiscard = useCallback(
    (filePath: string) => {
      if (!workspacePath) return;
      const displayPath = filePath.startsWith(workspacePath)
        ? filePath.slice(workspacePath.length).replace(/^\//, "")
        : filePath;
      setConfirmDialog({
        title: ct("放弃更改？", "Discard changes?"),
        message: ct(
          `「${displayPath}」的未提交修改将被丢弃，恢复为仓库中的版本，此操作无法撤销。`,
          `Uncommitted changes to "${displayPath}" will be discarded and the file restored from the repository. This cannot be undone.`
        ),
        autoFocusIndex: 0,
        actions: [
          {
            label: ct("取消", "Cancel"),
            kind: "default",
            onClick: () => setConfirmDialog(null),
          },
          {
            label: ct("放弃更改", "Discard"),
            kind: "danger",
            onClick: () => {
              setConfirmDialog(null);
              void gitDiscardNow(filePath);
            },
          },
        ],
      });
    },
    [workspacePath, ct]
  );

  const gitDiscardNow = useCallback(
    async (filePath: string) => {
      if (!workspacePath) return;
      try {
        await gitDiscardFile(workspacePath, filePath);
        await refreshGitStatus(workspacePath);
        if (tabsRef.current.some((t) => t.path === filePath)) {
          const reloaded = await readFileContent(filePath);
          setTabs((prev) =>
            prev.map((t) =>
              t.path === filePath
                ? {
                    ...t,
                    content: reloaded.content,
                    savedContent: reloaded.content,
                    isDirty: false,
                  }
                : t
            )
          );
          if (activeTabPath === filePath) {
            await refreshActiveGitGutter(workspacePath, filePath, true);
          }
        }
        showToast("info", "已放弃更改");
      } catch (err) {
        showToast("error", `放弃更改失败：${String(err)}`);
      }
    },
    [workspacePath, activeTabPath, refreshGitStatus, refreshActiveGitGutter, showToast]
  );

  const handleGitCommit = useCallback(
    async (message: string): Promise<boolean> => {
      if (!workspacePath) return false;
      try {
        const hash = await gitCommit(workspacePath, message);
        await refreshGitStatus(workspacePath);
        if (activeTabPath) {
          await refreshActiveGitGutter(workspacePath, activeTabPath, true);
        }
        showToast("success", `已提交 ${hash}`);
        return true;
      } catch (err) {
        showToast("error", `提交失败：${String(err)}`);
        return false;
      }
    },
    [workspacePath, activeTabPath, refreshGitStatus, refreshActiveGitGutter, showToast]
  );

  const handleViewDiff = useCallback(
    async (file: GitFileChange) => {
      if (!workspacePath) return;
      try {
        const diff = await getFileGitDiff(workspacePath, file.path);
        setActiveDiffSubtitle(undefined);
        setActiveDiff(diff);
      } catch (err) {
        showToast("error", `读取 Diff 失败：${String(err)}`);
      }
    },
    [workspacePath, showToast]
  );

  const handleViewCommitFileDiff = useCallback(
    async (commit: GitCommitSummary, file: GitCommitFile) => {
      if (!workspacePath) return;
      try {
        const diff = await getCommitFileDiff(
          workspacePath,
          commit.hash,
          file.relative_path
        );
        setActiveDiffSubtitle(`@${commit.short_hash} · ${commit.summary}`);
        setActiveDiff(diff);
      } catch (err) {
        showToast("error", `读取历史 Diff 失败：${String(err)}`);
      }
    },
    [workspacePath, showToast]
  );

  const handleCreateEntry = useCallback(
    async (parentDir: string, name: string, isDir: boolean) => {
      try {
        const entry = await createEntry(parentDir, name, isDir);
        await loadDirectory(parentDir);
        if (!isDir) {
          await handleOpenFile(entry, { preview: false, focusEditor: true });
        } else {
          setExpandedDirs((prev) => new Set(prev).add(entry.path));
          await loadDirectory(entry.path);
        }
        void refreshGitStatus(workspacePath);
        showToast("success", `已创建 ${entry.name}`);
      } catch (err) {
        showToast("error", `创建失败：${String(err)}`);
      }
    },
    [loadDirectory, handleOpenFile, workspacePath, refreshGitStatus, showToast]
  );

  const handleDeleteEntry = useCallback(
    (entry: FileEntry) => {
      setConfirmDialog({
        title: entry.is_dir
          ? ct(`删除文件夹「${entry.name}」？`, `Delete folder "${entry.name}"?`)
          : ct(`删除文件「${entry.name}」？`, `Delete file "${entry.name}"?`),
        message: entry.is_dir
          ? ct(
              "文件夹及其全部内容将被永久删除，不会进入废纸篓，此操作无法撤销。",
              "The folder and all its contents will be permanently deleted, bypassing the Trash. This cannot be undone."
            )
          : ct(
              "文件将被永久删除，不会进入废纸篓，此操作无法撤销。",
              "The file will be permanently deleted, bypassing the Trash. This cannot be undone."
            ),
        autoFocusIndex: 0,
        actions: [
          {
            label: ct("取消", "Cancel"),
            kind: "default",
            onClick: () => setConfirmDialog(null),
          },
          {
            label: ct("删除", "Delete"),
            kind: "danger",
            onClick: () => {
              setConfirmDialog(null);
              void deleteEntryNow(entry);
            },
          },
        ],
      });
    },
    [ct]
  );

  const deleteEntryNow = useCallback(
    async (entry: FileEntry) => {
      try {
        await deleteEntry(entry.path);
        const parent = entry.path.slice(0, entry.path.lastIndexOf("/"));
        if (parent) await loadDirectory(parent);
        // The file is already gone: close its tab without a save prompt.
        if (!entry.is_dir) closeTabNow(entry.path);
        void refreshGitStatus(workspacePath);
        showToast("info", `已删除 ${entry.name}`);
      } catch (err) {
        showToast("error", `删除失败：${String(err)}`);
      }
    },
    [loadDirectory, closeTabNow, workspacePath, refreshGitStatus, showToast]
  );

  const handleRenameEntry = useCallback(
    async (entry: FileEntry, newName: string) => {
      try {
        const renamed = await renameEntry(entry.path, newName);
        const parent = entry.path.slice(0, entry.path.lastIndexOf("/"));
        if (parent) await loadDirectory(parent);
        setTabs((prev) =>
          prev.map((t) =>
            t.path === entry.path
              ? { ...t, path: renamed.path, name: renamed.name, extension: renamed.extension }
              : t
          )
        );
        setActiveTabPath((curr) => (curr === entry.path ? renamed.path : curr));
        void refreshGitStatus(workspacePath);
        showToast("success", `已重命名为 ${renamed.name}`);
      } catch (err) {
        showToast("error", `重命名失败：${String(err)}`);
      }
    },
    [loadDirectory, workspacePath, refreshGitStatus, showToast]
  );

  const handleRefreshTree = useCallback(async () => {
    if (!workspacePath) return;
    await loadDirectory(workspacePath);
    for (const dir of expandedDirs) {
      if (dir !== workspacePath) await loadDirectory(dir);
    }
    void refreshGitStatus(workspacePath);
    showToast("info", "目录已刷新");
  }, [workspacePath, expandedDirs, loadDirectory, refreshGitStatus, showToast]);

  const handleCollapseAll = useCallback(() => {
    if (!workspacePath) return;
    setExpandedDirs(new Set([workspacePath]));
  }, [workspacePath]);

  const handleSelectRailTab = useCallback(
    (tab: SidebarTab) => {
      if (sidebarOpen && sidebarTab === tab) {
        setSidebarOpen(false);
      } else {
        setSidebarTab(tab);
        setSidebarOpen(true);
        if (tab === "search") setSearchFocusTrigger((n) => n + 1);
        else if (tab === "git") void refreshGitStatus(workspacePath);
      }
    },
    [sidebarOpen, sidebarTab, workspacePath, refreshGitStatus]
  );

  const handleJumpToSymbol = useCallback(
    (symbol: DocumentSymbol) => {
      if (!activeTabPath) return;
      setPendingJump({
        path: activeTabPath,
        line: symbol.line,
        col: symbol.column,
        nonce: ++jumpNonceRef.current,
      });
    },
    [activeTabPath]
  );

  const handleResizeSidebar = useCallback((deltaX: number) => {
    setSidebarWidth((prev) => Math.max(196, Math.min(440, prev + deltaX)));
  }, []);

  const handleResizeBottom = useCallback((deltaY: number) => {
    setBottomHeight((prev) => Math.max(120, Math.min(520, prev - deltaY)));
  }, []);

  const debugActive =
    debugState === "running" ||
    debugState === "paused" ||
    debugState === "starting";

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (e.key === "F5") {
        e.preventDefault();
        if (e.shiftKey && debugActive) void debugStop();
        else if (debugState === "paused") void debugContinue();
        else if (!debugActive && workspacePath) void handleStartDebug();
        return;
      }
      if (e.key === "F10" && debugState === "paused") {
        e.preventDefault();
        void debugStepOver();
        return;
      }
      if (e.key === "F11" && debugState === "paused") {
        e.preventDefault();
        if (e.shiftKey) void debugStepOut();
        else void debugStepInto();
        return;
      }

      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;

      const key = e.key.toLowerCase();
      if (key === ",") {
        e.preventDefault();
        setSettingsSection("appearance");
        setSettingsOpen(true);
      } else if (key === "=" || key === "+") {
        e.preventDefault();
        updateSettings({ fontSize: Math.min(22, settings.fontSize + 1) });
      } else if (key === "-") {
        e.preventDefault();
        updateSettings({ fontSize: Math.max(11, settings.fontSize - 1) });
      } else if (key === "0") {
        e.preventDefault();
        updateSettings({ fontSize: DEFAULT_IDE_SETTINGS.fontSize });
      } else if (key === "n") {
        e.preventDefault();
        void handleNewFile();
      } else if (key === "p" && e.shiftKey) {
        e.preventDefault();
        setCommandPaletteOpen((v) => !v);
      } else if (key === "x" && e.shiftKey) {
        e.preventDefault();
        setSidebarOpen(true);
        setSidebarTab("plugins");
      } else if (key === "f" && e.shiftKey) {
        e.preventDefault();
        setSidebarOpen(true);
        setSidebarTab("search");
        setSearchFocusTrigger((n) => n + 1);
      } else if (key === "g" && e.shiftKey) {
        e.preventDefault();
        setSidebarOpen(true);
        setSidebarTab("git");
        void refreshGitStatus(workspacePath);
      } else if (key === "d" && e.shiftKey) {
        e.preventDefault();
        setSidebarOpen(true);
        setSidebarTab("debug");
      } else if (key === "o" && e.shiftKey) {
        e.preventDefault();
        void handleOpenSingleFile();
      } else if (key === "o") {
        e.preventDefault();
        void handleOpenFolder();
      } else if (key === "b") {
        e.preventDefault();
        setSidebarOpen((v) => !v);
      } else if (key === "j" || (e.ctrlKey && e.key === "`")) {
        e.preventDefault();
        setBottomOpen((v) => !v);
      } else if (key === "r" && workspacePath && targets.length > 0) {
        e.preventDefault();
        if (isRunning) void handleStopRun();
        else void handleRun();
      } else if (key === "p") {
        e.preventDefault();
        setQuickOpenVisible((v) => !v);
      } else if (key === "w" && activeTabPath) {
        e.preventDefault();
        handleCloseTab(activeTabPath);
      } else if (key === "s" && e.altKey) {
        e.preventDefault();
        void handleSaveAllTabs();
      } else if (key === "s" && activeTabPath) {
        e.preventDefault();
        void handleSaveTab(activeTabPath);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    activeTabPath,
    workspacePath,
    targets.length,
    isRunning,
    debugActive,
    debugState,
    settings.fontSize,
    updateSettings,
    handleCloseTab,
    handleOpenFolder,
    handleOpenSingleFile,
    handleNewFile,
    handleSaveTab,
    handleSaveAllTabs,
    handleRun,
    handleStopRun,
    handleStartDebug,
    refreshGitStatus,
  ]);

  const paletteCommands = useMemo<PaletteCommand[]>(() => {
    const zh = settings.language !== "en-US";
    const builtins: PaletteCommand[] = [
      {
        id: "builtin.openFolder",
        title: zh ? "打开项目文件夹..." : "Open Folder...",
        shortcut: "⌘O",
        source: "builtin",
        run: () => void handleOpenFolder(),
      },
      {
        id: "builtin.openFile",
        title: zh ? "打开文件..." : "Open File...",
        shortcut: "⌘⇧O",
        source: "builtin",
        run: () => void handleOpenSingleFile(),
      },
      {
        id: "builtin.newFile",
        title: zh ? "新建文件..." : "New File...",
        shortcut: "⌘N",
        source: "builtin",
        run: () => void handleNewFile(),
      },
      {
        id: "builtin.quickOpen",
        title: zh ? "快速查找文件..." : "Quick Open File...",
        shortcut: "⌘P",
        source: "builtin",
        run: () => setQuickOpenVisible(true),
      },
      {
        id: "builtin.toggleTheme",
        title: zh ? "切换深色 / 浅色主题" : "Toggle Dark / Light Theme",
        source: "builtin",
        run: () =>
          updateSettings({
            themePreference: effectiveTheme === "dark" ? "light" : "dark",
          }),
      },
      {
        id: "builtin.openSettings",
        title: zh ? "打开偏好设置..." : "Open Settings...",
        shortcut: "⌘,",
        source: "builtin",
        run: () => {
          setSettingsSection("appearance");
          setSettingsOpen(true);
        },
      },
      {
        id: "builtin.openPlugins",
        title: zh ? "打开插件面板" : "Open Plugins Panel",
        shortcut: "⌘⇧X",
        source: "builtin",
        run: () => {
          setSidebarOpen(true);
          setSidebarTab("plugins");
        },
      },
      {
        id: "builtin.reloadPlugins",
        title: zh ? "重载全部插件" : "Reload All Plugins",
        source: "builtin",
        run: () => {
          void pluginHost
            .reload(workspacePath)
            .then(() => showToast("info", zh ? "插件已重载" : "Plugins reloaded"));
        },
      },
      {
        id: "builtin.openProtocolDoc",
        title: zh ? "查看开放插件协议文档 (v1.0)" : "View Plugin Protocol Doc (v1.0)",
        source: "builtin",
        run: () => void handleOpenProtocolDoc(),
      },
    ];
    const fromPlugins: PaletteCommand[] = pluginSnap.commands.map((cmd) => ({
      id: cmd.id,
      title: cmd.title,
      subtitle: cmd.description
        ? `${cmd.pluginName} · ${cmd.description}`
        : cmd.pluginName,
      shortcut: cmd.shortcut,
      source: "plugin",
      run: () => void pluginHost.executeCommand(cmd.id),
    }));
    return [...fromPlugins, ...builtins];
  }, [
    settings.language,
    effectiveTheme,
    workspacePath,
    pluginSnap.commands,
    handleOpenFolder,
    handleOpenSingleFile,
    handleNewFile,
    handleOpenProtocolDoc,
    updateSettings,
    showToast,
  ]);

  const backgroundTasks = useMemo<BackgroundProgressTask[]>(() => {
    const msgs = getMessages(settings.language);
    const list: BackgroundProgressTask[] = Object.values(lspProgressMap);
    if (
      lspStatusInfo?.mode === "starting" &&
      !lspProgressMap["kestrel-lsp-boot"]
    ) {
      list.push({
        id: "lsp-starting-fallback",
        title: msgs.bgStartingLsp,
        message: lspStatusInfo.message || msgs.bgStartingLsp,
        percentage: null,
      });
    }
    if (isReloadingPlugins) {
      list.push({
        id: "plugins-reloading",
        title: msgs.bgReloadingPlugins,
        percentage: null,
      });
    }
    return list;
  }, [lspProgressMap, lspStatusInfo, isReloadingPlugins, settings.language]);

  if (!sessionReady) {
    return <SplashScreen message={bootMessage} progress={bootProgress} />;
  }

  return (
    <div
      className="flex flex-col w-full h-full overflow-hidden"
      style={{ backgroundColor: "var(--bg-editor)" }}
    >
      <TitleBar
        workspaceName={workspaceName}
        theme={effectiveTheme}
        lang={settings.language}
        sidebarOpen={sidebarOpen}
        bottomOpen={bottomOpen}
        targets={targets}
        selectedTargetId={selectedTargetId}
        isRunning={isRunning}
        onSelectTarget={setSelectedTargetId}
        onRun={() => void handleRun()}
        onDebug={() => void handleStartDebug()}
        onStop={() => void handleStopRun()}
        onToggleSidebar={() => setSidebarOpen((v) => !v)}
        onToggleBottom={() => setBottomOpen((v) => !v)}
        onToggleTheme={() =>
          updateSettings({
            themePreference: effectiveTheme === "dark" ? "light" : "dark",
          })
        }
        onOpenFolder={() => void handleOpenFolder()}
        onOpenQuickSearch={() => setQuickOpenVisible(true)}
      />

      <div className="flex flex-1 min-h-0 overflow-hidden">
        <ActivityRail
          activeTab={sidebarTab}
          sidebarOpen={sidebarOpen}
          bottomOpen={bottomOpen}
          gitChangeCount={gitChangeCount}
          debugActive={debugActive}
          pluginCount={pluginSnap.plugins.filter((p) => p.enabled).length}
          lang={settings.language}
          onSelectTab={handleSelectRailTab}
          onToggleTerminal={() => {
            if (bottomOpen && bottomTab === "terminal") {
              setBottomOpen(false);
            } else {
              setBottomOpen(true);
              setBottomTab("terminal");
            }
          }}
          onOpenSettings={() => {
            setSettingsSection("appearance");
            setSettingsOpen(true);
          }}
        />

        {sidebarOpen && (
          <>
            <aside
              className="shrink-0 h-full overflow-hidden"
              style={{
                width: sidebarWidth,
                backgroundColor: "var(--bg-sidebar)",
                borderRight: "1px solid var(--border-subtle)",
              }}
            >
              {sidebarTab === "files" ? (
                <FileTree
                  workspacePath={workspacePath}
                  workspaceName={workspaceName}
                  treeCache={treeCache}
                  expandedDirs={expandedDirs}
                  activeFilePath={activeTabPath}
                  gitStatusMap={gitStatus?.status_map ?? {}}
                  onOpenFolder={() => void handleOpenFolder()}
                  onToggleDir={(dir) => void handleToggleDir(dir)}
                  onOpenFile={(entry, opts) => void handleOpenFile(entry, opts)}
                  onRefresh={() => void handleRefreshTree()}
                  onCollapseAll={handleCollapseAll}
                  onCreateEntry={handleCreateEntry}
                  onDeleteEntry={handleDeleteEntry}
                  onRenameEntry={handleRenameEntry}
                />
              ) : sidebarTab === "search" ? (
                <SearchPanel
                  workspacePath={workspacePath}
                  focusTrigger={searchFocusTrigger}
                  onOpenMatch={(path, _name, _ext, line, col, preview) =>
                    void openFileAtLocation(path, line, col, preview)
                  }
                />
              ) : sidebarTab === "git" ? (
                <GitPanel
                  workspacePath={workspacePath}
                  status={gitStatus}
                  onRefresh={() => void refreshGitStatus(workspacePath)}
                  onStage={(p) => void handleGitStage(p)}
                  onUnstage={(p) => void handleGitUnstage(p)}
                  onDiscard={(p) => void handleGitDiscard(p)}
                  onCommit={handleGitCommit}
                  onViewDiff={(f) => void handleViewDiff(f)}
                  onViewCommitFileDiff={(c, f) => void handleViewCommitFileDiff(c, f)}
                  onOpenFile={(f) =>
                    void handleOpenFile(
                      {
                        name: f.name,
                        path: f.path,
                        is_dir: false,
                        extension: f.extension,
                        size: 0,
                        has_children: false,
                      },
                      { preview: false, focusEditor: true }
                    )
                  }
                />
              ) : sidebarTab === "debug" ? (
                <DebugPanel
                  workspacePath={workspacePath}
                  debugState={debugState}
                  debugMessage={debugMessage}
                  frames={debugFrames}
                  selectedFrameId={selectedFrameId}
                  variables={debugVars}
                  breakpoints={allBreakpoints}
                  onStartDebug={() => void handleStartDebug()}
                  onAttachJdwp={(h, p) => void handleAttachJdwp(h, p)}
                  onContinue={() => void debugContinue()}
                  onStepOver={() => void debugStepOver()}
                  onStepInto={() => void debugStepInto()}
                  onStepOut={() => void debugStepOut()}
                  onStop={() => void debugStop()}
                  onSelectFrame={(f) => void handleSelectFrame(f)}
                  onJumpToBreakpoint={(bp) =>
                    void openFileAtLocation(bp.file, bp.line, 1, false)
                  }
                  onRemoveBreakpoint={(bp) =>
                    handleToggleBreakpoint(bp.file, bp.line)
                  }
                />
              ) : sidebarTab === "plugins" ? (
                <PluginsPanel
                  plugins={pluginSnap.plugins}
                  commands={pluginSnap.commands}
                  panelData={pluginSnap.panelData}
                  runtimeErrors={pluginSnap.runtimeErrors}
                  lang={settings.language}
                  onReload={() => {
                    void pluginHost
                      .reload(workspacePath)
                      .then(() => showToast("info", "插件已重载"));
                  }}
                  onToggleEnabled={(id, enabled) =>
                    void handleTogglePluginEnabled(id, enabled)
                  }
                  onCreateTemplate={handleCreatePluginTemplate}
                  onInstallFromFolder={() => void handleInstallPluginFromFolder()}
                  onUninstall={(id) => void handleUninstallPlugin(id)}
                  onOpenSource={(plugin) => {
                    if (plugin.entry_path) handleOpenRecentFile(plugin.entry_path);
                  }}
                  onOpenProtocolDoc={() => void handleOpenProtocolDoc()}
                  onExecuteCommand={(cmdId) =>
                    void pluginHost.executeCommand(cmdId)
                  }
                  onClearPanel={() => pluginHost.clearPanel()}
                  onJumpToItem={(item) => {
                    if (item.path) {
                      void openFileAtLocation(
                        item.path,
                        item.line ?? 1,
                        item.column ?? 1,
                        false
                      );
                    }
                  }}
                />
              ) : (
                <OutlinePanel
                  activeFileName={activeTab?.name ?? null}
                  isKotlin={activeIsKotlin}
                  outline={outline}
                  onJumpToSymbol={handleJumpToSymbol}
                />
              )}
            </aside>
            <SplitResizer orientation="vertical" onResize={handleResizeSidebar} />
          </>
        )}

        <main className="flex flex-col flex-1 min-w-0 min-h-0 overflow-hidden">
          <TabBar
            tabs={tabs}
            activeTabPath={activeTabPath}
            onSelectTab={setActiveTabPath}
            onCloseTab={handleCloseTab}
            onPinTab={handlePinTab}
          />

          <div className="flex-1 min-h-0 overflow-hidden">
            {activeTab ? (
              <EditorPane
                workspacePath={workspacePath}
                tab={activeTab}
                theme={effectiveTheme}
                editorSettings={editorSettingsProp}
                openTabPaths={openTabPaths}
                focusNonce={focusNonce}
                pendingJump={pendingJump}
                pendingEditorOp={pendingEditorOp}
                diagnostics={activeEditorDiagnostics}
                gitGutterMarks={gitGutterMarks}
                breakpoints={breakpointsByFile[activeTab.path] ?? []}
                debugActiveLine={
                  debugExecLoc && debugExecLoc.file === activeTab.path
                    ? debugExecLoc.line
                    : null
                }
                onToggleBreakpoint={handleToggleBreakpoint}
                onContentChange={handleContentChange}
                onMarkDirty={handleMarkDirty}
                onCursorChange={handleCursorChange}
                onSave={(path) => void handleSaveTab(path)}
                onJumpConsumed={() => setPendingJump(null)}
                onEditorOpConsumed={() => setPendingEditorOp(null)}
                onJumpToLocation={(filePath, line, col) =>
                  void openFileAtLocation(filePath, line, col, false)
                }
                onNotify={showToast}
                liveContentGetterRef={liveContentGetterRef}
              />
            ) : (
              <WelcomeView
                hasWorkspace={Boolean(workspacePath)}
                hasSampleProject={Boolean(samplePath)}
                recentProjects={recentProjects}
                recentFiles={recentFiles}
                lang={settings.language}
                onOpenFile={() => void handleOpenSingleFile()}
                onOpenFolder={() => void handleOpenFolder()}
                onOpenSample={() => void handleOpenSample()}
                onOpenRecentProject={handleOpenRecentProject}
                onOpenRecentFile={handleOpenRecentFile}
                onClearRecent={handleClearRecent}
              />
            )}
          </div>

          {bottomOpen && (
            <SplitResizer orientation="horizontal" onResize={handleResizeBottom} />
          )}

          <BottomPanel
            open={bottomOpen}
            height={bottomHeight}
            activeTab={bottomTab}
            theme={effectiveTheme}
            lang={settings.language}
            workspacePath={workspacePath}
            activeFilePath={activeTabPath}
            outline={outline}
            logs={runLogs}
            isRunning={isRunning}
            lastRunStatus={lastRunStatus}
            diagnostics={diagnostics}
            lspDiagnostics={allLspDiagnostics}
            onSelectTab={setBottomTab}
            onClose={() => setBottomOpen(false)}
            onClearLogs={() => {
              setRunLogs([]);
              setLastRunStatus(null);
            }}
            onJumpToLocation={(filePath, line, col) =>
              void openFileAtLocation(filePath, line, col, false)
            }
          />
        </main>
      </div>

      <StatusBar
        workspaceName={workspaceName}
        activeTab={activeTab}
        outline={outline}
        gitBranch={gitStatus?.is_repo ? gitStatus.branch : null}
        lspStatus={lspStatusInfo}
        pluginStatusItems={pluginSnap.statusBarItems}
        backgroundTasks={backgroundTasks}
        lang={settings.language}
        tabSize={settings.tabSize}
        onClickGitBranch={() => {
          setSidebarOpen(true);
          setSidebarTab("git");
          void refreshGitStatus(workspacePath);
        }}
        onClickLsp={() => {
          setSettingsSection("lsp");
          setSettingsOpen(true);
        }}
        onClickPluginStatusItem={(item) => {
          if (item.command) {
            void pluginHost.executeCommand(item.command);
          }
        }}
      />

      <CommandPaletteModal
        open={commandPaletteOpen}
        commands={paletteCommands}
        lang={settings.language}
        onClose={() => setCommandPaletteOpen(false)}
      />

      <QuickOpenModal
        open={quickOpenVisible}
        workspacePath={workspacePath}
        onClose={() => setQuickOpenVisible(false)}
        onSelectFile={(entry) =>
          void handleOpenFile(entry, { preview: false, focusEditor: true })
        }
      />

      <DiffModal
        diff={activeDiff}
        subtitle={activeDiffSubtitle}
        onClose={() => {
          setActiveDiff(null);
          setActiveDiffSubtitle(undefined);
        }}
        onOpenFile={(filePath) => {
          const name = getBaseName(filePath);
          void handleOpenFile(
            {
              name,
              path: filePath,
              is_dir: false,
              extension: getFileExtension(name),
              size: 0,
              has_children: false,
            },
            { preview: false, focusEditor: true }
          );
        }}
      />

      <SettingsModal
        open={settingsOpen}
        initialSection={settingsSection}
        settings={settings}
        lspStatus={lspStatusInfo}
        onClose={() => setSettingsOpen(false)}
        onChangeSettings={updateSettings}
        onConnectLsp={async (customPath) => {
          if (!workspacePath) return;
          const info = await lspStart(workspacePath, customPath);
          setLspStatusInfo(info);
          showToast("info", info.message);
        }}
        onDisconnectLsp={async () => {
          await lspStop();
          showToast("info", "已断开外部 LSP，切换回内置智能模式");
        }}
      />

      <AboutModal
        mode={aboutMode}
        lang={settings.language}
        onClose={() => setAboutMode(null)}
      />

      <ConfirmModal
        dialog={confirmDialog}
        onCancel={() => setConfirmDialog(null)}
      />

      {toast && (
        <div
          className="fixed bottom-9 right-4 z-50 px-3.5 py-2 rounded-lg text-[12px] font-medium animate-fade-in"
          style={{
            backgroundColor: "var(--bg-surface)",
            color:
              toast.kind === "error"
                ? "var(--danger)"
                : toast.kind === "success"
                ? "var(--success)"
                : "var(--text-primary)",
            border: "1px solid var(--border-strong)",
            boxShadow: "var(--shadow-popover)",
          }}
        >
          {toast.text}
        </div>
      )}
    </div>
  );
};

export default App;
