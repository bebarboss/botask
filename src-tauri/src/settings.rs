//! App settings, stored as one JSON value in `kv['settings']`. The virtual key is NOT here —
//! it lives in Windows Credential Manager only.

use ask_core::vscode::ModelInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const APP_NAME: &str = "BotAsk";
pub const KEY_SERVICE: &str = "BotAsk/LiteLLM Gateway";
pub const KEY_USER: &str = "virtual-key";
/// bump when `Settings::migrate` gains a step
pub const SETTINGS_REV: u32 = 2;

pub fn credentials() -> ask_core::credentials::Credentials {
    ask_core::credentials::Credentials::new(KEY_SERVICE, KEY_USER)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VisionCheck {
    pub ok: bool,
    /// unix ms
    pub checked_at: i64,
    /// why not (the gateway's error), or "error ระหว่างใช้งาน"
    pub detail: String,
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
    /// the gateway key's tokens-per-minute limit (0 = no limit)
    pub tpm_limit: u64,
    /// hold a request when it would take the last minute above this % of `tpm_limit`
    pub tpm_threshold_pct: u8,
    /// agent rounds (model calls) per task before it stops with a checkpoint
    pub max_rounds: usize,
    /// per model: does it accept an image? (tested with an 8×8 PNG; cleared when the key changes)
    pub vision_checks: BTreeMap<String, VisionCheck>,
    /// "ไว้ทีหลัง" on the Typhoon OCR offer
    pub ocr_offer_dismissed: bool,
    /// settings format revision, for one-time migrations of changed defaults
    #[serde(default)]
    pub settings_rev: u32,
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
    /// hosts allowed for remote MCP HTTP (empty = HTTP MCP disabled)
    pub mcp_http_allowlist: Vec<String>,
    /// saved RDP targets (passwords in Credential Manager)
    pub rdp_hosts: Vec<RdpHost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RdpHost {
    pub host: String,
    pub username: String,
    pub domain: String,
    pub label: String,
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
            context_budget: 32_000,
            tpm_limit: 50_000,
            tpm_threshold_pct: 90,
            max_rounds: 40,
            vision_checks: BTreeMap::new(),
            ocr_offer_dismissed: false,
            settings_rev: SETTINGS_REV,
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
            mcp_http_allowlist: vec![],
            rdp_hosts: vec![],
        }
    }
}

impl Settings {
    pub fn load(conn: &rusqlite::Connection) -> Self {
        let mut s: Self = crate::db::kv_get(conn, "settings").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        s.migrate();
        s
    }

    /// One-time moves of defaults that changed, without overriding values the user picked.
    fn migrate(&mut self) {
        if self.settings_rev < 2 {
            // v0.1.5 shipped 48k as the default; with a 50k tokens-per-minute key that leaves
            // no room for the answer, so the new default is 32k
            if self.context_budget == 48_000 {
                self.context_budget = 32_000;
            }
            self.settings_rev = 2;
        }
    }

    pub fn save(&self, conn: &rusqlite::Connection) -> ask_core::AppResult<()> {
        crate::db::kv_set(conn, "settings", &serde_json::to_string(self)?)
    }

    #[cfg(test)]
    pub fn from_json(s: &str) -> Self {
        let mut v: Self = serde_json::from_str(s).unwrap();
        v.migrate();
        v
    }

    pub fn model_info(&self, id: &str) -> ModelInfo {
        let mut m = self.models.iter().find(|m| m.id == id).cloned().unwrap_or_else(|| {
            let mut m = ModelInfo::named(id);
            m.vision = self.vision;
            m.tool_calling = self.tool_calling;
            m
        });
        // a tested answer wins over what VS Code's file or the defaults claim
        if let Some(c) = self.vision_checks.get(id) {
            m.vision = c.ok;
        }
        m
    }

    /// Record a vision result for a model (test or a failure during use).
    pub fn set_vision(&mut self, id: &str, ok: bool, detail: &str) {
        self.vision_checks.insert(id.to_string(), VisionCheck { ok, checked_at: crate::db::now(), detail: detail.to_string() });
        if let Some(m) = self.models.iter_mut().find(|m| m.id == id) {
            m.vision = ok;
        }
        if self.default_model == id {
            self.vision = ok;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_context_budget_moves_to_32k() {
        let s = Settings::from_json(r#"{"contextBudget":48000}"#);
        assert_eq!(s.context_budget, 32_000);
        assert_eq!(s.settings_rev, SETTINGS_REV);
        assert_eq!(s.tpm_limit, 50_000);
        assert_eq!(s.tpm_threshold_pct, 90);
    }

    #[test]
    fn a_budget_the_user_picked_is_kept() {
        let s = Settings::from_json(r#"{"contextBudget":64000}"#);
        assert_eq!(s.context_budget, 64_000);
        // already migrated: 48k chosen on purpose afterwards stays
        let s = Settings::from_json(&format!(r#"{{"contextBudget":48000,"settingsRev":{SETTINGS_REV}}}"#));
        assert_eq!(s.context_budget, 48_000);
    }
}
