//! Alternate agent backends (OpenBot-style): Cursor Agent (ACP) and Claude Code (print).
//! Default remains the organisation LiteLLM gateway. CLI providers own their own tools —
//! BotAsk's `approval::gate` / tool registry do not wrap the child's tool loop.

mod claude;
mod cli;
mod cursor;
pub mod cursor_setup;
mod run;

pub use cli::{discover, ProviderKind, ProviderStatus};
pub use run::run_provider_task;

use ask_core::{AppError, AppResult};
use serde::Serialize;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvidersStatus {
    pub cursor: ProviderStatus,
    pub claude: ProviderStatus,
}

#[tauri::command]
pub fn providers_status(app: AppHandle) -> ProvidersStatus {
    let cursor = match cursor_setup::resolve_cursor(&app) {
        Some(b) => ProviderStatus {
            id: "cursor".into(),
            label: ProviderKind::Cursor.label().into(),
            found: true,
            path: Some(b.path.display().to_string()),
            detail: "พบ CLI".into(),
        },
        None => discover(ProviderKind::Cursor),
    };
    ProvidersStatus {
        cursor,
        claude: discover(ProviderKind::Claude),
    }
}

pub fn parse_kind(s: &str) -> ProviderKind {
    match s.trim().to_ascii_lowercase().as_str() {
        "cursor" => ProviderKind::Cursor,
        "claude" => ProviderKind::Claude,
        _ => ProviderKind::Gateway,
    }
}

pub fn validate_kind(s: &str) -> AppResult<()> {
    match s.trim().to_ascii_lowercase().as_str() {
        "" | "gateway" | "cursor" | "claude" => Ok(()),
        other => Err(AppError::new("provider", format!("ไม่รู้จัก provider `{other}` (gateway | cursor | claude)"))),
    }
}

/// Build a plain-text transcript the CLI providers can consume.
pub fn transcript(system: &str, messages: &[(String, String)]) -> String {
    let mut out = String::new();
    if !system.trim().is_empty() {
        out.push_str("## System\n");
        out.push_str(system.trim());
        out.push_str("\n\n");
    }
    for (role, content) in messages {
        let label = match role.as_str() {
            "user" => "User",
            "assistant" => "Assistant",
            other => other,
        };
        out.push_str("## ");
        out.push_str(label);
        out.push('\n');
        out.push_str(content.trim());
        out.push_str("\n\n");
    }
    out.push_str("## Assistant\n");
    out
}
