import React, { useState } from "react";
import {
  ArrowDownToLine,
  ArrowRight,
  ArrowUpFromLine,
  Bug,
  ChevronDown,
  ChevronRight,
  Play,
  Square,
  Trash2,
} from "lucide-react";
import type {
  BreakpointSpec,
  DebugStackFrame,
  DebugVariable,
} from "../types/ide";
import { debugGetObjectFields } from "../lib/tauri";
import { getBaseName } from "../lib/kotlinLang";

interface DebugPanelProps {
  workspacePath: string | null;
  debugState: string;
  debugMessage: string;
  frames: DebugStackFrame[];
  selectedFrameId: number | null;
  variables: DebugVariable[];
  breakpoints: BreakpointSpec[];
  onStartDebug: () => void;
  onAttachJdwp: (host: string, port: number) => void;
  onContinue: () => void;
  onStepOver: () => void;
  onStepInto: () => void;
  onStepOut: () => void;
  onStop: () => void;
  onSelectFrame: (frame: DebugStackFrame) => void;
  onJumpToBreakpoint: (bp: BreakpointSpec) => void;
  onRemoveBreakpoint: (bp: BreakpointSpec) => void;
}

export const DebugPanel: React.FC<DebugPanelProps> = ({
  workspacePath,
  debugState,
  debugMessage,
  frames,
  selectedFrameId,
  variables,
  breakpoints,
  onStartDebug,
  onAttachJdwp,
  onContinue,
  onStepOver,
  onStepInto,
  onStepOut,
  onStop,
  onSelectFrame,
  onJumpToBreakpoint,
  onRemoveBreakpoint,
}) => {
  const [showAttach, setShowAttach] = useState(false);
  const [attachHost, setAttachHost] = useState("127.0.0.1");
  const [attachPort, setAttachPort] = useState("5005");
  const [expandedObjects, setExpandedObjects] = useState<
    Record<number, DebugVariable[]>
  >({});

  const isPaused = debugState === "paused";
  const isActive =
    debugState === "running" ||
    debugState === "paused" ||
    debugState === "starting";

  const toggleObject = async (objId: number) => {
    if (expandedObjects[objId]) {
      setExpandedObjects((prev) => {
        const next = { ...prev };
        delete next[objId];
        return next;
      });
      return;
    }
    try {
      const fields = await debugGetObjectFields(objId);
      setExpandedObjects((prev) => ({ ...prev, [objId]: fields }));
    } catch {
      setExpandedObjects((prev) => ({ ...prev, [objId]: [] }));
    }
  };

  const renderVariable = (v: DebugVariable, depth: number, keyPrefix: string) => {
    const children = v.object_id ? expandedObjects[v.object_id] : undefined;
    const isExpanded = Boolean(children);

    return (
      <div key={keyPrefix}>
        <div
          onClick={() => {
            if (v.expandable && v.object_id) {
              void toggleObject(v.object_id);
            }
          }}
          className={`flex items-center gap-1.5 pr-2.5 py-[3px] font-mono-code text-[11.5px] ${
            v.expandable ? "cursor-pointer hover:bg-[var(--bg-surface-hover)]" : ""
          }`}
          style={{ paddingLeft: 10 + depth * 12 }}
          title={`${v.name}: ${v.type_name} = ${v.value}`}
        >
          <span className="w-3 shrink-0" style={{ color: "var(--text-muted)" }}>
            {v.expandable ? (
              isExpanded ? <ChevronDown size={11} /> : <ChevronRight size={11} />
            ) : null}
          </span>
          <span style={{ color: "var(--accent-soft)" }} className="shrink-0">
            {v.name}
          </span>
          <span style={{ color: "var(--text-muted)" }}>=</span>
          <span className="truncate flex-1" style={{ color: "var(--text-primary)" }}>
            {v.value}
          </span>
          <span
            className="text-[10px] shrink-0"
            style={{ color: "var(--text-muted)" }}
          >
            {v.type_name}
          </span>
        </div>
        {isExpanded &&
          children?.map((child, idx) =>
            renderVariable(child, depth + 1, `${keyPrefix}-${child.name}-${idx}`)
          )}
      </div>
    );
  };

  const statusColor =
    debugState === "paused"
      ? "var(--warning)"
      : debugState === "running"
      ? "var(--success)"
      : debugState === "starting"
      ? "var(--accent-soft)"
      : "var(--text-muted)";

  const statusText =
    debugState === "paused"
      ? "已暂停"
      : debugState === "running"
      ? "运行中"
      : debugState === "starting"
      ? "启动中"
      : "空闲";

  return (
    <div className="flex flex-col h-full select-none-ui">
      <div
        className="flex items-center justify-between px-3 shrink-0"
        style={{
          height: 36,
          borderBottom: "1px solid var(--border-subtle)",
        }}
      >
        <span className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider" style={{ color: "var(--text-secondary)" }}>
          <Bug size={12.5} style={{ color: "var(--accent-soft)" }} />
          JVM 调试
        </span>
        <span className="flex items-center gap-1.5 text-[10.5px]" style={{ color: statusColor }}>
          <span className="w-1.5 h-1.5 rounded-full" style={{ backgroundColor: statusColor }} />
          {statusText}
        </span>
      </div>

      {/* Control toolbar */}
      <div
        className="flex items-center justify-between gap-1 px-2.5 py-2 shrink-0"
        style={{ borderBottom: "1px solid var(--border-subtle)" }}
      >
        {!isActive ? (
          <button
            type="button"
            disabled={!workspacePath}
            onClick={onStartDebug}
            className="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11.5px] font-medium cursor-pointer disabled:opacity-40"
            style={{
              backgroundColor: "var(--accent)",
              color: "#ffffff",
            }}
          >
            <Bug size={12} />
            启动调试 (F5)
          </button>
        ) : (
          <div className="flex items-center gap-0.5">
            <button
              type="button"
              disabled={!isPaused}
              onClick={onContinue}
              className="p-1.5 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer disabled:opacity-35"
              style={{ color: "var(--success)" }}
              title="继续 (F5)"
            >
              <Play size={13} fill="currentColor" />
            </button>
            <button
              type="button"
              disabled={!isPaused}
              onClick={onStepOver}
              className="p-1.5 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer disabled:opacity-35"
              style={{ color: "var(--text-primary)" }}
              title="单步跳过 (F10)"
            >
              <ArrowRight size={13} />
            </button>
            <button
              type="button"
              disabled={!isPaused}
              onClick={onStepInto}
              className="p-1.5 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer disabled:opacity-35"
              style={{ color: "var(--text-primary)" }}
              title="单步步入 (F11)"
            >
              <ArrowDownToLine size={13} />
            </button>
            <button
              type="button"
              disabled={!isPaused}
              onClick={onStepOut}
              className="p-1.5 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer disabled:opacity-35"
              style={{ color: "var(--text-primary)" }}
              title="单步步出 (⇧F11)"
            >
              <ArrowUpFromLine size={13} />
            </button>
            <button
              type="button"
              onClick={onStop}
              className="p-1.5 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer"
              style={{ color: "var(--danger)" }}
              title="停止调试 (⇧F5)"
            >
              <Square size={12} fill="currentColor" />
            </button>
          </div>
        )}

        <button
          type="button"
          onClick={() => setShowAttach((v) => !v)}
          className="text-[11px] px-2 py-1 rounded hover:bg-[var(--bg-surface-hover)] cursor-pointer"
          style={{ color: "var(--text-muted)" }}
        >
          附加端口
        </button>
      </div>

      {showAttach && (
        <div
          className="px-2.5 py-2 flex items-center gap-1.5 shrink-0"
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
        >
          <input
            type="text"
            value={attachHost}
            onChange={(e) => setAttachHost(e.target.value)}
            className="flex-1 min-w-0 px-2 py-1 rounded text-[11px] font-mono-code outline-none"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-strong)",
            }}
          />
          <input
            type="number"
            value={attachPort}
            onChange={(e) => setAttachPort(e.target.value)}
            className="w-16 px-2 py-1 rounded text-[11px] font-mono-code outline-none"
            style={{
              backgroundColor: "var(--bg-editor)",
              color: "var(--text-primary)",
              border: "1px solid var(--border-strong)",
            }}
          />
          <button
            type="button"
            disabled={!workspacePath}
            onClick={() => {
              const p = Number(attachPort);
              if (p > 0) onAttachJdwp(attachHost, p);
            }}
            className="px-2 py-1 rounded text-[11px] font-medium cursor-pointer"
            style={{
              backgroundColor: "var(--bg-pill-hover)",
              color: "var(--text-primary)",
            }}
          >
            连接
          </button>
        </div>
      )}

      {debugMessage && (
        <div
          className="px-3 py-1.5 text-[11px] truncate shrink-0"
          style={{
            color: "var(--text-muted)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
          title={debugMessage}
        >
          {debugMessage}
        </div>
      )}

      <div className="flex-1 overflow-y-auto flex flex-col">
        {/* Variables */}
        <div style={{ borderBottom: "1px solid var(--border-subtle)" }}>
          <div
            className="px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-secondary)" }}
          >
            变量 ({variables.length})
          </div>
          <div className="pb-2">
            {variables.length === 0 ? (
              <div className="px-3 py-2 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                {isPaused ? "当前作用域无局部变量" : "暂停在断点后显示局部变量"}
              </div>
            ) : (
              variables.map((v, idx) =>
                renderVariable(v, 0, `${v.name}-${idx}`)
              )
            )}
          </div>
        </div>

        {/* Call Stack */}
        <div style={{ borderBottom: "1px solid var(--border-subtle)" }}>
          <div
            className="px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-secondary)" }}
          >
            调用栈 ({frames.length})
          </div>
          <div className="pb-1.5">
            {frames.length === 0 ? (
              <div className="px-3 py-2 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                {isPaused ? "无调用栈信息" : "运行并在断点暂停后显示"}
              </div>
            ) : (
              frames.map((frame) => {
                const selected = frame.frame_id === selectedFrameId;
                return (
                  <button
                    key={frame.frame_id}
                    type="button"
                    onClick={() => onSelectFrame(frame)}
                    className="w-full flex items-center justify-between gap-2 px-3 py-1 text-left cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                    style={{
                      backgroundColor: selected ? "var(--bg-active)" : "transparent",
                    }}
                  >
                    <span
                      className="text-[11.5px] font-mono-code truncate"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {frame.method_name}
                    </span>
                    <span
                      className="text-[10.5px] font-mono-code shrink-0"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {frame.source_name ?? frame.class_name.split(".").pop()}:{frame.line}
                    </span>
                  </button>
                );
              })
            )}
          </div>
        </div>

        {/* Breakpoints */}
        <div>
          <div
            className="px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: "var(--text-secondary)" }}
          >
            断点 ({breakpoints.length})
          </div>
          <div className="pb-2">
            {breakpoints.length === 0 ? (
              <div className="px-3 py-2 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                点击编辑器行号左侧空白处添加断点
              </div>
            ) : (
              breakpoints.map((bp) => (
                <div
                  key={`${bp.file}:${bp.line}`}
                  onClick={() => onJumpToBreakpoint(bp)}
                  className="group flex items-center justify-between gap-2 px-3 py-1 cursor-pointer hover:bg-[var(--bg-surface-hover)]"
                >
                  <span className="flex items-center gap-2 min-w-0">
                    <span className="w-2 h-2 rounded-full bg-[#f43f5e] shrink-0" />
                    <span
                      className="text-[11.5px] truncate"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {getBaseName(bp.file)}
                    </span>
                  </span>
                  <span className="flex items-center gap-1.5 shrink-0">
                    <span
                      className="text-[10.5px] font-mono-code"
                      style={{ color: "var(--text-muted)" }}
                    >
                      :{bp.line}
                    </span>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onRemoveBreakpoint(bp);
                      }}
                      className="hidden group-hover:block p-0.5 rounded hover:bg-[var(--bg-pill-hover)] cursor-pointer"
                      style={{ color: "var(--danger)" }}
                      title="移除断点"
                    >
                      <Trash2 size={11} />
                    </button>
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
