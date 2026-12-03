//! Built-in RDP tools — talk to the `botask-rdp` sidecar. `rdp_run_command` is External.

use super::*;
use crate::agent::prompt::wrap_data;

pub struct RdpConnect;
pub struct RdpRunCommand;
pub struct RdpStatus;
pub struct RdpDisconnect;

#[async_trait]
impl Tool for RdpConnect {
    fn name(&self) -> &str {
        "rdp_connect"
    }
    fn description(&self) -> String {
        "เชื่อมต่อ RDP แบบไม่แสดงหน้าจอไปยังโฮสต์ที่บันทึกไว้ใน Connect (รหัสผ่านจาก Credential Manager)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "host":{"type":"string","description":"hostname หรือ IP"},
            "username":{"type":"string"},
            "domain":{"type":"string"}
        },"required":["host","username"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Rdp
    }
    async fn assess(&self, _ctx: &ToolCtx, args: &Value) -> Assessment {
        let host = opt_str(args, "host").unwrap_or_default();
        Assessment {
            title: "เชื่อมต่อ RDP".into(),
            context: format!("host={host}"),
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let host = arg_str(&args, "host")?;
        let username = arg_str(&args, "username")?;
        let domain = opt_str(&args, "domain");
        let st = crate::rdp::connect(&ctx.app, &host, &username, domain.as_deref())?;
        Ok(ToolOutput::text(wrap_data("rdp:status", &st.to_string())))
    }
}

#[async_trait]
impl Tool for RdpRunCommand {
    fn name(&self) -> &str {
        "rdp_run_command"
    }
    fn description(&self) -> String {
        "รันคำสั่งบนเครื่องปลายทางผ่าน PowerShell แล้วอ่านผลจาก clipboard (ถามอนุมัติทุกครั้ง)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "command":{"type":"string","description":"คำสั่ง PowerShell"},
            "timeout_ms":{"type":"integer"}
        },"required":["command"]})
    }
    fn risk(&self) -> Risk {
        Risk::External
    }
    fn group(&self) -> Group {
        Group::Rdp
    }
    fn title(&self, args: &Value) -> String {
        let c = opt_str(args, "command").unwrap_or_default();
        format!("RDP {}", c.chars().take(80).collect::<String>())
    }
    async fn assess(&self, _ctx: &ToolCtx, args: &Value) -> Assessment {
        let command = opt_str(args, "command").unwrap_or_default();
        Assessment {
            risk: Some(Risk::External),
            must_ask: true,
            title: "รันคำสั่งบนเครื่องปลายทาง (RDP)".into(),
            context: "ผลกลับผ่าน clipboard channel · session หลุด = ไม่ทราบผล ห้ามรันซ้ำเอง".into(),
            preview: Preview::Command { command },
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let command = arg_str(&args, "command")?;
        let timeout_ms = opt_u64(&args, "timeout_ms");
        let out = crate::rdp::run_command(&ctx.app, &command, timeout_ms)?;
        // log without password (command only)
        crate::logs::write(
            &ctx.app,
            crate::logs::LogEntry {
                task_id: &ctx.task_id,
                chat_id: &ctx.chat_id,
                bot_id: &ctx.bot.id,
                tool: "rdp_run_command",
                args: &json!({"command": command}).to_string(),
                result: &out.to_string(),
                ok: true,
                ms: 0,
            },
        );
        Ok(ToolOutput::text(wrap_data("rdp:command", &out.to_string())))
    }
}

#[async_trait]
impl Tool for RdpStatus {
    fn name(&self) -> &str {
        "rdp_status"
    }
    fn description(&self) -> String {
        "สถานะเซสชัน RDP ปัจจุบัน".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{}})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Rdp
    }
    async fn execute(&self, ctx: &ToolCtx, _args: Value) -> AppResult<ToolOutput> {
        let st = crate::rdp::status(&ctx.app)?;
        Ok(ToolOutput::text(wrap_data("rdp:status", &st.to_string())))
    }
}

#[async_trait]
impl Tool for RdpDisconnect {
    fn name(&self) -> &str {
        "rdp_disconnect"
    }
    fn description(&self) -> String {
        "ตัดการเชื่อมต่อ RDP".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{}})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Rdp
    }
    async fn execute(&self, ctx: &ToolCtx, _args: Value) -> AppResult<ToolOutput> {
        let st = crate::rdp::disconnect(&ctx.app)?;
        Ok(ToolOutput::text(format!("ตัดแล้ว: {st}")))
    }
}
