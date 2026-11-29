//! `todo` — the bot's plan, shown in the right panel ("แผนงาน (todo)").

use super::*;
use crate::agent::{emit_ev, EventKind};
use crate::chats::TodoItem;
use crate::state::state;

pub struct Todo;

#[async_trait]
impl Tool for Todo {
    fn name(&self) -> &'static str {
        "todo"
    }
    fn description(&self) -> String {
        "ตั้งหรืออัปเดตแผนงานของงานนี้ (ส่งรายการทั้งหมดทุกครั้ง) status: pending | in_progress | done ให้มี in_progress ทีละ 1 ข้อ ติ๊ก done ทันทีที่ทำเสร็จ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{
            "text":{"type":"string"},"status":{"type":"string","enum":["pending","in_progress","done"]}},"required":["text","status"]}}},"required":["items"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn title(&self, args: &Value) -> String {
        let n = args.get("items").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let done = args.get("items").and_then(Value::as_array).map(|a| a.iter().filter(|i| i["status"] == "done").count()).unwrap_or(0);
        format!("อัปเดตแผนงาน ({done}/{n} เสร็จ)")
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let items: Vec<TodoItem> = serde_json::from_value(args.get("items").cloned().unwrap_or(Value::Array(vec![])))
            .map_err(|e| AppError::new("bad_args", format!("items ไม่ถูกต้อง: {e}")))?;
        let items: Vec<TodoItem> = items
            .into_iter()
            .take(50)
            .map(|mut i| {
                if !["pending", "in_progress", "done"].contains(&i.status.as_str()) {
                    i.status = "pending".into();
                }
                i
            })
            .collect();
        state(&ctx.app).db.lock().execute("UPDATE chats SET todo=?2 WHERE id=?1", rusqlite::params![ctx.chat_id, serde_json::to_string(&items)?])?;
        emit_ev(&ctx.app, &ctx.chat_id, &ctx.task_id, &ctx.bot.id, EventKind::Todo { items: items.clone() });
        let left = items.iter().filter(|i| i.status != "done").count();
        Ok(ToolOutput::text(format!("บันทึกแผนงานแล้ว ({} ข้อ เหลือ {left})", items.len())))
    }
}
