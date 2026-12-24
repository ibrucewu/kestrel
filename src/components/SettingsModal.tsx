import React, { useEffect, useState } from "react";
import {
  Code2,
  Cpu,
  Globe,
  Monitor,
  Moon,
  Palette,
  Sun,
  X,
} from "lucide-react";
import type {
  AccentColor,
  IdeSettings,
  LspStatusInfo,
  SettingsSection,
  ThemePreference,
  UiLanguage,
} from "../types/ide";
import { getMessages } from "../lib/i18n";

interface SettingsModalProps {
  open: boolean;
  initialSection: SettingsSection;
  settings: IdeSettings;
  lspStatus: LspStatusInfo | null;
  onClose: () => void;
  onChangeSettings: (patch: Partial<IdeSettings>) => void;
  onConnectLsp: (customPath: string | null) => Promise<void>;
  onDisconnectLsp: () => Promise<void>;
}

const ACCENT_PRESETS: { id: AccentColor; labelZh: string; labelEn: string; hex: string }[] = [
  { id: "violet", labelZh: "Kotlin 紫", labelEn: "Violet", hex: "#8b5cf6" },
  { id: "blue", labelZh: "极光蓝", labelEn: "Blue", hex: "#3b82f6" },
  { id: "emerald", labelZh: "翡翠绿", labelEn: "Emerald", hex: "#10b981" },
  { id: "amber", labelZh: "琥珀金", labelEn: "Amber", hex: "#f59e0b" },
  { id: "rose", labelZh: "玫瑰红", labelEn: "Rose", hex: "#f43f5e" },
];

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialSection,
  settings,
  lspStatus,
  onClose,
  onChangeSettings,
  onConnectLsp,
  onDisconnectLsp,
}) => {
  const [section, setSection] = useState<SettingsSection>(initialSection);
  const [customLspPath, setCustomLspPath] = useState(lspStatus?.server_path ?? "");
  const [lspBusy, setLspBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setSection(initialSection);
      setCustomLspPath(lspStatus?.server_path ?? "");
    }
  }, [open, initialSection, lspStatus?.server_path]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const zh = settings.language === "zh-CN";
  const m = getMessages(settings.language);
  const isExternalLsp = lspStatus?.mode === "external";

  const navItems: { id: SettingsSection; label: string; icon: React.ReactNode }[] = [
    { id: "appearance", label: m.secAppearance, icon: <Palette size={14} /> },
    { id: "editor", label: m.secEditor, icon: <Code2 size={14} /> },
    { id: "language", label: m.secLanguage, icon: <Globe size={14} /> },
    { id: "lsp", label: m.secLsp, icon: <Cpu size={14} /> },
  ];

  const renderToggle = (checked: boolean, onToggle: () => void) => (
    <button
      type="button"
      onClick={onToggle}
      className="relative w-9 h-5 rounded-full transition-colors cursor-pointer shrink-0"
      style={{
        backgroundColor: checked ? "var(--accent)" : "var(--bg-pill-hover)",
        border: "1px solid var(--border-strong)",
      }}
    >
      <span
        className="absolute top-[2px] w-3.5 h-3.5 rounded-full bg-white transition-all"
        style={{ left: checked ? 18 : 2 }}
      />
    </button>
  );

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-6"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.45)" }}
      onClick={onClose}
    >
      <div
        className="w-[740px] max-w-[94vw] h-[490px] max-h-[84vh] flex flex-col rounded-xl overflow-hidden animate-fade-in"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between px-4 shrink-0"
          style={{
            height: 44,
            backgroundColor: "var(--bg-chrome)",
            borderBottom: "1px solid var(--border-subtle)",
          }}
        >
          <span
            className="text-[13.5px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            {m.settingsTitle}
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

        <div className="flex flex-1 min-h-0">
          {/* Left nav */}
          <nav
            className="w-[172px] shrink-0 p-2.5 flex flex-col gap-1"
            style={{
              backgroundColor: "var(--bg-chrome)",
              borderRight: "1px solid var(--border-subtle)",
            }}
          >
            {navItems.map((item) => {
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSection(item.id)}
                  className="flex items-center gap-2.5 px-3 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer text-left"
                  style={{
                    backgroundColor: active ? "var(--bg-active)" : "transparent",
                    color: active ? "var(--text-primary)" : "var(--text-secondary)",
                  }}
                >
                  <span style={{ color: active ? "var(--accent-soft)" : "var(--text-muted)" }}>
                    {item.icon}
                  </span>
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>

          {/* Right content */}
          <div className="flex-1 overflow-y-auto p-6 flex flex-col gap-6">
            {section === "appearance" && (
              <>
                <div className="flex flex-col gap-2.5">
                  <div className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                    {zh ? "界面主题" : "Color Theme"}
                  </div>
                  <div className="grid grid-cols-3 gap-2.5">
                    {(
                      [
                        { id: "dark", label: zh ? "深色" : "Dark", icon: <Moon size={15} /> },
                        { id: "light", label: zh ? "浅色" : "Light", icon: <Sun size={15} /> },
                        { id: "system", label: zh ? "跟随系统" : "System", icon: <Monitor size={15} /> },
                      ] as { id: ThemePreference; label: string; icon: React.ReactNode }[]
                    ).map((opt) => {
                      const active = settings.themePreference === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => onChangeSettings({ themePreference: opt.id })}
                          className="flex flex-col items-center justify-center gap-2 py-3.5 rounded-xl cursor-pointer transition-colors"
                          style={{
                            backgroundColor: active ? "var(--bg-active)" : "var(--bg-editor)",
                            border: `1px solid ${active ? "var(--accent)" : "var(--border-subtle)"}`,
                            color: active ? "var(--text-primary)" : "var(--text-secondary)",
                          }}
                        >
                          {opt.icon}
                          <span className="text-[12px] font-medium">{opt.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="flex flex-col gap-2.5">
                  <div className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                    {zh ? "强调色" : "Accent Color"}
                  </div>
                  <div className="flex items-center gap-2.5 flex-wrap">
                    {ACCENT_PRESETS.map((preset) => {
                      const active = settings.accentColor === preset.id;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          onClick={() => onChangeSettings({ accentColor: preset.id })}
                          className="flex items-center gap-2 px-3 py-1.5 rounded-lg cursor-pointer transition-colors"
                          style={{
                            backgroundColor: active ? "var(--bg-active)" : "var(--bg-editor)",
                            border: `1px solid ${active ? preset.hex : "var(--border-subtle)"}`,
                            color: "var(--text-primary)",
                          }}
                        >
                          <span
                            className="w-3 h-3 rounded-full"
                            style={{ backgroundColor: preset.hex }}
                          />
                          <span className="text-[12px]">
                            {zh ? preset.labelZh : preset.labelEn}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </>
            )}

            {section === "editor" && (
              <div className="flex flex-col gap-5">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                      {zh ? "字体大小" : "Font Size"}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {zh ? "快捷键：⌘+ / ⌘- / ⌘0" : "Shortcuts: ⌘+ / ⌘- / ⌘0"}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="range"
                      min={11}
                      max={22}
                      step={0.5}
                      value={settings.fontSize}
                      onChange={(e) =>
                        onChangeSettings({ fontSize: Number(e.target.value) })
                      }
                      className="w-28 accent-[var(--accent)]"
                    />
                    <span
                      className="w-12 text-right font-mono-code text-[12px]"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {settings.fontSize}px
                    </span>
                  </div>
                </div>

                <div className="flex items-center justify-between gap-4">
                  <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                    {zh ? "行高" : "Line Height"}
                  </div>
                  <div className="flex items-center gap-1.5">
                    {[1.45, 1.6, 1.68, 1.85].map((lh) => (
                      <button
                        key={lh}
                        type="button"
                        onClick={() => onChangeSettings({ lineHeight: lh })}
                        className="px-2.5 py-1 rounded-md text-[11.5px] font-mono-code cursor-pointer"
                        style={{
                          backgroundColor:
                            settings.lineHeight === lh ? "var(--bg-active)" : "var(--bg-editor)",
                          border: `1px solid ${
                            settings.lineHeight === lh ? "var(--accent)" : "var(--border-subtle)"
                          }`,
                          color: "var(--text-primary)",
                        }}
                      >
                        {lh}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="flex items-center justify-between gap-4">
                  <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                    {zh ? "Tab 缩进宽度" : "Tab Size"}
                  </div>
                  <div className="flex items-center gap-1.5">
                    {([2, 4] as const).map((sz) => (
                      <button
                        key={sz}
                        type="button"
                        onClick={() => onChangeSettings({ tabSize: sz })}
                        className="px-3 py-1 rounded-md text-[11.5px] font-mono-code cursor-pointer"
                        style={{
                          backgroundColor:
                            settings.tabSize === sz ? "var(--bg-active)" : "var(--bg-editor)",
                          border: `1px solid ${
                            settings.tabSize === sz ? "var(--accent)" : "var(--border-subtle)"
                          }`,
                          color: "var(--text-primary)",
                        }}
                      >
                        {sz} Spaces
                      </button>
                    ))}
                  </div>
                </div>

                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                      {zh ? "自动换行" : "Word Wrap"}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {zh ? "长行自动折行显示" : "Wrap long lines within editor viewport"}
                    </div>
                  </div>
                  {renderToggle(settings.wordWrap, () =>
                    onChangeSettings({ wordWrap: !settings.wordWrap })
                  )}
                </div>

                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                      {zh ? "等宽字体连字" : "Font Ligatures"}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {zh ? "将 ->、!=、<= 等渲染为连字符号" : "Render ->, !=, <= as typographic ligatures"}
                    </div>
                  </div>
                  {renderToggle(settings.fontLigatures, () =>
                    onChangeSettings({ fontLigatures: !settings.fontLigatures })
                  )}
                </div>

                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                      {zh ? "自动保存" : "Auto Save"}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {zh ? "停止输入 1.5 秒后自动保存文件" : "Automatically save dirty files after 1.5s idle"}
                    </div>
                  </div>
                  {renderToggle(settings.autoSave, () =>
                    onChangeSettings({ autoSave: !settings.autoSave })
                  )}
                </div>
              </div>
            )}

            {section === "language" && (
              <div className="flex flex-col gap-3">
                <div className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  {zh ? "界面与菜单栏语言" : "Display & Menu Language"}
                </div>
                <p className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  {zh
                    ? "切换后将立即同步更新应用界面与 macOS 顶部原生菜单栏。"
                    : "Changes take effect immediately for both the workspace UI and native macOS menu bar."}
                </p>
                <div className="grid grid-cols-2 gap-3 pt-1">
                  {(
                    [
                      { id: "zh-CN", title: "简体中文", sub: "Simplified Chinese (zh-CN)" },
                      { id: "en-US", title: "English", sub: "United States (en-US)" },
                    ] as { id: UiLanguage; title: string; sub: string }[]
                  ).map((opt) => {
                    const active = settings.language === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => onChangeSettings({ language: opt.id })}
                        className="flex flex-col items-start gap-1 p-4 rounded-xl cursor-pointer transition-colors text-left"
                        style={{
                          backgroundColor: active ? "var(--bg-active)" : "var(--bg-editor)",
                          border: `1px solid ${active ? "var(--accent)" : "var(--border-subtle)"}`,
                        }}
                      >
                        <span className="text-[13px] font-semibold" style={{ color: "var(--text-primary)" }}>
                          {opt.title}
                        </span>
                        <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                          {opt.sub}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {section === "lsp" && (
              <div className="flex flex-col gap-3.5 text-[12.5px]">
                <div
                  className="p-3.5 rounded-lg flex flex-col gap-1"
                  style={{
                    backgroundColor: "var(--bg-editor)",
                    border: "1px solid var(--border-subtle)",
                  }}
                >
                  <div className="flex items-center gap-2">
                    <span
                      className="w-2 h-2 rounded-full"
                      style={{
                        backgroundColor: isExternalLsp
                          ? "var(--success)"
                          : "var(--accent-soft)",
                      }}
                    />
                    <span className="font-semibold" style={{ color: "var(--text-primary)" }}>
                      {isExternalLsp
                        ? `${zh ? "已连接外部 LSP：" : "Connected: "}${lspStatus?.server_name}`
                        : zh
                        ? "当前模式：Tree-sitter 内置极速智能"
                        : "Mode: Built-in Tree-sitter Intelligence"}
                    </span>
                  </div>
                  <p className="text-[11.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                    {lspStatus?.message}
                  </p>
                </div>

                <div className="flex flex-col gap-1.5">
                  <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                    {zh
                      ? "外部 Kotlin LSP 可执行文件路径（留空自动探测）"
                      : "External Kotlin LSP binary path (leave blank to auto-detect)"}
                  </label>
                  <input
                    type="text"
                    value={customLspPath}
                    placeholder="/opt/homebrew/Caskroom/kotlin-lsp/.../bin/intellij-server"
                    onChange={(e) => setCustomLspPath(e.target.value)}
                    className="px-3 py-1.5 rounded-lg text-[12px] font-mono-code outline-none"
                    style={{
                      backgroundColor: "var(--bg-editor)",
                      color: "var(--text-primary)",
                      border: "1px solid var(--border-strong)",
                    }}
                  />
                </div>

                <div className="flex items-center justify-end gap-2 pt-1">
                  {isExternalLsp && (
                    <button
                      type="button"
                      disabled={lspBusy}
                      onClick={async () => {
                        setLspBusy(true);
                        await onDisconnectLsp();
                        setLspBusy(false);
                      }}
                      className="px-3 py-1.5 rounded-lg text-[12px] cursor-pointer"
                      style={{
                        backgroundColor: "var(--bg-pill)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      {zh ? "断开外部 LSP" : "Disconnect"}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={lspBusy}
                    onClick={async () => {
                      setLspBusy(true);
                      await onConnectLsp(customLspPath.trim() || null);
                      setLspBusy(false);
                    }}
                    className="px-3.5 py-1.5 rounded-lg text-[12px] font-medium cursor-pointer"
                    style={{
                      backgroundColor: "var(--accent)",
                      color: "#ffffff",
                    }}
                  >
                    {lspBusy
                      ? zh
                        ? "连接中..."
                        : "Connecting..."
                      : zh
                      ? "探测 / 连接 LSP"
                      : "Detect & Connect"}
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
