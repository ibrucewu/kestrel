import {
  listPlugins,
  readFileContent,
  runStdioPluginCommand,
  searchFiles,
} from "./tauri";
import type {
  LoadedPlugin,
  LspCompletionItem,
  PluginCommandEntry,
  PluginPanelData,
  PluginPanelItem,
  PluginStatusBarItem,
  StdioPluginResponse,
} from "../types/ide";

export interface PluginActiveDocument {
  path: string;
  name: string;
  extension: string | null;
  content: string;
  cursorLine: number;
  cursorCol: number;
  isReadOnly: boolean;
}

export interface PluginHostBridge {
  getWorkspacePath: () => string | null;
  getActiveDocument: () => PluginActiveDocument | null;
  replaceActiveContent: (text: string) => void;
  insertActiveText: (text: string) => void;
  jumpToLocation: (path: string, line: number, col: number) => void;
  showToast: (kind: "info" | "success" | "error", text: string) => void;
}

export interface PluginHostSnapshot {
  plugins: LoadedPlugin[];
  commands: PluginCommandEntry[];
  statusBarItems: PluginStatusBarItem[];
  panelData: PluginPanelData | null;
  runtimeErrors: Record<string, string>;
}

type CompletionProviderFn = (ctx: {
  language: string;
  prefix: string;
  content: string;
  line: number;
  column: number;
}) => Array<{
  label: string;
  kind?: string;
  detail?: string;
  insertText?: string;
  documentation?: string;
}>;

interface RegisteredCommand {
  entry: PluginCommandEntry;
  handler: () => unknown | Promise<unknown>;
}

interface RegisteredCompletionProvider {
  pluginId: string;
  language: string;
  provider: CompletionProviderFn;
}

interface PluginLifecycle {
  deactivate?: () => void;
  saveListeners: Array<(doc: PluginActiveDocument) => void>;
  activeDocListeners: Array<(doc: PluginActiveDocument | null) => void>;
}

const PROTOCOL_VERSION = "1.0";

function isPrefixMatch(candidate: string, prefix: string): boolean {
  if (!prefix) return true;
  return candidate.toLowerCase().includes(prefix.toLowerCase());
}

export class PluginHost {
  private bridge: PluginHostBridge | null = null;
  private listeners = new Set<(snap: PluginHostSnapshot) => void>();
  private plugins: LoadedPlugin[] = [];
  private commands = new Map<string, RegisteredCommand>();
  private statusItems = new Map<string, PluginStatusBarItem>();
  private panelData: PluginPanelData | null = null;
  private runtimeErrors: Record<string, string> = {};
  private completionProviders: RegisteredCompletionProvider[] = [];
  private lifecycles = new Map<string, PluginLifecycle>();

  configureBridge(bridge: PluginHostBridge) {
    this.bridge = bridge;
  }

  subscribe(listener: (snap: PluginHostSnapshot) => void): () => void {
    this.listeners.add(listener);
    listener(this.getSnapshot());
    return () => {
      this.listeners.delete(listener);
    };
  }

  getSnapshot(): PluginHostSnapshot {
    return {
      plugins: this.plugins,
      commands: Array.from(this.commands.values()).map((c) => c.entry),
      statusBarItems: Array.from(this.statusItems.values()),
      panelData: this.panelData,
      runtimeErrors: { ...this.runtimeErrors },
    };
  }

  private emit() {
    const snap = this.getSnapshot();
    for (const listener of this.listeners) {
      listener(snap);
    }
  }

  private recordError(pluginId: string, err: unknown) {
    const msg = err instanceof Error ? err.message : String(err);
    this.runtimeErrors[pluginId] = msg;
    this.emit();
  }

  clearPanel() {
    this.panelData = null;
    this.emit();
  }

  private teardownAll() {
    for (const [pluginId, lc] of this.lifecycles.entries()) {
      try {
        lc.deactivate?.();
      } catch (err) {
        this.recordError(pluginId, err);
      }
    }
    this.lifecycles.clear();
    this.commands.clear();
    this.statusItems.clear();
    this.completionProviders = [];
    this.runtimeErrors = {};
  }

  async reload(workspacePath: string | null): Promise<PluginHostSnapshot> {
    this.teardownAll();
    try {
      this.plugins = await listPlugins(workspacePath);
    } catch (err) {
      this.bridge?.showToast("error", `加载插件列表失败：${String(err)}`);
      this.plugins = [];
      this.emit();
      return this.getSnapshot();
    }

    for (const plugin of this.plugins) {
      if (!plugin.enabled || plugin.load_error) continue;
      this.activatePlugin(plugin);
    }

    this.emit();
    return this.getSnapshot();
  }

