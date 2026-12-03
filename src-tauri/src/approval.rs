//! Approval system.
//!
//! * per bot and tool: `auto` / `ask` / `deny` (defaults: read=auto, write=ask, external=ask)
//! * external actions (send / post / buy / delete) always ask — never auto-approved, not even in
//!   a Routine and not with Auto review off
//! * Auto review off: everything that isn't a read runs without asking (external still asks)
//! * a waiting approval stays in "รออนุมัติ" until the user answers; when nobody is looking a
//!   notification is shown. Nothing here ever approves on its own.

use crate::bots::Mode;
use crate::db::now;
use crate::state::{emit, state};
use crate::tools::{Assessment, Preview, Risk};
use ask_core::{AppError, AppResult, CancellationToken};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::Ordering;
use tauri::AppHandle;

#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    Run,
    Ask,
    Deny(String),
}

/// The one rule table.
pub fn gate(mode: Mode, risk: Risk, a: &Assessment, auto_review: bool, task_allowed: bool) -> Gate {
    if mode == Mode::Deny {
        return Gate::Deny("ผู้ใช้ปิดสิทธิ์เครื่องมือนี้สำหรับบอทนี้".into());
    }
    if risk == Risk::External {
        // only an explicit "อนุญาตเสมอสำหรับงานนี้" click from the user covers it
        return if task_allowed { Gate::Run } else { Gate::Ask };
    }
    if a.must_ask {
        return if task_allowed { Gate::Run } else { Gate::Ask };
    }
    if !auto_review && risk != Risk::Read {
        return Gate::Run;
    }
    if mode == Mode::Auto || task_allowed {
        return Gate::Run;
    }
    Gate::Ask
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decision {
    /// อนุญาตครั้งเดียว (with the text the user may have edited)
    Once { edited: Option<String> },
    /// อนุญาตเสมอสำหรับงานนี้
    Task { edited: Option<String> },
    /// อนุญาตแก้ไฟล์ในโปรเจกต์นี้เสมอ
    Workspace,
    /// ปฏิเสธ / ข้าม (reason goes back to the bot)
    Deny { reason: Option<String> },
    /// answer to `ask_user` (free text or a chosen option)
    Answer { text: String },
}

/// Why the task is waiting — approval card vs clarifying question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaitingKind {
    #[default]
    Approval,
    UserQuestion,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub id: String,
    pub task_id: String,
    pub chat_id: String,
    pub bot_id: String,
    pub tool: String,
    pub risk: Risk,
    pub title: String,
    pub context: String,
    pub preview: Preview,
    pub index: usize,
    pub total: usize,
    pub status: String,
    pub created_at: i64,
    /// the full arguments (shown collapsed)
    pub args: Value,
}

pub struct AskInput<'a> {
    pub app: &'a AppHandle,
    pub task_id: &'a str,
    pub chat_id: &'a str,
    pub bot_id: &'a str,
    pub bot_name: &'a str,
    pub tool: &'a str,
    pub risk: Risk,
    pub assessment: &'a Assessment,
    pub args: &'a Value,
    pub index: usize,
    pub total: usize,
    /// a Routine (nobody is watching the chat)
    pub unattended: bool,
    pub cancel: &'a CancellationToken,
    pub waiting_kind: WaitingKind,
}

