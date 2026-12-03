//! One Tool per MCP remote tool — risk defaults to Write (ask).

use super::*;
use crate::agent::prompt::wrap_data;
use crate::mcp::CachedTool;

pub struct McpTool {
    pub name: String,
    pub description: String,
    pub schema: Value,
    pub server_id: String,
    pub server_label: String,
    pub remote_name: String,
}

pub fn make(server_id: &str, server_label: &str, cached: &CachedTool) -> ToolRef {
    let name = if cached.name.is_empty() {
        crate::mcp::local_tool_name(server_id, &cached.remote_name)
    } else {
        cached.name.clone()
    };
    Arc::new(McpTool {
        name,
        description: if cached.description.is_empty() {
            format!("ปลั๊กอิน MCP «{server_label}» · {}", cached.remote_name)
        } else {
            format!("[{server_label}] {}", cached.description)
        },
        schema: if cached.schema.is_null() {
            json!({"type":"object","properties":{}})
        } else {
            cached.schema.clone()
        },
        server_id: server_id.into(),
        server_label: server_label.into(),
        remote_name: cached.remote_name.clone(),
    })
}

#[async_trait]
impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> String {
        self.description.clone()
    }
    fn schema(&self) -> Value {
        self.schema.clone()
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Mcp
    }
    fn title(&self, args: &Value) -> String {
        let summary = args
            .as_object()
            .and_then(|o| o.values().find_map(|v| v.as_str()))
            .map(|s| s.chars().take(60).collect::<String>())
            .unwrap_or_default();
        if summary.is_empty() {
            format!("MCP {} · {}", self.server_label, self.remote_name)
        } else {
            format!("MCP {} · {} {}", self.server_label, self.remote_name, summary)
        }
    }
    async fn assess(&self, _ctx: &ToolCtx, args: &Value) -> Assessment {
        Assessment {
            title: format!("ปลั๊กอิน {} · {}", self.server_label, self.remote_name),
            context: format!("เรียกเครื่องมือ MCP `{}/{}`", self.server_label, self.remote_name),
            preview: Preview::Text {
                field: "_".into(),
                label: "อาร์กิวเมนต์".into(),
                value: args.to_string(),
            },
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let text = crate::mcp::call_tool(&ctx.app, &self.server_id, &self.remote_name, args).await?;
        Ok(ToolOutput::text(wrap_data(&format!("mcp:{}", self.server_label), &text)))
    }
}
