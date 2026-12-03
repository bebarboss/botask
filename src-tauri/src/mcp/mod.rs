//! MCP plugin client (M15): stdio on this machine; HTTP only when the host is in the allowlist.
//! Secrets for env vars live in Credential Manager — never in SQLite or logs.

mod client;
mod store;

pub use client::{call_tool, drop_server_all, refresh_tools, tools_from_cache};
pub use store::{
    cached_tool_infos, delete_server, ensure_schema, get_server, list_servers, save_server, set_enabled, set_secret, CachedTool, McpServer,
    McpTransport,
};

use ask_core::{AppError, AppResult};
use tauri::AppHandle;

/// Host of an HTTP MCP URL must be in `settings.mcp_http_allowlist` (exact or parent domain).
pub fn http_host_allowed(url: &str, allowlist: &[String]) -> AppResult<String> {
    let u = url::Url::parse(url.trim()).map_err(|_| AppError::new("mcp_url", "URL ของ MCP ไม่ถูกต้อง"))?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return Err(AppError::new("mcp_url", "MCP HTTP รองรับเฉพาะ http/https"));
    }
    let host = u.host_str().ok_or_else(|| AppError::new("mcp_url", "URL ไม่มี host"))?.to_lowercase();
    if allowlist.is_empty() {
        return Err(AppError::new(
            "mcp_http_blocked",
            "MCP แบบ HTTP ปิดเป็นค่าเริ่มต้น — ใส่โดเมนใน allowlist ที่หน้า Connect ก่อน (ออกนอก gateway)",
        ));
    }
    let ok = allowlist.iter().any(|d| {
        let d = d.trim().to_lowercase();
        !d.is_empty() && (host == d || host.ends_with(&format!(".{d}")))
    });
    if !ok {
        return Err(AppError::new(
            "mcp_http_blocked",
            format!("โดเมน `{host}` ไม่อยู่ใน allowlist ของ MCP HTTP"),
        ));
    }
    Ok(host)
}

/// Local tool name: `mcp_<server>_<tool>` with only [A-Za-z0-9_].
pub fn local_tool_name(server_id: &str, remote: &str) -> String {
    let sid = sanitize_id(server_id);
    let tool = sanitize_id(remote);
    let mut name = format!("mcp_{sid}_{tool}");
    if name.len() > 64 {
        name = name.chars().take(64).collect();
    }
    name
}

pub fn sanitize_id(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "x".into()
    } else {
        out
    }
}

#[tauri::command]
pub fn mcp_list(app: AppHandle) -> AppResult<Vec<serde_json::Value>> {
    let st = crate::state::state(&app);
    let rows = list_servers(&st.db.lock())?;
    Ok(rows.into_iter().map(|s| s.to_json()).collect())
}

#[tauri::command]
pub async fn mcp_save(app: AppHandle, server: serde_json::Value, secrets: Option<serde_json::Value>) -> AppResult<serde_json::Value> {
    let mut s = McpServer::from_json(&server)?;
    let st = crate::state::state(&app);
    {
        let conn = st.db.lock();
        if s.transport == McpTransport::Http {
            let allow = &st.settings.read().mcp_http_allowlist;
            let _ = http_host_allowed(&s.url, allow)?;
        }
        if s.id.is_empty() {
            s.id = uuid::Uuid::new_v4().to_string();
            s.created_at = crate::db::now();
        }
        save_server(&conn, &s)?;
    }
    if let Some(serde_json::Value::Object(map)) = secrets {
        for (k, v) in map {
            if let Some(val) = v.as_str().filter(|x| !x.is_empty()) {
                set_secret(&s.id, &k, Some(val))?;
                if !s.env_keys.iter().any(|e| e == &k) {
                    s.env_keys.push(k);
                }
            }
        }
        let conn = st.db.lock();
        save_server(&conn, &s)?;
    }
    Ok(s.to_json())
}

#[tauri::command]
pub fn mcp_delete(app: AppHandle, id: String) -> AppResult<()> {
    client::drop_server(&id);
    let st = crate::state::state(&app);
    let conn = st.db.lock();
    if let Ok(s) = get_server(&conn, &id) {
        for k in &s.env_keys {
            let _ = store::set_secret(&id, k, None);
        }
    }
    delete_server(&conn, &id)?;
    Ok(())
}

#[tauri::command]
pub fn mcp_set_enabled(app: AppHandle, id: String, enabled: bool) -> AppResult<()> {
    let st = crate::state::state(&app);
    set_enabled(&st.db.lock(), &id, enabled)?;
    if !enabled {
        client::drop_server(&id);
    }
    Ok(())
}

#[tauri::command]
pub async fn mcp_test(app: AppHandle, id: String) -> AppResult<serde_json::Value> {
    let tools = refresh_tools(&app, &id).await?;
    Ok(serde_json::json!({
        "ok": true,
        "tools": tools.iter().map(|t| serde_json::json!({
            "name": t.name,
            "remoteName": t.remote_name,
            "description": t.description,
        })).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
pub fn mcp_set_http_allowlist(app: AppHandle, domains: Vec<String>) -> AppResult<crate::settings::Settings> {
    let st = crate::state::state(&app);
    let mut s = st.settings();
    s.mcp_http_allowlist = domains
        .into_iter()
        .map(|d| d.trim().to_lowercase().replace(['/', '\\'], ""))
        .filter(|d| !d.is_empty())
        .collect();
    st.update_settings(|cur| cur.mcp_http_allowlist = s.mcp_http_allowlist.clone())?;
    Ok(st.settings())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_tool_names() {
        assert_eq!(local_tool_name("Git Hub!", "list-repos"), "mcp_git_hub_list_repos");
        assert_eq!(sanitize_id("@@@"), "x");
    }

    #[test]
    fn http_allowlist_gates_remote() {
        assert!(http_host_allowed("https://mcp.example.com/v1", &[]).is_err());
        assert!(http_host_allowed("https://mcp.example.com/v1", &["other.com".into()]).is_err());
        assert_eq!(http_host_allowed("https://mcp.example.com/v1", &["example.com".into()]).unwrap(), "mcp.example.com");
        assert_eq!(http_host_allowed("https://example.com/mcp", &["example.com".into()]).unwrap(), "example.com");
    }
}