/// Show the approval / question card and wait for the user's decision.
pub async fn ask(input: AskInput<'_>) -> AppResult<Decision> {
    let st = state(input.app);
    let id = uuid::Uuid::new_v4().to_string();
    let view = ApprovalView {
        id: id.clone(),
        task_id: input.task_id.into(),
        chat_id: input.chat_id.into(),
        bot_id: input.bot_id.into(),
        tool: input.tool.into(),
        risk: input.risk,
        title: if input.assessment.title.is_empty() { input.tool.to_string() } else { input.assessment.title.clone() },
        context: input.assessment.context.clone(),
        preview: input.assessment.preview.clone(),
        index: input.index,
        total: input.total,
        status: "pending".into(),
        created_at: now(),
        args: input.args.clone(),
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    let wait_state = match input.waiting_kind {
        WaitingKind::UserQuestion => "waiting_user",
        WaitingKind::Approval => "waiting",
    };
    {
        let conn = st.db.lock();
        conn.execute(
            "INSERT INTO approvals(id,task_id,chat_id,bot_id,tool,detail,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,'pending',?7)",
            rusqlite::params![id, input.task_id, input.chat_id, input.bot_id, input.tool, serde_json::to_string(&view)?, view.created_at],
        )?;
        conn.execute("UPDATE tasks SET status=?2 WHERE id=?1", rusqlite::params![input.task_id, wait_state])?;
        // keep a checkpoint so "ทำต่อ" still works if the app closes while waiting
        if let Ok(Some(mut cp)) = crate::checkpoint::load(&conn, input.chat_id) {
            cp.state = wait_state.into();
            cp.waiting_until = None;
            let _ = crate::checkpoint::save(&conn, &cp);
        }
    }
    st.approvals.lock().insert(id.clone(), tx);
    emit(input.app, "approval", &view);
    emit(input.app, "approvals-changed", pending_count(input.app));
    if input.unattended || !st.window_visible.load(Ordering::SeqCst) {
        let heading = match input.waiting_kind {
            WaitingKind::UserQuestion => format!("{} มีคำถาม", input.bot_name),
            WaitingKind::Approval => format!("{} รออนุมัติ", input.bot_name),
        };
        let body = if view.context.is_empty() { view.title.clone() } else { view.context.chars().take(120).collect() };
        crate::notify::notify(input.app, &heading, &body);
    }
    let decision = tokio::select! {
        d = rx => d.map_err(|_| AppError::new("approval", "การขออนุมัติถูกยกเลิก"))?,
        _ = input.cancel.cancelled() => {
            st.approvals.lock().remove(&id);
            resolve_row(input.app, &id, "expired", None)?;
            return Err(AppError::cancelled());
        }
    };
    {
        let conn = st.db.lock();
        conn.execute("UPDATE tasks SET status='running' WHERE id=?1", [input.task_id])?;
        if let Ok(Some(mut cp)) = crate::checkpoint::load(&conn, input.chat_id) {
            cp.state = "running".into();
            let _ = crate::checkpoint::save(&conn, &cp);
        }
    }
    Ok(decision)
}

fn resolve_row(app: &AppHandle, id: &str, status: &str, reason: Option<&str>) -> AppResult<()> {
    let st = state(app);
    st.db.lock().execute(
        "UPDATE approvals SET status=?2, reason=?3, decided_at=?4 WHERE id=?1",
        rusqlite::params![id, status, reason, now()],
    )?;
    emit(app, "approval-resolved", id);
    emit(app, "approvals-changed", pending_count(app));
    Ok(())
}

pub fn pending_count(app: &AppHandle) -> i64 {
    state(app).db.lock().query_row("SELECT COUNT(*) FROM approvals WHERE status='pending'", [], |r| r.get(0)).unwrap_or(0)
}

#[tauri::command]
pub fn decide_approval(app: AppHandle, id: String, decision: Decision) -> AppResult<()> {
    let st = state(&app);
    let tx = st.approvals.lock().remove(&id).ok_or_else(|| AppError::new("approval_gone", "รายการนี้หมดอายุแล้ว (งานหยุดไปแล้ว)"))?;
    let (status, reason) = match &decision {
        Decision::Deny { reason } => ("denied", reason.clone()),
        Decision::Answer { text } => ("answered", Some(text.clone())),
        _ => ("approved", None),
    };
    resolve_row(&app, &id, status, reason.as_deref())?;
    let _ = tx.send(decision);
    Ok(())
}

#[tauri::command]
pub fn list_approvals(app: AppHandle, pending_only: bool) -> AppResult<Vec<ApprovalView>> {
    let st = state(&app);
    let conn = st.db.lock();
    let sql = if pending_only {
        "SELECT detail, status FROM approvals WHERE status='pending' ORDER BY created_at"
    } else {
        "SELECT detail, status FROM approvals ORDER BY created_at DESC LIMIT 200"
    };
    let mut s = conn.prepare(sql)?;
    let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (detail, status) = row?;
        if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&detail) {
            v["status"] = Value::String(status);
            if let Ok(view) = serde_json::from_value::<ApprovalViewIn>(v) {
                out.push(view.into());
            }
        }
    }
    Ok(out)
}

