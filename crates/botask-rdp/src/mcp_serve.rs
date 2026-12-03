//! MCP stdio front-end (minimal, no proc-macros — list/call tools by hand).

use crate::engine::Engine;
use botask_rdp::DEFAULT_COMMAND_TIMEOUT_MS;
use parking_lot::Mutex;
use rmcp::model::{
    CallToolRequestParam, CallToolResult, Content, ListToolsResult, PaginatedRequestParam, ServerCapabilities,
    ServerInfo, Tool, ToolAnnotations,
};
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
struct RdpMcp {
    engine: Arc<Mutex<Engine>>,
}

impl ServerHandler for RdpMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            instructions: Some(
                "BotAsk RDP: rdp_connect, rdp_run_command, rdp_status, rdp_disconnect. \
                 ห้ามใส่รหัสผ่านใน log. session หลุดระหว่างคำสั่ง = ไม่ทราบผล ห้ามรันซ้ำเอง."
                    .into(),
            ),
            ..Default::default()
        }
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParam>,
        _context: rmcp::service::RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, rmcp::ErrorData> {
        Ok(ListToolsResult {
            tools: vec![
                tool(
                    "rdp_connect",
                    "เชื่อมต่อ RDP แบบไม่แสดงหน้าจอ",
                    json!({"type":"object","properties":{
                        "host":{"type":"string"},
                        "username":{"type":"string"},
                        "password":{"type":"string"},
                        "domain":{"type":"string"}
                    },"required":["host","username","password"]}),
                ),
                tool(
                    "rdp_run_command",
                    "รันคำสั่งบนเครื่องปลายทางผ่าน PowerShell + clipboard marker",
                    json!({"type":"object","properties":{
                        "command":{"type":"string"},
                        "timeout_ms":{"type":"integer"}
                    },"required":["command"]}),
                ),
                tool("rdp_status", "สถานะเซสชัน RDP", json!({"type":"object","properties":{}})),
                tool("rdp_disconnect", "ตัดการเชื่อมต่อ RDP", json!({"type":"object","properties":{}})),
            ],
            next_cursor: None,
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParam,
        _context: rmcp::service::RequestContext<RoleServer>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let args = request.arguments.unwrap_or_default();
        let text = match request.name.as_ref() {
            "rdp_connect" => {
                let host = str_arg(&args, "host")?;
                let username = str_arg(&args, "username")?;
                let password = str_arg(&args, "password")?;
                let domain = args.get("domain").and_then(|v| v.as_str());
                match crate::connect(&self.engine, host, username, password, domain) {
                    Ok(st) => ok_json(&st),
                    Err(e) => err_text(&e),
                }
            }
            "rdp_run_command" => {
                let command = str_arg(&args, "command")?;
                let timeout = args.get("timeout_ms").and_then(|v| v.as_u64()).unwrap_or(DEFAULT_COMMAND_TIMEOUT_MS);
                match crate::run_command(&self.engine, command, timeout) {
                    Ok((r, st)) => ok_json(&json!({"result": r, "status": st})),
                    Err(e) => err_text(&e),
                }
            }
            "rdp_status" => ok_json(&crate::status(&self.engine)),
            "rdp_disconnect" => ok_json(&crate::disconnect(&self.engine)),
            other => err_text(&format!("unknown tool: {other}")),
        };
        Ok(text)
    }
}

fn tool(name: &str, description: &str, schema: serde_json::Value) -> Tool {
    let obj = schema.as_object().cloned().unwrap_or_default();
    Tool {
        name: name.to_string().into(),
        title: None,
        description: Some(description.to_string().into()),
        input_schema: std::sync::Arc::new(obj),
        output_schema: None,
        annotations: Some(ToolAnnotations::new().read_only(name == "rdp_status")),
        icons: None,
    }
}

fn str_arg<'a>(args: &'a serde_json::Map<String, serde_json::Value>, k: &str) -> Result<&'a str, rmcp::ErrorData> {
    args.get(k)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| rmcp::ErrorData::invalid_params(format!("missing `{k}`"), None))
}

fn ok_json<T: serde::Serialize>(v: &T) -> CallToolResult {
    CallToolResult::success(vec![Content::text(serde_json::to_string(v).unwrap_or_default())])
}

fn err_text(e: &str) -> CallToolResult {
    CallToolResult::error(vec![Content::text(e.to_string())])
}

pub fn run() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async move {
        let server = RdpMcp { engine: Arc::new(Mutex::new(Engine::new())) };
        let transport = rmcp::transport::io::stdio();
        let service = server.serve(transport).await?;
        service.waiting().await?;
        Ok(())
    })
}
