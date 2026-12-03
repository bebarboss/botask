//! `ask_bot(bot, message)` — send a sub-task to another bot and wait for its reply.
//! Works outside group chats (unlike `handoff`). Depth and cycles share the handoff budget.

use super::*;
use crate::agent::{self, Handoffs, TaskOpts};
use crate::chats::{self, NewMessage};
use crate::queue;
use crate::state::{emit, state};
use parking_lot::Mutex;
use std::sync::Arc;

pub struct AskBot;

#[async_trait]
impl Tool for AskBot {
    fn name(&self) -> &'static str {
        "ask_bot"
    }
    fn description(&self) -> String {
        "ส่งงานย่อยให้บอทอื่นทำแล้วรอผลกลับ (ใช้ได้นอกแชทกลุ่ม) · บอกชื่องานให้ชัด \
         จำกัดความลึก 6 ทอด และห้ามส่งวนกลับไปบอทที่อยู่ในสายงานนี้แล้ว"
            .into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "bot": { "type": "string", "description": "ชื่อบอทปลายทาง" },
                "message": { "type": "string", "description": "งานย่อยที่ต้องการผลกลับ" }
            },
            "required": ["bot", "message"]
        })
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        crate::bots::list(&state(&ctx.app).db.lock()).map(|b| b.len() > 1).unwrap_or(false)
    }
    fn title(&self, args: &Value) -> String {
        format!("ถามบอท {}", opt_str(args, "bot").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let name = arg_str(&args, "bot")?;
        let msg = arg_str(&args, "message")?;
        if !queue::can_hop(ctx.hop_depth, agent::MAX_HANDOFFS) {
            return Err(AppError::new("ask_bot_depth", format!("ส่งงานต่อครบ {} ทอดแล้ว — สรุปผลที่มีให้ผู้ใช้", agent::MAX_HANDOFFS)));
        }
        let st = state(&ctx.app);
        let bots = crate::bots::list(&st.db.lock())?;
        let n = name.trim().trim_start_matches('@').to_lowercase();
        let target = bots
            .iter()
            .find(|b| b.name.to_lowercase() == n)
            .or_else(|| bots.iter().find(|b| b.name.to_lowercase().contains(&n)))
            .ok_or_else(|| {
                AppError::new(
                    "ask_bot",
                    format!("ไม่พบบอทชื่อ {name} — มี: {}", bots.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ")),
                )
            })?
            .clone();
        if target.id == ctx.bot.id {
            return Err(AppError::new("ask_bot", "ส่งงานให้ตัวเองไม่ได้ — ทำเองหรือใช้ todo"));
        }
        if queue::would_cycle(&ctx.chain, &target.id) {
            let chain = ctx
                .chain
                .iter()
                .map(|id| bots.iter().find(|b| b.id == *id).map(|b| b.name.as_str()).unwrap_or(id.as_str()))
                .collect::<Vec<_>>()
                .join(" → ");
            return Err(AppError::new("ask_bot_cycle", format!("ห้ามส่งวน: {} อยู่ในสายงานนี้แล้ว ({chain})", target.name)));
        }
        let chat = chats::open_bot_chat(ctx.app.clone(), target.id.clone())?;
        if st.running.lock().contains_key(&chat.id) {
            return Err(AppError::new(
                "ask_bot_busy",
                format!("{} กำลังทำงานอยู่ — รอให้เสร็จแล้วค่อยถาม หรือให้ผู้ใช้จัดคิวที่หน้ารายละเอียดบอท", target.name),
            ));
        }
        let handoff_text = format!("จาก {}: {msg}", ctx.bot.name);
        {
            let conn = st.db.lock();
            let meta = json!({"askBot": true, "from": ctx.bot.id});
            chats::add_message(
                &conn,
                NewMessage {
                    chat_id: &chat.id,
                    task_id: None,
                    bot_id: Some(&ctx.bot.id),
                    role: "handoff",
                    content: &handoff_text,
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                    meta: Some(&meta),
                },
            )?;
        }
        let mut child_chain = ctx.chain.clone();
        if !child_chain.iter().any(|id| id == &ctx.bot.id) {
            child_chain.push(ctx.bot.id.clone());
        }
        child_chain.push(target.id.clone());
        let opts = TaskOpts {
            unattended: ctx.unattended,
            routine_id: None,
            hop_depth: ctx.hop_depth + 1,
            chain: child_chain,
        };
        let cancel = ctx.cancel.clone();
        let handoffs: Handoffs = Arc::new(Mutex::new(Vec::new()));
        st.running.lock().insert(
            chat.id.clone(),
            crate::state::Running {
                task_id: String::new(),
                bot_id: target.id.clone(),
                cancel: cancel.clone(),
            },
        );
        let out = agent::run_task(&ctx.app, &chat.id, &target.id, Some(handoff_text), &cancel, &opts, handoffs).await;
        st.running.lock().remove(&chat.id);
        emit(&ctx.app, "queue-changed", &target.id);
        match out.status.as_str() {
            "done" => {
                let body = if out.final_text.trim().is_empty() {
                    "(ไม่มีข้อความสรุป — ดูแชทของบอทนั้นได้)".to_string()
                } else {
                    out.final_text
                };
                Ok(ToolOutput::text(format!("ผลจาก {}:\n{body}", target.name)))
            }
            "cancelled" => Err(AppError::new("ask_bot", format!("งานของ {} ถูกหยุด", target.name))),
            _ => Err(AppError::new(
                "ask_bot",
                format!("{} ทำไม่สำเร็จ: {}", target.name, out.error.unwrap_or_else(|| "ไม่ทราบสาเหตุ".into())),
            )),
        }
    }
}
