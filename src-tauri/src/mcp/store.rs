//! SQLite registry + Credential Manager for MCP env secrets.

use super::local_tool_name;
use crate::tools::{Group, Risk, ToolInfo};
use ask_core::{AppError, AppResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;

const SECRET_SERVICE: &str = "BotAsk/MCP";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum McpTransport {
    Stdio,
    Http,
}

impl McpTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Http => "http",
        }
    }
    pub fn parse(s: &str) -> AppResult<Self> {
        match s.trim().to_lowercase().as_str() {
            "stdio" | "" => Ok(Self::Stdio),
            "http" => Ok(Self::Http),
            _ => Err(AppError::new("mcp_transport", "transport ต้องเป็น stdio หรือ http")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub transport: McpTransport,
    pub command: String,
    pub args: Vec<String>,
    pub cwd: String,
    /// env var names only — values in Credential Manager
    pub env_keys: Vec<String>,
    pub url: String,
    /// last successful list_tools cache for the permissions UI
    pub tool_cache: Vec<CachedTool>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CachedTool {
    pub name: String,
    pub remote_name: String,
    pub description: String,
    pub schema: Value,
}

impl McpServer {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "enabled": self.enabled,
            "transport": self.transport.as_str(),
            "command": self.command,
            "args": self.args,
            "cwd": self.cwd,
            "envKeys": self.env_keys,
            "url": self.url,
            "toolCache": self.tool_cache,
            "createdAt": self.created_at,
            "hasSecrets": self.env_keys.iter().any(|k| secret_status(&self.id, k).0),
        })
    }

    pub fn from_json(v: &Value) -> AppResult<Self> {
        let transport = McpTransport::parse(v.get("transport").and_then(|x| x.as_str()).unwrap_or("stdio"))?;
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if name.is_empty() {
            return Err(AppError::new("mcp_name", "ต้องใส่ชื่อปลั๊กอิน"));
        }
        let command = v.get("command").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        match transport {
            McpTransport::Stdio if command.is_empty() => {
                return Err(AppError::new("mcp_command", "stdio ต้องระบุคำสั่ง (command)"));
            }
            McpTransport::Http if url.is_empty() => {
                return Err(AppError::new("mcp_url", "http ต้องระบุ URL"));
            }
            _ => {}
        }
        let args = v
            .get("args")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let env_keys = v
            .get("envKeys")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let tool_cache = v
            .get("toolCache")
            .cloned()
            .and_then(|x| serde_json::from_value(x).ok())
            .unwrap_or_default();
        Ok(Self {
            id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            name,
            enabled: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
            transport,
            command,
            args,
            cwd: v.get("cwd").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
            env_keys,
            url,
            tool_cache,
            created_at: v.get("createdAt").and_then(|x| x.as_i64()).unwrap_or(0),
        })
    }
}

pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS mcp_servers (
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  enabled       INTEGER NOT NULL DEFAULT 1,
  transport     TEXT NOT NULL DEFAULT 'stdio',
  command       TEXT NOT NULL DEFAULT '',
  args_json     TEXT NOT NULL DEFAULT '[]',
  cwd           TEXT NOT NULL DEFAULT '',
  env_keys_json TEXT NOT NULL DEFAULT '[]',
  url           TEXT NOT NULL DEFAULT '',
  tool_cache    TEXT NOT NULL DEFAULT '[]',
  created_at    INTEGER NOT NULL
);
"#,
    )?;
    Ok(())
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<McpServer> {
    let transport = McpTransport::parse(&r.get::<_, String>(3)?).unwrap_or(McpTransport::Stdio);
    let args: Vec<String> = serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default();
    let env_keys: Vec<String> = serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default();
    let tool_cache: Vec<CachedTool> = serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default();
    Ok(McpServer {
        id: r.get(0)?,
        name: r.get(1)?,
        enabled: r.get::<_, i64>(2)? != 0,
        transport,
        command: r.get(4)?,
        args,
        cwd: r.get(6)?,
        env_keys,
        url: r.get(8)?,
        tool_cache,
        created_at: r.get(10)?,
    })
}

const COLS: &str = "id,name,enabled,transport,command,args_json,cwd,env_keys_json,url,tool_cache,created_at";

