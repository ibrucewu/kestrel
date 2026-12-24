import React, { useState, useRef, useEffect } from "react";
import {
  ChevronRight,
  ChevronDown,
  FilePlus,
  FolderPlus,
  RefreshCw,
  ChevronsDownUp,
  Trash2,
  Pencil,
  FolderOpen,
} from "lucide-react";
import type { FileEntry } from "../types/ide";
import { FileIcon } from "./FileIcon";

interface FileTreeProps {
  workspacePath: string | null;
  workspaceName: string | null;
  treeCache: Record<string, FileEntry[]>;
  expandedDirs: Set<string>;
  activeFilePath: string | null;
  gitStatusMap: Record<string, string>;
  onOpenFolder: () => void;
  onToggleDir: (dirPath: string) => void;
  onOpenFile: (
    entry: FileEntry,
    options?: { preview?: boolean; focusEditor?: boolean }
  ) => void;
  onRefresh: () => void;
  onCollapseAll: () => void;
  onCreateEntry: (parentDir: string, name: string, isDir: boolean) => Promise<void>;
  onDeleteEntry: (entry: FileEntry) => Promise<void>;
  onRenameEntry: (entry: FileEntry, newName: string) => Promise<void>;
}

export const FileTree: React.FC<FileTreeProps> = ({
  workspacePath,
  workspaceName,
  treeCache,
  expandedDirs,
  activeFilePath,
  gitStatusMap,
  onOpenFolder,
  onToggleDir,
  onOpenFile,
  onRefresh,
  onCollapseAll,
  onCreateEntry,
  onDeleteEntry,
  onRenameEntry,
}) => {
  const [creating, setCreating] = useState<{
    parentDir: string;
    isDir: boolean;
  } | null>(null);
  const [newName, setNewName] = useState("");
  const [renamingPath, setRenamingPath] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (creating || renamingPath) {
      inputRef.current?.focus();
    }
  }, [creating, renamingPath]);

  const submitCreate = async () => {
    if (!creating) return;
    const trimmed = newName.trim();
    if (!trimmed) {
      setCreating(null);
      setNewName("");
      return;
    }
    await onCreateEntry(creating.parentDir, trimmed, creating.isDir);
    setCreating(null);
    setNewName("");
  };

  const submitRename = async (entry: FileEntry) => {
    const trimmed = renameValue.trim();
    setRenamingPath(null);
    if (!trimmed || trimmed === entry.name) return;
    await onRenameEntry(entry, trimmed);
  };

  if (!workspacePath) {
    return (
      <div className="flex flex-col items-center justify-center h-full px-5 text-center gap-3">
        <p className="text-[12px]" style={{ color: "var(--text-muted)" }}>
          尚未打开任何 Kotlin 项目
        </p>
        <button
          type="button"
          onClick={onOpenFolder}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[12px] font-medium transition-colors cursor-pointer"
          style={{
            backgroundColor: "var(--accent)",
            color: "#ffffff",
          }}
        >
          <FolderOpen size={13} />
          打开文件夹
        </button>
      </div>
    );
  }

  const renderCreateRow = (depth: number) => {
    if (!creating) return null;
    return (
      <div
        className="flex items-center gap-1.5 pr-2 py-1"
        style={{ paddingLeft: 10 + depth * 14 }}
      >
        <FileIcon
          name={newName || "a.kt"}
          extension={creating.isDir ? null : newName.split(".").pop() ?? null}
          size={13}
        />
        <input
          ref={inputRef}
          type="text"
          value={newName}
          placeholder={creating.isDir ? "新建文件夹名..." : "新建文件名 (如 App.kt)..."}
          onChange={(e) => setNewName(e.target.value)}
          onBlur={submitCreate}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              void submitCreate();
            } else if (e.key === "Escape") {
              setCreating(null);
              setNewName("");
            }
          }}
          className="w-full px-1.5 py-0.5 text-[12px] rounded outline-none"
          style={{
            backgroundColor: "var(--bg-editor)",
            color: "var(--text-primary)",
            border: "1px solid var(--accent)",
          }}
        />
      </div>
    );
  };

  const renderNodes = (parentPath: string, depth: number): React.ReactNode => {
    const items = treeCache[parentPath] ?? [];
    return (
      <>
        {creating?.parentDir === parentPath && renderCreateRow(depth)}
        {items.map((entry) => {
          const isExpanded = expandedDirs.has(entry.path);
          const isActive = activeFilePath === entry.path;
          const isRenaming = renamingPath === entry.path;

          return (
            <div key={entry.path}>
              <div
                className="group flex items-center justify-between pr-2 cursor-pointer transition-colors"
                style={{
                  height: 26,
                  paddingLeft: 8 + depth * 14,
                  backgroundColor: isActive ? "var(--bg-active)" : "transparent",
                  color: isActive
                    ? "var(--text-primary)"
                    : entry.is_dir
                    ? "var(--text-primary)"
                    : "var(--text-secondary)",
                }}
                onClick={() => {
                  if (isRenaming) return;
                  if (entry.is_dir) {
                    onToggleDir(entry.path);
                  } else {
                    onOpenFile(entry, { preview: true, focusEditor: false });
                  }
                }}
                onDoubleClick={() => {
                  if (isRenaming || entry.is_dir) return;
                  onOpenFile(entry, { preview: false, focusEditor: true });
                }}
                onMouseEnter={(e) => {
                  if (!isActive) {
                    e.currentTarget.style.backgroundColor = "var(--bg-surface-hover)";
                  }
                }}
                onMouseLeave={(e) => {
                  if (!isActive) {
                    e.currentTarget.style.backgroundColor = "transparent";
                  }
                }}
              >
                <div className="flex items-center gap-1.5 min-w-0 flex-1">
                  {entry.is_dir ? (
                    <span
                      className="inline-flex items-center justify-center shrink-0"
                      style={{ width: 14, color: "var(--text-muted)" }}
                    >
                      {isExpanded ? (
                        <ChevronDown size={13} />
                      ) : (
                        <ChevronRight size={13} />
                      )}
                    </span>
                  ) : (
                    <span className="shrink-0" style={{ width: 14 }} />
                  )}

                  {!entry.is_dir && (
                    <FileIcon
                      name={entry.name}
                      extension={entry.extension}
                      size={13}
                    />
                  )}

                  {isRenaming ? (
                    <input
                      ref={inputRef}
                      type="text"
                      value={renameValue}
                      onClick={(e) => e.stopPropagation()}
                      onDoubleClick={(e) => e.stopPropagation()}
                      onChange={(e) => setRenameValue(e.target.value)}
                      onBlur={() => void submitRename(entry)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          void submitRename(entry);
                        } else if (e.key === "Escape") {
                          setRenamingPath(null);
                        }
                      }}
                      className="w-full px-1 py-0 text-[12px] rounded outline-none"
                      style={{
                        backgroundColor: "var(--bg-editor)",
                        color: "var(--text-primary)",
                        border: "1px solid var(--accent)",
                      }}
                    />
                  ) : (
                    <span
                      className="truncate text-[12.5px]"
                      style={{
                        color:
                          !entry.is_dir && gitStatusMap[entry.path]
                            ? gitStatusMap[entry.path] === "U" ||
                              gitStatusMap[entry.path] === "A"
                              ? "#4ade80"
                              : "#93c5fd"
                            : undefined,
                      }}
                    >
                      {entry.name}
                    </span>
                  )}
                </div>

                {!isRenaming && !entry.is_dir && gitStatusMap[entry.path] && (
                  <span
                    className="group-hover:hidden text-[10px] font-mono-code font-bold pr-0.5 shrink-0"
                    style={{
                      color:
                        gitStatusMap[entry.path] === "U" ||
                        gitStatusMap[entry.path] === "A"
                          ? "#4ade80"
                          : gitStatusMap[entry.path] === "D"
                          ? "#f87171"
                          : "#60a5fa",
                    }}
                  >
                    {gitStatusMap[entry.path]}
                  </span>
                )}

                {!isRenaming && (
                  <div
                    className="hidden group-hover:flex items-center gap-0.5 shrink-0"
                    onDoubleClick={(e) => e.stopPropagation()}
                  >
                    {entry.is_dir && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!isExpanded) onToggleDir(entry.path);
                          setCreating({ parentDir: entry.path, isDir: false });
                          setNewName("");
                        }}
                        className="p-0.5 rounded hover:opacity-100 opacity-70 cursor-pointer"
                        title="在此目录新建文件"
                      >
                        <FilePlus size={12} />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setRenamingPath(entry.path);
                        setRenameValue(entry.name);
                      }}
                      className="p-0.5 rounded hover:opacity-100 opacity-70 cursor-pointer"
                      title="重命名"
                    >
                      <Pencil size={11} />
                    </button>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void onDeleteEntry(entry);
                      }}
                      className="p-0.5 rounded hover:opacity-100 opacity-70 cursor-pointer"
                      style={{ color: "var(--danger)" }}
                      title="删除"
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                )}
              </div>

              {entry.is_dir && isExpanded && renderNodes(entry.path, depth + 1)}
            </div>
          );
        })}
      </>
    );
  };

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
          className="text-[11px] font-semibold uppercase tracking-wider truncate"
          style={{ color: "var(--text-secondary)" }}
        >
          {workspaceName ?? "项目"}
        </span>
        <div className="flex items-center gap-0.5" style={{ color: "var(--text-muted)" }}>
          <button
            type="button"
            onClick={() => {
              setCreating({ parentDir: workspacePath, isDir: false });
              setNewName("");
            }}
            className="p-1 rounded hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)] cursor-pointer"
            title="新建文件"
          >
            <FilePlus size={13} />
          </button>
          <button
            type="button"
            onClick={() => {
              setCreating({ parentDir: workspacePath, isDir: true });
              setNewName("");
            }}
            className="p-1 rounded hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)] cursor-pointer"
            title="新建文件夹"
          >
            <FolderPlus size={13} />
          </button>
          <button
            type="button"
            onClick={onCollapseAll}
            className="p-1 rounded hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)] cursor-pointer"
            title="折叠全部"
          >
            <ChevronsDownUp size={13} />
          </button>
          <button
            type="button"
            onClick={onRefresh}
            className="p-1 rounded hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)] cursor-pointer"
            title="刷新目录"
          >
            <RefreshCw size={12} />
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto py-1.5">
        {renderNodes(workspacePath, 0)}
      </div>
    </div>
  );
};
