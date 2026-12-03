//! `%APPDATA%\BotAsk\botask.db` — bots, chats, routines, logs, settings.

use ask_core::AppResult;
use rusqlite::Connection;
use std::path::Path;

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS kv (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS bots (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  color       TEXT NOT NULL DEFAULT 'blue',
  description TEXT NOT NULL DEFAULT '',
  role        TEXT NOT NULL DEFAULT '',
  template    TEXT NOT NULL DEFAULT 'blank',
  is_main     INTEGER NOT NULL DEFAULT 0,
  tools       TEXT NOT NULL DEFAULT '[]',
  perms       TEXT NOT NULL DEFAULT '{}',
  domains     TEXT NOT NULL DEFAULT '[]',
  model       TEXT NOT NULL DEFAULT '',
  sort        INTEGER NOT NULL DEFAULT 0,
  created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chats (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL DEFAULT 'bot',
  title       TEXT NOT NULL DEFAULT '',
  bot_id      TEXT,
  members     TEXT NOT NULL DEFAULT '[]',
  workspace   TEXT,
  auto_review INTEGER NOT NULL DEFAULT 1,
  todo        TEXT NOT NULL DEFAULT '[]',
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS messages (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  chat_id      TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  task_id      TEXT,
  bot_id       TEXT,
  role         TEXT NOT NULL,
  content      TEXT NOT NULL DEFAULT '',
  tool_calls   TEXT,
  tool_call_id TEXT,
  name         TEXT,
  meta         TEXT,
  hidden       INTEGER NOT NULL DEFAULT 0,
  created_at   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS messages_chat ON messages(chat_id, id);

CREATE TABLE IF NOT EXISTS tasks (
  id                TEXT PRIMARY KEY,
  chat_id           TEXT NOT NULL,
  bot_id            TEXT NOT NULL,
  status            TEXT NOT NULL,
  started_at        INTEGER NOT NULL,
  finished_at       INTEGER,
  prompt_tokens     INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  steps             INTEGER NOT NULL DEFAULT 0,
  error             TEXT,
  routine_id        TEXT
);
CREATE INDEX IF NOT EXISTS tasks_chat ON tasks(chat_id);
CREATE INDEX IF NOT EXISTS tasks_started ON tasks(started_at);

CREATE TABLE IF NOT EXISTS approvals (
  id         TEXT PRIMARY KEY,
  task_id    TEXT NOT NULL,
  chat_id    TEXT NOT NULL,
  bot_id     TEXT NOT NULL,
  tool       TEXT NOT NULL,
  detail     TEXT NOT NULL,
  status     TEXT NOT NULL DEFAULT 'pending',
  reason     TEXT,
  created_at INTEGER NOT NULL,
  decided_at INTEGER
);

CREATE TABLE IF NOT EXISTS tool_logs (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  ts      INTEGER NOT NULL,
  task_id TEXT,
  chat_id TEXT,
  bot_id  TEXT,
  tool    TEXT NOT NULL,
  args    TEXT NOT NULL,
  result  TEXT NOT NULL,
  ok      INTEGER NOT NULL,
  ms      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tool_logs_ts ON tool_logs(ts);

CREATE TABLE IF NOT EXISTS routines (
  id          TEXT PRIMARY KEY,
  bot_id      TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
  name        TEXT NOT NULL,
  prompt      TEXT NOT NULL,
  schedule    TEXT NOT NULL,
  enabled     INTEGER NOT NULL DEFAULT 1,
  last_run_at INTEGER,
  created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS routine_runs (
  id          TEXT PRIMARY KEY,
  routine_id  TEXT NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
  task_id     TEXT,
  chat_id     TEXT,
  started_at  INTEGER NOT NULL,
  finished_at INTEGER,
  status      TEXT NOT NULL,
  summary     TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS snapshots (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  task_id    TEXT NOT NULL,
  chat_id    TEXT NOT NULL,
  path       TEXT NOT NULL,
  backup     TEXT,
  created_at INTEGER NOT NULL,
  restored   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS snapshots_task ON snapshots(task_id);

CREATE TABLE IF NOT EXISTS llm_logs (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  ts                INTEGER NOT NULL,
  kind              TEXT NOT NULL,
  task_id           TEXT,
  chat_id           TEXT,
  model             TEXT NOT NULL,
  est_tokens        INTEGER NOT NULL,
  prompt_tokens     INTEGER,
  completion_tokens INTEGER,
  wait_ms           INTEGER NOT NULL,
  n429              INTEGER NOT NULL,
  ok                INTEGER NOT NULL,
  error             TEXT
);
CREATE INDEX IF NOT EXISTS llm_logs_ts ON llm_logs(ts);

CREATE TABLE IF NOT EXISTS checkpoints (
  chat_id    TEXT PRIMARY KEY,
  task_id    TEXT NOT NULL,
  bot_id     TEXT NOT NULL,
  data       TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

-- summarize_rows: chunk results by hash of (prompt version, model, prompt, data)
CREATE TABLE IF NOT EXISTS llm_cache (
  hash       TEXT PRIMARY KEY,
  result     TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

-- on-device OCR results by SHA-256 of the image
CREATE TABLE IF NOT EXISTS ocr_cache (
  hash       TEXT PRIMARY KEY,
  text       TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS apps (
  name       TEXT PRIMARY KEY,
  exe        TEXT,
  found      INTEGER NOT NULL,
  extra      TEXT NOT NULL DEFAULT '{}',
  scanned_at INTEGER NOT NULL
);
"#;

pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    init(&conn)?;
    Ok(conn)
}

/// Schema + clean-up of what the last session left behind.
pub fn init(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(SCHEMA)?;
    crate::memory::ensure_schema(conn)?;
    crate::queue::ensure_schema(conn)?;
    crate::bots::ensure_schema(conn)?;
    crate::mcp::ensure_schema(conn)?;
    // anything that was waiting when the app last closed can no longer be answered
    conn.execute("UPDATE approvals SET status='expired', decided_at=?1 WHERE status='pending'", [now()])?;
    conn.execute(
        "UPDATE tasks SET status='interrupted', finished_at=?1 WHERE status IN ('running','waiting','waiting_user','paused','waiting_quota')",
        [now()],
    )?;
    // their checkpoints stay: the chat offers "ทำต่อ"
    crate::checkpoint::mark_interrupted(conn)?;
    Ok(())
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn kv_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).ok()
}

pub fn kv_set(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute("INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value])?;
    Ok(())
}

/// Tool-call log retention: 30 days.
pub fn purge_old_logs(conn: &Connection) -> AppResult<()> {
    let cutoff = now() - 30 * 24 * 3600 * 1000;
    conn.execute("DELETE FROM tool_logs WHERE ts < ?1", [cutoff])?;
    conn.execute("DELETE FROM llm_logs WHERE ts < ?1", [cutoff])?;
    conn.execute("DELETE FROM llm_cache WHERE created_at < ?1", [now() - 90 * 24 * 3600 * 1000])?;
    Ok(())
}
