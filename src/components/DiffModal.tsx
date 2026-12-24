import React, { useEffect } from "react";
import { ExternalLink, X } from "lucide-react";
import type { FileGitDiff } from "../types/ide";
import { getBaseName } from "../lib/kotlinLang";

interface DiffModalProps {
  diff: FileGitDiff | null;
  subtitle?: string;
  onClose: () => void;
  onOpenFile: (path: string) => void;
}

export const DiffModal: React.FC<DiffModalProps> = ({
  diff,
  subtitle,
  onClose,
  onOpenFile,
}) => {
  useEffect(() => {
    if (!diff) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [diff, onClose]);

  if (!diff) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-6"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.45)" }}
      onClick={onClose}
    >
      <div
        className="w-[880px] max-w-[94vw] max-h-[82vh] flex flex-col rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-editor)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between px-4 shrink-0"
          style={{
            height: 44,
            backgroundColor: "var(--bg-chrome)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center gap-3 min-w-0">
            <span
              className="text-[13px] font-semibold truncate"
              style={{ color: "var(--text-primary)" }}
            >
              {getBaseName(diff.path)}
            </span>
            <span
              className="text-[11px] font-mono-code truncate"
              style={{ color: "var(--text-muted)" }}
            >
              {subtitle ?? diff.relative_path}
            </span>
            <span className="flex items-center gap-1.5 text-[11px] font-mono-code shrink-0">
              <span style={{ color: "var(--success)" }}>+{diff.additions}</span>
              <span style={{ color: "var(--danger)" }}>-{diff.deletions}</span>
            </span>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => {
                onOpenFile(diff.path);
                onClose();
              }}
              className="flex items-center gap-1 px-2.5 py-1 rounded-md text-[11.5px] cursor-pointer hover:bg-[var(--bg-pill-hover)]"
              style={{ color: "var(--text-secondary)" }}
            >
              <ExternalLink size={12} />
              打开文件
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-md cursor-pointer hover:bg-[var(--bg-pill-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-auto font-mono-code text-[12px] leading-[1.6]">
          {diff.lines.length === 0 ? (
            <div className="py-12 text-center" style={{ color: "var(--text-muted)" }}>
              文件与 HEAD 内容一致，无差异
            </div>
          ) : (
            diff.lines.map((line, idx) => {
              if (line.kind === "hunk") {
                return (
                  <div
                    key={idx}
                    className="px-4 py-1 text-[11px]"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      color: "var(--accent-soft)",
                      borderTop: idx > 0 ? "1px solid var(--border-subtle)" : undefined,
                      borderBottom: "1px solid var(--border-subtle)",
                    }}
                  >
                    {line.content}
                  </div>
                );
              }

              const bg =
                line.kind === "add"
                  ? "rgba(74, 222, 128, 0.11)"
                  : line.kind === "delete"
                  ? "rgba(248, 113, 113, 0.11)"
                  : "transparent";
              const sign =
                line.kind === "add" ? "+" : line.kind === "delete" ? "-" : " ";
              const signColor =
                line.kind === "add"
                  ? "var(--success)"
                  : line.kind === "delete"
                  ? "var(--danger)"
                  : "var(--text-muted)";

              return (
                <div
                  key={idx}
                  className="flex items-start px-2 whitespace-pre"
                  style={{ backgroundColor: bg }}
                >
                  <span
                    className="w-10 text-right pr-2 shrink-0 select-none opacity-60 text-[11px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {line.old_line ?? ""}
                  </span>
                  <span
                    className="w-10 text-right pr-2 shrink-0 select-none opacity-60 text-[11px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {line.new_line ?? ""}
                  </span>
                  <span className="w-4 shrink-0 select-none" style={{ color: signColor }}>
                    {sign}
                  </span>
                  <span style={{ color: "var(--text-primary)" }}>
                    {line.content}
                  </span>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
