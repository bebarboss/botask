//! Per-bot FIFO job queue: user follow-ups while busy, and `ask_bot` work waiting for a free chat.
//! Shown on the bot details page; the person can reorder or cancel pending items.

use crate::db::now;
use ask_core::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    User,
    AskBot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub bot_id: String,
    pub chat_id: String,
    pub kind: JobKind,
    /// user text / ask message / attachments JSON
    pub payload: Value,
    pub position: i64,
    pub status: String,
    pub created_at: i64,
}

pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS job_queue (
  id         TEXT PRIMARY KEY,
  bot_id     TEXT NOT NULL,
  chat_id    TEXT NOT NULL,
  kind       TEXT NOT NULL,
  payload    TEXT NOT NULL,
  position   INTEGER NOT NULL,
  status     TEXT NOT NULL DEFAULT 'pending',
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS job_queue_bot ON job_queue(bot_id, status, position);
"#,
    )?;
    Ok(())
}

fn next_position(conn: &Connection, bot_id: &str) -> AppResult<i64> {
    let max: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), 0) FROM job_queue WHERE bot_id=?1 AND status='pending'",
            [bot_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(max + 1)
}

pub fn enqueue(conn: &Connection, bot_id: &str, chat_id: &str, kind: JobKind, payload: Value) -> AppResult<Job> {
    let kind_s = match kind {
        JobKind::User => "user",
        JobKind::AskBot => "ask_bot",
    };
    let job = Job {
        id: uuid::Uuid::new_v4().to_string(),
        bot_id: bot_id.into(),
        chat_id: chat_id.into(),
        kind,
        payload,
        position: next_position(conn, bot_id)?,
        status: "pending".into(),
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO job_queue(id,bot_id,chat_id,kind,payload,position,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![job.id, job.bot_id, job.chat_id, kind_s, job.payload.to_string(), job.position, job.status, job.created_at],
    )?;
    Ok(job)
}

fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    let kind = match r.get::<_, String>(3)?.as_str() {
        "ask_bot" => JobKind::AskBot,
        _ => JobKind::User,
    };
    let payload: Value = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null);
    Ok(Job {
        id: r.get(0)?,
        bot_id: r.get(1)?,
        chat_id: r.get(2)?,
        kind,
        payload,
        position: r.get(5)?,
        status: r.get(6)?,
        created_at: r.get(7)?,
    })
}

pub fn list_pending(conn: &Connection, bot_id: &str) -> AppResult<Vec<Job>> {
    let mut st = conn.prepare(
        "SELECT id,bot_id,chat_id,kind,payload,position,status,created_at FROM job_queue \
         WHERE bot_id=?1 AND status='pending' ORDER BY position, created_at",
    )?;
    let rows = st.query_map([bot_id], from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn cancel(conn: &Connection, bot_id: &str, id: &str) -> AppResult<bool> {
    let n = conn.execute(
        "UPDATE job_queue SET status='cancelled' WHERE id=?1 AND bot_id=?2 AND status='pending'",
        params![id, bot_id],
    )?;
    Ok(n > 0)
}

/// Reorder pending jobs to the given id sequence (others keep relative order after).
pub fn reorder(conn: &Connection, bot_id: &str, ids: &[String]) -> AppResult<()> {
    let pending = list_pending(conn, bot_id)?;
    let mut ordered: Vec<String> = Vec::new();
    for id in ids {
        if pending.iter().any(|j| j.id == *id) && !ordered.contains(id) {
            ordered.push(id.clone());
        }
    }
    for j in &pending {
        if !ordered.contains(&j.id) {
            ordered.push(j.id.clone());
        }
    }
    for (i, id) in ordered.iter().enumerate() {
        conn.execute(
            "UPDATE job_queue SET position=?1 WHERE id=?2 AND bot_id=?3 AND status='pending'",
            params![(i as i64) + 1, id, bot_id],
        )?;
    }
    Ok(())
}

pub fn pop_next(conn: &Connection, bot_id: &str) -> AppResult<Option<Job>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM job_queue WHERE bot_id=?1 AND status='pending' ORDER BY position, created_at LIMIT 1",
            [bot_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else { return Ok(None) };
    conn.execute("UPDATE job_queue SET status='running' WHERE id=?1", [&id])?;
    let job = conn.query_row(
        "SELECT id,bot_id,chat_id,kind,payload,position,status,created_at FROM job_queue WHERE id=?1",
        [&id],
        from_row,
    )?;
    Ok(Some(job))
}

pub fn finish(conn: &Connection, id: &str, status: &str) -> AppResult<()> {
    conn.execute("UPDATE job_queue SET status=?2 WHERE id=?1", params![id, status])?;
    Ok(())
}

/// Pure cycle check for ask_bot / handoff chains (unit-tested without the DB).
pub fn would_cycle(chain: &[String], target_bot_id: &str) -> bool {
    chain.iter().any(|id| id == target_bot_id)
}

pub fn can_hop(depth: usize, max: usize) -> bool {
    depth < max
}

#[tauri::command]
pub fn list_bot_queue(app: tauri::AppHandle, bot_id: String) -> AppResult<Vec<Job>> {
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    list_pending(&conn, &bot_id)
}

#[tauri::command]
pub fn cancel_queue_job(app: tauri::AppHandle, bot_id: String, id: String) -> AppResult<()> {
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    if !cancel(&conn, &bot_id, &id)? {
        return Err(AppError::new("no_job", "ไม่พบงานในคิว"));
    }
    crate::state::emit(&app, "queue-changed", &bot_id);
    Ok(())
}

#[tauri::command]
pub fn reorder_bot_queue(app: tauri::AppHandle, bot_id: String, ids: Vec<String>) -> AppResult<()> {
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    reorder(&conn, &bot_id, &ids)?;
    crate::state::emit(&app, "queue-changed", &bot_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use serde_json::json;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        ensure_schema(&c).unwrap();
        c
    }

    #[test]
    fn fifo_and_reorder_and_cancel() {
        let c = db();
        let a = enqueue(&c, "b1", "c1", JobKind::User, json!({"text": "1"})).unwrap();
        let b = enqueue(&c, "b1", "c1", JobKind::User, json!({"text": "2"})).unwrap();
        let _ = enqueue(&c, "b2", "c2", JobKind::User, json!({"text": "x"})).unwrap();
        assert_eq!(list_pending(&c, "b1").unwrap().iter().map(|j| j.id.as_str()).collect::<Vec<_>>(), vec![a.id.as_str(), b.id.as_str()]);
        reorder(&c, "b1", &[b.id.clone(), a.id.clone()]).unwrap();
        let ids: Vec<_> = list_pending(&c, "b1").unwrap().into_iter().map(|j| j.id).collect();
        assert_eq!(ids, vec![b.id.clone(), a.id.clone()]);
        assert!(cancel(&c, "b1", &b.id).unwrap());
        let next = pop_next(&c, "b1").unwrap().unwrap();
        assert_eq!(next.id, a.id);
        assert_eq!(list_pending(&c, "b1").unwrap().len(), 0);
    }

    #[test]
    fn cycle_and_hop_limits() {
        assert!(would_cycle(&["a".into(), "b".into()], "a"));
        assert!(!would_cycle(&["a".into()], "b"));
        assert!(can_hop(5, 6));
        assert!(!can_hop(6, 6));
    }
}
