import React, { useState, useEffect, useRef } from "react";
import { ChevronDown, ChevronRight, Search, SlidersHorizontal, Zap } from "lucide-react";
import type { ContentMatchLine, ContentSearchResult } from "../types/ide";
import { searchContent } from "../lib/tauri";
import { FileIcon } from "./FileIcon";

interface SearchPanelProps {
  workspacePath: string | null;
  focusTrigger: number;
  onOpenMatch: (
    path: string,
    name: string,
    extension: string | null,
    line: number,
    col: number,
    preview: boolean
  ) => void;
}

function renderMatchedSnippet(match: ContentMatchLine) {
  const chars = Array.from(match.line_text);
  const start = Math.max(0, match.column - 1);
  const end = Math.min(chars.length, start + Math.max(1, match.match_len));
  const before = chars.slice(0, start).join("");
  const mid = chars.slice(start, end).join("");
  const after = chars.slice(end).join("");

  return (
    <span className="truncate font-mono-code text-[11.5px]">
      <span style={{ color: "var(--text-secondary)" }}>{before}</span>
      <span
        className="rounded-[2px] px-[1px]"
        style={{
          backgroundColor: "rgba(139, 92, 246, 0.28)",
          color: "var(--text-primary)",
        }}
      >
        {mid}
      </span>
      <span style={{ color: "var(--text-secondary)" }}>{after}</span>
    </span>
  );
}

