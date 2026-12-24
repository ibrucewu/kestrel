# Kestrel

**Kestrel** 是一款由 **Rust + Tauri v2 + React 19 + TypeScript + CodeMirror 6** 打造的极简、极速 Kotlin IDE。

它致力于解决传统 JVM IDE 启动慢、内存占用高、界面臃肿的问题，在保持克制美观的现代桌面体验的同时，提供日常 Kotlin 开发必备的核心能力：**智能补全、跨文件与系统库源码跳转、JDWP 原生断点调试、Git 集成与历史对比、内置终端、一键编译运行，以及开放插件协议**。

---

## 界面预览

### 极简主界面（浅色主题 · `intellij-server` LSP · 只读标准库源码）

![Kestrel 编辑器主界面](docs/screenshots/kestrel-editor.jpg)

### 智能点号补全（`kotlin.text` 标准库扩展与作用域函数）

![Kestrel 智能补全](docs/screenshots/kestrel-autocomplete.jpg)

---

## 核心特性

### 1. 极速启动与克制体验
- **IDEA 风格启动加载卡片**：启动时屏幕中央仅展示紧凑的 Logo 卡片与加载进度，无全屏欢迎页闪现；仅在无最近项目时展示欢迎页。
- **会话自动恢复**：启动自动恢复上次打开的工程、展开目录、已打开标签页、激活标签与光标位置；切换不同工程时自动记忆各自打开的 Tab。
- **预览 / 编辑双态标签页**：类似 VS Code，单击文件树斜体预览切换阅读，双击或编辑自动固定为常驻标签页。
- **原生 macOS 菜单栏与最近打开**：完整的双语原生菜单（简体中文 / English），`File -> 最近打开` 实时维护最近项目与最近文件（支持一键清除）。
- **外观与编辑器设置**（`⌘,`）：支持深色 / 浅色 / 跟随系统主题、5 种强调色（Violet / Blue / Emerald / Amber / Rose）、字体大小缩放（`⌘+`/`⌘-`/`⌘0`）、行高、缩进、连字、自动换行与自动保存。

### 2. Kotlin 语言智能与代码编辑
- **双引擎 LSP 架构**：自动探测并接入外部 JetBrains `kotlin-lsp`（`intellij-server`），同时内置 **Rust Tree-sitter** 极速回退引擎，离线或未配置 Gradle 时依然秒级响应。
- **智能表达式与点号补全**：完整支持字符串字面量（`"hello".`、中文 UTF-8、`"""多行"""`、模板表达式 `"${"abc".}"`）、字符/数字/布尔字面量、函数参数、主构造函数属性、链式调用（`"a,b".split(",")[0].`）、安全调用 `?.` / `!!.` 及工作区用户自定义扩展函数；内置 100+ 项 Kotlin 标准库 `String` / `List` / `Map` / `Char` / `StringBuilder` / `Regex` 方法与扩展。
- **IDEA 风格参数 Hint 与 `Tab` 流转**：选中方法或带参类构造器补全项时自动补全 `()` 并定位光标到首个参数；多参数以浅色幽灵文字提示 `参数 = 默认值`，按 `Tab` 即可自动填入并跳转下一参数（`Esc` 退出，0 参数方法光标自动置于 `)` 外）。
- **系统库与第三方依赖源码跳转**（`F12` / `⌘+Click`）：支持只读打开 JDK `lib/src.zip`、`kotlin-stdlib-sources.jar`、Gradle cache `*-sources.jar` 及 `javap` 反编译回退，并带完整 **KDoc / Javadoc** 悬停注释卡片。
- **编辑细节**：`/*` 与 `/**` 回车自动闭合注释块（`/**` 自动生成 `@param` 模板）；底部状态栏右下角集成 **LSP `$/progress` 后台索引进度条**。
- **实时语法大纲**：基于 `tree-sitter-kotlin-ng` 毫秒级解析文件结构（Package / Class / Interface / Object / Enum / Companion / Function / Property / TypeAlias）与语法错误定位。

