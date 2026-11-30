//! Every tool implements one trait (`Tool`): name, JSON schema, risk, execute.
//! Tools are registered in one registry; each bot only sees the groups it has enabled
//! (and never a tool whose permission is `deny`).

pub mod analyze;
pub mod browser;
#[cfg(windows)]
pub mod desktop;
pub mod data;
pub mod docread;
pub mod docs;
pub mod family;
pub mod fs;
pub mod handoff;
pub mod condense;
pub mod sandbox;
pub mod select;
pub mod shell;
pub mod todo;

use crate::bots::{Bot, Mode};
use crate::settings::Settings;
use ask_core::{AppError, AppResult, CancellationToken};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::AppHandle;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// reads only — default auto
    Read,
    /// changes something on this machine — default ask
    Write,
    /// sends / posts / buys / deletes / leaves the machine — always ask
    External,
}

impl Risk {
    pub fn default_mode(self) -> Mode {
        match self {
            Risk::Read => Mode::Auto,
            Risk::Write | Risk::External => Mode::Ask,
        }
    }
}

/// Tool groups the user turns on per bot ("เครื่องมือที่ใช้ได้").
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// always available (todo, handoff)
    Core,
    Browser,
    Docs,
    Files,
    Terminal,
    Code,
    Desktop,
}

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::Core => "core",
            Group::Browser => "browser",
            Group::Docs => "docs",
            Group::Files => "files",
            Group::Terminal => "terminal",
            Group::Code => "code",
            Group::Desktop => "desktop",
        }
    }
}