export const SearchPanel: React.FC<SearchPanelProps> = ({
  workspacePath,
  focusTrigger,
  onOpenMatch,
}) => {
  const [query, setQuery] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [useRegex, setUseRegex] = useState(false);
  const [showFilters, setShowFilters] = useState(false);
  const [fileGlob, setFileGlob] = useState("");
  const [result, setResult] = useState<ContentSearchResult | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [collapsedFiles, setCollapsedFiles] = useState<Set<string>>(() => new Set());
  const inputRef = useRef<HTMLInputElement>(null);
  const reqIdRef = useRef(0);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [focusTrigger]);

  useEffect(() => {
    if (!workspacePath || !query) {
      setResult(null);
      setErrorMsg(null);
      return;
    }

    const reqId = ++reqIdRef.current;
    const timer = window.setTimeout(() => {
      searchContent(
        workspacePath,
        query,
        caseSensitive,
        useRegex,
        fileGlob.trim() || null,
        500
      )
        .then((res) => {
          if (reqId === reqIdRef.current) {
            setResult(res);
            setErrorMsg(null);
          }
        })
        .catch((err) => {
          if (reqId === reqIdRef.current) {
            setResult(null);
            setErrorMsg(String(err));
          }
        });
    }, 130);

    return () => window.clearTimeout(timer);
  }, [workspacePath, query, caseSensitive, useRegex, fileGlob]);

  const toggleFileCollapse = (path: string) => {
    setCollapsedFiles((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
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
          className="text-[11px] font-semibold uppercase tracking-wider"
          style={{ color: "var(--text-secondary)" }}
        >
          全局搜索
        </span>
        <button
          type="button"
          onClick={() => setShowFilters((v) => !v)}
          className="p-1 rounded transition-colors cursor-pointer"
          style={{
            color: showFilters ? "var(--accent-soft)" : "var(--text-muted)",
            backgroundColor: showFilters ? "var(--accent-bg)" : "transparent",
          }}
          title="文件过滤规则 (Glob)"
        >
          <SlidersHorizontal size={12.5} />
        </button>
      </div>

      <div
        className="p-2.5 flex flex-col gap-2 shrink-0"
        style={{ borderBottom: "1px solid var(--border-subtle)" }}
      >
        <div
          className="flex items-center gap-1.5 px-2 rounded-lg"
          style={{
            height: 30,
            backgroundColor: "var(--bg-editor)",
            border: "1px solid var(--border-strong)",
          }}
        >
          <Search size={12.5} style={{ color: "var(--text-muted)" }} className="shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            placeholder={workspacePath ? "搜索项目内容..." : "请先打开项目"}
            disabled={!workspacePath}
            onChange={(e) => setQuery(e.target.value)}
            className="flex-1 min-w-0 bg-transparent outline-none text-[12px]"
            style={{ color: "var(--text-primary)" }}
          />
          <button
            type="button"
            onClick={() => setCaseSensitive((v) => !v)}
            className="px-1 py-0.5 rounded text-[10.5px] font-mono-code font-semibold cursor-pointer transition-colors"
            style={{
              backgroundColor: caseSensitive ? "var(--accent-bg)" : "transparent",
              color: caseSensitive ? "var(--accent-soft)" : "var(--text-muted)",
            }}
            title="区分大小写"
          >
            Aa
          </button>
          <button
            type="button"
            onClick={() => setUseRegex((v) => !v)}
            className="px-1 py-0.5 rounded text-[10.5px] font-mono-code font-semibold cursor-pointer transition-colors"
            style={{
              backgroundColor: useRegex ? "var(--accent-bg)" : "transparent",
              color: useRegex ? "var(--accent-soft)" : "var(--text-muted)",
            }}
            title="正则表达式"
          >
            .*
          </button>
        </div>

        {showFilters && (
          <input
            type="text"
            value={fileGlob}
            placeholder="文件过滤，如 *.kt, *.kts"
            onChange={(e) => setFileGlob(e.target.value)}
            className="w-full px-2.5 py-1 rounded-md text-[11.5px] font-mono-code outline-none"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-subtle)",
            }}
          />
        )}

        {result && (
          <div
            className="flex items-center justify-between text-[10.5px] font-mono-code px-0.5"
            style={{ color: "var(--text-muted)" }}
          >
            <span>
              {result.total_matches}
              {result.truncated ? "+" : ""} 处匹配 · {result.files.length} 个文件
            </span>
            <span className="flex items-center gap-0.5">
              <Zap size={10} style={{ color: "var(--accent-soft)" }} />
              {(result.duration_us / 1000).toFixed(2)}ms
            </span>
          </div>
        )}

        {errorMsg && (
          <div
            className="text-[11px] px-1 leading-snug"
            style={{ color: "var(--danger)" }}
          >
            {errorMsg}
          </div>
        )}
      </div>

      <div className="flex-1 overflow-y-auto py-1">
        {!workspacePath ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            打开项目后即可使用 ripgrep 级全文搜索
          </div>
        ) : !query ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            输入关键词，毫秒级检索全仓代码
          </div>
        ) : result && result.files.length === 0 ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            未找到匹配项
          </div>
        ) : (
          result?.files.map((fileGroup) => {
            const isCollapsed = collapsedFiles.has(fileGroup.path);
            return (
              <div key={fileGroup.path} className="mb-1">
                <button
                  type="button"
                  onClick={() => toggleFileCollapse(fileGroup.path)}
                  className="w-full flex items-center justify-between gap-2 px-2 py-1 text-left transition-colors cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                >
                  <span className="flex items-center gap-1.5 min-w-0">
                    <span style={{ color: "var(--text-muted)" }} className="shrink-0">
                      {isCollapsed ? (
                        <ChevronRight size={12} />
                      ) : (
                        <ChevronDown size={12} />
                      )}
                    </span>
                    <FileIcon
                      name={fileGroup.name}
                      extension={fileGroup.extension}
                      size={12.5}
                    />
                    <span
                      className="text-[12px] font-medium truncate"
                      style={{ color: "var(--text-primary)" }}
                      title={fileGroup.relative_path}
                    >
                      {fileGroup.name}
                    </span>
                  </span>
                  <span
                    className="text-[10px] font-mono-code px-1.5 py-0 rounded-full shrink-0"
                    style={{
                      backgroundColor: "var(--bg-pill)",
                      color: "var(--text-muted)",
                    }}
                  >
                    {fileGroup.matches.length}
                  </span>
                </button>

                {!isCollapsed && (
                  <div className="flex flex-col">
                    {fileGroup.matches.map((m, idx) => (
                      <button
                        key={`${fileGroup.path}-${m.line_number}-${idx}`}
                        type="button"
                        onClick={() =>
                          onOpenMatch(
                            fileGroup.path,
                            fileGroup.name,
                            fileGroup.extension,
                            m.line_number,
                            m.column,
                            true
                          )
                        }
                        onDoubleClick={() =>
                          onOpenMatch(
                            fileGroup.path,
                            fileGroup.name,
                            fileGroup.extension,
                            m.line_number,
                            m.column,
                            false
                          )
                        }
                        className="w-full flex items-center gap-2 pl-7 pr-2.5 py-[3px] text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                        title={`${fileGroup.relative_path}:${m.line_number}:${m.column}`}
                      >
                        <span
                          className="text-[10.5px] font-mono-code shrink-0 w-7 text-right"
                          style={{ color: "var(--text-muted)" }}
                        >
                          {m.line_number}
                        </span>
                        {renderMatchedSnippet(m)}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
