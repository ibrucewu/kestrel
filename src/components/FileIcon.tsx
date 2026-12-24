import React from "react";
import {
  FileCode2,
  FileJson,
  FileText,
  FileType2,
  Braces,
  Settings,
} from "lucide-react";

interface FileIconProps {
  name: string;
  extension: string | null;
  size?: number;
}

export const FileIcon: React.FC<FileIconProps> = ({
  name,
  extension,
  size = 14,
}) => {
  const lower = name.toLowerCase();
  const ext = extension?.toLowerCase();

  if (lower.endsWith(".gradle.kts") || lower.endsWith(".gradle")) {
    return (
      <span
        className="inline-flex items-center justify-center shrink-0 rounded-[3px] font-bold font-mono-code"
        style={{
          width: size,
          height: size,
          fontSize: 9,
          color: "#38bdf8",
          background: "rgba(56, 189, 248, 0.14)",
        }}
      >
        G
      </span>
    );
  }

  if (ext === "kt" || ext === "kts") {
    return (
      <span
        className="inline-flex items-center justify-center shrink-0 rounded-[3px] font-bold font-mono-code"
        style={{
          width: size,
          height: size,
          fontSize: 9,
          color: "#a78bfa",
          background: "rgba(139, 92, 246, 0.18)",
        }}
      >
        K
      </span>
    );
  }

  if (ext === "java") {
    return <FileCode2 size={size} className="shrink-0" style={{ color: "#fb923c" }} />;
  }

  if (ext === "json") {
    return <FileJson size={size} className="shrink-0" style={{ color: "#fbbf24" }} />;
  }

  if (ext === "xml" || ext === "html" || ext === "svg") {
    return <Braces size={size} className="shrink-0" style={{ color: "#f472b6" }} />;
  }

  if (ext === "md" || ext === "markdown") {
    return <FileType2 size={size} className="shrink-0" style={{ color: "#60a5fa" }} />;
  }

  if (ext === "toml" || ext === "properties" || ext === "yaml" || ext === "yml" || lower.startsWith(".")) {
    return <Settings size={size} className="shrink-0" style={{ color: "var(--text-muted)" }} />;
  }

  return <FileText size={size} className="shrink-0" style={{ color: "var(--text-muted)" }} />;
};

export const KestrelLogo: React.FC<{ size?: number }> = ({ size = 28 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 64 64"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
  >
    <defs>
      <linearGradient id="kLogoBg" x1="0" y1="0" x2="64" y2="64" gradientUnits="userSpaceOnUse">
        <stop stopColor="#1e2133" />
        <stop offset="1" stopColor="#0f1119" />
      </linearGradient>
      <linearGradient id="kLogoFg" x1="16" y1="12" x2="50" y2="52" gradientUnits="userSpaceOnUse">
        <stop stopColor="#c4b5fd" />
        <stop offset="0.55" stopColor="#8b5cf6" />
        <stop offset="1" stopColor="#6366f1" />
      </linearGradient>
    </defs>
    <rect x="2" y="2" width="60" height="60" rx="15" fill="url(#kLogoBg)" stroke="rgba(167,139,250,0.28)" strokeWidth="1.5" />
    <path
      d="M19 15H26.5V31L42 15H49.5L33 31.8L50 49H41.8L26.5 33.4V49H19V15Z"
      fill="url(#kLogoFg)"
    />
  </svg>
);
