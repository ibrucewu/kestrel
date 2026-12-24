import React from "react";
import { AlertCircle, CheckCircle2, Cpu, GitBranch, Zap } from "lucide-react";
import type {
  BackgroundProgressTask,
  LspStatusInfo,
  OpenTab,
  ParseOutlineResult,
  PluginStatusBarItem,
  UiLanguage,
} from "../types/ide";
import { getLanguageLabel, isKotlinFile } from "../lib/kotlinLang";
import { getMessages } from "../lib/i18n";

interface StatusBarProps {
  workspaceName: string | null;
  activeTab: OpenTab | null;
  outline: ParseOutlineResult | null;
  gitBranch: string | null;
  lspStatus: LspStatusInfo | null;
  pluginStatusItems: PluginStatusBarItem[];
  backgroundTasks: BackgroundProgressTask[];
  lang: UiLanguage;
  tabSize: 2 | 4;
  onClickGitBranch: () => void;
  onClickLsp: () => void;
  onClickPluginStatusItem: (item: PluginStatusBarItem) => void;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  workspaceName,
  activeTab,
  outline,
  gitBranch,
  lspStatus,
  pluginStatusItems,
  backgroundTasks,
  lang,
  tabSize,
  onClickGitBranch,
  onClickLsp,
  onClickPluginStatusItem,
}) => {
  const m = getMessages(lang);
  const isKt = activeTab ? isKotlinFile(activeTab.extension) : false;
  const activeTask = backgroundTasks[0] ?? null;
  const extraTaskCount = Math.max(0, backgroundTasks.length - 1);
  const taskPercent =
    activeTask && typeof activeTask.percentage === "number"
      ? Math.max(0, Math.min(100, Math.round(activeTask.percentage)))
      : null;

  return (
    <footer
      className="select-none-ui flex items-center justify-between shrink-0 px-3 text-[11px]"
      style={{
        height: 24,
        backgroundColor: "var(--bg-chrome)",
        borderTop: "1px solid var(--border-subtle)",
        color: "var(--text-muted)",
      }}
    >
      <div className="flex items-center gap-3 min-w-0">
        <span className="flex items-center gap-1.5 truncate">
          <span
            className="w-1.5 h-1.5 rounded-full shrink-0"
            style={{
              backgroundColor: workspaceName ? "var(--success)" : "var(--text-muted)",
            }}
          />
          <span style={{ color: "var(--text-secondary)" }}>
            {workspaceName ?? m.noProject}
          </span>
        </span>

        {gitBranch && (
          <button
            type="button"
            onClick={onClickGitBranch}
            className="flex items-center gap-1 hover:text-[var(--text-primary)] cursor-pointer transition-colors"
            style={{ color: "var(--text-secondary)" }}
            title="打开 Git 面板 (⌘⇧G)"
          >
            <GitBranch size={11} />
            <span className="font-mono-code text-[10.5px]">{gitBranch}</span>
          </button>
        )}

        {workspaceName && (
          <button
            type="button"
            onClick={onClickLsp}
            className="flex items-center gap-1 font-mono-code text-[10.5px] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
            title={lspStatus?.message ?? "点击配置 Kotlin LSP"}
          >
            <Cpu
              size={10.5}
              style={{
                color:
                  lspStatus?.mode === "external"
                    ? "var(--success)"
                    : "var(--accent-soft)",
              }}
            />
            <span>
              LSP:{" "}
              {lspStatus?.mode === "external"
                ? lspStatus.server_name
                : m.lspBuiltin}
            </span>
          </button>
        )}

        {isKt && outline && (
          <span className="flex items-center gap-1.5 font-mono-code text-[10.5px]">
            {outline.has_syntax_errors ? (
              <span className="flex items-center gap-1" style={{ color: "var(--danger)" }}>
                <AlertCircle size={11} />
                {m.syntaxErrors(outline.error_lines.length)}
              </span>
            ) : (
              <span className="flex items-center gap-1" style={{ color: "var(--success)" }}>
                <CheckCircle2 size={11} />
                {m.syntaxOk}
              </span>
            )}
            <span className="opacity-60">·</span>
            <span className="flex items-center gap-0.5">
              <Zap size={10} style={{ color: "var(--accent-soft)" }} />
              {(outline.parse_time_us / 1000).toFixed(2)}ms
            </span>
          </span>
        )}
      </div>

      <div className="flex items-center gap-3 font-mono-code text-[10.5px] shrink-0">
        {activeTab && (
          <>
            {pluginStatusItems.map((item) => (
              <button
                key={item.key}
                type="button"
                title={item.tooltip ?? item.text}
                onClick={() => onClickPluginStatusItem(item)}
                className="px-1.5 py-0 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer transition-colors"
                style={{ color: "var(--accent-soft)" }}
              >
                {item.text}
              </button>
            ))}
            <span>
              Ln {activeTab.cursorLine}, Col {activeTab.cursorCol}
            </span>
            <span>UTF-8</span>
            <span>{tabSize} Spaces</span>
            <span style={{ color: "var(--text-secondary)" }}>
              {getLanguageLabel(activeTab.name, activeTab.extension)}
            </span>
          </>
        )}

        {activeTask && (
          <div
            className="flex items-center gap-2 pl-2"
            style={{
              borderLeft: activeTab ? "1px solid var(--border-subtle)" : "none",
            }}
            title={[activeTask.title, activeTask.message].filter(Boolean).join(" — ")}
          >
            <span
              className="truncate max-w-[160px] text-[10.5px] font-sans"
              style={{ color: "var(--text-secondary)" }}
            >
              {activeTask.message || activeTask.title}
              {extraTaskCount > 0 ? ` (+${extraTaskCount})` : ""}
            </span>
            <div
              className="relative w-[72px] h-[5px] rounded-full overflow-hidden shrink-0"
              style={{ backgroundColor: "var(--bg-surface-hover)" }}
            >
              {taskPercent !== null ? (
                <div
                  className="h-full rounded-full transition-all duration-200 ease-out"
                  style={{
                    width: `${taskPercent}%`,
                    backgroundColor: "var(--accent)",
                  }}
                />
              ) : (
                <div
                  className="kestrel-progress-indeterminate h-full rounded-full"
                  style={{ backgroundColor: "var(--accent)" }}
                />
              )}
            </div>
            {taskPercent !== null && (
              <span className="text-[10px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                {taskPercent}%
              </span>
            )}
          </div>
        )}
      </div>
    </footer>
  );
};
