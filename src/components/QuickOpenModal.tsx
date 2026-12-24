import React, { useState, useEffect, useRef } from "react";
import { Search, Zap } from "lucide-react";
import type { FileEntry, FileMatch, FileSearchResult } from "../types/ide";
import { searchFiles } from "../lib/tauri";
import { FileIcon } from "./FileIcon";

interface QuickOpenModalProps {
  open: boolean;
  workspacePath: string | null;
  onClose: () => void;
  onSelectFile: (entry: FileEntry) => void;
}

function renderHighlightedPath(text: string, indices: number[]) {
  if (!indices || indices.length === 0) return text;
  const set = new Set(indices);
  const chars = Array.from(text);
  return chars.map((ch, idx) =>
    set.has(idx) ? (
      <span
        key={idx}
        style={{
          color: "var(--accent-soft)",
          fontWeight: 600,
        }}
      >
        {ch}
      </span>
    ) : (
      <React.Fragment key={idx}>{ch}</React.Fragment>
    )
  );
}

export const QuickOpenModal: React.FC<QuickOpenModalProps> = ({
  open,
  workspacePath,
  onClose,
  onSelectFile,
}) => {
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<FileSearchResult | null>(null);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const reqIdRef = useRef(0);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    if (!open || !workspacePath) {
      setResult(null);
      return;
    }

    const reqId = ++reqIdRef.current;
    const timer = window.setTimeout(() => {
      searchFiles(workspacePath, query, 50)
        .then((res) => {
          if (reqId === reqIdRef.current) {
            setResult(res);
            setSelectedIndex(0);
          }
        })
        .catch(() => {
          if (reqId === reqIdRef.current) {
            setResult(null);
          }
        });
    }, query.trim() ? 45 : 0);

    return () => window.clearTimeout(timer);
  }, [open, workspacePath, query]);

  if (!open) return null;

  const matches: FileMatch[] = result?.matches ?? [];

  const selectMatch = (match: FileMatch) => {
    onSelectFile({
      name: match.name,
      path: match.path,
      is_dir: false,
      extension: match.extension,
      size: 0,
      has_children: false,
    });
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[12vh]"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.38)" }}
      onClick={onClose}
    >
      <div
        className="w-[540px] max-w-[92vw] rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center gap-2.5 px-3.5"
          style={{
            height: 44,
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <Search size={15} style={{ color: "var(--text-muted)" }} />
          <input
            ref={inputRef}
            type="text"
            value={query}
            placeholder="模糊搜索项目中的任意文件..."
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                onClose();
              } else if (e.key === "ArrowDown") {
                e.preventDefault();
                setSelectedIndex((i) =>
                  Math.min(i + 1, Math.max(0, matches.length - 1))
                );
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSelectedIndex((i) => Math.max(i - 1, 0));
              } else if (e.key === "Enter" && matches[selectedIndex]) {
                e.preventDefault();
                selectMatch(matches[selectedIndex]);
              }
            }}
            className="flex-1 bg-transparent outline-none text-[13px]"
            style={{ color: "var(--text-primary)" }}
          />
          <kbd
            className="text-[10px] font-mono-code px-1.5 py-0.5 rounded"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-muted)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            ESC
          </kbd>
        </div>

        <div className="max-h-[320px] overflow-y-auto py-1">
          {!workspacePath ? (
            <div
              className="py-8 text-center text-[12px]"
              style={{ color: "var(--text-muted)" }}
            >
              请先打开一个项目文件夹
            </div>
          ) : matches.length === 0 ? (
            <div
              className="py-8 text-center text-[12px]"
              style={{ color: "var(--text-muted)" }}
            >
              未找到匹配的文件
            </div>
          ) : (
            matches.map((match, idx) => {
              const active = idx === selectedIndex;
              const nameStart = Math.max(
                0,
                match.relative_path.length - match.name.length
              );
              const nameIndices = match.match_indices
                .filter((i) => i >= nameStart)
                .map((i) => i - nameStart);

              return (
                <button
                  key={match.path}
                  type="button"
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => selectMatch(match)}
                  className="w-full flex items-center justify-between gap-3 px-3.5 py-2 text-left cursor-pointer"
                  style={{
                    backgroundColor: active ? "var(--bg-active)" : "transparent",
                  }}
                >
                  <span className="flex items-center gap-2 min-w-0 shrink-0">
                    <FileIcon
                      name={match.name}
                      extension={match.extension}
                      size={13}
                    />
                    <span
                      className="text-[12.5px] font-medium truncate"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {renderHighlightedPath(match.name, nameIndices)}
                    </span>
                  </span>
                  <span
                    className="text-[11px] font-mono-code truncate"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {renderHighlightedPath(
                      match.relative_path,
                      match.match_indices
                    )}
                  </span>
                </button>
              );
            })
          )}
        </div>

        {workspacePath && result && (
          <div
            className="flex items-center justify-between px-3.5 py-1.5 text-[10.5px] font-mono-code"
            style={{
              backgroundColor: "var(--bg-chrome)",
              borderTop: "1px solid var(--border-subtle)",
              color: "var(--text-muted)",
            }}
          >
            <span>
              已索引 {result.total_scanned} 个文件 · 显示 {matches.length} 项
            </span>
            <span className="flex items-center gap-1">
              <Zap size={10} style={{ color: "var(--accent-soft)" }} />
              nucleo {(result.duration_us / 1000).toFixed(2)} ms
            </span>
          </div>
        )}
      </div>
    </div>
  );
};
