import React, { useEffect, useRef } from "react";
import { AlertTriangle } from "lucide-react";

export interface ConfirmAction {
  label: string;
  kind: "primary" | "danger" | "default";
  onClick: () => void | Promise<void>;
}

export interface ConfirmDialogState {
  title: string;
  message: string;
  /** Buttons rendered left to right; the last one is the emphasized action. */
  actions: ConfirmAction[];
  /** Index of the button focused on open. Defaults to the last action. */
  autoFocusIndex?: number;
}

interface ConfirmModalProps {
  dialog: ConfirmDialogState | null;
  onCancel: () => void;
}

/**
 * Shared confirmation dialog for destructive / data-loss actions
 * (closing unsaved tabs, deleting files, discarding Git changes, …).
 * Esc and clicking the overlay both cancel.
 */
export const ConfirmModal: React.FC<ConfirmModalProps> = ({ dialog, onCancel }) => {
  const buttonRefs = useRef<Array<HTMLButtonElement | null>>([]);

  useEffect(() => {
    if (!dialog) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKey);
    const idx = dialog.autoFocusIndex ?? dialog.actions.length - 1;
    buttonRefs.current[idx]?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [dialog, onCancel]);

  if (!dialog) return null;

  const buttonStyle = (kind: ConfirmAction["kind"]): React.CSSProperties => {
    if (kind === "danger") {
      return { backgroundColor: "var(--danger)", color: "#ffffff" };
    }
    if (kind === "primary") {
      return { backgroundColor: "var(--accent)", color: "#ffffff" };
    }
    return {
      backgroundColor: "var(--bg-surface-hover)",
      color: "var(--text-primary)",
      border: "1px solid var(--border-strong)",
    };
  };

  return (
    <div
      className="fixed inset-0 z-[60] flex items-center justify-center p-6"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.45)" }}
      onClick={onCancel}
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={dialog.title}
        className="w-[420px] max-w-[92vw] rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 pt-5 pb-4 flex items-start gap-3">
          <span
            className="flex items-center justify-center w-8 h-8 rounded-lg shrink-0"
            style={{ backgroundColor: "var(--accent-bg)", color: "var(--danger)" }}
          >
            <AlertTriangle size={16} />
          </span>
          <div className="min-w-0">
            <div
              className="text-[13.5px] font-semibold leading-snug"
              style={{ color: "var(--text-primary)" }}
            >
              {dialog.title}
            </div>
            <p
              className="text-[12.5px] leading-relaxed mt-1.5 whitespace-pre-wrap break-words"
              style={{ color: "var(--text-secondary)" }}
            >
              {dialog.message}
            </p>
          </div>
        </div>

        <div
          className="flex items-center justify-end gap-2 px-5 py-3.5"
          style={{
            backgroundColor: "var(--bg-chrome)",
            borderTop: "1px solid var(--border-subtle)",
          }}
        >
          {dialog.actions.map((action, idx) => (
            <button
              key={action.label}
              ref={(el) => {
                buttonRefs.current[idx] = el;
              }}
              type="button"
              onClick={() => void action.onClick()}
              className="px-3.5 py-1.5 rounded-lg text-[12.5px] font-medium cursor-pointer transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--accent)]"
              style={buttonStyle(action.kind)}
            >
              {action.label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
