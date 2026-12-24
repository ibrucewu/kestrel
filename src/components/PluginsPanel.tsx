import React, { useState } from "react";
import {
  AlertCircle,
  BookOpen,
  ChevronDown,
  ChevronRight,
  Code2,
  FolderPlus,
  Play,
  Plus,
  Puzzle,
  RefreshCw,
  Trash2,
  X,
} from "lucide-react";
import type {
  LoadedPlugin,
  PluginCommandEntry,
  PluginPanelData,
  PluginPanelItem,
  UiLanguage,
} from "../types/ide";

interface PluginsPanelProps {
  plugins: LoadedPlugin[];
  commands: PluginCommandEntry[];
  panelData: PluginPanelData | null;
  runtimeErrors: Record<string, string>;
  lang: UiLanguage;
  onReload: () => void;
  onToggleEnabled: (pluginId: string, enabled: boolean) => void;
  onCreateTemplate: (name: string) => Promise<void>;
  onInstallFromFolder: () => void;
  onUninstall: (pluginId: string) => void;
  onOpenSource: (plugin: LoadedPlugin) => void;
  onOpenProtocolDoc: () => void;
  onExecuteCommand: (commandId: string) => void;
  onClearPanel: () => void;
  onJumpToItem: (item: PluginPanelItem) => void;
}

