//! `handoff(bot, message)` — pass work to another bot in a group chat. The other bot starts
//! after this one finishes its reply.

use super::*;

pub struct Handoff;

#[async_trait]
impl Tool for Handoff {
    fn name(&self) -> &'static str {
        "handoff"
    }
    fn description(&self) -> String {
        "ส่งงานต่อให้บอทตัวอื่นในแชทกลุ่ม พร้อมข้อความที่บอกให้ชัดว่าต้องทำอะไร และข้อมูล/ไฟล์ที่ได้มา บอทนั้นจะเริ่มทำหลังคุณตอบเสร็จ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"bot":{"type":"string","description":"ชื่อบอทในกลุ่ม"},"message":{"type":"string"}},"required":["bot","message"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        ctx.members.len() > 1
    }
    fn title(&self, args: &Value) -> String {
        format!("ส่งงานต่อให้ {}", opt_str(args, "bot").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let name = arg_str(&args, "bot")?;
        let msg = arg_str(&args, "message")?;
        let n = name.trim().trim_start_matches('@').to_lowercase();
        let target = ctx
            .members
            .iter()
            .find(|b| b.name.to_lowercase() == n)
            .or_else(|| ctx.members.iter().find(|b| b.name.to_lowercase().contains(&n)))
            .ok_or_else(|| AppError::new("handoff", format!("ไม่มีบอทชื่อ {name} ในกลุ่มนี้ — มี: {}", ctx.members.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", "))))?;
        if target.id == ctx.bot.id {
            return Err(AppError::new("handoff", "ส่งงานให้ตัวเองไม่ได้"));
        }
        ctx.handoffs.lock().push((target.id.clone(), format!("จาก {}: {msg}", ctx.bot.name)));
        Ok(ToolOutput::text(format!("ส่งงานต่อให้ {} แล้ว — จะเริ่มหลังคุณตอบเสร็จ สรุปสั้นๆ ให้ผู้ใช้ได้เลย", target.name)))
    }
}
