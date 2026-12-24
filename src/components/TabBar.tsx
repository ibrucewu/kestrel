import React from "react";
import { Lock, X } from "lucide-react";
import type { OpenTab } from "../types/ide";
import { FileIcon } from "./FileIcon";

interface TabBarProps {
  tabs: OpenTab[];
  activeTabPath: string | null;
  onSelectTab: (path: string) => void;
  onCloseTab: (path: string) => void;
  onPinTab: (path: string) => void;
}

export const TabBar: React.FC<TabBarProps> = ({
  tabs,
  activeTabPath,
  onSelectTab,
  onCloseTab,
  onPinTab,
}) => {
  if (tabs.length === 0) return null;

  return (
    <div
      className="select-none-ui flex items-center shrink-0 overflow-x-auto"
      style={{
        height: 36,
        backgroundColor: "var(--bg-chrome)",
        borderBottom: "1px solid var(--border-subtle)",
      }}
    >
      {tabs.map((tab) => {
        const isActive = tab.path === activeTabPath;
        return (
          <div
            key={tab.path}
            onClick={() => onSelectTab(tab.path)}
            onDoubleClick={() => {
              if (tab.isPreview) {
                onPinTab(tab.path);
              }
            }}
            onAuxClick={(e) => {
              if (e.button === 1) {
                e.preventDefault();
                onCloseTab(tab.path);
              }
            }}
            className="group relative flex items-center gap-2 h-full px-3 cursor-pointer transition-colors shrink-0 max-w-[200px]"
            style={{
              backgroundColor: isActive ? "var(--bg-editor)" : "transparent",
              color: isActive ? "var(--text-primary)" : "var(--text-secondary)",
              borderRight: "1px solid var(--border-subtle)",
            }}
            onMouseEnter={(e) => {
              if (!isActive) {
                e.currentTarget.style.backgroundColor = "var(--bg-surface)";
              }
            }}
            onMouseLeave={(e) => {
              if (!isActive) {
                e.currentTarget.style.backgroundColor = "transparent";
              }
            }}
            title={
              tab.isReadOnly
                ? `${tab.libraryLabel ?? "外部库"}（只读）· ${tab.path}`
                : tab.isPreview
                ? `${tab.path}（预览模式，双击固定）`
                : tab.path
            }
          >
            {isActive && (
              <span
                className="absolute top-0 left-0 right-0"
                style={{ height: 2, backgroundColor: "var(--accent)" }}
              />
            )}

            <FileIcon name={tab.name} extension={tab.extension} size={13} />
            <span
              className={`text-[12px] truncate ${tab.isPreview ? "italic" : ""}`}
            >
              {tab.name}
            </span>
            {tab.isReadOnly && (
              <Lock
                size={10.5}
                className="shrink-0 opacity-65"
                style={{ color: "var(--text-muted)" }}
              />
            )}

            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onCloseTab(tab.path);
              }}
              className="flex items-center justify-center w-4 h-4 rounded transition-colors cursor-pointer shrink-0 hover:bg-[var(--bg-pill-hover)]"
              title={tab.isDirty ? "未保存 — 点击关闭" : "关闭标签页 (⌘W)"}
            >
              {tab.isDirty ? (
                <>
                  <span
                    className="w-1.5 h-1.5 rounded-full group-hover:hidden"
                    style={{ backgroundColor: "var(--accent-soft)" }}
                  />
                  <X
                    size={11}
                    className="hidden group-hover:block"
                    style={{ color: "var(--text-secondary)" }}
                  />
                </>
              ) : (
                <X
                  size={11}
                  className={
                    isActive
                      ? "opacity-60 hover:opacity-100"
                      : "opacity-0 group-hover:opacity-70 hover:!opacity-100"
                  }
                />
              )}
            </button>
          </div>
        );
      })}
    </div>
  );
};
