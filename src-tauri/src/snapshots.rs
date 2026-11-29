//! Undo without git: before a bot changes a file, the original is copied to
//! `%APPDATA%\BotAsk\snapshots\<task>\`. A whole task can be rolled back.

use crate::db::now;
use crate::state::state;
use crate::tools::{DiffLine, ToolCtx};
use ask_core::{AppError, AppResult};
use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;

/// Back up `path` once per task (the first version is the one to restore).
pub fn before_change(ctx: &ToolCtx, path: &Path) -> AppResult<()> {
    let st = state(&ctx.app);
    let p = path.to_string_lossy().into_owned();
    let already: i64 = st
        .db
        .lock()
        .query_row("SELECT COUNT(*) FROM snapshots WHERE task_id=?1 AND path=?2", rusqlite::params![ctx.task_id, p], |r| r.get(0))?;
    if already > 0 {
        return Ok(());
    }
    let backup = if path.is_file() {
        let dir = st.snapshots_dir().join(&ctx.task_id);
        std::fs::create_dir_all(&dir)?;
        let n: i64 = st.db.lock().query_row("SELECT COUNT(*) FROM snapshots WHERE task_id=?1", [&ctx.task_id], |r| r.get(0))?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dest = dir.join(format!("{n:04}-{name}"));
        std::fs::copy(path, &dest)?;
        Some(dest.to_string_lossy().into_owned())
    } else {
        None
    };
    st.db.lock().execute(
        "INSERT INTO snapshots(task_id,chat_id,path,backup,created_at) VALUES(?1,?2,?3,?4,?5)",
        rusqlite::params![ctx.task_id, ctx.chat_id, p, backup, now()],
    )?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotFile {
    pub path: String,
    pub created: bool,
    pub restored: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSnapshot {
    pub task_id: String,
    pub created_at: i64,
    pub files: Vec<SnapshotFile>,
    pub restored: bool,
}

#[tauri::command]
pub fn list_snapshots(app: AppHandle, chat_id: String) -> AppResult<Vec<TaskSnapshot>> {
    let st = state(&app);
    let conn = st.db.lock();
    let mut s = conn.prepare("SELECT task_id, path, backup, created_at, restored FROM snapshots WHERE chat_id=?1 ORDER BY id")?;
    let rows = s.query_map([&chat_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)? != 0))
    })?;
    let mut out: Vec<TaskSnapshot> = Vec::new();
    for row in rows {
        let (task, path, backup, at, restored) = row?;
        let f = SnapshotFile { path, created: backup.is_none(), restored };
        match out.iter_mut().find(|t| t.task_id == task) {
            Some(t) => t.files.push(f),
            None => out.push(TaskSnapshot { task_id: task, created_at: at, restored, files: vec![f] }),
        }
    }
    for t in out.iter_mut() {
        t.restored = t.files.iter().all(|f| f.restored);
    }
    Ok(out)
}

/// Roll back every file the task changed (files it created are deleted).
#[tauri::command]
pub fn undo_task(app: AppHandle, task_id: String) -> AppResult<usize> {
    let st = state(&app);
    if st.running.lock().values().any(|r| r.task_id == task_id) {
        return Err(AppError::new("busy", "หยุดบอทก่อนย้อนกลับ"));
    }
    let rows: Vec<(i64, String, Option<String>)> = {
        let conn = st.db.lock();
        let mut s = conn.prepare("SELECT id, path, backup FROM snapshots WHERE task_id=?1 AND restored=0 ORDER BY id DESC")?;
        let v = s.query_map([&task_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        v
    };
    let mut n = 0;
    for (id, path, backup) in rows {
        match backup {
            Some(b) => {
                if let Some(parent) = Path::new(&path).parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(&b, &path)?;
            }
            None => {
                if Path::new(&path).is_file() {
                    std::fs::remove_file(&path)?;
                }
            }
        }
        st.db.lock().execute("UPDATE snapshots SET restored=1 WHERE id=?1", [id])?;
        n += 1;
    }
    Ok(n)
}

/// Unified diff lines for the approval card (3 lines of context, capped).
pub fn diff_lines(old: &str, new: &str) -> (Vec<DiffLine>, usize, usize) {
    use similar::{ChangeTag, TextDiff};
    let diff = TextDiff::from_lines(old, new);
    let mut out = Vec::new();
    let (mut added, mut removed) = (0, 0);
    for (gi, group) in diff.grouped_ops(3).iter().enumerate() {
        if gi > 0 {
            out.push(DiffLine { t: "hunk", old: None, new: None, text: "⋯".into() });
        }
        for op in group {
            for ch in diff.iter_changes(op) {
                let text = ch.value().trim_end_matches(['\n', '\r']).to_string();
                let (t, o, n) = match ch.tag() {
                    ChangeTag::Equal => ("ctx", ch.old_index().map(|i| i + 1), ch.new_index().map(|i| i + 1)),
                    ChangeTag::Delete => {
                        removed += 1;
                        ("del", ch.old_index().map(|i| i + 1), None)
                    }
                    ChangeTag::Insert => {
                        added += 1;
                        ("add", None, ch.new_index().map(|i| i + 1))
                    }
                };
                if out.len() < 400 {
                    out.push(DiffLine { t, old: o, new: n, text: text.chars().take(400).collect() });
                }
            }
        }
    }
    (out, added, removed)
}
