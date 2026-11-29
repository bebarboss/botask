//! Every tool call is logged to SQLite (kept 30 days). Arguments and results are trimmed and
//! redacted — the virtual key can never end up here.

use crate::db::now;
use crate::state::state;
use ask_core::redact::redact_secret;
use ask_core::AppResult;
use serde::Serialize;
use tauri::AppHandle;

pub struct LogEntry<'a> {
    pub task_id: &'a str,
    pub chat_id: &'a str,
    pub bot_id: &'a str,
    pub tool: &'a str,
    pub args: &'a str,
    pub result: &'a str,
    pub ok: bool,
    pub ms: u128,
}

fn trim(s: &str, n: usize) -> String {
    let s = redact_secret(s, None);
    if s.chars().count() <= n {
        s
    } else {
        format!("{}… (ตัดเหลือ {n} ตัวอักษร)", s.chars().take(n).collect::<String>())
    }
}

pub fn write(app: &AppHandle, e: LogEntry) {
    let st = state(app);
    if !st.settings.read().log_actions {
        return;
    }
    let _ = st.db.lock().execute(
        "INSERT INTO tool_logs(ts,task_id,chat_id,bot_id,tool,args,result,ok,ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        rusqlite::params![now(), e.task_id, e.chat_id, e.bot_id, e.tool, trim(e.args, 4000), trim(e.result, 4000), e.ok as i64, e.ms as i64],
    );
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogRow {
    pub id: i64,
    pub ts: i64,
    pub task_id: Option<String>,
    pub chat_id: Option<String>,
    pub bot_id: Option<String>,
    pub tool: String,
    pub args: String,
    pub result: String,
    pub ok: bool,
    pub ms: i64,
}

#[tauri::command]
pub fn list_logs(app: AppHandle, task_id: Option<String>, limit: Option<u32>) -> AppResult<Vec<LogRow>> {
    let st = state(&app);
    let conn = st.db.lock();
    let limit = limit.unwrap_or(300).min(2000);
    let map = |r: &rusqlite::Row| -> rusqlite::Result<LogRow> {
        Ok(LogRow {
            id: r.get(0)?,
            ts: r.get(1)?,
            task_id: r.get(2)?,
            chat_id: r.get(3)?,
            bot_id: r.get(4)?,
            tool: r.get(5)?,
            args: r.get(6)?,
            result: r.get(7)?,
            ok: r.get::<_, i64>(8)? != 0,
            ms: r.get(9)?,
        })
    };
    let cols = "id,ts,task_id,chat_id,bot_id,tool,args,result,ok,ms";
    let rows = match task_id {
        Some(t) => {
            let mut s = conn.prepare(&format!("SELECT {cols} FROM tool_logs WHERE task_id=?1 ORDER BY id DESC LIMIT ?2"))?;
            let v = s.query_map(rusqlite::params![t, limit], map)?.collect::<Result<Vec<_>, _>>()?;
            v
        }
        None => {
            let mut s = conn.prepare(&format!("SELECT {cols} FROM tool_logs ORDER BY id DESC LIMIT ?1"))?;
            let v = s.query_map([limit], map)?.collect::<Result<Vec<_>, _>>()?;
            v
        }
    };
    Ok(rows)
}
