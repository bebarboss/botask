//! App settings, stored as one JSON value in `kv['settings']`. The virtual key is NOT here —
//! it lives in Windows Credential Manager only.

use ask_core::vscode::ModelInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const APP_NAME: &str = "BotAsk";
pub const KEY_SERVICE: &str = "BotAsk/LiteLLM Gateway";
pub const KEY_USER: &str = "virtual-key";

pub fn credentials() -> ask_core::credentials::Credentials {
    ask_core::credentials::Credentials::new(KEY_SERVICE, KEY_USER)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSite {
    pub name: String,
    pub domains: Vec<String>,
    /// bot ids that may use this site
    pub bots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub setup_done: bool,
    pub gateway_url: String,
    pub default_model: String,
    /// models known to the app (from /v1/models and/or VS Code import)
    pub models: Vec<ModelInfo>,
    /// results of the last gateway test
    pub tool_calling: bool,
    pub vision: bool,
    /// stop a task once it used this many tokens (0 = unlimited)
    pub task_token_cap: u64,
    /// working context per round: history beyond this is summarised (0 = the model's full window).
    /// Every round re-sends the whole history, so a smaller budget makes long tasks much cheaper.
    pub context_budget: u64,
    pub allowed_folders: Vec<String>,
    pub deny_list: Vec<String>,
    pub shell_timeout_secs: u64,
    pub log_actions: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    /// ".docx" → app name (from the apps scan)
    pub open_with: BTreeMap<String, String>,
    pub web_sites: Vec<WebSite>,
    /// bots may only visit `web_sites` (others need approval)
    pub web_allowlist_only: bool,
    /// workspaces where "อนุญาตแก้ไฟล์ในโปรเจกต์นี้เสมอ" was chosen
    pub always_allow_edit_workspaces: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let docs = dirs::document_dir().map(|d| d.join("BotAsk").to_string_lossy().into_owned());
        let mut open_with = BTreeMap::new();
        open_with.insert(".docx".into(), "WordCraft".into());
        open_with.insert(".xlsx".into(), "GridCraft".into());
        open_with.insert(".pdf".into(), "PdfCraft".into());
        open_with.insert(".csv".into(), "GridCraft".into());
        Self {
            setup_done: false,
            gateway_url: String::new(),
            default_model: String::new(),
            models: vec![],
            tool_calling: true,
            vision: false,
            task_token_cap: 500_000,
            context_budget: 48_000,
            allowed_folders: docs.into_iter().collect(),
            deny_list: vec![
                "Format-Volume".into(),
                "Remove-Item -Recurse C:\\".into(),
                "shutdown".into(),
                "reg delete".into(),
            ],
            shell_timeout_secs: 120,
            log_actions: true,
            autostart: false,
            close_to_tray: true,
            open_with,
            web_sites: vec![],
            web_allowlist_only: true,
            always_allow_edit_workspaces: vec![],
        }
    }
}

impl Settings {
    pub fn load(conn: &rusqlite::Connection) -> Self {
        crate::db::kv_get(conn, "settings").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, conn: &rusqlite::Connection) -> ask_core::AppResult<()> {
        crate::db::kv_set(conn, "settings", &serde_json::to_string(self)?)
    }

    pub fn model_info(&self, id: &str) -> ModelInfo {
        self.models.iter().find(|m| m.id == id).cloned().unwrap_or_else(|| {
            let mut m = ModelInfo::named(id);
            m.vision = self.vision;
            m.tool_calling = self.tool_calling;
            m
        })
    }
}
