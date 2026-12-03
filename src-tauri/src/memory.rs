//! Per-bot durable notes in SQLite, shared across every chat of that bot.
//! The person can also browse/delete them on the bot details page.

use crate::db::now;
use ask_core::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub bot_id: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 20_000;

pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS memories (
  id         TEXT PRIMARY KEY,
  bot_id     TEXT NOT NULL,
  title      TEXT NOT NULL DEFAULT '',
  body       TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS memories_bot ON memories(bot_id, updated_at DESC);
"#,
    )?;
    Ok(())
}

fn validate(title: &str, body: &str) -> AppResult<()> {
    if body.trim().is_empty() {
        return Err(AppError::new("bad_args", "ต้องมีเนื้อหาความจำ"));
    }
    if title.chars().count() > MAX_TITLE {
        return Err(AppError::new("bad_args", format!("หัวข้อยาวเกิน {MAX_TITLE} ตัวอักษร")));
    }
    if body.chars().count() > MAX_BODY {
        return Err(AppError::new("bad_args", format!("เนื้อหายาวเกิน {MAX_BODY} ตัวอักษร")));
    }
    Ok(())
}

pub fn save(conn: &Connection, bot_id: &str, title: &str, body: &str, id: Option<&str>) -> AppResult<Memory> {
    let title = title.trim();
    let body = body.trim();
    validate(title, body)?;
    let t = now();
    if let Some(id) = id.filter(|s| !s.is_empty()) {
        let n = conn.execute(
            "UPDATE memories SET title=?2, body=?3, updated_at=?4 WHERE id=?1 AND bot_id=?5",
            params![id, title, body, t, bot_id],
        )?;
        if n == 0 {
            return Err(AppError::new("no_memory", "ไม่พบความจำนี้"));
        }
        return get(conn, bot_id, id)?.ok_or_else(|| AppError::new("no_memory", "ไม่พบความจำนี้"));
    }
    let m = Memory {
        id: uuid::Uuid::new_v4().to_string(),
        bot_id: bot_id.into(),
        title: if title.is_empty() {
            body.chars().take(60).collect()
        } else {
            title.into()
        },
        body: body.into(),
        created_at: t,
        updated_at: t,
    };
    conn.execute(
        "INSERT INTO memories(id,bot_id,title,body,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![m.id, m.bot_id, m.title, m.body, m.created_at, m.updated_at],
    )?;
    Ok(m)
}

pub fn get(conn: &Connection, bot_id: &str, id: &str) -> AppResult<Option<Memory>> {
    conn.query_row(
        "SELECT id,bot_id,title,body,created_at,updated_at FROM memories WHERE id=?1 AND bot_id=?2",
        params![id, bot_id],
        |r| {
            Ok(Memory {
                id: r.get(0)?,
                bot_id: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

pub fn list(conn: &Connection, bot_id: &str, limit: usize) -> AppResult<Vec<Memory>> {
    let lim = limit.clamp(1, 200) as i64;
    let mut st = conn.prepare(
        "SELECT id,bot_id,title,body,created_at,updated_at FROM memories WHERE bot_id=?1 ORDER BY updated_at DESC LIMIT ?2",
    )?;
    let rows = st
        .query_map(params![bot_id, lim], |r| {
            Ok(Memory {
                id: r.get(0)?,
                bot_id: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Case-insensitive substring search over title + body (personal scale; no FTS yet).
pub fn search(conn: &Connection, bot_id: &str, query: &str, limit: usize) -> AppResult<Vec<Memory>> {
    let q = query.trim();
    if q.is_empty() {
        return list(conn, bot_id, limit);
    }
    let lim = limit.clamp(1, 100) as i64;
    let like = format!("%{}%", q.replace(['%', '_'], ""));
    let mut st = conn.prepare(
        "SELECT id,bot_id,title,body,created_at,updated_at FROM memories \
         WHERE bot_id=?1 AND (title LIKE ?2 COLLATE NOCASE OR body LIKE ?2 COLLATE NOCASE) \
         ORDER BY updated_at DESC LIMIT ?3",
    )?;
    let rows = st
        .query_map(params![bot_id, like, lim], |r| {
            Ok(Memory {
                id: r.get(0)?,
                bot_id: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn delete(conn: &Connection, bot_id: &str, id: &str) -> AppResult<bool> {
    let n = conn.execute("DELETE FROM memories WHERE id=?1 AND bot_id=?2", params![id, bot_id])?;
    Ok(n > 0)
}

pub fn delete_all_for_bot(conn: &Connection, bot_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM memories WHERE bot_id=?1", [bot_id])?;
    Ok(())
}

#[tauri::command]
pub fn list_memories(app: tauri::AppHandle, bot_id: String) -> AppResult<Vec<Memory>> {
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    list(&conn, &bot_id, 200)
}

#[tauri::command]
pub fn delete_memory(app: tauri::AppHandle, bot_id: String, id: String) -> AppResult<()> {
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    if !delete(&conn, &bot_id, &id)? {
        return Err(AppError::new("no_memory", "ไม่พบความจำนี้"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn setup() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        ensure_schema(&c).unwrap();
        c
    }

    #[test]
    fn save_list_search_delete() {
        let c = setup();
        let m = save(&c, "b1", "ลูกค้า A", "ชอบสีครีม ส่งต่างจังหวัด 2–3 วัน", None).unwrap();
        let _ = save(&c, "b1", "งบ", "งบเดือนนี้ 50,000 บาท", None).unwrap();
        let _ = save(&c, "b2", "อื่น", "ไม่ควรเห็น", None).unwrap();
        assert_eq!(list(&c, "b1", 10).unwrap().len(), 2);
        let hit = search(&c, "b1", "ครีม", 10).unwrap();
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].id, m.id);
        assert!(delete(&c, "b1", &m.id).unwrap());
        assert_eq!(list(&c, "b1", 10).unwrap().len(), 1);
        assert!(!delete(&c, "b1", &m.id).unwrap());
    }

    #[test]
    fn rejects_empty_body() {
        let c = setup();
        assert!(save(&c, "b1", "t", "  ", None).is_err());
    }
}
