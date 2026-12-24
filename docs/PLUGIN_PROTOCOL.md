# Kestrel Plugin Protocol v1.0 (`kestrel.plugin/v1`)

Kestrel 提供轻量、透明、语言无关的开放插件协议 **`kestrel.plugin/v1`**。开发者既可以使用 **JavaScript** 编写零配置、即时热重载的编辑器插件，也可以使用 **Rust / Kotlin / Python / Shell / Go** 等任意语言通过 **JSON-over-stdio** 协议开发高性能外部插件。

---

## 1. 插件发现与目录结构

Kestrel 会按顺序自动扫描以下两个目录中的子文件夹（包含 `plugin.json` 即被识别为插件）：

1. **全局插件目录**：`~/.kestrel/plugins/<plugin-dir>/`
2. **工作区本地插件目录**：`<workspace>/.kestrel/plugins/<plugin-dir>/`

启用 / 禁用状态持久化在 `~/.kestrel/plugins-config.json` 中。

标准目录结构示例：

```text
my-plugin/
├── plugin.json     # 插件清单（必需）
├── main.js         # JS 运行时入口（runtime = "js"）
├── plugin.py       # 或外部可执行程序（runtime = "stdio"）
└── README.md       # 说明文档（可选）
```

> 提示：在 Kestrel 侧边栏「插件」（`⌘⇧X`）面板点击 **`+`** 即可一键生成插件模板并自动打开源码，保存后点击「重载」即可即时生效。

---

## 2. 清单文件规范（`plugin.json`）

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `id` | `string` | 是 | 全局唯一标识（如 `com.example.my-plugin`） |
| `name` | `string` | 是 | 插件显示名称 |
| `version` | `string` | 否 | 语义化版本号（默认 `"0.1.0"`） |
| `protocolVersion` | `string` | 否 | 协议版本，当前为 `"1.0"` |
| `description` | `string` | 否 | 插件功能简述 |
| `author` | `string` | 否 | 作者名称 |
| `runtime` | `"js" \| "stdio"` | 否 | 运行时类型，默认 `"js"` |
| `entry` | `string` | JS 必填 | 相对插件目录的 JS 入口文件路径（默认 `"main.js"`） |
| `executable` | `string[]` | Stdio 必填 | 外部命令及参数数组（如 `["python3", "plugin.py"]`） |
| `permissions` | `string[]` | 否 | 声明所需权限，未声明的 API 调用将被宿主拒绝 |
| `contributes.commands` | `Command[]` | 否 | 注册到命令面板（`⌘⇧P`）与插件面板的命令列表 |
| `contributes.snippets` | `Snippet[]` | 否 | 自动注入 Kotlin 自动补全的代码片段 |

### 权限列表（`permissions`）

| 权限 | 允许的能力 |
| --- | --- |
| `editor:read` | 读取当前活动文档内容、光标位置、订阅保存与切换事件 |
| `editor:write` | 替换文档全文、在光标处插入文本（保留 CodeMirror 撤销栈） |
| `workspace:read` | 获取工作区根目录、读取文件、调用模糊文件搜索 |
| `ui:command` | 注册命令到命令面板（`⌘⇧P`）与插件侧边栏 |
| `ui:statusbar` | 在底部状态栏展示自定义徽章/按钮 |
| `ui:panel` | 在侧边栏插件面板底部推送可点击跳转的结果列表 |
| `ui:toast` | 弹出轻量级 Toast 提示（`info` / `success` / `error`） |
| `completion:provide` | 注册动态代码补全或清单 `snippets` 片段 |
| `process:exec` | 声明外部进程执行能力（`stdio` 插件） |

---

## 3. JavaScript 运行时（`runtime: "js"`）

JS 插件在 `main.js` 中定义 `activate(api)` 与可选的 `deactivate()` 生命周期函数：

```js
function activate(api) {
  api.commands.register("my-plugin.hello", () => {
    const doc = api.editor.getActiveDocument();
    api.ui.showToast(`当前文件：${doc ? doc.name : "无"}`, "success");
  }, {
    title: "My Plugin: 打招呼",
    description: "显示当前活动文件名",
  });

  api.languages.registerCompletionProvider("kotlin", (ctx) => {
    if (!"klog".startsWith(ctx.prefix.toLowerCase())) return [];
    return [{
      label: "klog",
      kind: "keyword",
      detail: "My Plugin 片段 · 日志输出",
      insertText: 'println("[Kestrel] ")',
    }];
  });
}

function deactivate() {
  // 清理资源（可选）
}
```

