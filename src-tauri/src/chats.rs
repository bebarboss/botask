//! Chats (one bot, or a group of 2–6 bots), their messages and tasks.

use crate::db::now;
use crate::state::state;
use ask_core::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub text: String,
    /// pending | in_progress | done
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    /// bot | group | routine
    pub kind: String,
    pub title: String,
    pub bot_id: Option<String>,
    pub members: Vec<String>,
    pub workspace: Option<String>,
    pub auto_review: bool,
    pub todo: Vec<TodoItem>,
    pub created_at: i64,
    pub updated_at: i64,
    pub running: bool,
}

const COLS: &str = "id,kind,title,bot_id,members,workspace,auto_review,todo,created_at,updated_at";

fn from_row(r: &Row) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        bot_id: r.get(3)?,
        members: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
        workspace: r.get(5)?,
        auto_review: r.get::<_, i64>(6)? != 0,
        todo: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        running: false,
    })
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Chat> {
    conn.query_row(&format!("SELECT {COLS} FROM chats WHERE id=?1"), [id], from_row)
        .map_err(|_| AppError::new("no_chat", "ไม่พบแชทนี้"))
}

pub fn touch(conn: &Connection, id: &str) {
    let _ = conn.execute("UPDATE chats SET updated_at=?2 WHERE id=?1", params![id, now()]);
}

pub fn create(conn: &Connection, kind: &str, title: &str, bot_id: Option<&str>, members: &[String], workspace: Option<&str>) -> AppResult<Chat> {
    let id = uuid::Uuid::new_v4().to_string();
    let t = now();
    conn.execute(
        &format!("INSERT INTO chats({COLS}) VALUES(?1,?2,?3,?4,?5,?6,1,'[]',?7,?7)"),
        params![id, kind, title, bot_id, serde_json::to_string(members)?, workspace, t],
    )?;
    get(conn, &id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub task_id: Option<String>,
    pub bot_id: Option<String>,
    pub role: String,
    pub content: String,
    pub tool_calls: Option<Value>,
    pub tool_call_id: Option<String>,
    pub name: Option<String>,
    pub meta: Option<Value>,
    pub hidden: bool,
    pub created_at: i64,
}

fn msg_from_row(r: &Row) -> rusqlite::Result<Message> {
    let json = |s: Option<String>| s.and_then(|s| serde_json::from_str(&s).ok());
    Ok(Message {
        id: r.get(0)?,
        task_id: r.get(1)?,
        bot_id: r.get(2)?,
        role: r.get(3)?,
        content: r.get(4)?,
        tool_calls: json(r.get(5)?),
        tool_call_id: r.get(6)?,
        name: r.get(7)?,
        meta: json(r.get(8)?),
        hidden: r.get::<_, i64>(9)? != 0,
        created_at: r.get(10)?,
    })
}

const MCOLS: &str = "id,task_id,bot_id,role,content,tool_calls,tool_call_id,name,meta,hidden,created_at";

pub fn messages(conn: &Connection, chat_id: &str) -> AppResult<Vec<Message>> {
    let mut s = conn.prepare(&format!("SELECT {MCOLS} FROM messages WHERE chat_id=?1 ORDER BY id"))?;
    let v = s.query_map([chat_id], msg_from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

pub struct NewMessage<'a> {
    pub chat_id: &'a str,
    pub task_id: Option<&'a str>,
    pub bot_id: Option<&'a str>,
    pub role: &'a str,
    pub content: &'a str,
    pub tool_calls: Option<&'a Value>,
    pub tool_call_id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub meta: Option<&'a Value>,
}

pub fn add_message(conn: &Connection, m: NewMessage) -> AppResult<i64> {
    let js = |v: Option<&Value>| v.map(|v| v.to_string());
    conn.execute(
        "INSERT INTO messages(chat_id,task_id,bot_id,role,content,tool_calls,tool_call_id,name,meta,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![m.chat_id, m.task_id, m.bot_id, m.role, m.content, js(m.tool_calls), m.tool_call_id, m.name, js(m.meta), now()],
    )?;
    touch(conn, m.chat_id);
    Ok(conn.last_insert_rowid())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub chat_id: String,
    pub bot_id: String,
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub steps: i64,
    pub error: Option<String>,
    pub routine_id: Option<String>,
}

pub fn task_from_row(r: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        chat_id: r.get(1)?,
        bot_id: r.get(2)?,
        status: r.get(3)?,
        started_at: r.get(4)?,
        finished_at: r.get(5)?,
        prompt_tokens: r.get(6)?,
        completion_tokens: r.get(7)?,
        steps: r.get(8)?,
        error: r.get(9)?,
        routine_id: r.get(10)?,
    })
}

pub const TCOLS: &str = "id,chat_id,bot_id,status,started_at,finished_at,prompt_tokens,completion_tokens,steps,error,routine_id";


// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn list_chats(app: AppHandle) -> AppResult<Vec<Chat>> {
    let st = state(&app);
    let conn = st.db.lock();
    let mut s = conn.prepare(&format!("SELECT {COLS} FROM chats WHERE kind != 'routine' ORDER BY updated_at DESC"))?;
    let mut v = s.query_map([], from_row)?.collect::<Result<Vec<_>, _>>()?;
    let running = st.running.lock();
    for c in v.iter_mut() {
        c.running = running.contains_key(&c.id);
    }
    Ok(v)
}

