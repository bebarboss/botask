//! One BotAsk task backed by Cursor ACP or Claude Code print (no LiteLLM tool loop).

use super::cli::ProviderKind;
use super::{claude, cursor, parse_kind, transcript};
use crate::agent::{emit_ev, EventKind};
use crate::bots::Bot;
use crate::chats::{self, NewMessage};
use crate::checkpoint::{self, Checkpoint};
use crate::db::now;
use crate::state::{emit, state};
use ask_core::{AppError, AppResult, CancellationToken};
use serde_json::json;
use tauri::AppHandle;

pub async fn run_provider_task(
    app: &AppHandle,
    chat_id: &str,
    task_id: &str,
    bot: &Bot,
    cancel: &CancellationToken,
) -> AppResult<String> {
    let kind = parse_kind(&bot.provider);
    if matches!(kind, ProviderKind::Gateway) {
        return Err(AppError::new("provider", "เรียก run_provider_task ด้วย gateway"));
    }

    let st = state(app);
    let chat = chats::get(&st.db.lock(), chat_id)?;
    let workspace = chat.workspace.clone().map(std::path::PathBuf::from);
    let sys = if bot.role.trim().is_empty() {
        format!("คุณคือบอท {} ของ BotAsk", bot.name)
    } else {
        bot.role.clone()
    };

    let history = {
        let rows = chats::messages(&st.db.lock(), chat_id)?;
        rows.into_iter()
            .filter(|m| !m.hidden && (m.role == "user" || m.role == "assistant"))
            .filter(|m| m.role == "user" || m.bot_id.as_deref() == Some(bot.id.as_str()))
            .rev()
            .take(30)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| (m.role, m.content))
            .collect::<Vec<_>>()
    };
    let prompt = transcript(&sys, &history);
    let model = if bot.model.trim().is_empty() { None } else { Some(bot.model.as_str()) };
    let cwd = workspace.as_deref();

    let mut cp = Checkpoint {
        task_id: task_id.into(),
        chat_id: chat_id.into(),
        bot_id: bot.id.clone(),
        state: "running".into(),
        next: format!("{} · {}", kind.label(), model.unwrap_or("default")),
        ..Default::default()
    };
    checkpoint::save(&st.db.lock(), &cp)?;
    emit_ev(
        app,
        chat_id,
        task_id,
        &bot.id,
        EventKind::StepStarted {
            call_id: "provider".into(),
            tool: kind.as_str().into(),
            title: format!("ใช้ {} (เครื่องมือของ CLI — ไม่ผ่าน approval ของ BotAsk)", kind.label()),
        },
    );

    let (delta_tx, delta_rx) = std::sync::mpsc::channel::<String>();
    let (a, c, t, b) = (app.clone(), chat_id.to_string(), task_id.to_string(), bot.id.clone());
    let pump = tokio::task::spawn_blocking(move || {
        while let Ok(chunk) = delta_rx.recv() {
            emit_ev(&a, &c, &t, &b, EventKind::TextDelta { text: chunk });
        }
    });

    let text = match kind {
        ProviderKind::Cursor => cursor::run_prompt(app, &prompt, model, cwd, cancel, delta_tx).await?.text,
        ProviderKind::Claude => claude::run_prompt(&prompt, model, cwd, cancel, delta_tx).await?.text,
        ProviderKind::Gateway => unreachable!(),
    };
    let _ = pump.await;

    let meta = json!({ "provider": kind.as_str() });
    chats::add_message(
        &st.db.lock(),
        NewMessage {
            chat_id,
            task_id: Some(task_id),
            bot_id: Some(&bot.id),
            role: "assistant",
            content: &text,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            meta: Some(&meta),
        },
    )?;
    let _ = st.db.lock().execute(
        "UPDATE tasks SET status='done', finished_at=?2, steps=1 WHERE id=?1",
        rusqlite::params![task_id, now()],
    );
    cp.state = "done".into();
    let _ = checkpoint::save(&st.db.lock(), &cp);
    emit_ev(
        app,
        chat_id,
        task_id,
        &bot.id,
        EventKind::StepFinished {
            call_id: "provider".into(),
            tool: kind.as_str().into(),
            ok: true,
            summary: format!("{} ตอบแล้ว", kind.label()),
            ms: 0,
        },
    );
    emit_ev(app, chat_id, task_id, &bot.id, EventKind::Message);
    emit(app, "chat-updated", chat_id);
    emit_ev(
        app,
        chat_id,
        task_id,
        &bot.id,
        EventKind::Done {
            status: "done".into(),
            error: None,
        },
    );

    Ok(text)
}
