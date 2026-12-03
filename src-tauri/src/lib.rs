//! BotAsk — a local agent whose brain is the organisation's LiteLLM gateway.
//!
//! All network traffic lives here in Rust and goes to the configured gateway by default (exceptions:
//! the bot's Chrome, MCP HTTP allowlist, RDP hosts, and optional Cursor/Claude CLIs). The webview's
//! CSP forbids any outbound connection. The agent loop runs in Rust so Routines keep working from the tray.

mod agent;
mod apps;
mod approval;
mod bots;
mod browser;
mod chats;
mod checkpoint;
mod cmd_browser;
mod cmd_settings;
mod cmd_setup;
mod db;
mod desktop;
mod llm;
mod logs;
mod mcp;
mod memory;
mod notify;
mod queue;
mod ocr;
mod rdp;
mod pdf;
mod providers;
mod routines;
mod settings;
mod snapshots;
mod state;
mod tools;

use state::AppState;
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

/// Passed by the autostart entry: start in the tray without showing the window.
const AUTOSTART_ARG: &str = "--autostart";

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        app.state::<AppState>().window_visible.store(true, Ordering::SeqCst);
    }
}

/// The default size is for a 1440×900 design; on a smaller screen (or high scaling) shrink to
/// the monitor's work area — or maximise when even the minimum barely fits.
fn fit_to_screen(w: &tauri::WebviewWindow) {
    let Ok(Some(m)) = w.current_monitor() else { return };
    let area = m.work_area();
    let (aw, ah) = (area.size.width as f64, area.size.height as f64);
    let Ok(size) = w.outer_size() else { return };
    if size.width as f64 <= aw && size.height as f64 <= ah {
        return;
    }
    let scale = m.scale_factor();
    let (lw, lh) = (aw / scale, ah / scale);
    if lw < 1100.0 || lh < 700.0 {
        let _ = w.maximize();
        return;
    }
    let _ = w.set_size(tauri::LogicalSize::new((lw * 0.94).floor(), (lh * 0.94).floor()));
    let _ = w.center();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "เปิด BotAsk", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "หยุดบอททั้งหมด", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "ออก", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &stop, &sep, &quit])?;
    let mut b = TrayIconBuilder::with_id("main").tooltip("BotAsk").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.on_menu_event(|app, e| match e.id.as_ref() {
        "open" => show_main(app),
        "stop" => {
            agent::stop_all(app);
            notify::notify(app, "BotAsk", "หยุดบอททั้งหมดแล้ว");
        }
        "quit" => {
            agent::stop_all(app);
            crate::mcp::drop_server_all();
            crate::rdp::shutdown();
            crate::browser::shutdown_bot_chrome(app);
            ocr::stop_blocking();
            app.exit(0);
        }
        _ => {}
    })
    .on_tray_icon_event(|tray, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_main(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![AUTOSTART_ARG])))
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
            for f in app.state::<AppState>().settings().allowed_folders {
                let _ = std::fs::create_dir_all(&f);
            }
            let h = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let _ = apps::scan_apps(h).await;
            });
            routines::spawn_scheduler(app.handle().clone());
            build_tray(app.handle())?;
            let hidden = std::env::args().any(|a| a == AUTOSTART_ARG);
            if hidden {
                app.state::<AppState>().window_visible.store(false, Ordering::SeqCst);
            } else if let Some(w) = app.get_webview_window("main") {
                fit_to_screen(&w);
                w.show()?;
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() != "main" {
                return;
            }
            let app = w.app_handle();
            let st = app.state::<AppState>();
            match e {
                WindowEvent::CloseRequested { api, .. } => {
                    if st.settings.read().close_to_tray {
                        api.prevent_close();
                        let _ = w.hide();
                        st.window_visible.store(false, Ordering::SeqCst);
                    } else {
                        agent::stop_all(app);
                        crate::mcp::drop_server_all();
                        crate::rdp::shutdown();
                        crate::browser::shutdown_bot_chrome(app);
                        ocr::stop_blocking();
                        app.exit(0);
                    }
                }
                WindowEvent::Focused(true) => st.window_visible.store(true, Ordering::SeqCst),
                _ => {}
            }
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
            cmd_setup::check_vision,
            cmd_setup::vision_status,
            cmd_setup::dismiss_ocr_offer,
            ocr::ocr_status,
            ocr::ocr_download,
            ocr::ocr_cancel_download,
            ocr::ocr_remove,
            bots::bot_templates,
            bots::list_bots,
            bots::get_bot,
            bots::save_bot,
            bots::set_main_bot,
            bots::delete_bot,
            bots::export_bot,
            bots::import_bot,
            memory::list_memories,
            memory::delete_memory,
            queue::list_bot_queue,
            queue::cancel_queue_job,
            queue::reorder_bot_queue,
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
            agent::resume_chat,
            agent::get_checkpoint,
            agent::discard_checkpoint,
            agent::stop_chat,
            agent::stop_all_bots,
            agent::running_tasks,
            approval::decide_approval,
            approval::list_approvals,
            logs::list_logs,
            tools::list_tools,
            mcp::mcp_list,
            mcp::mcp_save,
            mcp::mcp_delete,
            mcp::mcp_set_enabled,
            mcp::mcp_test,
            mcp::mcp_set_http_allowlist,
            cmd_browser::hide_bot_chrome,
            providers::providers_status,
            providers::cursor_setup::cursor_ensure,
            providers::cursor_setup::cursor_login,
            providers::cursor_setup::cursor_auth_status,
            rdp::rdp_list_hosts,
            rdp::rdp_save_host,
            rdp::rdp_delete_host,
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
            cmd_settings::usage_stats,
            cmd_settings::set_token_cap,
            cmd_settings::set_context_budget,
            cmd_settings::set_tpm,
            cmd_settings::set_max_rounds,
            cmd_settings::llm_log,
            cmd_settings::save_security,
            cmd_settings::set_startup,
            cmd_settings::app_version,
            cmd_settings::check_update,
            cmd_settings::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BotAsk");
}
