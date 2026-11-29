//! BotAsk — a local agent whose brain is the organisation's LiteLLM gateway.
//!
//! All network traffic lives here in Rust and goes to the configured gateway only (the bot's own
//! Chrome is the one exception, and only for sites the user allows). The webview's CSP forbids
//! any outbound connection. The agent loop runs in Rust so Routines keep working from the tray.

mod cmd_setup;
mod db;
mod settings;
mod state;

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running BotAsk");
}
