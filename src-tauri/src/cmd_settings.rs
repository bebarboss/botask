//! Settings page commands: token usage, security, startup & tray, updates.

use crate::settings::Settings;
use crate::state::state;
use ask_core::{AppError, AppResult};
use chrono::{Datelike, Local, TimeZone};
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Override at build time: `$env:BOTASK_UPDATE_URL="https://…/latest.json"`.
pub const UPDATE_URL: &str = match option_env!("BOTASK_UPDATE_URL") {
    Some(u) => u,
    None => "https://github.com/bebarboss/BotAsk/releases/latest/download/latest.json",
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageStats {
    pub today: i64,
    pub month: i64,
    pub top_bot: Option<String>,
    pub top_bot_tokens: i64,
}

#[tauri::command]
pub fn usage_stats(app: AppHandle) -> AppResult<UsageStats> {
    let st = state(&app);
    let conn = st.db.lock();
    let now = Local::now();
    let day = Local.with_ymd_and_hms(now.year(), now.month(), now.day(), 0, 0, 0).single().map(|d| d.timestamp_millis()).unwrap_or(0);
    let month = Local.with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0).single().map(|d| d.timestamp_millis()).unwrap_or(0);
    let sum = |since: i64| -> i64 {
        conn.query_row("SELECT COALESCE(SUM(prompt_tokens+completion_tokens),0) FROM tasks WHERE started_at>=?1", [since], |r| r.get(0)).unwrap_or(0)
    };
    let top: Option<(String, i64)> = conn
        .query_row(
            "SELECT b.name, SUM(t.prompt_tokens+t.completion_tokens) s FROM tasks t JOIN bots b ON b.id=t.bot_id WHERE t.started_at>=?1 GROUP BY t.bot_id ORDER BY s DESC LIMIT 1",
            [month],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    Ok(UsageStats { today: sum(day), month: sum(month), top_bot_tokens: top.as_ref().map(|t| t.1).unwrap_or(0), top_bot: top.map(|t| t.0) })
}

#[tauri::command]
pub fn set_token_cap(app: AppHandle, cap: u64) -> AppResult<Settings> {
    state(&app).update_settings(|s| s.task_token_cap = cap)
}

#[tauri::command]
pub fn set_context_budget(app: AppHandle, budget: u64) -> AppResult<Settings> {
    state(&app).update_settings(|s| s.context_budget = budget)
}

#[tauri::command]
pub fn set_max_rounds(app: AppHandle, rounds: usize) -> AppResult<Settings> {
    state(&app).update_settings(|s| s.max_rounds = rounds.clamp(5, crate::agent::MAX_STEPS))
}

/// Tokens-per-minute of the key and the % of it a request may fill before it waits.
#[tauri::command]
pub fn set_tpm(app: AppHandle, limit: u64, threshold_pct: u8) -> AppResult<Settings> {
    if !(10..=100).contains(&threshold_pct) {
        return Err(AppError::new("tpm", "เกณฑ์ต้องอยู่ระหว่าง 10–100%"));
    }
    state(&app).update_settings(|s| {
        s.tpm_limit = limit;
        s.tpm_threshold_pct = threshold_pct;
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmLogRow {
    pub ts: i64,
    pub kind: String,
    pub model: String,
    pub est_tokens: i64,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub wait_ms: i64,
    pub n429: i64,
    pub ok: bool,
    pub error: Option<String>,
}

/// The latest requests to the model, newest first, plus the token use of the last minute.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmLog {
    pub rows: Vec<LlmLogRow>,
    pub last_minute: i64,
}

#[tauri::command]
pub fn llm_log(app: AppHandle, limit: Option<u32>) -> AppResult<LlmLog> {
    let st = state(&app);
    let conn = st.db.lock();
    let mut q = conn.prepare(
        "SELECT ts,kind,model,est_tokens,prompt_tokens,completion_tokens,wait_ms,n429,ok,error FROM llm_logs ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = q
        .query_map([limit.unwrap_or(100).min(1000)], |r| {
            Ok(LlmLogRow {
                ts: r.get(0)?,
                kind: r.get(1)?,
                model: r.get(2)?,
                est_tokens: r.get(3)?,
                prompt_tokens: r.get(4)?,
                completion_tokens: r.get(5)?,
                wait_ms: r.get(6)?,
                n429: r.get(7)?,
                ok: r.get(8)?,
                error: r.get(9)?,
            })
        })?
        .filter_map(Result::ok)
        .collect();
    let last_minute: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(COALESCE(prompt_tokens,0)+COALESCE(completion_tokens,0)),0) FROM llm_logs WHERE ts>=?1",
            [crate::db::now() - 60_000],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(LlmLog { rows, last_minute })
}

#[tauri::command]
pub fn save_security(app: AppHandle, allowed_folders: Vec<String>, deny_list: Vec<String>, log_actions: bool) -> AppResult<Settings> {
    let mut folders = Vec::new();
    for f in allowed_folders {
        let f = f.trim().to_string();
        if f.is_empty() {
            continue;
        }
        let p = std::path::Path::new(&f);
        if !p.exists() {
            std::fs::create_dir_all(p).map_err(|_| AppError::new("folder", format!("สร้างโฟลเดอร์ {f} ไม่ได้")))?;
        }
        let c = dunce::canonicalize(p).map_err(|_| AppError::new("folder", format!("ไม่พบโฟลเดอร์ {f}")))?;
        // refuse whole drives / system folders
        let s = c.to_string_lossy().to_lowercase();
        if c.parent().is_none() || s.starts_with("c:\\windows") || s.starts_with("c:\\program files") {
            return Err(AppError::new("folder", format!("ไม่อนุญาตทั้งไดรฟ์หรือโฟลเดอร์ระบบ: {}", c.display())));
        }
        let v = c.to_string_lossy().into_owned();
        if !folders.contains(&v) {
            folders.push(v);
        }
    }
    let deny: Vec<String> = deny_list.into_iter().map(|d| d.trim().to_string()).filter(|d| !d.is_empty()).collect();
    state(&app).update_settings(|s| {
        s.allowed_folders = folders;
        s.deny_list = deny;
        s.log_actions = log_actions;
    })
}

#[tauri::command]
pub fn set_startup(app: AppHandle, autostart: bool, close_to_tray: bool) -> AppResult<Settings> {
    let al = app.autolaunch();
    let r = if autostart { al.enable() } else { al.disable() };
    r.map_err(|e| AppError::new("autostart", format!("ตั้งเปิดพร้อม Windows ไม่ได้: {e}")))?;
    state(&app).update_settings(|s| {
        s.autostart = autostart;
        s.close_to_tray = close_to_tray;
    })
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> AppResult<ask_core::updater::UpdateInfo> {
    ask_core::updater::check(&app, UPDATE_URL).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> AppResult<()> {
    crate::agent::stop_all(&app);
    ask_core::updater::install(&app, UPDATE_URL).await
}
