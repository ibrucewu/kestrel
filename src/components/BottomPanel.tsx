import React, { useEffect, useRef } from "react";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Loader2,
  Trash2,
  X,
} from "lucide-react";
import type {
  BottomTab,
  BuildDiagnostic,
  LspDiagnostic,
  ParseOutlineResult,
  RunLogEntry,
  ThemeMode,
  UiLanguage,
} from "../types/ide";
import { getMessages } from "../lib/i18n";
import { TerminalView } from "./TerminalView";
import { getBaseName } from "../lib/kotlinLang";

interface BottomPanelProps {
  open: boolean;
  height: number;
  activeTab: BottomTab;
  theme: ThemeMode;
  lang: UiLanguage;
  workspacePath: string | null;
  activeFilePath: string | null;
  outline: ParseOutlineResult | null;
  logs: RunLogEntry[];
  isRunning: boolean;
  lastRunStatus: { success: boolean; exitCode: number; durationMs: number } | null;
  diagnostics: BuildDiagnostic[];
  lspDiagnostics: LspDiagnostic[];
  onSelectTab: (tab: BottomTab) => void;
  onClose: () => void;
  onClearLogs: () => void;
  onJumpToLocation: (filePath: string, line: number, col: number) => void;
}

export const BottomPanel: React.FC<BottomPanelProps> = ({
  open,
  height,
  activeTab,
  theme,
  lang,
  workspacePath,
  activeFilePath,
  outline,
  logs,
  isRunning,
  lastRunStatus,
  diagnostics,
  lspDiagnostics,
  onSelectTab,
  onClose,
  onClearLogs,
  onJumpToLocation,
}) => {
  const outputEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open && activeTab === "output") {
      outputEndRef.current?.scrollIntoView({ block: "end" });
    }
  }, [logs.length, open, activeTab]);

  const m = getMessages(lang);
  const syntaxProblemCount =
    outline?.has_syntax_errors ? outline.error_lines.length : 0;
  const totalProblems =
    diagnostics.length + lspDiagnostics.length + syntaxProblemCount;

  const renderTabBtn = (tab: BottomTab, label: string, badge?: number) => {
    const active = activeTab === tab;
    return (
      <button
        type="button"
        onClick={() => onSelectTab(tab)}
        className="relative flex items-center gap-1.5 h-full px-3 text-[11.5px] font-medium transition-colors cursor-pointer"
        style={{
          color: active ? "var(--text-primary)" : "var(--text-muted)",
        }}
      >
        <span>{label}</span>
        {typeof badge === "number" && badge > 0 && (
          <span
            className="text-[10px] font-mono-code px-1.5 rounded-full leading-[15px]"
            style={{
              backgroundColor: "rgba(248, 113, 113, 0.16)",
              color: "var(--danger)",
            }}
          >
            {badge}
          </span>
        )}
        {active && (
          <span
            className="absolute bottom-0 left-2 right-2"
            style={{ height: 2, backgroundColor: "var(--accent)", borderRadius: 2 }}
          />
        )}
      </button>
    );
  };

  return (
    <section
      className="flex flex-col shrink-0 overflow-hidden"
      style={{
        display: open ? "flex" : "none",
        height,
        backgroundColor: theme === "light" ? "#ffffff" : "#11141c",
        borderTop: "1px solid var(--border-subtle)",
      }}
    >
      <div
        className="select-none-ui flex items-center justify-between px-2 shrink-0"
        style={{
          height: 34,
          backgroundColor: "var(--bg-chrome)",
          borderBottom: "1px solid var(--border-subtle)",
        }}
      >
        <div className="flex items-center h-full">
          {renderTabBtn("output", m.tabOutput)}
          {renderTabBtn("terminal", m.tabTerminal)}
          {renderTabBtn("problems", m.tabProblems, totalProblems)}
        </div>

        <div className="flex items-center gap-2 pr-1">
          {activeTab === "output" && (
            <>
              {isRunning ? (
                <span
                  className="flex items-center gap-1 text-[11px] font-mono-code"
                  style={{ color: "var(--accent-soft)" }}
                >
                  <Loader2 size={11} className="animate-spin" />
                  运行中...
                </span>
              ) : lastRunStatus ? (
                <span
                  className="flex items-center gap-1 text-[11px] font-mono-code"
                  style={{
                    color: lastRunStatus.success
                      ? "var(--success)"
                      : "var(--danger)",
                  }}
                >
                  {lastRunStatus.success ? (
                    <CheckCircle2 size={11} />
                  ) : (
                    <AlertCircle size={11} />
                  )}
                  {lastRunStatus.success
                    ? `完成 · ${(lastRunStatus.durationMs / 1000).toFixed(2)}s`
                    : `失败 (exit ${lastRunStatus.exitCode})`}
                </span>
              ) : null}

              {logs.length > 0 && (
                <button
                  type="button"
                  onClick={onClearLogs}
                  className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                  style={{ color: "var(--text-muted)" }}
                  title="清空输出"
                >
                  <Trash2 size={12.5} />
                </button>
              )}
            </>
          )}

          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            title="收起底栏 (⌘J)"
          >
            <X size={13} />
          </button>
        </div>
      </div>

      {/* Output tab */}
      <div
        className="flex-1 min-h-0 overflow-y-auto px-3.5 py-2 font-mono-code text-[12px] leading-[1.6]"
        style={{ display: activeTab === "output" ? "block" : "none" }}
      >
        {logs.length === 0 ? (
          <div className="py-6 text-[12px]" style={{ color: "var(--text-muted)" }}>
            点击顶栏「运行」按钮（或按 ⌘R）编译运行 Kotlin / Gradle 项目
          </div>
        ) : (
          logs.map((entry) => {
            const color =
              entry.stream === "system"
                ? "var(--accent-soft)"
                : entry.stream === "stderr"
                ? entry.diagnostic?.severity === "warning"
                  ? "var(--warning)"
                  : "var(--danger)"
                : "var(--text-primary)";

            if (entry.diagnostic) {
              const d = entry.diagnostic;
              return (
                <button
                  key={entry.id}
                  type="button"
                  onClick={() => onJumpToLocation(d.file, d.line, d.column)}
                  className="block w-full text-left whitespace-pre-wrap break-all hover:underline cursor-pointer"
                  style={{ color }}
                  title="点击跳转到报错位置"
                >
                  {entry.text}
                </button>
              );
            }

            return (
              <div
                key={entry.id}
                className="whitespace-pre-wrap break-all"
                style={{ color }}
              >
                {entry.text || "\u00A0"}
              </div>
            );
          })
        )}
        <div ref={outputEndRef} />
      </div>

      {/* Terminal tab — always mounted so PTY session survives tab switches */}
      <div
        className="flex-1 min-h-0 overflow-hidden"
        style={{ display: activeTab === "terminal" ? "block" : "none" }}
      >
        <TerminalView
          workspacePath={workspacePath}
          theme={theme}
          visible={open && activeTab === "terminal"}
        />
      </div>

      {/* Problems tab */}
      <div
        className="flex-1 min-h-0 overflow-y-auto py-1"
        style={{ display: activeTab === "problems" ? "block" : "none" }}
      >
        {totalProblems === 0 ? (
          <div
            className="flex items-center gap-2 px-4 py-6 text-[12px]"
            style={{ color: "var(--text-muted)" }}
          >
            <CheckCircle2 size={14} style={{ color: "var(--success)" }} />
            <span>未检测到编译诊断或语法错误</span>
          </div>
        ) : (
          <>
            {diagnostics.map((d, idx) => (
              <button
                key={`diag-${idx}-${d.file}-${d.line}`}
                type="button"
                onClick={() => onJumpToLocation(d.file, d.line, d.column)}
                className="w-full flex items-center justify-between gap-3 px-3.5 py-1.5 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
              >
                <span className="flex items-center gap-2 min-w-0">
                  {d.severity === "warning" ? (
                    <AlertTriangle
                      size={13}
                      className="shrink-0"
                      style={{ color: "var(--warning)" }}
                    />
                  ) : (
                    <AlertCircle
                      size={13}
                      className="shrink-0"
                      style={{ color: "var(--danger)" }}
                    />
                  )}
                  <span
                    className="text-[12px] truncate"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {d.message}
                  </span>
                </span>
                <span
                  className="text-[11px] font-mono-code shrink-0"
                  style={{ color: "var(--text-muted)" }}
                >
                  {getBaseName(d.file)}:{d.line}:{d.column}
                </span>
              </button>
            ))}

            {lspDiagnostics.map((d, idx) => (
              <button
                key={`lsp-${idx}-${d.file}-${d.line}`}
                type="button"
                onClick={() => onJumpToLocation(d.file, d.line, d.column)}
                className="w-full flex items-center justify-between gap-3 px-3.5 py-1.5 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
              >
                <span className="flex items-center gap-2 min-w-0">
                  {d.severity === "warning" ? (
                    <AlertTriangle
                      size={13}
                      className="shrink-0"
                      style={{ color: "var(--warning)" }}
                    />
                  ) : (
                    <AlertCircle
                      size={13}
                      className="shrink-0"
                      style={{ color: "var(--danger)" }}
                    />
                  )}
                  <span
                    className="text-[12px] truncate"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {d.message}
                  </span>
                </span>
                <span
                  className="text-[11px] font-mono-code shrink-0"
                  style={{ color: "var(--text-muted)" }}
                >
                  {d.source} · {getBaseName(d.file)}:{d.line}:{d.column}
                </span>
              </button>
            ))}

            {activeFilePath &&
              outline?.has_syntax_errors &&
              outline.error_lines.map((line) => (
                <button
                  key={`ts-${line}`}
                  type="button"
                  onClick={() => onJumpToLocation(activeFilePath, line, 1)}
                  className="w-full flex items-center justify-between gap-3 px-3.5 py-1.5 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                >
                  <span className="flex items-center gap-2 min-w-0">
                    <AlertCircle
                      size={13}
                      className="shrink-0"
                      style={{ color: "var(--danger)" }}
                    />
                    <span
                      className="text-[12px] truncate"
                      style={{ color: "var(--text-primary)" }}
                    >
                      Tree-sitter 检测到 Kotlin 语法错误
                    </span>
                  </span>
                  <span
                    className="text-[11px] font-mono-code shrink-0"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {getBaseName(activeFilePath)}:{line}
                  </span>
                </button>
              ))}
          </>
        )}
      </div>
    </section>
  );
};