### `KestrelPluginApi` 参考（`api.protocolVersion === "1.0"`）

- **`api.commands`**
  - `register(id, handler, { title?, description?, shortcut? })`
  - `execute(id)`
- **`api.editor`**
  - `getActiveDocument()` → `{ path, name, extension, content, cursorLine, cursorCol, isReadOnly } | null`
  - `replaceContent(text)`
  - `insertText(text)`
  - `jumpTo(path, line, column?)`
  - `onDidSave(callback)`
  - `onDidChangeActiveDocument(callback)`
- **`api.workspace`**
  - `getRootPath()` → `string | null`
  - `readFile(path)` → `Promise<string>`
  - `searchFiles(query)` → `Promise<FileMatch[]>`
- **`api.languages`**
  - `registerCompletionProvider(language, ({ language, prefix, content, line, column }) => Item[])`
- **`api.ui`**
  - `showToast(message, kind?)` (`"info" | "success" | "error"`)
  - `setStatusBarItem({ id, text, tooltip?, command? })`（`text` 为空字符串时移除）
  - `showPanel(title, items)`（每项 `{ label, detail?, path?, line?, column? }`）
- **`api.storage`**
  - `get(key)` / `set(key, value)`（按插件 ID 隔离的本地持久化存储）

---

## 4. 多语言外部插件协议（`runtime: "stdio"`）

任何能读写 `stdin` / `stdout` 的可执行程序（Rust / Kotlin / Python / Go / Shell）均可实现 Kestrel 插件。每次执行命令时，Kestrel 会启动 `executable`（工作目录为插件目录，超时 10 秒），向 `stdin` 写入一段 JSON 请求：

### 请求格式（Kestrel → 插件 stdin）

```json
{
  "protocolVersion": "1.0",
  "pluginId": "com.example.my-stdio-plugin",
  "command": "echo.ping",
  "workspacePath": "/path/to/project",
  "payload": {
    "document": {
      "path": "/path/to/Main.kt",
      "name": "Main.kt",
      "extension": "kt",
      "content": "fun main() {}",
      "cursorLine": 1,
      "cursorCol": 1,
      "isReadOnly": false
    }
  }
}
```

### 响应格式（插件 stdout → Kestrel）

```json
{
  "ok": true,
  "toast": "执行成功",
  "toastKind": "success",
  "replaceContent": null,
  "insertText": null,
  "panelTitle": "扫描结果",
  "panelItems": [
    {
      "label": "示例条目",
      "detail": "Main.kt:1",
      "path": "/path/to/Main.kt",
      "line": 1,
      "column": 1
    }
  ],
  "statusBar": {
    "id": "my-badge",
    "text": "OK",
    "tooltip": "点击再次执行",
    "command": "echo.ping"
  }
}
```

### Python 最小示例

`plugin.json`:

```json
{
  "id": "example.python-hello",
  "name": "Python Helper",
  "version": "1.0.0",
  "protocolVersion": "1.0",
  "description": "使用 Python 编写的 Kestrel stdio 插件",
  "author": "You",
  "runtime": "stdio",
  "executable": ["python3", "plugin.py"],
  "permissions": ["ui:command", "ui:toast", "process:exec"],
  "contributes": {
    "commands": [
      { "id": "python.countLines", "title": "Python Helper: 统计行数" }
    ]
  }
}
```

`plugin.py`:

```python
import json, sys

req = json.loads(sys.stdin.read())
doc = (req.get("payload") or {}).get("document") or {}
lines = len((doc.get("content") or "").splitlines())

print(json.dumps({
    "ok": True,
    "toast": f"{doc.get('name', '无文件')} 共 {lines} 行",
    "toastKind": "success"
}))
```

---

## 5. 官方内置示例插件

首次启动时，Kestrel 会自动在 `~/.kestrel/plugins/kotlin-toolkit/` 生成示例插件 **Kotlin Toolkit**（若目录已存在则不会覆盖你的修改），包含：

- Kotlin 代码片段：`dclass`、`sclass`、`mainf`、`coro`、`tryc`
- 命令：`扫描 TODO / FIXME`、`插入 data class 模板`、`统计当前文件信息`
- 状态栏 `TODO: N` 实时徽章与可点击跳转的结果面板
