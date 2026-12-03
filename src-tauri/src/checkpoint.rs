//! Checkpoints: where a task stands, so it can continue after waiting for quota or after the
//! app was closed. One per chat (a chat runs one task at a time), saved before every request
//! and whenever the task starts waiting; removed when the task finishes.
//!
//! The chat history itself is already in the database, so resuming means: start the same bot
//! again with a short system note saying where it stopped and which notes files (v0.1.4's
//! per-chunk notes, written with `write` + `append`) hold its findings. The app never writes
//! into those files itself.

use crate::db::now;
use ask_core::AppResult;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Checkpoint {
    pub task_id: String,
    pub chat_id: String,
    pub bot_id: String,
    /// agent round about to be sent (1-based)
    pub round: usize,
    /// tool calls run so far
    pub steps: usize,
    /// plan items done / still open (from the bot's todo)
    pub done: Vec<String>,
    pub pending: Vec<String>,
    /// what the next request is ("รอบที่ 7 · ~21,400 token")
    pub next: String,
    /// notes files this task appended to
    pub notes_files: Vec<String>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// "running" | "waiting_quota" | "waiting" | "waiting_user" | "interrupted"
    pub state: String,
    /// unix ms when a quota wait should end
    pub waiting_until: Option<i64>,
    pub updated_at: i64,
}

pub fn save(conn: &Connection, cp: &Checkpoint) -> AppResult<()> {
    let mut cp = cp.clone();
    cp.updated_at = now();
    conn.execute(
        "INSERT INTO checkpoints(chat_id,task_id,bot_id,data,updated_at) VALUES(?1,?2,?3,?4,?5) \
         ON CONFLICT(chat_id) DO UPDATE SET task_id=excluded.task_id, bot_id=excluded.bot_id, data=excluded.data, updated_at=excluded.updated_at",
        rusqlite::params![cp.chat_id, cp.task_id, cp.bot_id, serde_json::to_string(&cp)?, cp.updated_at],
    )?;
    Ok(())
}

pub fn load(conn: &Connection, chat_id: &str) -> AppResult<Option<Checkpoint>> {
    let data: Option<String> = conn.query_row("SELECT data FROM checkpoints WHERE chat_id=?1", [chat_id], |r| r.get(0)).optional()?;
    Ok(data.and_then(|d| serde_json::from_str(&d).ok()))
}

pub fn delete(conn: &Connection, chat_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM checkpoints WHERE chat_id=?1", [chat_id])?;
    Ok(())
}

/// At start-up nothing is running: every checkpoint left behind belongs to a task that was
/// cut off by closing the app (or a crash).
pub fn mark_interrupted(conn: &Connection) -> AppResult<()> {
    let rows: Vec<(String, String)> = {
        let mut q = conn.prepare("SELECT chat_id, data FROM checkpoints")?;
        let it = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        it.filter_map(Result::ok).collect()
    };
    for (chat_id, data) in rows {
        let Ok(mut cp) = serde_json::from_str::<Checkpoint>(&data) else {
            delete(conn, &chat_id)?;
            continue;
        };
        if cp.state != "interrupted" {
            cp.state = "interrupted".into();
            cp.waiting_until = None;
            save(conn, &cp)?;
        }
    }
    Ok(())
}

/// The note the resumed bot reads first (stored as a hidden "resume" message).
pub fn resume_prompt(cp: &Checkpoint) -> String {
    let mut s = format!(
        "[ระบบ] ทำงานต่อจากจุดที่หยุดไว้ (หยุดตอนจะส่งรอบที่ {} · ทำไปแล้ว {} ขั้นตอน)\n",
        cp.round.max(1),
        cp.steps
    );
    if !cp.done.is_empty() {
        s.push_str(&format!("เสร็จแล้ว: {}\n", cp.done.join(" · ")));
    }
    if !cp.pending.is_empty() {
        s.push_str(&format!("ยังค้าง: {}\n", cp.pending.join(" · ")));
    }
    if !cp.notes_files.is_empty() {
        s.push_str(&format!(
            "ผลที่จดไว้อยู่ในไฟล์บันทึก: {} — อ่านไฟล์นี้ก่อน (ประวัติเก่าอาจถูกย่อไปแล้ว) แล้วทำขั้นที่ค้างต่อ ไม่ต้องทำส่วนที่เสร็จซ้ำ\n",
            cp.notes_files.join(", ")
        ));
    } else {
        s.push_str("ทำขั้นที่ค้างต่อจากประวัติด้านบน ไม่ต้องทำส่วนที่เสร็จซ้ำ\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        crate::db::init(&c).unwrap();
        c
    }

    fn sample() -> Checkpoint {
        Checkpoint {
            task_id: "t1".into(),
            chat_id: "c1".into(),
            bot_id: "b1".into(),
            round: 7,
            steps: 12,
            done: vec!["อ่านไฟล์".into()],
            pending: vec!["จัดกลุ่มสาเหตุ".into(), "สร้าง Excel".into()],
            next: "รอบที่ 7 · ~21,400 token".into(),
            notes_files: vec!["C:\\Users\\u\\Documents\\BotAsk\\บันทึก-ticket.md".into()],
            prompt_tokens: 120_000,
            completion_tokens: 3_000,
            state: "waiting_quota".into(),
            waiting_until: Some(1_000),
            updated_at: 0,
        }
    }

    #[test]
    fn save_load_roundtrip_and_overwrite() {
        let c = conn();
        assert_eq!(load(&c, "c1").unwrap(), None);
        save(&c, &sample()).unwrap();
        let got = load(&c, "c1").unwrap().unwrap();
        assert_eq!(got.round, 7);
        assert_eq!(got.pending.len(), 2);
        assert!(got.updated_at > 0);
        // one checkpoint per chat: a later save replaces it
        let mut next = sample();
        next.task_id = "t2".into();
        next.round = 8;
        save(&c, &next).unwrap();
        let got = load(&c, "c1").unwrap().unwrap();
        assert_eq!((got.task_id.as_str(), got.round), ("t2", 8));
        delete(&c, "c1").unwrap();
        assert_eq!(load(&c, "c1").unwrap(), None);
    }

    #[test]
    fn restart_marks_checkpoints_interrupted() {
        let c = conn();
        save(&c, &sample()).unwrap();
        // what db::init does on the next start
        crate::db::init(&c).unwrap();
        let got = load(&c, "c1").unwrap().unwrap();
        assert_eq!(got.state, "interrupted");
        assert_eq!(got.waiting_until, None);
        assert_eq!(got.round, 7, "progress survives the restart");
    }

    #[test]
    fn broken_checkpoint_is_dropped_on_restart() {
        let c = conn();
        c.execute("INSERT INTO checkpoints(chat_id,task_id,bot_id,data,updated_at) VALUES('c9','t','b','{not json',0)", []).unwrap();
        crate::db::init(&c).unwrap();
        assert_eq!(load(&c, "c9").unwrap(), None);
    }

    #[test]
    fn resume_prompt_points_at_notes_and_open_items() {
        let p = resume_prompt(&sample());
        assert!(p.contains("รอบที่ 7"));
        assert!(p.contains("จัดกลุ่มสาเหตุ · สร้าง Excel"));
        assert!(p.contains("บันทึก-ticket.md"));
        let mut no_notes = sample();
        no_notes.notes_files.clear();
        assert!(resume_prompt(&no_notes).contains("ทำขั้นที่ค้างต่อจากประวัติ"));
    }
}