  private createScopedApi(plugin: LoadedPlugin, lc: PluginLifecycle) {
    const perms = new Set(plugin.manifest.permissions);
    const pluginId = plugin.manifest.id;
    const pluginName = plugin.manifest.name;

    const assertPerm = (perm: string) => {
      if (!perms.has(perm)) {
        throw new Error(`插件 [${pluginName}] 缺少权限: ${perm}`);
      }
    };

    const storagePrefix = `kestrel.plugin.storage.${pluginId}.`;

    return {
      protocolVersion: PROTOCOL_VERSION,
      pluginId,
      commands: {
        register: (
          id: string,
          handler: () => unknown | Promise<unknown>,
          meta?: { title?: string; description?: string; shortcut?: string }
        ) => {
          assertPerm("ui:command");
          const contributed = plugin.manifest.contributes.commands.find(
            (c) => c.id === id
          );
          this.commands.set(id, {
            entry: {
              id,
              pluginId,
              pluginName,
              title: meta?.title ?? contributed?.title ?? id,
              description: meta?.description ?? contributed?.description ?? undefined,
              shortcut: meta?.shortcut ?? contributed?.shortcut ?? undefined,
            },
            handler,
          });
          this.emit();
        },
        execute: (id: string) => this.executeCommand(id),
      },
      editor: {
        getActiveDocument: () => {
          assertPerm("editor:read");
          return this.bridge?.getActiveDocument() ?? null;
        },
        replaceContent: (text: string) => {
          assertPerm("editor:write");
          this.bridge?.replaceActiveContent(String(text));
        },
        insertText: (text: string) => {
          assertPerm("editor:write");
          this.bridge?.insertActiveText(String(text));
        },
        jumpTo: (path: string, line: number, col = 1) => {
          this.bridge?.jumpToLocation(path, Math.max(1, line), Math.max(1, col));
        },
        onDidSave: (fn: (doc: PluginActiveDocument) => void) => {
          assertPerm("editor:read");
          if (typeof fn === "function") lc.saveListeners.push(fn);
        },
        onDidChangeActiveDocument: (fn: (doc: PluginActiveDocument | null) => void) => {
          assertPerm("editor:read");
          if (typeof fn === "function") lc.activeDocListeners.push(fn);
        },
      },
      workspace: {
        getRootPath: () => {
          assertPerm("workspace:read");
          return this.bridge?.getWorkspacePath() ?? null;
        },
        readFile: async (path: string) => {
          assertPerm("workspace:read");
          const res = await readFileContent(path);
          return res.content;
        },
        searchFiles: async (query: string) => {
          assertPerm("workspace:read");
          const root = this.bridge?.getWorkspacePath();
          if (!root) return [];
          const res = await searchFiles(root, query, 50);
          return res.matches;
        },
      },
      languages: {
        registerCompletionProvider: (language: string, provider: CompletionProviderFn) => {
          assertPerm("completion:provide");
          if (typeof provider === "function") {
            this.completionProviders.push({ pluginId, language, provider });
          }
        },
      },
      ui: {
        showToast: (
          message: string,
          kind: "info" | "success" | "error" = "info"
        ) => {
          assertPerm("ui:toast");
          this.bridge?.showToast(kind, String(message));
        },
        setStatusBarItem: (item: {
          id: string;
          text: string;
          tooltip?: string;
          command?: string;
        }) => {
          assertPerm("ui:statusbar");
          const key = `${pluginId}::${item.id}`;
          if (!item.text) {
            this.statusItems.delete(key);
          } else {
            this.statusItems.set(key, {
              key,
              pluginId,
              id: item.id,
              text: item.text,
              tooltip: item.tooltip,
              command: item.command,
            });
          }
          this.emit();
        },
        showPanel: (title: string, items: PluginPanelItem[]) => {
          assertPerm("ui:panel");
          this.panelData = {
            pluginId,
            pluginName,
            title,
            items: Array.isArray(items) ? items : [],
          };
          this.emit();
        },
      },
      storage: {
        get: (key: string): unknown => {
          try {
            const raw = window.localStorage.getItem(storagePrefix + key);
            return raw ? JSON.parse(raw) : null;
          } catch {
            return null;
          }
        },
        set: (key: string, value: unknown) => {
          try {
            window.localStorage.setItem(storagePrefix + key, JSON.stringify(value));
          } catch {
            // ignore quota errors
          }
        },
      },
    };
  }

  private applyStdioResponse(plugin: LoadedPlugin, resp: StdioPluginResponse) {
    if (!resp.ok && resp.error) {
      this.recordError(plugin.manifest.id, resp.error);
      this.bridge?.showToast("error", `${plugin.manifest.name}: ${resp.error}`);
      return;
    }
    if (typeof resp.replaceContent === "string") {
      this.bridge?.replaceActiveContent(resp.replaceContent);
    }
    if (typeof resp.insertText === "string") {
      this.bridge?.insertActiveText(resp.insertText);
    }
    if (resp.statusBar) {
      const key = `${plugin.manifest.id}::${resp.statusBar.id}`;
      if (!resp.statusBar.text) {
        this.statusItems.delete(key);
      } else {
        this.statusItems.set(key, {
          key,
          pluginId: plugin.manifest.id,
          id: resp.statusBar.id,
          text: resp.statusBar.text,
          tooltip: resp.statusBar.tooltip ?? undefined,
          command: resp.statusBar.command ?? undefined,
        });
      }
    }
    if (resp.panelTitle || resp.panelItems) {
      this.panelData = {
        pluginId: plugin.manifest.id,
        pluginName: plugin.manifest.name,
        title: resp.panelTitle ?? plugin.manifest.name,
        items: resp.panelItems ?? [],
      };
    }
    if (resp.toast) {
      const kind =
        resp.toastKind === "error" || resp.toastKind === "success"
          ? resp.toastKind
          : "info";
      this.bridge?.showToast(kind, resp.toast);
    }
    this.emit();
  }

