import React from "react";
import { AlertCircle } from "lucide-react";
import type { DocumentSymbol, ParseOutlineResult, SymbolKind } from "../types/ide";

interface OutlinePanelProps {
  activeFileName: string | null;
  isKotlin: boolean;
  outline: ParseOutlineResult | null;
  onJumpToSymbol: (symbol: DocumentSymbol) => void;
}

const KIND_META: Record<
  SymbolKind,
  { badge: string; color: string; bg: string }
> = {
  package: { badge: "P", color: "#94a3b8", bg: "rgba(148,163,184,0.14)" },
  class: { badge: "C", color: "#7dd3fc", bg: "rgba(125,211,252,0.14)" },
  interface: { badge: "I", color: "#5eead4", bg: "rgba(94,234,212,0.14)" },
  object: { badge: "O", color: "#fbbf24", bg: "rgba(251,191,36,0.14)" },
  enum: { badge: "E", color: "#fb923c", bg: "rgba(251,146,60,0.14)" },
  companionObject: { badge: "CO", color: "#c084fc", bg: "rgba(192,132,252,0.14)" },
  function: { badge: "ƒ", color: "#93c5fd", bg: "rgba(147,197,253,0.14)" },
  property: { badge: "v", color: "#a78bfa", bg: "rgba(167,139,250,0.14)" },
  typeAlias: { badge: "T", color: "#f9a8d4", bg: "rgba(249,168,212,0.14)" },
};

export const OutlinePanel: React.FC<OutlinePanelProps> = ({
  activeFileName,
  isKotlin,
  outline,
  onJumpToSymbol,
}) => {
  const renderSymbol = (symbol: DocumentSymbol, depth: number): React.ReactNode => {
    const meta = KIND_META[symbol.kind];
    return (
      <div key={`${symbol.kind}-${symbol.name}-${symbol.line}-${symbol.column}`}>
        <button
          type="button"
          onClick={() => onJumpToSymbol(symbol)}
          className="w-full flex items-center justify-between gap-2 pr-3 text-left transition-colors cursor-pointer"
          style={{
            height: 26,
            paddingLeft: 10 + depth * 14,
            color: "var(--text-secondary)",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.backgroundColor = "var(--bg-surface-hover)";
            e.currentTarget.style.color = "var(--text-primary)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.backgroundColor = "transparent";
            e.currentTarget.style.color = "var(--text-secondary)";
          }}
          title={symbol.detail ? `${symbol.name} — ${symbol.detail}` : symbol.name}
        >
          <span className="flex items-center gap-2 min-w-0">
            <span
              className="inline-flex items-center justify-center shrink-0 rounded-[4px] font-mono-code font-bold"
              style={{
                width: meta.badge.length > 1 ? 20 : 16,
                height: 16,
                fontSize: 9.5,
                color: meta.color,
                backgroundColor: meta.bg,
              }}
            >
              {meta.badge}
            </span>
            <span className="truncate text-[12.5px]" style={{ color: "var(--text-primary)" }}>
              {symbol.name}
            </span>
          </span>
          <span
            className="text-[10.5px] font-mono-code shrink-0"
            style={{ color: "var(--text-muted)" }}
          >
            :{symbol.line}
          </span>
        </button>

        {symbol.children.map((child) => renderSymbol(child, depth + 1))}
      </div>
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
          className="text-[11px] font-semibold uppercase tracking-wider"
          style={{ color: "var(--text-secondary)" }}
        >
          代码大纲
        </span>
        {isKotlin && outline && (
          <span
            className="text-[10.5px] font-mono-code px-1.5 py-0.5 rounded"
            style={{
              backgroundColor: "var(--bg-pill)",
              color: "var(--text-muted)",
            }}
          >
            {(outline.parse_time_us / 1000).toFixed(2)} ms
          </span>
        )}
      </div>

      <div className="flex-1 overflow-y-auto py-1.5">
        {!activeFileName ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            打开一个 Kotlin 文件以查看符号结构
          </div>
        ) : !isKotlin ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            当前文件非 Kotlin 源码（.kt / .kts）
          </div>
        ) : !outline || outline.symbols.length === 0 ? (
          <div className="px-4 py-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            未检测到顶层符号声明
          </div>
        ) : (
          <>
            {outline.has_syntax_errors && (
              <div
                className="mx-2.5 mb-2 flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-[11.5px]"
                style={{
                  backgroundColor: "rgba(248, 113, 113, 0.1)",
                  color: "var(--danger)",
                }}
              >
                <AlertCircle size={13} className="shrink-0" />
                <span>
                  语法错误行：{outline.error_lines.slice(0, 4).join(", ")}
                </span>
              </div>
            )}
            {outline.symbols.map((sym) => renderSymbol(sym, 0))}
          </>
        )}
      </div>
    </div>
  );
};
