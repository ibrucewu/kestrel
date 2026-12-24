import React from "react";
import {
  Files,
  ListTree,
  Search,
  Terminal,
  GitBranch,
  Bug,
  Puzzle,
  Settings,
} from "lucide-react";
import type { SidebarTab, UiLanguage } from "../types/ide";
import { getMessages } from "../lib/i18n";

interface ActivityRailProps {
  activeTab: SidebarTab;
  sidebarOpen: boolean;
  bottomOpen: boolean;
  gitChangeCount: number;
  debugActive: boolean;
  pluginCount: number;
  lang: UiLanguage;
  onSelectTab: (tab: SidebarTab) => void;
  onToggleTerminal: () => void;
  onOpenSettings: () => void;
}

export const ActivityRail: React.FC<ActivityRailProps> = ({
  activeTab,
  sidebarOpen,
  bottomOpen,
  gitChangeCount,
  debugActive,
  pluginCount,
  lang,
  onSelectTab,
  onToggleTerminal,
  onOpenSettings,
}) => {
  const m = getMessages(lang);

  const renderPrimary = (
    tab: SidebarTab,
    label: string,
    icon: React.ReactNode,
    badge?: number
  ) => {
    const isActive = sidebarOpen && activeTab === tab;
    return (
      <button
        type="button"
        onClick={() => onSelectTab(tab)}
        title={label}
        className="relative flex items-center justify-center w-8 h-8 rounded-lg transition-colors cursor-pointer"
        style={{
          color: isActive ? "var(--accent-soft)" : "var(--text-muted)",
          backgroundColor: isActive ? "var(--accent-bg)" : "transparent",
        }}
        onMouseEnter={(e) => {
          if (!isActive) {
            e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
            e.currentTarget.style.color = "var(--text-primary)";
          }
        }}
        onMouseLeave={(e) => {
          if (!isActive) {
            e.currentTarget.style.backgroundColor = "transparent";
            e.currentTarget.style.color = "var(--text-muted)";
          }
        }}
      >
        {isActive && (
          <span
            className="absolute -left-[5px] w-[2px] h-4 rounded-r"
            style={{ backgroundColor: "var(--accent)" }}
          />
        )}
        {icon}
        {typeof badge === "number" && badge > 0 && (
          <span
            className="absolute -top-0.5 -right-0.5 min-w-[14px] h-[14px] px-1 rounded-full text-[9px] font-bold flex items-center justify-center"
            style={{
              backgroundColor: "var(--accent)",
              color: "#ffffff",
            }}
          >
            {badge > 99 ? "99" : badge}
          </span>
        )}
      </button>
    );
  };

  return (
    <aside
      className="select-none-ui flex flex-col items-center justify-between shrink-0 py-2.5"
      style={{
        width: 44,
        backgroundColor: "var(--bg-chrome)",
        borderRight: "1px solid var(--border-subtle)",
      }}
    >
      <div className="flex flex-col items-center gap-1.5">
        {renderPrimary("files", m.explorer, <Files size={17} strokeWidth={1.7} />)}
        {renderPrimary("search", m.search, <Search size={16} strokeWidth={1.7} />)}
        {renderPrimary("outline", m.outline, <ListTree size={17} strokeWidth={1.7} />)}
        {renderPrimary("git", m.git, <GitBranch size={16} strokeWidth={1.7} />, gitChangeCount)}

        <div
          className="w-5 my-1"
          style={{ height: 1, backgroundColor: "var(--border-subtle)" }}
        />

        <button
          type="button"
          onClick={onToggleTerminal}
          title={m.terminal}
          className="flex items-center justify-center w-8 h-8 rounded-lg transition-colors cursor-pointer"
          style={{
            color: bottomOpen ? "var(--accent-soft)" : "var(--text-muted)",
            backgroundColor: bottomOpen ? "var(--accent-bg)" : "transparent",
          }}
          onMouseEnter={(e) => {
            if (!bottomOpen) {
              e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
              e.currentTarget.style.color = "var(--text-primary)";
            }
          }}
          onMouseLeave={(e) => {
            if (!bottomOpen) {
              e.currentTarget.style.backgroundColor = "transparent";
              e.currentTarget.style.color = "var(--text-muted)";
            }
          }}
        >
          <Terminal size={16} strokeWidth={1.65} />
        </button>

        {renderPrimary("debug", m.debugger, <Bug size={16} strokeWidth={1.7} />)}
        {debugActive && (
          <span
            className="w-1.5 h-1.5 rounded-full -mt-1.5"
            style={{ backgroundColor: "var(--success)" }}
          />
        )}
        {renderPrimary(
          "plugins",
          m.plugins,
          <Puzzle size={16} strokeWidth={1.7} />,
          pluginCount > 0 ? pluginCount : undefined
        )}
      </div>

      <button
        type="button"
        onClick={onOpenSettings}
        title={m.settings}
        className="flex items-center justify-center w-8 h-8 rounded-lg transition-colors cursor-pointer"
        style={{ color: "var(--text-muted)" }}
        onMouseEnter={(e) => {
          e.currentTarget.style.backgroundColor = "var(--bg-pill-hover)";
          e.currentTarget.style.color = "var(--text-primary)";
        }}
        onMouseLeave={(e) => {
          e.currentTarget.style.backgroundColor = "transparent";
          e.currentTarget.style.color = "var(--text-muted)";
        }}
      >
        <Settings size={16} strokeWidth={1.7} />
      </button>
    </aside>
  );
};
