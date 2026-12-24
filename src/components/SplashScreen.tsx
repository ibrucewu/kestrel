import React from "react";
import { KestrelLogo } from "./FileIcon";

interface SplashScreenProps {
  message: string;
  progress: number;
}

export const SplashScreen: React.FC<SplashScreenProps> = ({
  message,
  progress,
}) => {
  const clamped = Math.max(6, Math.min(100, progress));

  return (
    <div
      className="select-none-ui fixed inset-0 z-50 flex items-center justify-center"
      style={{ backgroundColor: "var(--bg-chrome)" }}
    >
      <div
        className="w-[400px] max-w-[90vw] rounded-2xl p-7 flex flex-col items-center text-center animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
      >
        <div className="mb-4">
          <KestrelLogo size={52} />
        </div>

        <h1
          className="text-[20px] font-semibold tracking-tight"
          style={{ color: "var(--text-primary)" }}
        >
          Kestrel
        </h1>
        <p
          className="text-[11.5px] font-mono-code mt-0.5 mb-6"
          style={{ color: "var(--text-muted)" }}
        >
          v0.1.0 · Kotlin IDE
        </p>

        {/* Smooth slim progress bar */}
        <div
          className="w-full h-[4px] rounded-full overflow-hidden mb-2.5"
          style={{ backgroundColor: "var(--bg-editor)" }}
        >
          <div
            className="h-full rounded-full transition-all duration-200 ease-out"
            style={{
              width: `${clamped}%`,
              background:
                "linear-gradient(90deg, var(--accent), var(--accent-soft))",
            }}
          />
        </div>

        <div
          className="w-full flex items-center justify-between text-[11px]"
          style={{ color: "var(--text-secondary)" }}
        >
          <span className="truncate pr-2">{message}</span>
          <span
            className="font-mono-code shrink-0"
            style={{ color: "var(--text-muted)" }}
          >
            {Math.round(clamped)}%
          </span>
        </div>
      </div>
    </div>
  );
};
