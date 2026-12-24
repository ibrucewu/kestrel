import React, { useEffect, useMemo, useRef, useState } from "react";
import { Command, Puzzle, Terminal } from "lucide-react";
import type { UiLanguage } from "../types/ide";
import { getMessages } from "../lib/i18n";

export interface PaletteCommand {
  id: string;
  title: string;
  subtitle?: string;
  shortcut?: string;
  source: "builtin" | "plugin";
  run: () => void;
}

interface CommandPaletteModalProps {
  open: boolean;
  commands: PaletteCommand[];
  lang: UiLanguage;
  onClose: () => void;
}

export const CommandPaletteModal: React.FC<CommandPaletteModalProps> = ({
  open,
  commands,
  lang,
  onClose,
}) => {
  const m = getMessages(lang);
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIdx(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter(
      (c) =>
        c.title.toLowerCase().includes(q) ||
        (c.subtitle && c.subtitle.toLowerCase().includes(q)) ||
        c.id.toLowerCase().includes(q)
    );
  }, [commands, query]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query]);

  if (!open) return null;

  const executeSelected = (idx: number) => {
    const target = filtered[idx];
    if (!target) return;
    onClose();
    target.run();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIdx((i) => (filtered.length === 0 ? 0 : (i + 1) % filtered.length));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIdx((i) =>
        filtered.length === 0 ? 0 : (i - 1 + filtered.length) % filtered.length
      );
    } else if (e.key === "Enter") {
      e.preventDefault();
      executeSelected(selectedIdx);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[12vh] px-4"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.35)" }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="w-full max-w-[560px] rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onKeyDown={handleKeyDown}
      >
        <div
          className="flex items-center gap-2.5 px-3.5 py-2.5"
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
        >
          <Command size={14} style={{ color: "var(--accent-soft)" }} />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={m.commandPalettePlaceholder}
            className="flex-1 bg-transparent text-[13px] outline-none"
            style={{ color: "var(--text-primary)" }}
          />
          <kbd
            className="font-mono-code text-[10px] px-1.5 py-0.5 rounded"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-muted)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            Esc
          </kbd>
        </div>

        <div className="max-h-[340px] overflow-y-auto p-1.5">
          {filtered.length === 0 ? (
            <div
              className="py-8 text-center text-[12px]"
              style={{ color: "var(--text-muted)" }}
            >
              {lang === "en-US" ? "No matching commands" : "未找到匹配的命令"}
            </div>
          ) : (
            filtered.map((cmd, idx) => {
              const active = idx === selectedIdx;
              return (
                <button
                  key={cmd.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={() => executeSelected(idx)}
                  className="w-full flex items-center justify-between gap-3 px-2.5 py-2 rounded-lg text-left cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? "var(--bg-active)" : "transparent",
                  }}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    {cmd.source === "plugin" ? (
                      <Puzzle
                        size={13}
                        style={{ color: "var(--accent-soft)" }}
                        className="shrink-0"
                      />
                    ) : (
                      <Terminal
                        size={13}
                        style={{ color: "var(--text-muted)" }}
                        className="shrink-0"
                      />
                    )}
                    <div className="min-w-0">
                      <div
                        className="text-[12.5px] truncate"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {cmd.title}
                      </div>
                      {cmd.subtitle && (
                        <div
                          className="text-[10.5px] truncate"
                          style={{ color: "var(--text-muted)" }}
                        >
                          {cmd.subtitle}
                        </div>
                      )}
                    </div>
                  </div>
                  {cmd.shortcut && (
                    <kbd
                      className="font-mono-code text-[10px] px-1.5 py-0.5 rounded shrink-0"
                      style={{
                        backgroundColor: "var(--bg-editor)",
                        color: "var(--text-muted)",
                        border: "1px solid var(--border-subtle)",
                      }}
                    >
                      {cmd.shortcut}
                    </kbd>
                  )}
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
