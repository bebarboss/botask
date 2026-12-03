//! Durable notes for one bot (`memory_*`), shared across that bot's chats.

use super::*;
use crate::memory;
use crate::state::state;

pub struct MemorySave;
pub struct MemorySearch;
pub struct MemoryList;
pub struct MemoryDelete;

fn trunc(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

#[async_trait]
impl Tool for MemorySave {
    fn name(&self) -> &'static str {
        "memory_save"
    }
    fn description(&self) -> String {
        "บันทึกความจำของบอทนี้ (ใช้ร่วมกันทุกแชท) เก็บข้อเท็จจริงที่ควรจำระยะยาว เช่น ความชอบลูกค้า นโยบาย งบ \
         ใส่ id เพื่อแก้ของเดิม"
            .into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "หัวข้อสั้น (ไม่บังคับ)" },
                "content": { "type": "string", "description": "เนื้อหาที่ต้องจำ" },
                "id": { "type": "string", "description": "แก้ความจำเดิม (ถ้ามี)" }
            },
            "required": ["content"]
        })
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn title(&self, args: &Value) -> String {
        format!("จำ: {}", trunc(&opt_str(args, "title").or_else(|| opt_str(args, "content")).unwrap_or_default(), 40))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let content = arg_str(&args, "content")?;
        let title = opt_str(&args, "title").unwrap_or_default();
        let id = opt_str(&args, "id");
        let m = memory::save(&state(&ctx.app).db.lock(), &ctx.bot.id, &title, &content, id.as_deref())?;
        Ok(ToolOutput {
            text: format!("บันทึกความจำแล้ว id={} · {}", m.id, trunc(&m.title, 80)),
            meta: Some(json!({"id": m.id, "title": m.title})),
            ..Default::default()
        })
    }
}

#[async_trait]
impl Tool for MemorySearch {
    fn name(&self) -> &'static str {
        "memory_search"
    }
    fn description(&self) -> String {
        "ค้นความจำของบอทนี้ด้วยคำสำคัญ (ไม่สนตัวพิมพ์)".into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string" },
                "limit": { "type": "integer", "description": "สูงสุด 100 ค่าเริ่มต้น 20" }
            },
            "required": ["query"]
        })
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let query = arg_str(&args, "query")?;
        let limit = opt_u64(&args, "limit").unwrap_or(20) as usize;
        let rows = memory::search(&state(&ctx.app).db.lock(), &ctx.bot.id, &query, limit)?;
        if rows.is_empty() {
            return Ok(ToolOutput::text("ไม่พบความจำที่ตรงคำค้น"));
        }
        let mut out = format!("พบ {} รายการ:\n", rows.len());
        for m in &rows {
            out.push_str(&format!("- [{}] {} — {}\n", m.id, m.title, trunc(&m.body, 200)));
        }
        Ok(ToolOutput::text(out))
    }
}

#[async_trait]
impl Tool for MemoryList {
    fn name(&self) -> &'static str {
        "memory_list"
    }
    fn description(&self) -> String {
        "รายการความจำล่าสุดของบอทนี้".into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "limit": { "type": "integer", "description": "สูงสุด 200 ค่าเริ่มต้น 30" }
            }
        })
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let limit = opt_u64(&args, "limit").unwrap_or(30) as usize;
        let rows = memory::list(&state(&ctx.app).db.lock(), &ctx.bot.id, limit)?;
        if rows.is_empty() {
            return Ok(ToolOutput::text("ยังไม่มีความจำ"));
        }
        let mut out = format!("{} รายการล่าสุด:\n", rows.len());
        for m in &rows {
            out.push_str(&format!("- [{}] {} — {}\n", m.id, m.title, trunc(&m.body, 120)));
        }
        Ok(ToolOutput::text(out))
    }
}

#[async_trait]
impl Tool for MemoryDelete {
    fn name(&self) -> &'static str {
        "memory_delete"
    }
    fn description(&self) -> String {
        "ลบความจำของบอทนี้ตาม id".into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "id": { "type": "string" } },
            "required": ["id"]
        })
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn title(&self, args: &Value) -> String {
        format!("ลบความจำ {}", opt_str(args, "id").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let id = arg_str(&args, "id")?;
        if memory::delete(&state(&ctx.app).db.lock(), &ctx.bot.id, &id)? {
            Ok(ToolOutput::text(format!("ลบความจำ {id} แล้ว")))
        } else {
            Err(AppError::new("no_memory", "ไม่พบความจำนี้"))
        }
    }
}