  private activatePlugin(plugin: LoadedPlugin) {
    const pluginId = plugin.manifest.id;
    const lc: PluginLifecycle = {
      saveListeners: [],
      activeDocListeners: [],
    };
    this.lifecycles.set(pluginId, lc);

    // Register snippet contributions automatically if present
    const snippets = plugin.manifest.contributes.snippets ?? [];
    if (
      snippets.length > 0 &&
      plugin.manifest.permissions.includes("completion:provide")
    ) {
      this.completionProviders.push({
        pluginId,
        language: "kotlin",
        provider: ({ prefix }) =>
          snippets
            .filter((s) => isPrefixMatch(s.prefix, prefix))
            .map((s) => ({
              label: s.label || s.prefix,
              kind: "keyword",
              detail: s.detail ?? `${plugin.manifest.name} 片段`,
              insertText: s.body,
            })),
      });
    }

    // Stdio runtime: auto-bind contributed commands to JSON-over-stdio invocation
    if (plugin.manifest.runtime === "stdio") {
      for (const cmd of plugin.manifest.contributes.commands ?? []) {
        this.commands.set(cmd.id, {
          entry: {
            id: cmd.id,
            pluginId,
            pluginName: plugin.manifest.name,
            title: cmd.title,
            description: cmd.description ?? undefined,
            shortcut: cmd.shortcut ?? undefined,
          },
          handler: async () => {
            const doc = this.bridge?.getActiveDocument() ?? null;
            const resp = await runStdioPluginCommand(
              pluginId,
              this.bridge?.getWorkspacePath() ?? null,
              cmd.id,
              { document: doc }
            );
            this.applyStdioResponse(plugin, resp);
          },
        });
      }
      return;
    }

    // JS runtime: execute `main.js` inside a scoped Function wrapper
    if (plugin.manifest.runtime === "js" && plugin.entry_code) {
      try {
        const api = this.createScopedApi(plugin, lc);
        const factory = new Function(
          "api",
          `"use strict";\n${plugin.entry_code}\nreturn {\n  activate: typeof activate === "function" ? activate : undefined,\n  deactivate: typeof deactivate === "function" ? deactivate : undefined,\n};`
        );
        const mod = factory(api) as {
          activate?: (a: typeof api) => void;
          deactivate?: () => void;
        };
        lc.deactivate = mod?.deactivate;
        mod?.activate?.(api);
      } catch (err) {
        this.recordError(pluginId, err);
      }
    }
  }

  async executeCommand(commandId: string): Promise<boolean> {
    const reg = this.commands.get(commandId);
    if (!reg) return false;
    try {
      await reg.handler();
      return true;
    } catch (err) {
      this.recordError(reg.entry.pluginId, err);
      this.bridge?.showToast(
        "error",
        `插件命令执行失败 (${reg.entry.title})：${String(err)}`
      );
      return false;
    }
  }

  notifyDidSave(doc: PluginActiveDocument) {
    for (const [pluginId, lc] of this.lifecycles.entries()) {
      for (const fn of lc.saveListeners) {
        try {
          fn(doc);
        } catch (err) {
          this.recordError(pluginId, err);
        }
      }
    }
  }

  notifyActiveDocumentChanged(doc: PluginActiveDocument | null) {
    for (const [pluginId, lc] of this.lifecycles.entries()) {
      for (const fn of lc.activeDocListeners) {
        try {
          fn(doc);
        } catch (err) {
          this.recordError(pluginId, err);
        }
      }
    }
  }

  getCompletions(
    language: string,
    prefix: string,
    content: string,
    line: number,
    column: number
  ): LspCompletionItem[] {
    const out: LspCompletionItem[] = [];
    for (const reg of this.completionProviders) {
      if (reg.language !== "*" && reg.language.toLowerCase() !== language.toLowerCase()) {
        continue;
      }
      try {
        const items = reg.provider({ language, prefix, content, line, column });
        for (const it of items ?? []) {
          out.push({
            label: it.label,
            kind: it.kind ?? "keyword",
            detail: it.detail ?? null,
            insert_text: it.insertText ?? null,
            documentation: it.documentation ?? null,
            auto_import: null,
          });
        }
      } catch (err) {
        this.recordError(reg.pluginId, err);
      }
    }
    return out;
  }
}

export const pluginHost = new PluginHost();