export const PluginsPanel: React.FC<PluginsPanelProps> = ({
  plugins,
  commands,
  panelData,
  runtimeErrors,
  lang,
  onReload,
  onToggleEnabled,
  onCreateTemplate,
  onInstallFromFolder,
  onUninstall,
  onOpenSource,
  onOpenProtocolDoc,
  onExecuteCommand,
  onClearPanel,
  onJumpToItem,
}) => {
  const zh = lang !== "en-US";
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [expandedId, setExpandedId] = useState<string | null>(
    "com.kestrel.kotlin-toolkit"
  );

  const handleSubmitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newName.trim();
    if (!trimmed) return;
    await onCreateTemplate(trimmed);
    setNewName("");
    setCreating(false);
  };

  return (
    <div className="select-none-ui flex flex-col h-full w-full overflow-hidden">
      {/* Header */}
      <div
        className="flex items-center justify-between px-3 shrink-0"
        style={{
          height: 36,
          borderBottom: "1px solid var(--border-subtle)",
        }}
      >
        <span
          className="text-[11px] font-semibold uppercase tracking-wider flex items-center gap-1.5"
          style={{ color: "var(--text-secondary)" }}
        >
          <Puzzle size={12} style={{ color: "var(--accent-soft)" }} />
          {zh ? "插件" : "Plugins"}
          <span
            className="text-[10px] font-normal px-1.5 py-0.2 rounded-full"
            style={{
              backgroundColor: "var(--bg-surface-hover)",
              color: "var(--text-muted)",
            }}
          >
            {plugins.filter((p) => p.enabled).length}/{plugins.length}
          </span>
        </span>
        <div className="flex items-center gap-0.5">
          <button
            type="button"
            title={zh ? "新建插件模板" : "New Plugin Template"}
            onClick={() => setCreating((v) => !v)}
            className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer transition-colors"
            style={{ color: "var(--text-muted)" }}
          >
            <Plus size={13} />
          </button>
          <button
            type="button"
            title={zh ? "从本地目录安装插件" : "Install from Folder"}
            onClick={onInstallFromFolder}
            className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer transition-colors"
            style={{ color: "var(--text-muted)" }}
          >
            <FolderPlus size={13} />
          </button>
          <button
            type="button"
            title={zh ? "打开插件协议文档" : "Open Protocol Doc"}
            onClick={onOpenProtocolDoc}
            className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer transition-colors"
            style={{ color: "var(--text-muted)" }}
          >
            <BookOpen size={13} />
          </button>
          <button
            type="button"
            title={zh ? "重载全部插件" : "Reload Plugins"}
            onClick={onReload}
            className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer transition-colors"
            style={{ color: "var(--text-muted)" }}
          >
            <RefreshCw size={12.5} />
          </button>
        </div>
      </div>

      {/* Inline create template input */}
      {creating && (
        <form
          onSubmit={(e) => void handleSubmitCreate(e)}
          className="px-2.5 py-2 flex items-center gap-1.5 shrink-0"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <input
            type="text"
            autoFocus
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder={zh ? "插件名称 (如 My Helper)" : "Plugin name..."}
            className="flex-1 min-w-0 text-[12px] px-2 py-1 rounded outline-none"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-strong)",
            }}
          />
          <button
            type="submit"
            className="text-[11px] font-medium px-2 py-1 rounded cursor-pointer shrink-0"
            style={{ backgroundColor: "var(--accent)", color: "#ffffff" }}
          >
            {zh ? "创建" : "Create"}
          </button>
        </form>
      )}

      {/* Plugin list */}
      <div className="flex-1 min-h-0 overflow-y-auto p-2 flex flex-col gap-2">
        {plugins.length === 0 ? (
          <div
            className="text-center py-8 px-3 text-[12px] leading-relaxed"
            style={{ color: "var(--text-muted)" }}
          >
            {zh ? "暂无已安装的插件" : "No plugins installed"}
          </div>
        ) : (
          plugins.map((plugin) => {
            const { manifest } = plugin;
            const errMsg = plugin.load_error ?? runtimeErrors[manifest.id];
            const isExpanded = expandedId === manifest.id;
            const pluginCmds = commands.filter((c) => c.pluginId === manifest.id);

            return (
              <div
                key={`${plugin.scope}:${manifest.id}`}
                className="rounded-lg p-2.5 transition-colors"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      setExpandedId((curr) =>
                        curr === manifest.id ? null : manifest.id
                      )
                    }
                    className="flex items-center gap-1.5 min-w-0 text-left cursor-pointer"
                  >
                    <span style={{ color: "var(--text-muted)" }}>
                      {isExpanded ? (
                        <ChevronDown size={13} />
                      ) : (
                        <ChevronRight size={13} />
                      )}
                    </span>
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span
                          className="text-[12.5px] font-medium truncate"
                          style={{ color: "var(--text-primary)" }}
                        >
                          {manifest.name}
                        </span>
                        <span
                          className="text-[9.5px] font-mono-code px-1 rounded uppercase shrink-0"
                          style={{
                            backgroundColor: "var(--accent-bg)",
                            color: "var(--accent-soft)",
                          }}
                        >
                          {manifest.runtime}
                        </span>
                      </div>
                      <div
                        className="text-[10.5px] font-mono-code truncate"
                        style={{ color: "var(--text-muted)" }}
                      >
                        v{manifest.version} · {plugin.scope === "workspace" ? (zh ? "工作区" : "Workspace") : (zh ? "全局" : "Global")}
                      </div>
                    </div>
                  </button>

                  {/* Enable / Disable switch */}
                  <button
                    type="button"
                    onClick={() => onToggleEnabled(manifest.id, !plugin.enabled)}
                    title={plugin.enabled ? (zh ? "禁用插件" : "Disable") : (zh ? "启用插件" : "Enable")}
                    className="relative w-7 h-4 rounded-full transition-colors cursor-pointer shrink-0 mt-0.5"
                    style={{
                      backgroundColor: plugin.enabled
                        ? "var(--accent)"
                        : "var(--bg-surface-hover)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    <span
                      className="absolute top-0.5 w-2.5 h-2.5 rounded-full transition-transform"
                      style={{
                        backgroundColor: "#ffffff",
                        left: plugin.enabled ? 13 : 2,
                      }}
                    />
                  </button>
                </div>

                {manifest.description && (
                  <p
                    className="mt-1.5 text-[11.5px] leading-snug"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {manifest.description}
                  </p>
                )}

                {errMsg && (
                  <div
                    className="mt-2 px-2 py-1.5 rounded text-[11px] flex items-start gap-1.5 break-all"
                    style={{
                      backgroundColor: "rgba(248, 113, 113, 0.12)",
                      color: "var(--danger)",
                    }}
                  >
                    <AlertCircle size={12} className="shrink-0 mt-0.5" />
                    <span>{errMsg}</span>
                  </div>
                )}

                {isExpanded && (
                  <div
                    className="mt-2.5 pt-2 flex flex-col gap-2"
                    style={{ borderTop: "1px solid var(--border-subtle)" }}
                  >
                    {manifest.permissions.length > 0 && (
                      <div className="flex flex-wrap gap-1">
                        {manifest.permissions.map((perm) => (
                          <span
                            key={perm}
                            className="text-[9.5px] font-mono-code px-1.5 py-0.5 rounded"
                            style={{
                              backgroundColor: "var(--bg-editor)",
                              color: "var(--text-muted)",
                              border: "1px solid var(--border-subtle)",
                            }}
                          >
                            {perm}
                          </span>
                        ))}
                      </div>
                    )}

                    {pluginCmds.length > 0 && (
                      <div className="flex flex-col gap-1">
                        {pluginCmds.map((cmd) => (
                          <button
                            key={cmd.id}
                            type="button"
                            onClick={() => onExecuteCommand(cmd.id)}
                            className="flex items-center gap-1.5 px-2 py-1 rounded text-[11.5px] text-left cursor-pointer transition-colors hover:bg-[var(--bg-surface-hover)]"
                            style={{ color: "var(--text-primary)" }}
                          >
                            <Play
                              size={10.5}
                              style={{ color: "var(--accent-soft)" }}
                              className="shrink-0"
                            />
                            <span className="truncate">{cmd.title}</span>
                          </button>
                        ))}
                      </div>
                    )}

                    <div className="flex items-center gap-1.5 pt-0.5">
                      {plugin.entry_path && (
                        <button
                          type="button"
                          onClick={() => onOpenSource(plugin)}
                          className="flex items-center gap-1 px-2 py-1 rounded text-[10.5px] cursor-pointer hover:bg-[var(--bg-surface-hover)] transition-colors"
                          style={{
                            color: "var(--text-secondary)",
                            border: "1px solid var(--border-subtle)",
                          }}
                        >
                          <Code2 size={11} />
                          {zh ? "源码" : "Source"}
                        </button>
                      )}
                      {plugin.scope === "global" && (
                        <button
                          type="button"
                          onClick={() => onUninstall(manifest.id)}
                          className="flex items-center gap-1 px-2 py-1 rounded text-[10.5px] cursor-pointer hover:bg-[var(--bg-surface-hover)] transition-colors ml-auto"
                          style={{ color: "var(--danger)" }}
                        >
                          <Trash2 size={11} />
                          {zh ? "卸载" : "Uninstall"}
                        </button>
                      )}
                    </div>
                  </div>
                )}
              </div>
            );
          })
        )}

        {/* Plugin Protocol Hint Card */}
        <button
          type="button"
          onClick={onOpenProtocolDoc}
          className="mt-1 rounded-lg px-2.5 py-2 flex items-center justify-between text-left cursor-pointer transition-colors hover:bg-[var(--bg-surface-hover)]"
          style={{
            backgroundColor: "var(--bg-editor)",
            border: "1px dashed var(--border-strong)",
          }}
        >
          <div className="min-w-0">
            <div
              className="text-[11.5px] font-medium"
              style={{ color: "var(--text-primary)" }}
            >
              {zh ? "开放插件协议 v1.0" : "Plugin Protocol v1.0"}
            </div>
            <div
              className="text-[10.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {zh ? "支持 JS / Rust / Python / Kotlin" : "JS / Rust / Python / Kotlin"}
            </div>
          </div>
          <BookOpen size={13} style={{ color: "var(--accent-soft)" }} />
        </button>
      </div>

      {/* Plugin Result Output Panel (e.g., TODO scanner hits) */}
      {panelData && (
        <div
          className="shrink-0 flex flex-col max-h-[42%] overflow-hidden"
          style={{
            borderTop: "1px solid var(--border-strong)",
            backgroundColor: "var(--bg-chrome)",
          }}
        >
          <div
            className="flex items-center justify-between px-3 py-1.5 shrink-0"
            style={{ borderBottom: "1px solid var(--border-subtle)" }}
          >
            <span
              className="text-[11px] font-medium truncate"
              style={{ color: "var(--text-primary)" }}
            >
              {panelData.title} ({panelData.items.length})
            </span>
            <button
              type="button"
              onClick={onClearPanel}
              className="p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
              style={{ color: "var(--text-muted)" }}
            >
              <X size={12} />
            </button>
          </div>
          <div className="flex-1 min-h-0 overflow-y-auto p-1.5 flex flex-col gap-0.5">
            {panelData.items.length === 0 ? (
              <div
                className="text-[11px] px-2 py-3 text-center"
                style={{ color: "var(--text-muted)" }}
              >
                {zh ? "无结果" : "No items"}
              </div>
            ) : (
              panelData.items.map((item, idx) => (
                <button
                  key={`${item.label}-${idx}`}
                  type="button"
                  onClick={() => onJumpToItem(item)}
                  className="px-2 py-1.5 rounded text-left hover:bg-[var(--bg-surface-hover)] cursor-pointer transition-colors"
                >
                  <div
                    className="text-[11.5px] truncate"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {item.label}
                  </div>
                  {item.detail && (
                    <div
                      className="text-[10px] font-mono-code truncate"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {item.detail}
                    </div>
                  )}
                </button>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
};