### 3. 搜索、构建与内置终端
- **模糊文件搜索**（`⌘P`）：基于 Rust `nucleo-matcher` 与 `ignore` 的极速文件查找。
- **全局内容搜索**（`⌘⇧F`）：基于 Rust `grep-searcher` / `grep-regex`，支持大小写敏感、正则与 Glob 过滤。
- **内置原生终端**（`⌘J`）：`portable-pty` + `xterm.js`，完整支持交互式 zsh 会话。
- **一键编译运行**（`⌘R`）：自动检测 `kotlinc` 单文件 / Gradle / Maven 目标，流式输出日志并解析 `kotlinc` 2.x/传统诊断信息，点击即可跳回错误行。

### 4. 原生 Git 集成
- 基于 Rust `git2`（libgit2）实现状态检测、行级编辑器 Gutter 变更条、Unified Diff 对比弹窗、暂存 / 撤销 / 放弃更改 / 提交。
- 支持查看 **Git 提交历史**、历史提交变更文件列表及任意历史文件的 Diff。

### 5. 原生 JDWP JVM 断点调试
- 纯 Rust 实现 **JDWP** 二进制调试协议，支持 **Launch**（一键编译启动）与 **Attach**（挂载远程 JDWP 端口）。
- 支持行号区点击下断点、执行行高亮、继续（`F5`）、单步跳过（`F10`）、单步步入（`F11`）、单步步出（`⇧F11`）、停止（`⇧F5`）、调用栈切换、局部变量查看与对象字段展开。

### 6. 开放插件系统（`kestrel.plugin/v1`）
- **双运行时协议**：
  - **`runtime: "js"`**：零配置 JS 插件，宿主注入带权限校验的 `KestrelPluginApi`（`commands` / `editor` / `workspace` / `languages` / `ui` / `storage`），支持即时热重载与撤销栈保护。
  - **`runtime: "stdio"`**：通过 **JSON-over-stdio** 协议（10s 超时保护）支持使用 **Rust / Kotlin / Python / Go / Shell** 任意语言开发插件。
- **内置示例插件**：首次启动自动在 `~/.kestrel/plugins/kotlin-toolkit/` 生成 **Kotlin Toolkit**（代码片段 `dclass` / `sclass` / `mainf` / `coro` / `tryc`、TODO/FIXME 扫描、状态栏徽章与结果跳转面板）。
- **命令面板（`⌘⇧P`）与插件面板（`⌘⇧X`）**：支持一键新建插件模板、从本地目录安装、启停控制、源码直开与安全卸载。
- 完整协议规范见：[docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md)。

---

## 架构与技术栈

Kestrel 采用 **Rust 核心后端 + TypeScript/React 轻薄 UI** 的分层设计：

| 层级 | 技术栈 | 核心职责 |
| --- | --- | --- |
| **Rust 后端** (`src-tauri/src/`) | Tauri v2, `tree-sitter-kotlin-ng`, `git2`, `nucleo-matcher`, `grep-searcher`, `portable-pty`, `zip`, `serde` | 文件系统与虚拟库只读访问（`zip://` / `javap://`）、Tree-sitter 大纲解析、全局搜索、PTY 终端、构建运行器、Git 状态与历史、LSP 客户端与内置回退引擎、纯 Rust JDWP 调试器、会话持久化、插件管理器与 `stdio` 协议执行器、原生菜单栏 |
| **前端 UI** (`src/`) | React 19, TypeScript, Tailwind CSS v4, CodeMirror 6, `xterm.js`, `lucide-react` | 窗口布局与主题、CodeMirror 编辑器（高亮、内联诊断、Git Gutter、断点、KDoc 悬停、参数 Hint 与 `Tab` 补全）、命令面板、插件 JS 宿主运行时、状态栏进度条、国际化 |

### 目录结构

