use std::path::Path;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

use crate::error::AppError;
use crate::session;

fn format_compact_path(abs_path: &str) -> String {
    let name = Path::new(abs_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(abs_path);
    let compact = if let Ok(home) = std::env::var("HOME") {
        if let Some(rest) = abs_path.strip_prefix(&home) {
            format!("~{rest}")
        } else {
            abs_path.to_string()
        }
    } else {
        abs_path.to_string()
    };
    format!("{name}  —  {compact}")
}

pub fn build_menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<Wry>> {
    let zh = lang != "en-US";
    let tr = |zh_s: &'static str, en_s: &'static str| if zh { zh_s } else { en_s };

    // App Menu (Kestrel)
    let app_menu = Submenu::with_items(
        app,
        "Kestrel",
        true,
        &[
            &MenuItem::with_id(app, "about", tr("关于 Kestrel", "About Kestrel"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "settings", tr("设置...", "Settings..."), true, Some("CmdOrCtrl+,"))?,
            &MenuItem::with_id(app, "settings_appearance", tr("外观设置", "Appearance Settings"), true, None::<&str>)?,
            &MenuItem::with_id(app, "settings_language", tr("语言设置", "Language Settings"), true, None::<&str>)?,
            &MenuItem::with_id(app, "settings_lsp", tr("Kotlin LSP 设置", "Kotlin LSP Settings"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some(tr("服务", "Services")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(tr("隐藏 Kestrel", "Hide Kestrel")))?,
            &PredefinedMenuItem::hide_others(app, Some(tr("隐藏其他", "Hide Others")))?,
            &PredefinedMenuItem::show_all(app, Some(tr("显示全部", "Show All")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(tr("退出 Kestrel", "Quit Kestrel")))?,
        ],
    )?;

    // File -> Open Recent submenu (built dynamically from session.json)
    let snapshot = session::load_session_snapshot();
    let recent_menu = Submenu::new(app, tr("最近打开", "Open Recent"), true)?;
    let has_projects = !snapshot.recent_projects.is_empty();
    let has_files = !snapshot.recent_files.is_empty();

    if !has_projects && !has_files {
        let empty_item = MenuItem::with_id(
            app,
            "recent_empty",
            tr("(暂无最近记录)", "(No Recent Items)"),
            false,
            None::<&str>,
        )?;
        recent_menu.append(&empty_item)?;
    } else {
        if has_projects {
            let hdr = MenuItem::with_id(
                app,
                "recent_projects_hdr",
                tr("最近项目", "Recent Projects"),
                false,
                None::<&str>,
            )?;
            recent_menu.append(&hdr)?;
            for proj in snapshot.recent_projects.iter().take(8) {
                let item = MenuItem::with_id(
                    app,
                    format!("recent_project::{proj}"),
                    format_compact_path(proj),
                    true,
                    None::<&str>,
                )?;
                recent_menu.append(&item)?;
            }
        }
        if has_projects && has_files {
            recent_menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        if has_files {
            let hdr = MenuItem::with_id(
                app,
                "recent_files_hdr",
                tr("最近文件", "Recent Files"),
                false,
                None::<&str>,
            )?;
            recent_menu.append(&hdr)?;
            for file in snapshot.recent_files.iter().take(10) {
                let item = MenuItem::with_id(
                    app,
                    format!("recent_file::{file}"),
                    format_compact_path(file),
                    true,
                    None::<&str>,
                )?;
                recent_menu.append(&item)?;
            }
        }
        recent_menu.append(&PredefinedMenuItem::separator(app)?)?;
        let clear_item = MenuItem::with_id(
            app,
            "clear_recent",
            tr("清除最近记录", "Clear Recent History"),
            true,
            None::<&str>,
        )?;
        recent_menu.append(&clear_item)?;
    }

    // File Menu
    let file_menu = Submenu::with_items(
        app,
        tr("文件", "File"),
        true,
        &[
            &MenuItem::with_id(app, "new_file", tr("新建文件...", "New File..."), true, Some("CmdOrCtrl+N"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "open_file", tr("打开文件...", "Open File..."), true, Some("CmdOrCtrl+Shift+O"))?,
            &MenuItem::with_id(app, "open_folder", tr("打开文件夹...", "Open Folder..."), true, Some("CmdOrCtrl+O"))?,
            &recent_menu,
            &MenuItem::with_id(app, "open_sample", tr("打开示例 Kotlin 项目", "Open Sample Kotlin Project"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "save_file", tr("保存", "Save"), true, Some("CmdOrCtrl+S"))?,
            &MenuItem::with_id(app, "save_all", tr("全部保存", "Save All"), true, Some("CmdOrCtrl+Alt+S"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "close_tab", tr("关闭标签页", "Close Tab"), true, Some("CmdOrCtrl+W"))?,
            &MenuItem::with_id(app, "close_all_tabs", tr("关闭所有标签页", "Close All Tabs"), true, None::<&str>)?,
            &MenuItem::with_id(app, "close_workspace", tr("关闭文件夹", "Close Folder"), true, None::<&str>)?,
        ],
    )?;

    // Edit Menu
    let edit_menu = Submenu::with_items(
        app,
        tr("编辑", "Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(tr("撤销", "Undo")))?,
            &PredefinedMenuItem::redo(app, Some(tr("重做", "Redo")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(tr("剪切", "Cut")))?,
            &PredefinedMenuItem::copy(app, Some(tr("拷贝", "Copy")))?,
            &PredefinedMenuItem::paste(app, Some(tr("粘贴", "Paste")))?,
            &PredefinedMenuItem::select_all(app, Some(tr("全选", "Select All")))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quick_open", tr("快速打开文件...", "Quick Open File..."), true, Some("CmdOrCtrl+P"))?,
            &MenuItem::with_id(app, "global_search", tr("全局内容搜索", "Search in Workspace"), true, Some("CmdOrCtrl+Shift+F"))?,
        ],
    )?;

    // View -> Appearance submenu
    let appearance_menu = Submenu::with_items(
        app,
        tr("外观", "Appearance"),
        true,
        &[
            &MenuItem::with_id(app, "theme_dark", tr("深色主题", "Dark Theme"), true, None::<&str>)?,
            &MenuItem::with_id(app, "theme_light", tr("浅色主题", "Light Theme"), true, None::<&str>)?,
            &MenuItem::with_id(app, "theme_system", tr("跟随系统", "Follow System"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "font_zoom_in", tr("放大编辑器字体", "Zoom In Font"), true, Some("CmdOrCtrl+="))?,
            &MenuItem::with_id(app, "font_zoom_out", tr("缩小编辑器字体", "Zoom Out Font"), true, Some("CmdOrCtrl+-"))?,
            &MenuItem::with_id(app, "font_zoom_reset", tr("重置字体大小", "Reset Font Size"), true, Some("CmdOrCtrl+0"))?,
        ],
    )?;

    // View -> Language submenu
    let language_menu = Submenu::with_items(
        app,
        tr("语言", "Language"),
        true,
        &[
            &MenuItem::with_id(app, "lang_zh", "简体中文", true, None::<&str>)?,
            &MenuItem::with_id(app, "lang_en", "English", true, None::<&str>)?,
        ],
    )?;

    // View Menu
    let view_menu = Submenu::with_items(
        app,
        tr("视图", "View"),
        true,
        &[
            &appearance_menu,
            &language_menu,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "toggle_sidebar", tr("切换侧边栏", "Toggle Sidebar"), true, Some("CmdOrCtrl+B"))?,
            &MenuItem::with_id(app, "toggle_bottom", tr("切换底部面板", "Toggle Bottom Panel"), true, Some("CmdOrCtrl+J"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "command_palette", tr("命令面板...", "Command Palette..."), true, Some("CmdOrCtrl+Shift+P"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "view_files", tr("资源管理器", "Explorer"), true, None::<&str>)?,
            &MenuItem::with_id(app, "view_search", tr("全局搜索", "Search"), true, None::<&str>)?,
            &MenuItem::with_id(app, "view_outline", tr("代码大纲", "Outline"), true, None::<&str>)?,
            &MenuItem::with_id(app, "view_git", tr("Git 源代码管理", "Source Control"), true, Some("CmdOrCtrl+Shift+G"))?,
            &MenuItem::with_id(app, "view_debug", tr("JVM 断点调试", "Debugger"), true, Some("CmdOrCtrl+Shift+D"))?,
            &MenuItem::with_id(app, "view_plugins", tr("插件", "Plugins"), true, Some("CmdOrCtrl+Shift+X"))?,
            &MenuItem::with_id(app, "view_terminal", tr("内置终端", "Terminal"), true, None::<&str>)?,
            &MenuItem::with_id(app, "view_problems", tr("问题面板", "Problems"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, Some(tr("进入/退出全屏", "Toggle Fullscreen")))?,
        ],
    )?;

    // Run & Debug Menu
    let run_menu = Submenu::with_items(
        app,
        tr("运行", "Run"),
        true,
        &[
            &MenuItem::with_id(app, "run_project", tr("运行项目", "Run Project"), true, Some("CmdOrCtrl+R"))?,
            &MenuItem::with_id(app, "stop_run", tr("停止运行", "Stop Run"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "debug_start", tr("启动调试", "Start Debugging"), true, None::<&str>)?,
            &MenuItem::with_id(app, "debug_continue", tr("继续", "Continue"), true, None::<&str>)?,
            &MenuItem::with_id(app, "debug_step_over", tr("单步跳过", "Step Over"), true, None::<&str>)?,
            &MenuItem::with_id(app, "debug_step_into", tr("单步步入", "Step Into"), true, None::<&str>)?,
            &MenuItem::with_id(app, "debug_step_out", tr("单步步出", "Step Out"), true, None::<&str>)?,
            &MenuItem::with_id(app, "debug_stop", tr("停止调试", "Stop Debugging"), true, None::<&str>)?,
        ],
    )?;

    // Window Menu
    let window_menu = Submenu::with_items(
        app,
        tr("窗口", "Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(tr("最小化", "Minimize")))?,
            &PredefinedMenuItem::maximize(app, Some(tr("缩放", "Zoom")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(tr("关闭窗口", "Close Window")))?,
        ],
    )?;

    // Help Menu
    let help_menu = Submenu::with_items(
        app,
        tr("帮助", "Help"),
        true,
        &[
            &MenuItem::with_id(app, "show_shortcuts", tr("快捷键一览", "Keyboard Shortcuts"), true, None::<&str>)?,
            &MenuItem::with_id(app, "about", tr("关于 Kestrel", "About Kestrel"), true, None::<&str>)?,
        ],
    )?;

    Menu::with_items(
        app,
        &[
            &app_menu,
            &file_menu,
            &edit_menu,
            &view_menu,
            &run_menu,
            &window_menu,
            &help_menu,
        ],
    )
}

#[tauri::command]
pub fn rebuild_app_menu(app: AppHandle, lang: String) -> Result<(), AppError> {
    let menu = build_menu(&app, &lang)
        .map_err(|err| AppError::ParseError(format!("构建菜单失败: {err}")))?;
    app.set_menu(menu)
        .map_err(|err| AppError::ParseError(format!("更新菜单失败: {err}")))?;
    Ok(())
}
