pub mod debugger;
pub mod env_util;
pub mod error;
pub mod git;
pub mod lsp;
pub mod menu;
pub mod plugins;
pub mod runner;
pub mod search;
pub mod session;
pub mod syntax;
pub mod terminal;
pub mod workspace;

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Emitter, Manager, RunEvent, State};

/// Set once the frontend confirms quitting (after the unsaved-changes
/// prompt). Until then, exit requests (Cmd+Q, menu Quit) are held back
/// and forwarded to the frontend as an `exit-requested` event.
pub struct ExitGuard {
    allow_exit: AtomicBool,
}

/// Called by the frontend after the user saves/discards unsaved changes
/// (or when there are none) to let the app actually quit.
#[tauri::command]
fn confirm_exit(app: tauri::AppHandle, guard: State<'_, ExitGuard>) {
    guard.allow_exit.store(true, Ordering::SeqCst);
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let native_menu = menu::build_menu(app.handle(), "zh-CN")?;
            app.set_menu(native_menu)?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            let _ = app.emit("menu-action", event.id().as_ref());
        })
        .manage(ExitGuard {
            allow_exit: AtomicBool::new(false),
        })
        .manage(terminal::TerminalManager::new())
        .manage(runner::RunnerManager::new())
        .manage(lsp::LspManager::new())
        .manage(debugger::DebugManager::new())
        .invoke_handler(tauri::generate_handler![
            workspace::read_dir_entries,
            workspace::read_file_content,
            workspace::write_file_content,
            workspace::create_entry,
            workspace::delete_entry,
            workspace::rename_entry,
            workspace::get_sample_project_path,
            syntax::parse_kotlin_outline,
            search::search_files,
            search::search_content,
            terminal::spawn_terminal,
            terminal::write_terminal,
            terminal::resize_terminal,
            terminal::kill_terminal,
            runner::detect_project_targets,
            runner::run_target,
            runner::stop_run,
            git::get_git_status,
            git::get_file_git_diff,
            git::get_git_log,
            git::get_commit_files,
            git::get_commit_file_diff,
            git::git_stage_file,
            git::git_unstage_file,
            git::git_discard_file,
            git::git_commit,
            lsp::lsp_start,
            lsp::lsp_stop,
            lsp::lsp_status,
            lsp::lsp_did_open,
            lsp::lsp_did_change,
            lsp::lsp_did_save,
            lsp::lsp_did_close,
            lsp::lsp_completion,
            lsp::lsp_definition,
            lsp::lsp_hover,
            lsp::lsp_resolve_imports,
            debugger::debug_start_kotlin,
            debugger::debug_attach_jdwp,
            debugger::debug_set_breakpoints,
            debugger::debug_continue,
            debugger::debug_step_over,
            debugger::debug_step_into,
            debugger::debug_step_out,
            debugger::debug_stop,
            debugger::debug_get_frame_variables,
            debugger::debug_get_object_fields,
            menu::rebuild_app_menu,
            session::load_session_state,
            session::save_session_state,
            session::record_recent_project,
            session::record_recent_file,
            session::clear_recent_history,
            plugins::list_plugins,
            plugins::set_plugin_enabled,
            plugins::create_plugin_template,
            plugins::install_plugin_from_dir,
            plugins::uninstall_plugin,
            plugins::run_stdio_plugin_command,
            plugins::get_plugins_dir,
            plugins::get_plugin_protocol_doc_path,
            confirm_exit,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Kestrel IDE")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, .. } = event {
                let allowed = app
                    .try_state::<ExitGuard>()
                    .map(|guard| guard.allow_exit.load(Ordering::SeqCst))
                    .unwrap_or(false);
                // No window left (e.g. last window closed on Windows/Linux):
                // nothing can show the prompt, so let the app exit.
                if !allowed && !app.webview_windows().is_empty() {
                    api.prevent_exit();
                    let _ = app.emit("exit-requested", ());
                }
            }
        });
}