```text
.
├── src/                      # React 19 + TypeScript 前端界面与插件宿主
│   ├── components/           # 侧边栏、编辑器、标签栏、终端、启动页、弹窗等
│   ├── lib/                  # Tauri IPC 封装、PluginHost、签名解析、主题与 i18n
│   └── types/                # 前后端共享 TypeScript 类型
├── src-tauri/                # Rust 核心后端与 Tauri 配置
│   ├── src/
│   │   ├── debugger/         # 纯 Rust JDWP 协议客户端与调试会话管理
│   │   ├── git/              # git2 状态、Diff、提交与历史记录
│   │   ├── lsp/              # 外部 LSP 客户端、库源码定位与内置回退引擎
│   │   ├── plugins/          # kestrel.plugin/v1 发现、脚手架与 stdio 执行器
│   │   ├── runner/           # Kotlin/Gradle/Maven 构建运行器
│   │   ├── search/           # nucleo-matcher 文件搜索与 grep 内容搜索
│   │   ├── session/          # ~/.kestrel/session.json 会话与最近记录持久化
│   │   ├── syntax/           # Tree-sitter Kotlin 大纲与错误解析
│   │   ├── terminal/         # portable-pty 终端管理
│   │   ├── workspace/        # 目录树、CRUD 与 zip:// / javap:// 虚拟文件
│   │   └── menu.rs           # 原生 macOS 双语菜单栏（含动态「最近打开」）
│   └── tauri.conf.json       # 应用与 macOS Bundle 打包配置
├── docs/
│   └── PLUGIN_PROTOCOL.md    # 开放插件协议 v1.0 完整规范
└── sample-kotlin-project/    # 内置示例 Kotlin 工程
```

---

## 常用快捷键（macOS）

| 快捷键 | 功能 |
| --- | --- |
| `⌘ O` / `⌘⇧ O` | 打开项目文件夹 / 打开单个文件 |
| `⌘ N` | 新建文件 |
| `⌘ S` / `⌘⌥ S` | 保存当前文件 / 全部保存 |
| `⌘ W` | 关闭当前标签页 |
| `⌘ P` | 模糊快速打开文件 |
| `⌘⇧ P` | 打开命令面板（含所有插件命令） |
| `⌘⇧ F` | 全局内容搜索 |
| `⌘⇧ G` | 打开 Git 源代码管理 |
| `⌘⇧ D` | 打开 JVM 断点调试面板 |
| `⌘⇧ X` | 打开插件管理面板 |
| `⌘ B` / `⌘ J` | 切换侧边栏 / 切换底部面板（输出 · 终端 · 问题） |
| `⌘ R` | 编译并运行 / 停止运行 |
| `F5` / `⇧F5` | 启动或继续调试 / 停止调试 |
| `F10` / `F11` / `⇧F11` | 单步跳过 / 单步步入 / 单步步出 |
| `F12` / `⌘+Click` | 跳转到定义（含 JDK / Kotlin 标准库源码） |
| `Tab` / `Esc` | 参数 Hint 槽位补全与跳格 / 关闭参数 Hint |
| `⌘ ,` | 打开偏好设置 |
| `⌘ +` / `⌘ -` / `⌘ 0` | 放大 / 缩小 / 重置编辑器字体 |

---

## 开发、测试与打包

### 环境要求
- **Rust**（`rustc` / `cargo`，建议 1.80+）
- **Node.js 20+** 与 **pnpm**
- **JDK**（推荐 OpenJDK 17/21）与 **Kotlin 编译器**（`kotlinc`）
- *可选*：外部 **JetBrains `kotlin-lsp`**（安装后 Kestrel 会自动探测并接入）

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 启动桌面端开发模式
pnpm tauri dev

# 运行 Rust 单元测试与集成测试
cargo test --manifest-path src-tauri/Cargo.toml

# 仅构建与类型检查前端
pnpm build

# 构建 Release 版本并生成 macOS 安装包（.app 与 .dmg）
pnpm tauri build
```

打包产物位于：
- 应用包：`src-tauri/target/release/bundle/macos/Kestrel.app`
- 安装镜像：`src-tauri/target/release/bundle/dmg/Kestrel_<version>_<arch>.dmg`

---

## License

MIT
