//! `ask_user(question, choices?)` — pause the agent and ask the person looking at the chat.
//! When nobody is watching (Routine / tray), the question waits in "รออนุมัติ" with a notification.

use super::*;
use crate::approval::{self, Decision};

const MAX_QUESTION: usize = 2_000;
const MAX_CHOICES: usize = 6;
const MAX_CHOICE_LEN: usize = 120;

pub struct AskUser;

/// Validate and normalise arguments (also used by unit tests without an AppHandle).
pub fn parse_args(args: &Value) -> AppResult<(String, Vec<String>)> {
    let question = arg_str(args, "question")?;
    let question = question.trim();
    if question.is_empty() {
        return Err(AppError::new("bad_args", "ต้องระบุ `question`"));
    }
    if question.chars().count() > MAX_QUESTION {
        return Err(AppError::new("bad_args", format!("คำถามยาวเกิน {MAX_QUESTION} ตัวอักษร")));
    }
    let mut choices = Vec::new();
    if let Some(arr) = args.get("choices").and_then(Value::as_array) {
        for (i, v) in arr.iter().enumerate() {
            let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                return Err(AppError::new("bad_args", format!("choices[{i}] ต้องเป็นข้อความ")));
            };
            if s.chars().count() > MAX_CHOICE_LEN {
                return Err(AppError::new("bad_args", format!("ตัวเลือกยาวเกิน {MAX_CHOICE_LEN} ตัวอักษร")));
            }
            choices.push(s.to_string());
        }
    }
    if choices.len() > MAX_CHOICES {
        return Err(AppError::new("bad_args", format!("ตัวเลือกได้สูงสุด {MAX_CHOICES} ข้อ")));
    }
    // drop duplicates (case-insensitive) while keeping order
    let mut seen = std::collections::BTreeSet::new();
    choices.retain(|c| seen.insert(c.to_lowercase()));
    Ok((question.to_string(), choices))
}

/// What the model sees after the person answers (or skips).
pub fn format_result(question: &str, answer: Option<&str>) -> String {
    match answer.map(str::trim).filter(|s| !s.is_empty()) {
        Some(a) => format!("คำตอบจากผู้ใช้ต่อคำถาม \"{question}\":\n{a}"),
        None => format!("ผู้ใช้ข้ามคำถาม \"{question}\" — ทำต่อด้วยข้อมูลที่มี หรือสรุปว่าขาดอะไร"),
    }
}

#[async_trait]
impl Tool for AskUser {
    fn name(&self) -> &'static str {
        "ask_user"
    }
    fn description(&self) -> String {
        "ถามผู้ใช้เมื่อข้อมูลที่ขาดหาเองด้วยเครื่องมือไม่ได้ และคำตอบจะเปลี่ยนวิธีทำงาน \
         ถ้ามีคนดูอยู่จะแสดงการ์ดในแชท ถ้าไม่มีคนดู (Routine) คำถามรอในหน้า \"รออนุมัติ\" \
         ใส่ choices เป็นปุ่มตัวเลือกสั้นๆ ได้ (ไม่บังคับ)"
            .into()
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "question": { "type": "string", "description": "คำถามสั้น ชัด ภาษาไทย" },
                "choices": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "ตัวเลือกสั้นๆ ให้กด (ไม่บังคับ สูงสุด 6)"
                }
            },
            "required": ["question"]
        })
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn title(&self, args: &Value) -> String {
        let q = opt_str(args, "question").unwrap_or_default();
        let short: String = q.chars().take(60).collect();
        if short.is_empty() {
            "ถามผู้ใช้".into()
        } else {
            format!("ถามผู้ใช้: {short}")
        }
    }
    async fn assess(&self, _ctx: &ToolCtx, args: &Value) -> Assessment {
        match parse_args(args) {
            Ok((question, choices)) => Assessment {
                title: "ถามผู้ใช้".into(),
                context: question.clone(),
                preview: Preview::Question { question, choices },
                ..Default::default()
            },
            Err(e) => Assessment {
                title: "ถามผู้ใช้".into(),
                will_fail: true,
                context: e.message,
                ..Default::default()
            },
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let (question, choices) = parse_args(&args)?;
        let decision = approval::ask(approval::AskInput {
            app: &ctx.app,
            task_id: &ctx.task_id,
            chat_id: &ctx.chat_id,
            bot_id: &ctx.bot.id,
            bot_name: &ctx.bot.name,
            tool: self.name(),
            risk: self.risk(),
            assessment: &Assessment {
                title: "ถามผู้ใช้".into(),
                context: question.clone(),
                preview: Preview::Question { question: question.clone(), choices },
                ..Default::default()
            },
            args: &args,
            index: 1,
            total: 1,
            unattended: ctx.unattended,
            cancel: &ctx.cancel,
            waiting_kind: approval::WaitingKind::UserQuestion,
        })
        .await?;
        let answer = match decision {
            Decision::Answer { text } => Some(text),
            Decision::Deny { reason } => reason.filter(|r| !r.trim().is_empty()),
            // should not appear for ask_user cards; treat as skip
            Decision::Once { edited } | Decision::Task { edited } => edited,
            Decision::Workspace => None,
        };
        Ok(ToolOutput::text(format_result(&question, answer.as_deref())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_question_and_choices() {
        let (q, c) = parse_args(&json!({
            "question": "  ส่งรายงานวันไหน?  ",
            "choices": ["วันนี้", "พรุ่งนี้", "วันนี้"]
        }))
        .unwrap();
        assert_eq!(q, "ส่งรายงานวันไหน?");
        assert_eq!(c, vec!["วันนี้", "พรุ่งนี้"]);
    }

    #[test]
    fn rejects_empty_question() {
        assert!(parse_args(&json!({"question": "  "})).is_err());
    }

    #[test]
    fn rejects_too_many_choices() {
        let choices: Vec<String> = (0..8).map(|i| format!("c{i}")).collect();
        assert!(parse_args(&json!({"question": "q", "choices": choices})).is_err());
    }

    #[test]
    fn format_result_covers_answer_and_skip() {
        assert!(format_result("ชื่อใคร?", Some("สมชาย")).contains("สมชาย"));
        assert!(format_result("ชื่อใคร?", None).contains("ข้าม"));
        assert!(format_result("ชื่อใคร?", Some("  ")).contains("ข้าม"));
    }
}
