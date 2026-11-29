//! BotAsk — a local agent whose brain is the organisation's LiteLLM gateway.
//!
//! All network traffic lives here in Rust and goes to the configured gateway only (the bot's own
//! Chrome is the one exception, and only for sites the user allows). The webview's CSP forbids
//! any outbound connection. The agent loop runs in Rust so Routines keep working from the tray.

mod agent;
mod apps;
mod approval;
mod bots;
mod browser;
mod chats;
mod cmd_browser;
mod cmd_setup;
mod db;
mod desktop;
mod logs;
mod notify;
mod pdf;
mod routines;
mod settings;
mod snapshots;
mod state;
mod tools;

use state::AppState;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = ask_core::paths::app_dir(settings::APP_NAME)?;
            std::fs::create_dir_all(dir.join("snapshots"))?;
            std::fs::create_dir_all(dir.join("chrome-profile"))?;
            let conn = db::open(&dir.join("botask.db"))?;
            db::purge_old_logs(&conn)?;
            app.manage(AppState::new(dir, conn));
            let h = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let _ = apps::scan_apps(h).await;
            });
            routines::spawn_scheduler(app.handle().clone());
            if let Some(w) = app.get_webview_window("main") {
                w.show()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd_setup::get_settings,
            cmd_setup::key_status,
            cmd_setup::set_gateway_url,
            cmd_setup::set_key,
            cmd_setup::delete_key,
            cmd_setup::list_models,
            cmd_setup::import_vscode_models,
            cmd_setup::set_default_model,
            cmd_setup::test_gateway,
            cmd_setup::finish_setup,
            cmd_setup::key_budget,
            bots::bot_templates,
            bots::list_bots,
            bots::get_bot,
            bots::save_bot,
            bots::set_main_bot,
            bots::delete_bot,
            bots::export_bot,
            bots::import_bot,
            chats::list_chats,
            chats::open_bot_chat,
            chats::new_chat,
            chats::new_group_chat,
            chats::update_group,
            chats::delete_chat,
            chats::set_auto_review,
            chats::set_workspace,
            chats::chat_detail,
            agent::send_message,
            agent::stop_chat,
            agent::stop_all_bots,
            agent::running_tasks,
            approval::decide_approval,
            approval::list_approvals,
            logs::list_logs,
            tools::list_tools,
            snapshots::list_snapshots,
            snapshots::undo_task,
            apps::open_file,
            apps::reveal_file,
            apps::scan_apps,
            apps::list_apps,
            apps::set_open_with,
            cmd_browser::browser_view,
            cmd_browser::open_bot_chrome,
            cmd_browser::web_sites,
            cmd_browser::add_web_site,
            cmd_browser::update_web_site,
            cmd_browser::remove_web_site,
            cmd_browser::open_site_login,
            cmd_browser::logout_site,
            cmd_browser::set_web_allowlist_only,
            routines::list_routines,
            routines::save_routine,
            routines::delete_routine,
            routines::set_routine_enabled,
            routines::test_routine,
            routines::routine_runs,
            routines::draft_routine_from_chat,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BotAsk");
}
