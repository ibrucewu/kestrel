import React, { useEffect } from "react";
import { X } from "lucide-react";
import type { UiLanguage } from "../types/ide";
import { KestrelLogo } from "./FileIcon";

interface AboutModalProps {
  mode: "about" | "shortcuts" | null;
  lang: UiLanguage;
  onClose: () => void;
}

const SHORTCUT_GROUPS = [
  { keys: "⌘ ,", zh: "打开设置", en: "Open Settings" },
  { keys: "⌘ N", zh: "新建文件", en: "New File" },
  { keys: "⌘⇧ O", zh: "打开单个文件", en: "Open File" },
  { keys: "⌘ O", zh: "打开项目文件夹", en: "Open Folder" },
  { keys: "⌘ S / ⌘⌥ S", zh: "保存 / 全部保存", en: "Save / Save All" },
  { keys: "⌘ P", zh: "模糊查找文件", en: "Quick Open File" },
  { keys: "⌘⇧ F", zh: "全局内容搜索", en: "Search in Workspace" },
  { keys: "⌘⇧ G / ⌘⇧ D", zh: "Git / 调试面板", en: "Git / Debug Panel" },
  { keys: "⌘ B / ⌘ J", zh: "显隐侧边栏 / 底栏", en: "Toggle Sidebar / Panel" },
  { keys: "⌘ R / F5", zh: "运行 / 调试继续", en: "Run / Debug Continue" },
  { keys: "F10 / F11", zh: "单步跳过 / 步入", en: "Step Over / Step Into" },
  { keys: "F12 / ⌘+点击", zh: "跳转到定义（含系统库）", en: "Go to Definition" },
  { keys: "⌘+ / ⌘- / ⌘0", zh: "放大 / 缩小 / 重置字体", en: "Zoom In / Out / Reset Font" },
  { keys: "⌘ W", zh: "关闭标签页", en: "Close Tab" },
];

export const AboutModal: React.FC<AboutModalProps> = ({
  mode,
  lang,
  onClose,
}) => {
  useEffect(() => {
    if (!mode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mode, onClose]);

  if (!mode) return null;

  const zh = lang === "zh-CN";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-6"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.45)" }}
      onClick={onClose}
    >
      <div
        className="w-[480px] max-w-[92vw] rounded-xl overflow-hidden animate-fade-in"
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
          <span className="text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
            {mode === "about"
              ? zh
                ? "关于 Kestrel"
                : "About Kestrel"
              : zh
              ? "快捷键一览"
              : "Keyboard Shortcuts"}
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

        {mode === "about" ? (
          <div className="p-6 flex flex-col items-center text-center gap-3">
            <KestrelLogo size={52} />
            <div>
              <h2 className="text-[18px] font-semibold" style={{ color: "var(--text-primary)" }}>
                Kestrel IDE
              </h2>
              <p className="text-[11.5px] font-mono-code mt-0.5" style={{ color: "var(--text-muted)" }}>
                v0.1.0 · macOS ARM64
              </p>
            </div>
            <p className="text-[12.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              {zh
                ? "轻量、极速、极简美观的 Kotlin IDE。"
                : "A lightweight, fast, and minimalist Kotlin IDE."}
              <br />
              Rust · Tauri v2 · CodeMirror 6 · Tree-sitter · git2 · JDWP · kotlin-lsp
            </p>
          </div>
        ) : (
          <div className="p-4 max-h-[65vh] overflow-y-auto flex flex-col gap-1.5">
            {SHORTCUT_GROUPS.map((row) => (
              <div
                key={row.keys}
                className="flex items-center justify-between px-2.5 py-1.5 rounded-md"
                style={{ backgroundColor: "var(--bg-editor)" }}
              >
                <span className="text-[12px]" style={{ color: "var(--text-secondary)" }}>
                  {zh ? row.zh : row.en}
                </span>
                <kbd
                  className="font-mono-code text-[10.5px] px-2 py-0.5 rounded"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    color: "var(--text-primary)",
                    border: "1px solid var(--border-subtle)",
                  }}
                >
                  {row.keys}
                </kbd>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