pub fn list_servers(conn: &Connection) -> AppResult<Vec<McpServer>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLS} FROM mcp_servers ORDER BY created_at ASC"))?;
    let v = stmt.query_map([], row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

pub fn get_server(conn: &Connection, id: &str) -> AppResult<McpServer> {
    conn.query_row(&format!("SELECT {COLS} FROM mcp_servers WHERE id=?1"), [id], row)
        .map_err(|_| AppError::new("not_found", "ไม่พบปลั๊กอิน MCP"))
}

pub fn save_server(conn: &Connection, s: &McpServer) -> AppResult<()> {
    conn.execute(
        "INSERT INTO mcp_servers(id,name,enabled,transport,command,args_json,cwd,env_keys_json,url,tool_cache,created_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
         ON CONFLICT(id) DO UPDATE SET
           name=excluded.name, enabled=excluded.enabled, transport=excluded.transport,
           command=excluded.command, args_json=excluded.args_json, cwd=excluded.cwd,
           env_keys_json=excluded.env_keys_json, url=excluded.url, tool_cache=excluded.tool_cache",
        params![
            s.id,
            s.name,
            s.enabled as i64,
            s.transport.as_str(),
            s.command,
            serde_json::to_string(&s.args).unwrap_or_else(|_| "[]".into()),
            s.cwd,
            serde_json::to_string(&s.env_keys).unwrap_or_else(|_| "[]".into()),
            s.url,
            serde_json::to_string(&s.tool_cache).unwrap_or_else(|_| "[]".into()),
            s.created_at,
        ],
    )?;
    Ok(())
}

pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> AppResult<()> {
    let n = conn.execute("UPDATE mcp_servers SET enabled=?1 WHERE id=?2", params![enabled as i64, id])?;
    if n == 0 {
        return Err(AppError::new("not_found", "ไม่พบปลั๊กอิน MCP"));
    }
    Ok(())
}

pub fn delete_server(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM mcp_servers WHERE id=?1", [id])?;
    Ok(())
}

pub fn update_tool_cache(conn: &Connection, id: &str, tools: &[CachedTool]) -> AppResult<()> {
    conn.execute(
        "UPDATE mcp_servers SET tool_cache=?1 WHERE id=?2",
        params![serde_json::to_string(tools).unwrap_or_else(|_| "[]".into()), id],
    )?;
    Ok(())
}

fn secret_user(server_id: &str, key: &str) -> String {
    format!("{server_id}/{key}")
}

pub fn set_secret(server_id: &str, key: &str, value: Option<&str>) -> AppResult<()> {
    let key = key.trim();
    if key.is_empty() || key.chars().any(|c| !(c.is_ascii_alphanumeric() || c == '_')) {
        return Err(AppError::new("mcp_env", "ชื่อตัวแปร env ไม่ถูกต้อง"));
    }
    let cred = ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(server_id, key));
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => cred.set_raw(v),
        None => {
            let _ = cred.delete();
            Ok(())
        }
    }
}

pub fn get_secret(server_id: &str, key: &str) -> AppResult<Option<String>> {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(server_id, key)).get()
}

pub fn secret_status(server_id: &str, key: &str) -> (bool, Option<String>) {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(server_id, key)).status()
}

pub fn load_env(server: &McpServer) -> AppResult<Vec<(String, String)>> {
    let mut out = Vec::new();
    for k in &server.env_keys {
        if let Some(v) = get_secret(&server.id, k)? {
            out.push((k.clone(), v));
        }
    }
    Ok(out)
}

pub fn redact_env_values(text: &str, env: &[(String, String)]) -> String {
    let mut out = ask_core::redact::redact_secret(text, None);
    for (_, v) in env {
        if v.len() >= 4 {
            out = out.replace(v, "••••");
        }
    }
    out
}

pub fn cached_tool_infos(app: &AppHandle) -> AppResult<Vec<ToolInfo>> {
    let st = crate::state::state(app);
    let rows = list_servers(&st.db.lock())?;
    let mut out = Vec::new();
    for s in rows.into_iter().filter(|s| s.enabled) {
        for t in &s.tool_cache {
            let name = if t.name.is_empty() {
                local_tool_name(&s.id, &t.remote_name)
            } else {
                t.name.clone()
            };
            out.push(ToolInfo {
                name,
                group: Group::Mcp,
                risk: Risk::Write,
                description: format!("[{}] {}", s.name, t.description),
            });
        }
    }
    Ok(out)
}

