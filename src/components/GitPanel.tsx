import React, { useState, useEffect } from "react";
import {
  ChevronDown,
  ChevronRight,
  GitBranch,
  GitCommitHorizontal,
  Minus,
  Plus,
  RefreshCw,
  RotateCcw,
  ExternalLink,
} from "lucide-react";
import type {
  GitCommitFile,
  GitCommitSummary,
  GitFileChange,
  GitStatusSummary,
} from "../types/ide";
import { getCommitFiles, getGitLog } from "../lib/tauri";
import { FileIcon } from "./FileIcon";

interface GitPanelProps {
  workspacePath: string | null;
  status: GitStatusSummary | null;
  onRefresh: () => void;
  onStage: (path: string) => void;
  onUnstage: (path: string) => void;
  onDiscard: (path: string) => void;
  onCommit: (message: string) => Promise<boolean>;
  onViewDiff: (file: GitFileChange) => void;
  onViewCommitFileDiff: (commit: GitCommitSummary, file: GitCommitFile) => void;
  onOpenFile: (file: GitFileChange) => void;
}

const STATUS_COLOR: Record<string, string> = {
  M: "#60a5fa",
  A: "#4ade80",
  U: "#4ade80",
  D: "#f87171",
  R: "#fbbf24",
};

function formatRelativeTime(timestampSec: number): string {
  const diffSec = Math.max(0, Math.floor(Date.now() / 1000) - timestampSec);
  if (diffSec < 60) return "刚刚";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} 分钟前`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)} 小时前`;
  if (diffSec < 86400 * 30) return `${Math.floor(diffSec / 86400)} 天前`;
  const d = new Date(timestampSec * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
    d.getDate()
  ).padStart(2, "0")}`;
}

export const GitPanel: React.FC<GitPanelProps> = ({
  workspacePath,
  status,
  onRefresh,
  onStage,
  onUnstage,
  onDiscard,
  onCommit,
  onViewDiff,
  onViewCommitFileDiff,
  onOpenFile,
}) => {
  const [mode, setMode] = useState<"changes" | "history">("changes");
  const [commitMsg, setCommitMsg] = useState("");
  const [committing, setCommitting] = useState(false);
  const [openGroups, setOpenGroups] = useState({
    staged: true,
    unstaged: true,
    untracked: true,
  });

  const [commits, setCommits] = useState<GitCommitSummary[]>([]);
  const [expandedCommit, setExpandedCommit] = useState<string | null>(null);
  const [commitFilesCache, setCommitFilesCache] = useState<
    Record<string, GitCommitFile[]>
  >({});

  const loadHistory = async () => {
    if (!workspacePath) return;
    try {
      const log = await getGitLog(workspacePath, 60);
      setCommits(log);
    } catch {
      setCommits([]);
    }
  };

  useEffect(() => {
    if (mode === "history" && status?.is_repo) {
      void loadHistory();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mode, workspacePath, status?.is_repo, status?.staged.length]);

  const toggleCommit = async (commit: GitCommitSummary) => {
    if (expandedCommit === commit.hash) {
      setExpandedCommit(null);
      return;
    }
    setExpandedCommit(commit.hash);
    if (!commitFilesCache[commit.hash] && workspacePath) {
      try {
        const files = await getCommitFiles(workspacePath, commit.hash);
        setCommitFilesCache((prev) => ({ ...prev, [commit.hash]: files }));
      } catch {
        setCommitFilesCache((prev) => ({ ...prev, [commit.hash]: [] }));
      }
    }
  };

  const submitCommit = async () => {
    const trimmed = commitMsg.trim();
    if (!trimmed || committing) return;
    setCommitting(true);
    const ok = await onCommit(trimmed);
    setCommitting(false);
    if (ok) {
      setCommitMsg("");
      setCommitFilesCache({});
      if (mode === "history") {
        void loadHistory();
      }
    }
  };

  if (!workspacePath) {
    return (
      <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
        打开项目后即可查看 Git 状态与历史
      </div>
    );
  }

  if (!status || !status.is_repo) {
    return (
      <div className="flex flex-col h-full select-none-ui">
        <div
          className="flex items-center justify-between px-3 shrink-0"
          style={{
            height: 36,
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-secondary)" }}
          >
            源代码管理
          </span>
          <button
            type="button"
            onClick={onRefresh}
            className="p-1 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            title="刷新 Git 状态"
          >
            <RefreshCw size={12} />
          </button>
        </div>
        <div className="px-4 py-8 text-center text-[12px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
          当前目录尚未初始化 Git 仓库
          <br />
          可在底部终端运行 <code className="font-mono-code">git init</code>
        </div>
      </div>
    );
  }

  const renderGroup = (
    key: "staged" | "unstaged" | "untracked",
    title: string,
    items: GitFileChange[]
  ) => {
    if (items.length === 0) return null;
    const isOpen = openGroups[key];

    return (
      <div className="mb-1.5">
        <button
          type="button"
          onClick={() =>
            setOpenGroups((prev) => ({ ...prev, [key]: !prev[key] }))
          }
          className="w-full flex items-center justify-between px-2.5 py-1 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
        >
          <span className="flex items-center gap-1 text-[11px] font-semibold" style={{ color: "var(--text-secondary)" }}>
            {isOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
            {title}
          </span>
          <span
            className="text-[10px] font-mono-code px-1.5 rounded-full"
            style={{
              backgroundColor: "var(--bg-pill)",
              color: "var(--text-muted)",
            }}
          >
            {items.length}
          </span>
        </button>

        {isOpen &&
          items.map((file) => (
            <div
              key={`${key}-${file.path}`}
              onClick={() => onViewDiff(file)}
              className="group flex items-center justify-between gap-2 pl-6 pr-2.5 cursor-pointer hover:bg-[var(--bg-surface-hover)]"
              style={{ height: 26 }}
              title={`${file.relative_path}（点击查看 Diff）`}
            >
              <div className="flex items-center gap-1.5 min-w-0 flex-1">
                <FileIcon name={file.name} extension={file.extension} size={13} />
                <span
                  className="text-[12px] truncate"
                  style={{ color: "var(--text-primary)" }}
                >
                  {file.name}
                </span>
              </div>

              <div className="flex items-center gap-1 shrink-0">
                <div className="hidden group-hover:flex items-center gap-0.5">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenFile(file);
                    }}
                    className="p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                    style={{ color: "var(--text-muted)" }}
                    title="打开文件"
                  >
                    <ExternalLink size={11} />
                  </button>

                  {key === "unstaged" && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onDiscard(file.path);
                      }}
                      className="p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                      style={{ color: "var(--danger)" }}
                      title="放弃更改"
                    >
                      <RotateCcw size={11} />
                    </button>
                  )}

                  {key === "staged" ? (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onUnstage(file.path);
                      }}
                      className="p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                      style={{ color: "var(--text-secondary)" }}
                      title="取消暂存"
                    >
                      <Minus size={12} />
                    </button>
                  ) : (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onStage(file.path);
                      }}
                      className="p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                      style={{ color: "var(--success)" }}
                      title="暂存更改"
                    >
                      <Plus size={12} />
                    </button>
                  )}
                </div>

                <span
                  className="text-[10.5px] font-mono-code font-bold w-3 text-center"
                  style={{ color: STATUS_COLOR[file.status] ?? "var(--text-muted)" }}
                >
                  {file.status}
                </span>
              </div>
            </div>
          ))}
      </div>
    );
  };

  const totalChanges =
    status.staged.length + status.unstaged.length + status.untracked.length;

  return (
    <div className="flex flex-col h-full select-none-ui">
      <div
        className="flex items-center justify-between px-3 shrink-0"
        style={{
          height: 36,
          borderBottom: "1px solid var(--border-subtle)",
        }}
      >
        <span className="flex items-center gap-1.5 min-w-0">
          <GitBranch size={12.5} style={{ color: "var(--accent-soft)" }} />
          <span
            className="text-[11.5px] font-semibold truncate"
            style={{ color: "var(--text-primary)" }}
          >
            {status.branch ?? "main"}
          </span>
        </span>
        <button
          type="button"
          onClick={() => {
            onRefresh();
            if (mode === "history") void loadHistory();
          }}
          className="p-1 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer"
          style={{ color: "var(--text-muted)" }}
          title="刷新"
        >
          <RefreshCw size={12} />
        </button>
      </div>

      {/* Mode switcher: Changes | History */}
      <div
        className="flex items-center px-2.5 pt-2 pb-1.5 gap-1 shrink-0"
        style={{ borderBottom: "1px solid var(--border-subtle)" }}
      >
        {(["changes", "history"] as const).map((tab) => {
          const active = mode === tab;
          return (
            <button
              key={tab}
              type="button"
              onClick={() => setMode(tab)}
              className="flex-1 py-1 rounded-md text-[11.5px] font-medium transition-colors cursor-pointer"
              style={{
                backgroundColor: active ? "var(--bg-active)" : "transparent",
                color: active ? "var(--text-primary)" : "var(--text-muted)",
              }}
            >
              {tab === "changes"
                ? `更改${totalChanges > 0 ? ` (${totalChanges})` : ""}`
                : "提交历史"}
            </button>
          );
        })}
      </div>

      {mode === "changes" ? (
        <>
          <div
            className="p-2.5 flex flex-col gap-2 shrink-0"
            style={{ borderBottom: "1px solid var(--border-subtle)" }}
          >
            <textarea
              rows={2}
              value={commitMsg}
              placeholder="输入提交信息 (⌘Enter 提交)"
              onChange={(e) => setCommitMsg(e.target.value)}
              onKeyDown={(e) => {
                if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                  e.preventDefault();
                  void submitCommit();
                }
              }}
              className="w-full resize-none px-2.5 py-1.5 rounded-lg text-[12px] outline-none"
              style={{
                backgroundColor: "var(--bg-editor)",
                color: "var(--text-primary)",
                border: "1px solid var(--border-strong)",
              }}
            />
            <button
              type="button"
              disabled={!commitMsg.trim() || status.staged.length === 0 || committing}
              onClick={() => void submitCommit()}
              className="w-full py-1.5 rounded-lg text-[12px] font-medium transition-opacity cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
              style={{
                backgroundColor: "var(--accent)",
                color: "#ffffff",
              }}
            >
              {committing
                ? "提交中..."
                : `提交 (${status.staged.length} 个已暂存)`}
            </button>
          </div>

          <div className="flex-1 overflow-y-auto py-1.5">
            {totalChanges === 0 ? (
              <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                工作区干净，无未提交更改
              </div>
            ) : (
              <>
                {renderGroup("staged", "已暂存更改", status.staged)}
                {renderGroup("unstaged", "更改", status.unstaged)}
                {renderGroup("untracked", "未跟踪文件", status.untracked)}
              </>
            )}
          </div>
        </>
      ) : (
        <div className="flex-1 overflow-y-auto py-1">
          {commits.length === 0 ? (
            <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
              暂无提交记录
            </div>
          ) : (
            commits.map((commit) => {
              const isExpanded = expandedCommit === commit.hash;
              const files = commitFilesCache[commit.hash] ?? [];
              return (
                <div
                  key={commit.hash}
                  style={{ borderBottom: "1px solid var(--border-subtle)" }}
                >
                  <button
                    type="button"
                    onClick={() => void toggleCommit(commit)}
                    className="w-full flex flex-col gap-0.5 px-2.5 py-2 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                  >
                    <div className="flex items-center gap-1.5 min-w-0">
                      <GitCommitHorizontal
                        size={13}
                        className="shrink-0"
                        style={{ color: "var(--accent-soft)" }}
                      />
                      <span
                        className="text-[12px] font-medium truncate flex-1"
                        style={{ color: "var(--text-primary)" }}
                        title={commit.summary}
                      >
                        {commit.summary}
                      </span>
                    </div>
                    <div
                      className="flex items-center justify-between gap-2 pl-[19px] text-[10.5px]"
                      style={{ color: "var(--text-muted)" }}
                    >
                      <span className="truncate">
                        {commit.author} · {formatRelativeTime(commit.timestamp)}
                      </span>
                      <span className="font-mono-code shrink-0">
                        {commit.short_hash}
                      </span>
                    </div>
                  </button>

                  {isExpanded && (
                    <div className="pb-1.5">
                      {files.length === 0 ? (
                        <div
                          className="pl-7 py-1 text-[11px]"
                          style={{ color: "var(--text-muted)" }}
                        >
                          无文件变更
                        </div>
                      ) : (
                        files.map((file) => (
                          <button
                            key={`${commit.hash}-${file.relative_path}`}
                            type="button"
                            onClick={() => onViewCommitFileDiff(commit, file)}
                            className="w-full flex items-center justify-between gap-2 pl-7 pr-2.5 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                            style={{ height: 24 }}
                            title={`${file.relative_path}（点击查看历史 Diff）`}
                          >
                            <span className="flex items-center gap-1.5 min-w-0">
                              <FileIcon
                                name={file.name}
                                extension={file.extension}
                                size={12.5}
                              />
                              <span
                                className="text-[11.5px] truncate"
                                style={{ color: "var(--text-secondary)" }}
                              >
                                {file.name}
                              </span>
                            </span>
                            <span
                              className="text-[10px] font-mono-code font-bold w-3 text-center shrink-0"
                              style={{
                                color:
                                  STATUS_COLOR[file.status] ?? "var(--text-muted)",
                              }}
                            >
                              {file.status}
                            </span>
                          </button>
                        ))
                      )}
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      )}
    </div>
  );
};