/// Read-back shape (Preview is serialise-only, kept as JSON here).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApprovalViewIn {
    id: String,
    task_id: String,
    chat_id: String,
    bot_id: String,
    tool: String,
    risk: Risk,
    title: String,
    context: String,
    preview: Value,
    index: usize,
    total: usize,
    status: String,
    created_at: i64,
    args: Value,
}

impl From<ApprovalViewIn> for ApprovalView {
    fn from(v: ApprovalViewIn) -> Self {
        ApprovalView {
            id: v.id,
            task_id: v.task_id,
            chat_id: v.chat_id,
            bot_id: v.bot_id,
            tool: v.tool,
            risk: v.risk,
            title: v.title,
            context: v.context,
            preview: preview_from_json(v.preview),
            index: v.index,
            total: v.total,
            status: v.status,
            created_at: v.created_at,
            args: v.args,
        }
    }
}

fn preview_from_json(v: Value) -> Preview {
    match v.get("kind").and_then(Value::as_str) {
        Some("text") => Preview::Text {
            field: v["field"].as_str().unwrap_or_default().into(),
            label: v["label"].as_str().unwrap_or_default().into(),
            value: v["value"].as_str().unwrap_or_default().into(),
        },
        Some("command") => Preview::Command { command: v["command"].as_str().unwrap_or_default().into() },
        Some("question") => Preview::Question {
            question: v["question"].as_str().unwrap_or_default().into(),
            choices: v["choices"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        },
        Some("diff") => Preview::Diff {
            path: v["path"].as_str().unwrap_or_default().into(),
            added: v["added"].as_u64().unwrap_or(0) as usize,
            removed: v["removed"].as_u64().unwrap_or(0) as usize,
            lines: v["lines"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|l| crate::tools::DiffLine {
                            t: match l["t"].as_str() {
                                Some("add") => "add",
                                Some("del") => "del",
                                Some("hunk") => "hunk",
                                _ => "ctx",
                            },
                            old: l["old"].as_u64().map(|x| x as usize),
                            new: l["new"].as_u64().map(|x| x as usize),
                            text: l["text"].as_str().unwrap_or_default().into(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        },
        _ => Preview::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{Assessment, Preview, Risk};
    use crate::bots::Mode;

    #[test]
    fn ask_user_read_risk_runs_through_gate() {
        let a = Assessment {
            preview: Preview::Question { question: "วันไหน?".into(), choices: vec!["จ.".into()] },
            title: "ถามผู้ใช้".into(),
            ..Default::default()
        };
        assert_eq!(gate(Mode::Auto, Risk::Read, &a, true, false), Gate::Run);
        assert_eq!(gate(Mode::Deny, Risk::Read, &a, true, false), Gate::Deny("ผู้ใช้ปิดสิทธิ์เครื่องมือนี้สำหรับบอทนี้".into()));
    }

    #[test]
    fn question_preview_roundtrips_json() {
        let v = serde_json::json!({
            "kind": "question",
            "question": "งบเท่าไหร่?",
            "choices": ["ต่ำ", "สูง"]
        });
        match preview_from_json(v) {
            Preview::Question { question, choices } => {
                assert_eq!(question, "งบเท่าไหร่?");
                assert_eq!(choices, vec!["ต่ำ", "สูง"]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn answer_decision_serialises() {
        let d = Decision::Answer { text: "พรุ่งนี้".into() };
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(v["kind"], "answer");
        assert_eq!(v["text"], "พรุ่งนี้");
        let back: Decision = serde_json::from_value(v).unwrap();
        assert!(matches!(back, Decision::Answer { text } if text == "พรุ่งนี้"));
    }
}