/// What the approval card shows for this call.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preview {
    #[default]
    None,
    /// a file change: unified diff lines
    Diff { path: String, lines: Vec<DiffLine>, added: usize, removed: usize },
    /// a message the user may edit before allowing (`field` = the argument to replace)
    Text { field: String, label: String, value: String },
    /// a shell command
    Command { command: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffLine {
    /// "ctx" | "add" | "del" | "hunk"
    pub t: &'static str,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

/// Per-call assessment (may raise the risk: e.g. clicking a "ส่ง" button is External).
#[derive(Debug, Clone, Default)]
pub struct Assessment {
    pub risk: Option<Risk>,
    /// ask even when auto review is off / mode is auto (e.g. a site outside the allowlist)
    pub must_ask: bool,
    /// short Thai title for the approval card ("ตอบคอมเมนต์", "แก้ไฟล์")
    pub title: String,
    /// context line for the card
    pub context: String,
    pub preview: Preview,
    /// the call will fail anyway (bad path, deny list …) — skip the approval card
    pub will_fail: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ToolOutput {
    pub text: String,
    /// shown in the chat (file card, …)
    pub meta: Option<Value>,
    /// data: URL of an image to show the model (vision only)
    pub image: Option<String>,
    /// file paths this call changed (for "ไฟล์ที่เปลี่ยนในงานนี้")
    pub changed: Vec<String>,
}

impl ToolOutput {
    pub fn text(t: impl Into<String>) -> Self {
        Self { text: t.into(), ..Default::default() }
    }
}

/// Everything a tool may use while it runs.
#[derive(Clone)]
pub struct ToolCtx {
    pub app: AppHandle,
    pub chat_id: String,
    pub task_id: String,
    pub bot: Bot,
    /// the chat's project folder (code tasks)
    pub workspace: Option<PathBuf>,
    pub settings: Settings,
    pub cancel: CancellationToken,
    pub vision: bool,
    /// group chat members (for handoff)
    pub members: Vec<Bot>,
    /// (bot id, message) queued by `handoff`
    pub handoffs: crate::agent::Handoffs,
    /// files the user attached in this chat (readable even outside the allowed folders)
    pub attachments: Vec<PathBuf>,
    /// tool groups whose definitions are sent this task (`load_tools` adds more)
    pub active_groups: select::ActiveGroups,
}

impl ToolCtx {
    /// Folders the bot may touch: settings + the chat workspace.
    pub fn allowed_roots(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.settings.allowed_folders.iter().map(PathBuf::from).collect();
        if let Some(w) = &self.workspace {
            v.push(w.clone());
        }
        v
    }

    /// Like `resolve`, but also lets read-only tools open files the user attached in this chat.
    pub fn resolve_read(&self, p: &str) -> AppResult<PathBuf> {
        match self.resolve(p) {
            Ok(x) => Ok(x),
            Err(e) => {
                let raw = p.trim().trim_matches('"');
                match dunce::canonicalize(raw) {
                    Ok(c) if self.attachments.iter().any(|a| a.to_string_lossy().eq_ignore_ascii_case(&c.to_string_lossy())) => Ok(c),
                    _ => Err(e),
                }
            }
        }
    }

    /// Resolve a path argument (relative → workspace or first allowed folder) inside the sandbox.
    pub fn resolve(&self, p: &str) -> AppResult<PathBuf> {
        let base = self.workspace.clone().or_else(|| self.settings.allowed_folders.first().map(PathBuf::from));
        sandbox::resolve(p, base.as_deref(), &self.allowed_roots())
    }
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> String;
    /// JSON schema of the arguments
    fn schema(&self) -> Value;
    fn risk(&self) -> Risk;
    fn group(&self) -> Group;
    /// hide the tool in this context (e.g. DocAsk not installed, no vision)
    fn available(&self, _ctx: &ToolCtx) -> bool {
        true
    }
    /// one-line Thai label for the step list
    fn title(&self, args: &Value) -> String {
        let first = args
            .as_object()
            .and_then(|o| o.values().find_map(|v| v.as_str()))
            .map(|s| s.chars().take(80).collect::<String>())
            .unwrap_or_default();
        if first.is_empty() {
            self.name().to_string()
        } else {
            format!("{} {}", self.name(), first)
        }
    }
    async fn assess(&self, _ctx: &ToolCtx, _args: &Value) -> Assessment {
        Assessment::default()
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput>;
}

pub type ToolRef = Arc<dyn Tool>;

pub fn registry() -> Vec<ToolRef> {
    #[allow(unused_mut)]
    let mut v: Vec<ToolRef> = vec![
        Arc::new(todo::Todo),
        Arc::new(handoff::Handoff),
        Arc::new(select::LoadTools),
        Arc::new(fs::Read),
        Arc::new(data::InspectFile),
        Arc::new(data::ReadColumns),
        Arc::new(data::ReadRows),
        Arc::new(data::ReadPages),
        Arc::new(data::ViewPage),
        Arc::new(analyze::TableQuery),
        Arc::new(analyze::SummarizeRows),
        Arc::new(fs::List),
        Arc::new(fs::Write),
        Arc::new(fs::Edit),
        Arc::new(fs::Glob),
        Arc::new(fs::Grep),
        Arc::new(shell::PowerShell),
        Arc::new(docs::CreateCsv),
        Arc::new(docs::CreateXlsx),
        Arc::new(docs::CreateDocx),
        Arc::new(docs::CreatePdf),
        Arc::new(family::OpenFile),
        Arc::new(family::DocaskServices),
        Arc::new(family::DocaskSearch),
        Arc::new(family::DocaskAsk),
        Arc::new(family::IncaskOpenTickets),
        Arc::new(family::IncaskReadExport),
        Arc::new(browser::BrowserOpen),
        Arc::new(browser::Navigate),
        Arc::new(browser::Snapshot),
        Arc::new(browser::Click),
        Arc::new(browser::TypeText),
        Arc::new(browser::Press),
        Arc::new(browser::Scroll),
        Arc::new(browser::SelectOption),
        Arc::new(browser::GetText),
        Arc::new(browser::WaitFor),
        Arc::new(browser::Tabs),
        Arc::new(browser::Back),
    ];
    #[cfg(windows)]
    v.extend([
        Arc::new(desktop::ListWindows) as ToolRef,
        Arc::new(desktop::WindowSnapshot),
        Arc::new(desktop::UiAction),
        Arc::new(desktop::SendKeys),
        Arc::new(desktop::OcrWindow),
        Arc::new(desktop::ClickText),
        Arc::new(desktop::Screenshot),
    ]);
    v
}

/// The tools this bot may see in this context.
pub fn tools_for(ctx: &ToolCtx) -> Vec<ToolRef> {
    registry()
        .into_iter()
        .filter(|t| t.group() == Group::Core || ctx.bot.tools.iter().any(|g| g == t.group().key()))
        .filter(|t| ctx.bot.mode_for(t.name(), t.risk(), t.group()) != Mode::Deny)
        .filter(|t| t.available(ctx))
        .collect()
}

#[derive(Serialize)]
pub struct ToolInfo {
    pub name: &'static str,
    pub group: Group,
    pub risk: Risk,
    pub description: String,
}

/// For the permissions UI.
#[tauri::command]
pub fn list_tools() -> Vec<ToolInfo> {
    registry().iter().map(|t| ToolInfo { name: t.name(), group: t.group(), risk: t.risk(), description: t.description() }).collect()
}

/// Tool definitions for the request. Descriptions are trimmed: they are re-sent every round.
pub fn openai_specs(tools: &[ToolRef]) -> Vec<Value> {
    tools
        .iter()
        .map(|t| {
            let mut params = t.schema();
            trim_property_descriptions(&mut params);
            json!({"type":"function","function":{"name":t.name(),"description":select::trim_description(&t.description(), 260),"parameters":params}})
        })
        .collect()
}

pub(crate) fn trim_property_descriptions(v: &mut Value) {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(d)) = o.get_mut("description") {
                *d = select::trim_description(d, 90);
            }
            for (_, x) in o.iter_mut() {
                trim_property_descriptions(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(trim_property_descriptions),
        _ => {}
    }
}

// ---------------------------------------------------------------- argument helpers

pub fn arg_str(args: &Value, k: &str) -> AppResult<String> {
    args.get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| AppError::new("bad_args", format!("ต้องระบุ `{k}` (ข้อความ)")))
}

pub fn opt_str(args: &Value, k: &str) -> Option<String> {
    args.get(k).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

pub fn opt_u64(args: &Value, k: &str) -> Option<u64> {
    args.get(k).and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
}

pub fn opt_bool(args: &Value, k: &str) -> Option<bool> {
    args.get(k).and_then(Value::as_bool)
}
