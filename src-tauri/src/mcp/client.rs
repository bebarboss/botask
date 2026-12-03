//! Live MCP sessions (stdio child process or streamable HTTP).

use super::store::{self, CachedTool, McpServer, McpTransport};
use super::{http_host_allowed, local_tool_name};
use ask_core::{AppError, AppResult};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use rmcp::model::CallToolRequestParam;
use rmcp::service::RunningService;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{ConfigureCommandExt, StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::process::Command;
use tokio::sync::Mutex as AsyncMutex;

type Client = RunningService<RoleClient, ()>;

struct Session {
    client: Arc<AsyncMutex<Client>>,
    env: Vec<(String, String)>,
}

static SESSIONS: Lazy<Mutex<HashMap<String, Arc<Session>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub fn drop_server(id: &str) {
    SESSIONS.lock().remove(id);
}

pub fn drop_server_all() {
    SESSIONS.lock().clear();
}

async fn connect(app: &AppHandle, server: &McpServer) -> AppResult<Arc<Session>> {
    let env = store::load_env(server)?;
    let client = match server.transport {
        McpTransport::Stdio => {
            let mut cmd = Command::new(&server.command);
            cmd.args(&server.args);
            if !server.cwd.trim().is_empty() {
                cmd.current_dir(&server.cwd);
            }
            for (k, v) in &env {
                cmd.env(k, v);
            }
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let transport = TokioChildProcess::new(cmd.configure(|_c| {}))
                .map_err(|e| AppError::new("mcp_spawn", redact_err(&e.to_string(), &env)))?;
            ().serve(transport).await.map_err(|e| AppError::new("mcp_connect", redact_err(&e.to_string(), &env)))?
        }
        McpTransport::Http => {
            let allow = crate::state::state(app).settings.read().mcp_http_allowlist.clone();
            let _ = http_host_allowed(&server.url, &allow)?;
            let mut headers = reqwest::header::HeaderMap::new();
            for (k, v) in &env {
                if k.eq_ignore_ascii_case("Authorization") || k.eq_ignore_ascii_case("AUTHORIZATION") {
                    if let Ok(val) = reqwest::header::HeaderValue::from_str(v) {
                        headers.insert(reqwest::header::AUTHORIZATION, val);
                    }
                } else if let (Ok(name), Ok(val)) = (
                    reqwest::header::HeaderName::from_bytes(k.as_bytes()),
                    reqwest::header::HeaderValue::from_str(v),
                ) {
                    headers.insert(name, val);
                }
            }
            let http = reqwest::Client::builder()
                .default_headers(headers)
                .build()
                .map_err(|e| AppError::new("mcp_http", e.to_string()))?;
            let transport = StreamableHttpClientTransport::with_client(
                http,
                StreamableHttpClientTransportConfig::with_uri(server.url.clone()),
            );
            ().serve(transport).await.map_err(|e| AppError::new("mcp_connect", redact_err(&e.to_string(), &env)))?
        }
    };
    Ok(Arc::new(Session { client: Arc::new(AsyncMutex::new(client)), env }))
}

fn redact_err(msg: &str, env: &[(String, String)]) -> String {
    store::redact_env_values(msg, env)
}

async fn ensure_connected(app: &AppHandle, id: &str) -> AppResult<Arc<Session>> {
    if let Some(s) = SESSIONS.lock().get(id).cloned() {
        return Ok(s);
    }
    let st = crate::state::state(app);
    let server = store::get_server(&st.db.lock(), id)?;
    if !server.enabled {
        return Err(AppError::new("mcp_disabled", "ปลั๊กอินนี้ปิดอยู่"));
    }
    let session = connect(app, &server).await?;
    SESSIONS.lock().insert(id.to_string(), session.clone());
    Ok(session)
}

pub async fn refresh_tools(app: &AppHandle, id: &str) -> AppResult<Vec<CachedTool>> {
    drop_server(id);
    let session = ensure_connected(app, id).await?;
    let list = {
        let client = session.client.lock().await;
        client
            .list_tools(Default::default())
            .await
            .map_err(|e| AppError::new("mcp_list", redact_err(&e.to_string(), &session.env)))?
    };
    let tools: Vec<CachedTool> = list
        .tools
        .into_iter()
        .map(|t| {
            let remote = t.name.to_string();
            CachedTool {
                name: local_tool_name(id, &remote),
                remote_name: remote,
                description: t.description.unwrap_or_default().to_string(),
                schema: Value::Object(t.input_schema.as_ref().clone()),
            }
        })
        .collect();
    let st = crate::state::state(app);
    store::update_tool_cache(&st.db.lock(), id, &tools)?;
    Ok(tools)
}

pub async fn call_tool(app: &AppHandle, server_id: &str, remote_name: &str, arguments: Value) -> AppResult<String> {
    let session = ensure_connected(app, server_id).await?;
    let args = match arguments {
        Value::Object(m) => Some(m),
        Value::Null => None,
        other => {
            let mut m = Map::new();
            m.insert("value".into(), other);
            Some(m)
        }
    };
    let result = {
        let client = session.client.lock().await;
        client
            .call_tool(CallToolRequestParam {
                name: remote_name.to_string().into(),
                arguments: args,
            })
            .await
            .map_err(|e| AppError::new("mcp_call", redact_err(&e.to_string(), &session.env)))?
    };
    let text = if result.content.is_empty() {
        json!({"isError": result.is_error.unwrap_or(false)}).to_string()
    } else {
        let parts: Vec<String> = result
            .content
            .iter()
            .map(|c| {
                if let Some(t) = c.as_text() {
                    t.text.clone()
                } else {
                    serde_json::to_string(c).unwrap_or_else(|_| format!("{c:?}"))
                }
            })
            .collect();
        parts.join("\n")
    };
    let text = store::redact_env_values(&text, &session.env);
    if result.is_error.unwrap_or(false) {
        return Err(AppError::new("mcp_tool_error", text));
    }
    Ok(text)
}

/// Build ToolRefs from every enabled server's tool cache (connect on demand at execute).
pub fn tools_from_cache(app: &AppHandle) -> Vec<crate::tools::ToolRef> {
    let Ok(rows) = store::list_servers(&crate::state::state(app).db.lock()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for s in rows.into_iter().filter(|s| s.enabled) {
        for t in &s.tool_cache {
            out.push(crate::tools::mcp_tool::make(&s.id, &s.name, t));
        }
    }
    out
}