/// The chat a bot opens on: its most recent one, or a new one.
#[tauri::command]
pub fn open_bot_chat(app: AppHandle, bot_id: String) -> AppResult<Chat> {
    let st = state(&app);
    let conn = st.db.lock();
    crate::bots::get(&conn, &bot_id)?;
    let existing: Option<String> = conn
        .query_row("SELECT id FROM chats WHERE kind='bot' AND bot_id=?1 ORDER BY updated_at DESC LIMIT 1", [&bot_id], |r| r.get(0))
        .optional()?;
    match existing {
        Some(id) => get(&conn, &id),
        None => create(&conn, "bot", "", Some(&bot_id), &[], None),
    }
}

#[tauri::command]
pub fn new_chat(app: AppHandle, bot_id: String) -> AppResult<Chat> {
    let st = state(&app);
    let conn = st.db.lock();
    crate::bots::get(&conn, &bot_id)?;
    create(&conn, "bot", "", Some(&bot_id), &[], None)
}

#[tauri::command]
pub fn new_group_chat(app: AppHandle, title: String, members: Vec<String>) -> AppResult<Chat> {
    if !(2..=6).contains(&members.len()) {
        return Err(AppError::new("group_size", "แชทกลุ่มต้องมีบอท 2–6 ตัว"));
    }
    let title = if title.trim().is_empty() { "แชทกลุ่ม".to_string() } else { title.trim().to_string() };
    let st = state(&app);
    let conn = st.db.lock();
    for m in &members {
        crate::bots::get(&conn, m)?;
    }
    create(&conn, "group", &title, None, &members, None)
}

#[tauri::command]
pub fn update_group(app: AppHandle, chat_id: String, title: String, members: Vec<String>) -> AppResult<Chat> {
    if !(2..=6).contains(&members.len()) {
        return Err(AppError::new("group_size", "แชทกลุ่มต้องมีบอท 2–6 ตัว"));
    }
    let st = state(&app);
    let conn = st.db.lock();
    conn.execute("UPDATE chats SET title=?2, members=?3 WHERE id=?1 AND kind='group'", params![chat_id, title, serde_json::to_string(&members)?])?;
    get(&conn, &chat_id)
}

#[tauri::command]
pub fn delete_chat(app: AppHandle, chat_id: String) -> AppResult<()> {
    let st = state(&app);
    if st.running.lock().contains_key(&chat_id) {
        return Err(AppError::new("chat_busy", "หยุดบอทก่อนลบแชท"));
    }
    st.db.lock().execute("DELETE FROM chats WHERE id=?1", [chat_id])?;
    Ok(())
}

#[tauri::command]
pub fn set_auto_review(app: AppHandle, chat_id: String, on: bool) -> AppResult<()> {
    state(&app).db.lock().execute("UPDATE chats SET auto_review=?2 WHERE id=?1", params![chat_id, on as i64])?;
    Ok(())
}

#[tauri::command]
pub fn set_workspace(app: AppHandle, chat_id: String, path: Option<String>) -> AppResult<Chat> {
    let st = state(&app);
    let canon = match &path {
        Some(p) => {
            let c = dunce::canonicalize(p).map_err(|_| AppError::new("workspace", "ไม่พบโฟลเดอร์นี้"))?;
            if !c.is_dir() {
                return Err(AppError::new("workspace", "ต้องเลือกโฟลเดอร์"));
            }
            Some(c.to_string_lossy().into_owned())
        }
        None => None,
    };
    let conn = st.db.lock();
    conn.execute("UPDATE chats SET workspace=?2 WHERE id=?1", params![chat_id, canon])?;
    get(&conn, &chat_id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatDetail {
    pub chat: Chat,
    pub messages: Vec<Message>,
    pub tasks: Vec<Task>,
    pub approvals: Vec<crate::approval::ApprovalView>,
    pub agents_md: bool,
}

#[tauri::command]
pub fn chat_detail(app: AppHandle, chat_id: String) -> AppResult<ChatDetail> {
    let st = state(&app);
    let (mut chat, messages, tasks) = {
        let conn = st.db.lock();
        let chat = get(&conn, &chat_id)?;
        let messages = messages(&conn, &chat_id)?;
        let mut s = conn.prepare(&format!("SELECT {TCOLS} FROM tasks WHERE chat_id=?1 ORDER BY started_at"))?;
        let tasks = s.query_map([&chat_id], task_from_row)?.collect::<Result<Vec<_>, _>>()?;
        (chat, messages, tasks)
    };
    chat.running = st.running.lock().contains_key(&chat_id);
    let approvals = crate::approval::list_approvals(app.clone(), true)?.into_iter().filter(|a| a.chat_id == chat_id).collect();
    let agents_md = chat.workspace.as_ref().map(|w| std::path::Path::new(w).join("AGENTS.md").is_file()).unwrap_or(false);
    Ok(ChatDetail { chat, messages, tasks, approvals, agents_md })
}
