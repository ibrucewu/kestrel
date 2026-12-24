import React, { useState } from "react";
import { Cpu, X } from "lucide-react";
import type { LspStatusInfo } from "../types/ide";

interface LspSettingsModalProps {
  open: boolean;
  status: LspStatusInfo | null;
  onClose: () => void;
  onConnect: (customPath: string | null) => Promise<void>;
  onDisconnect: () => Promise<void>;
}

export const LspSettingsModal: React.FC<LspSettingsModalProps> = ({
  open,
  status,
  onClose,
  onConnect,
  onDisconnect,
}) => {
  const [customPath, setCustomPath] = useState(status?.server_path ?? "");
  const [busy, setBusy] = useState(false);

  if (!open) return null;

  const isExternal = status?.mode === "external";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-6"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.42)" }}
      onClick={onClose}
    >
      <div
        className="w-[500px] max-w-[92vw] rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between px-4"
          style={{
            height: 44,
            backgroundColor: "var(--bg-chrome)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <span
            className="flex items-center gap-2 text-[13px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            <Cpu size={15} style={{ color: "var(--accent-soft)" }} />
            Kotlin LSP 语言服务
          </span>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-md cursor-pointer hover:bg-[var(--bg-pill-hover)]"
            style={{ color: "var(--text-muted)" }}
          >
            <X size={14} />
          </button>
        </div>

        <div className="p-4 flex flex-col gap-3.5 text-[12.5px]">
          <div
            className="p-3 rounded-lg flex flex-col gap-1"
            style={{
              backgroundColor: "var(--bg-editor)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2">
              <span
                className="w-2 h-2 rounded-full"
                style={{
                  backgroundColor: isExternal
                    ? "var(--success)"
                    : "var(--accent-soft)",
                }}
              />
              <span className="font-semibold" style={{ color: "var(--text-primary)" }}>
                {isExternal
                  ? `已连接外部 LSP：${status?.server_name}`
                  : "当前模式：Tree-sitter 内置极速智能"}
              </span>
            </div>
            <p className="text-[11.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              {status?.message}
            </p>
          </div>

          <div className="flex flex-col gap-1.5">
            <label
              className="text-[11.5px] font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              外部 Kotlin LSP 可执行文件路径（可选，留空自动探测）
            </label>
            <input
              type="text"
              value={customPath}
              placeholder="/path/to/kotlin-lsp 或 kotlin-language-server"
              onChange={(e) => setCustomPath(e.target.value)}
              className="px-3 py-1.5 rounded-lg text-[12px] font-mono-code outline-none"
              style={{
                backgroundColor: "var(--bg-editor)",
                color: "var(--text-primary)",
                border: "1px solid var(--border-strong)",
              }}
            />
          </div>

          <div
            className="p-3 rounded-lg text-[11.5px] leading-relaxed"
            style={{
              backgroundColor: "var(--bg-chrome)",
              color: "var(--text-muted)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            内置模式已支持 0 依赖跨文件跳转（<code className="font-mono-code">F12</code> / <code className="font-mono-code">⌘+点击</code>）、悬停签名、符号补全（<code className="font-mono-code">Ctrl+Space</code>）。
            若需完整的 Gradle 依赖语义与实时类型报错，请安装 JetBrains <code className="font-mono-code">kotlin-lsp</code> 或 <code className="font-mono-code">kotlin-language-server</code> 后点击下方连接。
          </div>

          <div className="flex items-center justify-end gap-2 pt-1">
            {isExternal && (
              <button
                type="button"
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  await onDisconnect();
                  setBusy(false);
                }}
                className="px-3 py-1.5 rounded-lg text-[12px] cursor-pointer"
                style={{
                  backgroundColor: "var(--bg-pill)",
                  color: "var(--text-secondary)",
                }}
              >
                断开外部 LSP
              </button>
            )}
            <button
              type="button"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                await onConnect(customPath.trim() || null);
                setBusy(false);
              }}
              className="px-3.5 py-1.5 rounded-lg text-[12px] font-medium cursor-pointer"
              style={{
                backgroundColor: "var(--accent)",
                color: "#ffffff",
              }}
            >
              {busy ? "连接中..." : "探测 / 连接 LSP"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
