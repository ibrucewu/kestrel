import React, { useEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import "@xterm/xterm/css/xterm.css";
import { RotateCw } from "lucide-react";
import type { ThemeMode } from "../types/ide";
import {
  killTerminal,
  onTerminalExit,
  onTerminalOutput,
  resizeTerminal,
  spawnTerminal,
  writeTerminal,
} from "../lib/tauri";

interface TerminalViewProps {
  workspacePath: string | null;
  theme: ThemeMode;
  visible: boolean;
}

function buildXtermTheme(theme: ThemeMode) {
  if (theme === "light") {
    return {
      background: "#ffffff",
      foreground: "#1e293b",
      cursor: "#7c3aed",
      cursorAccent: "#ffffff",
      selectionBackground: "rgba(124, 58, 237, 0.2)",
      black: "#0f172a",
      red: "#dc2626",
      green: "#16a34a",
      yellow: "#ca8a04",
      blue: "#2563eb",
      magenta: "#7c3aed",
      cyan: "#0891b2",
      white: "#cbd5e1",
      brightBlack: "#64748b",
      brightRed: "#ef4444",
      brightGreen: "#22c55e",
      brightYellow: "#eab308",
      brightBlue: "#3b82f6",
      brightMagenta: "#9333ea",
      brightCyan: "#06b6d4",
      brightWhite: "#f8fafc",
    };
  }
  return {
    background: "#11141c",
    foreground: "#d8dee9",
    cursor: "#a78bfa",
    cursorAccent: "#11141c",
    selectionBackground: "rgba(139, 92, 246, 0.3)",
    black: "#181c27",
    red: "#f87171",
    green: "#4ade80",
    yellow: "#fbbf24",
    blue: "#60a5fa",
    magenta: "#c084fc",
    cyan: "#22d3ee",
    white: "#e2e8f0",
    brightBlack: "#64748b",
    brightRed: "#fca5a5",
    brightGreen: "#86efac",
    brightYellow: "#fde047",
    brightBlue: "#93c5fd",
    brightMagenta: "#d8b4fe",
    brightCyan: "#67e8f9",
    brightWhite: "#f8fafc",
  };
}

export const TerminalView: React.FC<TerminalViewProps> = ({
  workspacePath,
  theme,
  visible,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<XTerm | null>(null);
  const fitAddonRef = useRef<FitAddon | null>(null);
  const sessionIdRef = useRef<string | null>(null);
  const startedRef = useRef(false);
  const [exited, setExited] = useState(false);

  const startSession = async (cwd: string | null) => {
    const term = termRef.current;
    const fitAddon = fitAddonRef.current;
    if (!term || !fitAddon) return;

    if (sessionIdRef.current) {
      await killTerminal(sessionIdRef.current).catch(() => {});
      sessionIdRef.current = null;
    }

    setExited(false);
    fitAddon.fit();
    try {
      const id = await spawnTerminal(cwd, term.cols || 80, term.rows || 24);
      sessionIdRef.current = id;
    } catch (err) {
      term.writeln(`\r\n\x1b[31m启动内置终端失败: ${String(err)}\x1b[0m`);
    }
  };

  // Mount xterm once
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const term = new XTerm({
      fontFamily:
        '"JetBrains Mono", "SF Mono", "Fira Code", Menlo, Monaco, Consolas, monospace',
      fontSize: 12.5,
      lineHeight: 1.4,
      cursorBlink: true,
      cursorStyle: "bar",
      scrollback: 5000,
      theme: buildXtermTheme(theme),
    });

    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.loadAddon(new WebLinksAddon());
    term.open(el);

    termRef.current = term;
    fitAddonRef.current = fitAddon;

    const dataDisposable = term.onData((data) => {
      if (sessionIdRef.current) {
        void writeTerminal(sessionIdRef.current, data);
      }
    });

    let unlistenOut: (() => void) | null = null;
    let unlistenExit: (() => void) | null = null;

    void onTerminalOutput((evt) => {
      if (evt.id === sessionIdRef.current) {
        term.write(evt.data);
      }
    }).then((fn) => {
      unlistenOut = fn;
    });

    void onTerminalExit((evt) => {
      if (evt.id === sessionIdRef.current) {
        setExited(true);
        term.writeln("\r\n\x1b[90m[终端会话已结束]\x1b[0m");
      }
    }).then((fn) => {
      unlistenExit = fn;
    });

    const observer = new ResizeObserver(() => {
      if (!el.offsetParent) return;
      try {
        fitAddon.fit();
        if (sessionIdRef.current) {
          void resizeTerminal(sessionIdRef.current, term.cols, term.rows);
        }
      } catch {
        // ignore resize errors when container is tiny
      }
    });
    observer.observe(el);

    return () => {
      observer.disconnect();
      dataDisposable.dispose();
      unlistenOut?.();
      unlistenExit?.();
      if (sessionIdRef.current) {
        void killTerminal(sessionIdRef.current);
        sessionIdRef.current = null;
      }
      term.dispose();
      termRef.current = null;
      fitAddonRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Update theme dynamically
  useEffect(() => {
    if (termRef.current) {
      termRef.current.options.theme = buildXtermTheme(theme);
    }
  }, [theme]);

  // Spawn lazily first time terminal becomes visible
  useEffect(() => {
    if (!visible) return;
    if (!startedRef.current) {
      startedRef.current = true;
      window.setTimeout(() => {
        void startSession(workspacePath);
        termRef.current?.focus();
      }, 20);
    } else {
      window.setTimeout(() => {
        fitAddonRef.current?.fit();
        if (sessionIdRef.current && termRef.current) {
          void resizeTerminal(
            sessionIdRef.current,
            termRef.current.cols,
            termRef.current.rows
          );
        }
        termRef.current?.focus();
      }, 20);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visible]);

  return (
    <div
      className="relative w-full h-full px-2.5 pt-2 pb-1"
      style={{
        backgroundColor: theme === "light" ? "#ffffff" : "#11141c",
      }}
    >
      <div ref={containerRef} className="w-full h-full" />
      {exited && (
        <button
          type="button"
          onClick={() => {
            termRef.current?.clear();
            void startSession(workspacePath);
            termRef.current?.focus();
          }}
          className="absolute top-2.5 right-3 flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11.5px] font-medium cursor-pointer"
          style={{
            backgroundColor: "var(--accent)",
            color: "#ffffff",
          }}
        >
          <RotateCw size={12} />
          重启终端
        </button>
      )}
    </div>
  );
};
