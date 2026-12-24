import React from "react";
import { Clock, FileCode2, FolderOpen, Sparkles } from "lucide-react";
import type { UiLanguage } from "../types/ide";
import { getMessages } from "../lib/i18n";
import { getBaseName } from "../lib/kotlinLang";
import { KestrelLogo } from "./FileIcon";

interface WelcomeViewProps {
  hasWorkspace: boolean;
  hasSampleProject: boolean;
  recentProjects: string[];
  recentFiles: string[];
  lang: UiLanguage;
  onOpenFile: () => void;
  onOpenFolder: () => void;
  onOpenSample: () => void;
  onOpenRecentProject: (path: string) => void;
  onOpenRecentFile: (path: string) => void;
  onClearRecent: () => void;
}

const SHORTCUTS = [
  { keys: "⌘ O", label: "打开项目文件夹" },
  { keys: "⌘ P", label: "模糊查找文件" },
  { keys: "⌘⇧ F", label: "全局内容搜索" },
  { keys: "⌘ R", label: "编译运行项目" },
  { keys: "⌘ J", label: "终端与输出面板" },
  { keys: "⌘ S", label: "保存当前文件" },
  { keys: "⌘ B", label: "显隐侧边栏" },
  { keys: "⌘ W", label: "关闭当前标签" },
];

export const WelcomeView: React.FC<WelcomeViewProps> = ({
  hasWorkspace,
  hasSampleProject,
  recentProjects,
  recentFiles,
  lang,
  onOpenFile,
  onOpenFolder,
  onOpenSample,
  onOpenRecentProject,
  onOpenRecentFile,
  onClearRecent,
}) => {
  const m = getMessages(lang);
  const hasRecent = recentProjects.length > 0 || recentFiles.length > 0;
  return (
    <div
      className="select-none-ui flex flex-col items-center justify-center h-full w-full px-6"
      style={{ backgroundColor: "var(--bg-editor)" }}
    >
      <div className="flex flex-col items-center max-w-[440px] w-full text-center">
        <div className="mb-5">
          <KestrelLogo size={56} />
        </div>

        <h1
          className="text-[22px] font-semibold tracking-tight mb-1.5"
          style={{ color: "var(--text-primary)" }}
        >
          Kestrel
        </h1>
        <p
          className="text-[13px] mb-7 leading-relaxed"
          style={{ color: "var(--text-secondary)" }}
        >
          {m.welcomeTagline}
          <br />
          {m.welcomeSub}
        </p>

        <div className="flex items-center flex-wrap justify-center gap-2.5 mb-9">
          <button
            type="button"
            onClick={onOpenFolder}
            className="flex items-center gap-2 px-4 py-2 rounded-lg text-[12.5px] font-medium transition-opacity hover:opacity-90 cursor-pointer"
            style={{
              backgroundColor: "var(--accent)",
              color: "#ffffff",
            }}
          >
            <FolderOpen size={14} />
            {hasWorkspace ? m.switchFolder : m.openFolder}
          </button>

          <button
            type="button"
            onClick={onOpenFile}
            className="flex items-center gap-2 px-3.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer"
            style={{
              backgroundColor: "var(--bg-surface)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-strong)",
            }}
            onMouseEnter={(e) => {
              e.currentTarget.style.backgroundColor = "var(--bg-surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.backgroundColor = "var(--bg-surface)";
            }}
          >
            <FileCode2 size={14} />
            {m.openFile}
          </button>

          {hasSampleProject && (
            <button
              type="button"
              onClick={onOpenSample}
              className="flex items-center gap-2 px-3.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer"
              style={{
                backgroundColor: "var(--bg-surface)",
                color: "var(--text-primary)",
                border: "1px solid var(--border-strong)",
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.backgroundColor = "var(--bg-surface-hover)";
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.backgroundColor = "var(--bg-surface)";
              }}
            >
              <Sparkles size={14} style={{ color: "var(--accent-soft)" }} />
              {m.openSample}
            </button>
          )}
        </div>

        {hasRecent && (
          <div
            className="w-full rounded-xl p-3.5 mb-4 text-left"
            style={{
              backgroundColor: "var(--bg-surface)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between mb-2">
              <span
                className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider"
                style={{ color: "var(--text-secondary)" }}
              >
                <Clock size={11.5} style={{ color: "var(--accent-soft)" }} />
                {recentProjects.length > 0 ? m.recentProjects : m.recentFiles}
              </span>
              <button
                type="button"
                onClick={onClearRecent}
                className="text-[10.5px] cursor-pointer hover:underline"
                style={{ color: "var(--text-muted)" }}
              >
                {m.clearRecent}
              </button>
            </div>
            <div className="flex flex-col gap-0.5 max-h-[140px] overflow-y-auto">
              {recentProjects.slice(0, 4).map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => onOpenRecentProject(p)}
                  className="flex items-center justify-between gap-3 px-2 py-1 rounded-md text-left hover:bg-[var(--bg-surface-hover)] cursor-pointer transition-colors"
                >
                  <span
                    className="flex items-center gap-1.5 text-[12px] shrink-0"
                    style={{ color: "var(--text-primary)" }}
                  >
                    <FolderOpen size={12} style={{ color: "var(--accent-soft)" }} />
                    {getBaseName(p)}
                  </span>
                  <span
                    className="text-[10.5px] font-mono-code truncate"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {p}
                  </span>
                </button>
              ))}
              {recentFiles.slice(0, 4).map((f) => (
                <button
                  key={f}
                  type="button"
                  onClick={() => onOpenRecentFile(f)}
                  className="flex items-center justify-between gap-3 px-2 py-1 rounded-md text-left hover:bg-[var(--bg-surface-hover)] cursor-pointer transition-colors"
                >
                  <span
                    className="flex items-center gap-1.5 text-[12px] shrink-0"
                    style={{ color: "var(--text-primary)" }}
                  >
                    <FileCode2 size={12} style={{ color: "var(--text-muted)" }} />
                    {getBaseName(f)}
                  </span>
                  <span
                    className="text-[10.5px] font-mono-code truncate"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {f}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}

        <div
          className="w-full rounded-xl p-4 grid grid-cols-2 gap-x-6 gap-y-2.5 text-left"
          style={{
            backgroundColor: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          {SHORTCUTS.map((item) => (
            <div
              key={item.keys}
              className="flex items-center justify-between gap-2 text-[11.5px]"
            >
              <span style={{ color: "var(--text-secondary)" }}>{item.label}</span>
              <kbd
                className="font-mono-code text-[10.5px] px-1.5 py-0.5 rounded shrink-0"
                style={{
                  backgroundColor: "var(--bg-editor)",
                  color: "var(--text-muted)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                {item.keys}
              </kbd>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
