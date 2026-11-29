//! Commands for the setup wizard and the Gateway section of Settings.

use crate::settings::{credentials, Settings};
use crate::state::state;
use ask_core::gateway::{validate_base, Gateway};
use ask_core::vscode::ModelInfo;
use ask_core::{AppError, AppResult};
use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub has_key: bool,
    pub last4: Option<String>,
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    state(&app).settings()
}

#[tauri::command]
pub fn key_status() -> KeyStatus {
    let (has_key, last4) = credentials().status();
    KeyStatus { has_key, last4 }
}

#[tauri::command]
pub fn set_gateway_url(app: AppHandle, url: String) -> AppResult<Settings> {
    let base = validate_base(&url)?;
    state(&app).update_settings(|s| s.gateway_url = base)
}

/// The key goes straight to Credential Manager; only the last 4 chars come back.
#[tauri::command]
pub fn set_key(key: String) -> AppResult<KeyStatus> {
    credentials().set(&key)?;
    Ok(key_status())
}

#[tauri::command]
pub fn delete_key() -> AppResult<KeyStatus> {
    credentials().delete()?;
    Ok(key_status())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    pub ids: Vec<String>,
    pub ms: u128,
}

#[tauri::command]
pub async fn list_models(app: AppHandle) -> AppResult<ModelList> {
    let gw = state(&app).gateway()?;
    let (ms, ids) = gw.ping().await?;
    Ok(ModelList { ids, ms })
}

/// Import from VS Code's chatLanguageModels.json (path chosen by the user, or found automatically).
#[tauri::command]
pub fn import_vscode_models(app: AppHandle, path: Option<String>) -> AppResult<Vec<ModelInfo>> {
    let path = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => ask_core::paths::vscode_model_files()
            .into_iter()
            .next()
            .ok_or_else(|| AppError::new("vscode_none", "ไม่พบไฟล์ chatLanguageModels.json ของ VS Code — เลือกไฟล์เอง"))?,
    };
    let models = ask_core::vscode::import_models(&path)?;
    let st = state(&app);
    st.update_settings(|s| {
        for m in &models {
            if let Some(x) = s.models.iter_mut().find(|x| x.id == m.id) {
                *x = m.clone();
            } else {
                s.models.push(m.clone());
            }
        }
    })?;
    Ok(models)
}

#[tauri::command]
pub fn set_default_model(app: AppHandle, model: String) -> AppResult<Settings> {
    if model.trim().is_empty() {
        return Err(AppError::new("model", "เลือกโมเดลก่อน"));
    }
    state(&app).update_settings(|s| {
        if !s.models.iter().any(|m| m.id == model) {
            s.models.push(ModelInfo::named(&model));
        }
        s.default_model = model;
    })
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TestRow {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub rows: Vec<TestRow>,
    pub tool_calling: bool,
    pub vision: bool,
    pub connected: bool,
}

fn row(id: &str, label: &str, ok: bool, detail: impl Into<String>) -> TestRow {
    TestRow { id: id.into(), label: label.into(), ok, detail: detail.into() }
}

/// Connection (ms) → key → tool calling → vision. Saves the capability flags.
#[tauri::command]
pub async fn test_gateway(app: AppHandle) -> AppResult<TestReport> {
    let st = state(&app);
    let s = st.settings();
    let mut rows = Vec::new();
    let url = s.gateway_url.clone();
    if url.is_empty() {
        return Err(AppError::new("no_gateway", "ยังไม่ได้ตั้ง Gateway URL"));
    }
    let key = credentials().get()?.unwrap_or_default();
    let gw = Gateway::new(&url, &key);

    // 1. reachability (any HTTP answer counts as reachable)
    let t = std::time::Instant::now();
    let probe = gw.list_models().await;
    let ms = t.elapsed().as_millis();
    let reachable = !matches!(&probe, Err(e) if e.code == "unreachable" || e.code == "http_timeout");
    rows.push(row("connect", "เชื่อมต่อ gateway", reachable, if reachable { format!("{ms} ms") } else { "ต่อไม่ได้".into() }));
    let key_ok = probe.is_ok();
    let key_detail = match &probe {
        Ok(_) => String::new(),
        Err(e) if key.is_empty() => {
            let _ = e;
            "ยังไม่ได้ใส่ key".into()
        }
        Err(e) => e.message.clone(),
    };
    rows.push(row("key", "Virtual key ใช้ได้", key_ok, key_detail));

    let model = s.default_model.clone();
    let (mut tools, mut vision) = (false, false);
    if key_ok && !model.is_empty() {
        match gw.test_tool_calling(&model).await {
            Ok(ok) => {
                tools = ok;
                rows.push(row("tools", "Tool calling", ok, if ok { "บอทสั่งงานเครื่องได้" } else { "โมเดลไม่เรียก tool — บอทจะใช้เครื่องมือไม่ได้" }));
            }
            Err(e) => rows.push(row("tools", "Tool calling", false, e.message)),
        }
        match gw.test_vision(&model).await {
            Ok(ok) => {
                vision = ok;
                rows.push(row("vision", "อ่านรูปภาพ (vision)", ok, if ok { "รองรับ" } else { "ไม่รองรับ · ใช้โหมดข้อความแทน" }));
            }
            Err(e) => rows.push(row("vision", "อ่านรูปภาพ (vision)", false, format!("ไม่รองรับ · ใช้โหมดข้อความแทน ({})", e.message))),
        }
    } else {
        rows.push(row("tools", "Tool calling", false, "ข้าม — ต้องเชื่อมต่อและเลือกโมเดลก่อน"));
        rows.push(row("vision", "อ่านรูปภาพ (vision)", false, "ข้าม"));
    }
    st.update_settings(|s| {
        s.tool_calling = tools;
        s.vision = vision;
        let id = s.default_model.clone();
        if let Some(m) = s.models.iter_mut().find(|m| m.id == id) {
            m.tool_calling = tools;
            m.vision = vision;
        }
    })?;
    Ok(TestReport { rows, tool_calling: tools, vision, connected: key_ok })
}

#[tauri::command]
pub fn finish_setup(app: AppHandle) -> AppResult<Settings> {
    let st = state(&app);
    let s = st.settings();
    if s.gateway_url.is_empty() || s.default_model.is_empty() || !credentials().status().0 {
        return Err(AppError::new("setup", "ต้องตั้ง Gateway URL, Virtual key และโมเดลให้ครบก่อน"));
    }
    let out = st.update_settings(|s| s.setup_done = true)?;
    crate::bots::ensure_main_bot(&app)?;
    Ok(out)
}

#[tauri::command]
pub async fn key_budget(app: AppHandle) -> AppResult<Option<ask_core::gateway::KeyInfo>> {
    let gw = state(&app).gateway()?;
    gw.key_info().await
}
