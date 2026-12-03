//! Read messages that were compacted out of the live prompt (`hidden=1`).

use super::*;
use crate::agent::prompt;
use crate::db::kv_get;
use crate::state::state;
use rusqlite::params;

pub struct ReadHistory;
pub struct RecallMessages;

fn trunc(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

/// Format one stored message for the model (no secrets beyond what was already in chat).
fn line(id: i64, role: &str, content: &str, hidden: bool) -> String {
    let tag = if hidden { "ย่อแล้ว" } else { "ล่าสุด" };
    format!("#{id} [{tag}/{role}] {}", trunc(content.trim(), 800))
}

#[async_trait]
impl Tool for ReadHistory {
    fn name(&self) -> &'static str {
        "read_history"
    }
    fn description(&self) -> String {
        "อ่านข้อความเก่าในแชทนี้ที่ถูกย่อออกจากบริบทแล้ว (hidden) หรือดูสรุปการย่อ \
         ใช้เมื่อต้องการรายละเอียดก่อนถูกย่อ · offset/limit เป็นหมายเลขข้อความ"
            .into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "offset": { "type": "integer", "description": "ข้าม N ข้อความแรกที่ย่อแล้ว (ค่าเริ่มต้น 0)" },
                "limit": { "type": "integer", "description": "จำนวนสูงสุด ค่าเริ่มต้น 20 สูงสุด 50" },
                "include_summary": { "type": "boolean", "description": "รวมสรุปการย่อของแชทนี้ด้วย (ค่าเริ่มต้น true)" }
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
        let offset = opt_u64(&args, "offset").unwrap_or(0) as i64;
        let limit = opt_u64(&args, "limit").unwrap_or(20).clamp(1, 50) as i64;
        let include_summary = opt_bool(&args, "include_summary").unwrap_or(true);
        let st = state(&ctx.app);
        let conn = st.db.lock();
        let mut out = String::new();
        if include_summary {
            if let Some(s) = kv_get(&conn, &format!("summary:{}", ctx.chat_id)) {
                out.push_str("## สรุปการย่อของแชทนี้\n");
                out.push_str(&trunc(&s, 4_000));
                out.push_str("\n\n");
            }
        }
        let mut q = conn.prepare(
            "SELECT id, role, content FROM messages WHERE chat_id=?1 AND hidden=1 ORDER BY id LIMIT ?2 OFFSET ?3",
        )?;
        let rows: Vec<(i64, String, String)> = q
            .query_map(params![ctx.chat_id, limit, offset], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        if rows.is_empty() && out.is_empty() {
            return Ok(ToolOutput::text("ยังไม่มีข้อความที่ย่อในแชทนี้"));
        }
        out.push_str(&format!("## ข้อความที่ย่อแล้ว (offset={offset}, {} รายการ)\n", rows.len()));
        for (id, role, content) in &rows {
            out.push_str(&line(*id, role, content, true));
            out.push('\n');
        }
        let more: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat_id=?1 AND hidden=1 AND id > ?2",
            params![ctx.chat_id, rows.last().map(|r| r.0).unwrap_or(0)],
            |r| r.get(0),
        )?;
        if more > 0 {
            out.push_str(&format!("\n… เหลืออีกประมาณ {more} ข้อความ ใช้ offset={} เพื่ออ่านต่อ", offset + rows.len() as i64));
        }
        Ok(ToolOutput::text(prompt::wrap_data("ประวัติแชทที่ย่อแล้ว", &out)))
    }
}

#[async_trait]
impl Tool for RecallMessages {
    fn name(&self) -> &'static str {
        "recall_messages"
    }
    fn description(&self) -> String {
        "ค้นข้อความเก่าของบอทนี้ทุกแชท (รวมที่ย่อแล้ว) ด้วยคำสำคัญ เมื่อจำไม่ได้ว่าคุยเรื่องนี้ในแชทไหน".into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string" },
                "limit": { "type": "integer", "description": "ค่าเริ่มต้น 15 สูงสุด 40" },
                "hidden_only": { "type": "boolean", "description": "เฉพาะข้อความที่ย่อแล้ว (ค่าเริ่มต้น false)" }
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
        let q = query.trim();
        if q.is_empty() {
            return Err(AppError::new("bad_args", "ต้องระบุ query"));
        }
        let limit = opt_u64(&args, "limit").unwrap_or(15).clamp(1, 40) as i64;
        let hidden_only = opt_bool(&args, "hidden_only").unwrap_or(false);
        let like = format!("%{}%", q.replace(['%', '_'], ""));
        let app_state = state(&ctx.app);
        let conn = app_state.db.lock();
        // chats owned by this bot (1:1) or group chats where it is a member
        let sql = if hidden_only {
            "SELECT m.id, m.chat_id, m.role, m.content, m.hidden, c.title \
             FROM messages m JOIN chats c ON c.id = m.chat_id \
             WHERE m.content LIKE ?1 COLLATE NOCASE AND m.hidden = 1 \
               AND (c.bot_id = ?2 OR (c.kind = 'group' AND c.members LIKE ?3)) \
             ORDER BY m.id DESC LIMIT ?4"
        } else {
            "SELECT m.id, m.chat_id, m.role, m.content, m.hidden, c.title \
             FROM messages m JOIN chats c ON c.id = m.chat_id \
             WHERE m.content LIKE ?1 COLLATE NOCASE \
               AND (c.bot_id = ?2 OR (c.kind = 'group' AND c.members LIKE ?3)) \
             ORDER BY m.id DESC LIMIT ?4"
        };
        let member_like = format!("%{}%", ctx.bot.id);
        let mut qst = conn.prepare(sql)?;
        let rows: Vec<(i64, String, String, String, i64, String)> = qst
            .query_map(params![like, ctx.bot.id, member_like, limit], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if rows.is_empty() {
            return Ok(ToolOutput::text("ไม่พบข้อความที่ตรงคำค้น"));
        }
        let mut out = format!("พบ {} ข้อความ:\n", rows.len());
        for (id, chat_id, role, content, hidden, title) in &rows {
            let title = if title.is_empty() { chat_id.as_str() } else { title.as_str() };
            out.push_str(&format!("แชท \"{title}\" · {}\n", line(*id, role, content, *hidden != 0)));
        }
        Ok(ToolOutput::text(prompt::wrap_data("ผลการค้นประวัติแชท", &out)))
    }
}

#[cfg(test)]
mod tests {
    use super::trunc;

    #[test]
    fn trunc_marks_overflow() {
        assert_eq!(trunc("abc", 10), "abc");
        assert!(trunc("abcdefghij", 5).ends_with('…'));
    }
}
