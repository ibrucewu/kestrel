import React from "react";
import {
  Bug,
  FolderOpen,
  PanelBottom,
  PanelLeft,
  Play,
  Search,
  Square,
  Sun,
  Moon,
} from "lucide-react";
import type { RunTarget, ThemeMode, UiLanguage } from "../types/ide";
import { getMessages } from "../lib/i18n";
import { KestrelLogo } from "./FileIcon";

interface TitleBarProps {
  workspaceName: string | null;
  theme: ThemeMode;
  lang: UiLanguage;
  sidebarOpen: boolean;
  bottomOpen: boolean;
  targets: RunTarget[];
  selectedTargetId: string | null;
  isRunning: boolean;
  onSelectTarget: (id: string) => void;
  onRun: () => void;
  onDebug: () => void;
  onStop: () => void;
  onToggleSidebar: () => void;
  onToggleBottom: () => void;
  onToggleTheme: () => void;
  onOpenFolder: () => void;
  onOpenQuickSearch: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  workspaceName,
  theme,
  lang,
  sidebarOpen,
  bottomOpen,
  targets,
  selectedTargetId,
  isRunning,
  onSelectTarget,
  onRun,
  onDebug,
  onStop,
  onToggleSidebar,
  onToggleBottom,
  onToggleTheme,
  onOpenFolder,
  onOpenQuickSearch,
}) => {
  const m = getMessages(lang);
  return (
    <header
      className="drag-region select-none-ui flex items-center justify-between shrink-0 px-3"
      style={{
        height: 40,
        backgroundColor: "var(--bg-chrome)",
        borderBottom: "1px solid var(--border-subtle)",
      }}
    >
      {/* Left: macOS traffic light safe area + workspace badge */}
      <div className="flex items-center gap-2 min-w-0" style={{ paddingLeft: 70 }}>
        <div className="flex items-center gap-1.5 no-drag shrink-0">
          <KestrelLogo size={18} />
          <span
            className="text-[12.5px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            Kestrel
          </span>
        </div>

        <span style={{ color: "var(--border-strong)" }}>/</span>

        <button
          type="button"
          onClick={onOpenFolder}
          className="no-drag flex items-center gap-1.5 px-2 py-1 rounded-md text-[12px] transition-colors cursor-pointer min-w-0"
          style={{
            color: workspaceName ? "var(--text-secondary)" : "var(--text-muted)",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
            e.currentTarget.style.color = "var(--text-primary)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.backgroundColor = "transparent";
            e.currentTarget.style.color = workspaceName
              ? "var(--text-secondary)"
              : "var(--text-muted)";
          }}
          title="切换或打开项目目录 (⌘O)"
        >
          <FolderOpen size={13} className="shrink-0" />
          <span className="max-w-[160px] truncate">
            {workspaceName ?? m.openProject}
          </span>
        </button>
      </div>

      {/* Center: minimalist quick open pill */}
      <button
        type="button"
        onClick={onOpenQuickSearch}
        className="no-drag flex items-center justify-between gap-4 px-3 rounded-lg transition-colors cursor-pointer shrink-0"
        style={{
          height: 26,
          minWidth: 240,
          backgroundColor: "var(--bg-pill)",
          border: "1px solid var(--border-subtle)",
          color: "var(--text-muted)",
        }}
        onMouseEnter={(e) => {
          e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
          e.currentTarget.style.borderColor = "var(--border-strong)";
        }}
        onMouseLeave={(e) => {
          e.currentTarget.style.backgroundColor = "var(--bg-pill)";
          e.currentTarget.style.borderColor = "var(--border-subtle)";
        }}
        title="快速模糊打开文件 (⌘P)"
      >
        <span className="flex items-center gap-1.5 text-[11.5px]">
          <Search size={12} />
          <span>
            {workspaceName ? m.searchInWorkspace(workspaceName) : m.quickSearchPlaceholder}
          </span>
        </span>
        <kbd
          className="text-[10px] font-mono-code px-1.5 py-0.5 rounded"
          style={{
            backgroundColor: "var(--bg-surface)",
            color: "var(--text-muted)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          ⌘P
        </kbd>
      </button>

      {/* Right: run pill + layout & theme toggles */}
      <div className="no-drag flex items-center gap-1.5 shrink-0">
        {workspaceName && targets.length > 0 && (
          <div
            className="flex items-center rounded-lg overflow-hidden mr-1"
            style={{
              height: 26,
              backgroundColor: "var(--bg-pill)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            {targets.length > 1 ? (
              <select
                value={selectedTargetId ?? ""}
                onChange={(e) => onSelectTarget(e.target.value)}
                disabled={isRunning}
                className="bg-transparent outline-none text-[11.5px] pl-2 pr-1 cursor-pointer max-w-[140px]"
                style={{ color: "var(--text-secondary)" }}
                title="选择运行目标"
              >
                {targets.map((t) => (
                  <option
                    key={t.id}
                    value={t.id}
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {t.label}
                  </option>
                ))}
              </select>
            ) : (
              <span
                className="text-[11.5px] pl-2.5 pr-1.5"
                style={{ color: "var(--text-secondary)" }}
              >
                {targets[0].label}
              </span>
            )}

            <button
              type="button"
              onClick={isRunning ? onStop : onRun}
              className="flex items-center justify-center px-2 h-full transition-colors cursor-pointer hover:bg-[var(--bg-pill-hover)]"
              style={{
                borderLeft: "1px solid var(--border-subtle)",
                color: isRunning ? "var(--danger)" : "var(--success)",
              }}
              title={isRunning ? m.stopTooltip : m.runTooltip}
            >
              {isRunning ? (
                <Square size={11} fill="currentColor" />
              ) : (
                <Play size={11.5} fill="currentColor" />
              )}
            </button>

            <button
              type="button"
              onClick={onDebug}
              className="flex items-center justify-center px-2 h-full transition-colors cursor-pointer hover:bg-[var(--bg-pill-hover)]"
              style={{
                borderLeft: "1px solid var(--border-subtle)",
                color: "var(--accent-soft)",
              }}
              title={m.debugTooltip}
            >
              <Bug size={11.5} />
            </button>
          </div>
        )}

        <button
          type="button"
          onClick={onToggleSidebar}
          className="p-1.5 rounded-md transition-colors cursor-pointer"
          style={{
            color: sidebarOpen ? "var(--text-primary)" : "var(--text-muted)",
            backgroundColor: sidebarOpen ? "var(--bg-pill)" : "transparent",
          }}
          title={m.toggleSidebar}
        >
          <PanelLeft size={14} />
        </button>
        <button
          type="button"
          onClick={onToggleBottom}
          className="p-1.5 rounded-md transition-colors cursor-pointer"
          style={{
            color: bottomOpen ? "var(--text-primary)" : "var(--text-muted)",
            backgroundColor: bottomOpen ? "var(--bg-pill)" : "transparent",
          }}
          title={m.toggleBottom}
        >
          <PanelBottom size={14} />
        </button>
        <button
          type="button"
          onClick={onToggleTheme}
          className="p-1.5 rounded-md transition-colors cursor-pointer"
          style={{ color: "var(--text-secondary)" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
            e.currentTarget.style.color = "var(--text-primary)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.backgroundColor = "transparent";
            e.currentTarget.style.color = "var(--text-secondary)";
          }}
          title={theme === "dark" ? m.switchToLight : m.switchToDark}
        >
          {theme === "dark" ? <Sun size={14} /> : <Moon size={14} />}
        </button>
      </div>
    </header>
  );
};
