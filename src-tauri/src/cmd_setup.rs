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
    let url = url.trim();
    // Empty is allowed — first-run / Cursor|Claude users can fill gateway later in Settings.
    if url.is_empty() {
        return state(&app).update_settings(|s| s.gateway_url = String::new());
    }
    let base = validate_base(url)?;
    state(&app).update_settings(|s| s.gateway_url = base)
}

/// The key goes straight to Credential Manager; only the last 4 chars come back.
/// A new key may reach other models: the cached vision results are cleared and re-checked.
#[tauri::command]
pub fn set_key(app: AppHandle, key: String) -> AppResult<KeyStatus> {
    credentials().set(&key)?;
    state(&app).update_settings(|s| s.vision_checks.clear())?;
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = check_vision_all(&a).await;
    });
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
        // every model on the list, one at a time (8×8 image, 1 token each)
        match check_vision_all(&app).await {
            Ok(report) => {
                vision = report.models.iter().any(|m| m.id == model && m.ok);
                let n_ok = report.models.iter().filter(|m| m.ok).count();
                let detail = if vision { format!("รองรับ · อ่านรูปได้ {n_ok} จาก {} โมเดล", report.models.len()) } else { format!("โมเดลนี้ไม่รองรับ · อ่านรูปได้ {n_ok} จาก {} โมเดล", report.models.len()) };
                rows.push(row("vision", "อ่านรูปภาพ (vision)", vision, detail));
            }
            Err(e) => rows.push(row("vision", "อ่านรูปภาพ (vision)", false, format!("ตรวจไม่ได้: {}", e.message))),
        }
    } else {
        rows.push(row("tools", "Tool calling", false, "ข้าม — ต้องเชื่อมต่อและเลือกโมเดลก่อน"));
        rows.push(row("vision", "อ่านรูปภาพ (vision)", false, "ข้าม"));
    }
    st.update_settings(|s| {
        s.tool_calling = tools;
        let id = s.default_model.clone();
        if let Some(m) = s.models.iter_mut().find(|m| m.id == id) {
            m.tool_calling = tools;
        }
    })?;
    Ok(TestReport { rows, tool_calling: tools, vision, connected: key_ok })
}

#[tauri::command]
pub fn finish_setup(app: AppHandle) -> AppResult<Settings> {
    // Gateway / key / model optional on first run — configure in Settings or use Cursor|Claude.
    let st = state(&app);
    let out = st.update_settings(|s| s.setup_done = true)?;
    crate::bots::ensure_main_bot(&app)?;
    Ok(out)
}

#[tauri::command]
pub async fn key_budget(app: AppHandle) -> AppResult<Option<ask_core::gateway::KeyInfo>> {
    let gw = state(&app).gateway()?;
    gw.key_info().await
}

// ---------------------------------------------------------------- vision check (every model)

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VisionRow {
    pub id: String,
    pub ok: bool,
    pub detail: String,
    pub checked_at: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VisionReport {
    pub models: Vec<VisionRow>,
    /// no model reads images
    pub none: bool,
    pub ocr_installed: bool,
    pub ocr_offer_dismissed: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct VisionProgress {
    done: usize,
    total: usize,
    model: String,
    finished: bool,
}

fn vision_report(app: &AppHandle) -> VisionReport {
    let s = state(app).settings();
    let models: Vec<VisionRow> = s.vision_checks.iter().map(|(id, c)| VisionRow { id: id.clone(), ok: c.ok, detail: c.detail.clone(), checked_at: c.checked_at }).collect();
    VisionReport { none: !models.is_empty() && !models.iter().any(|m| m.ok), models, ocr_installed: crate::ocr::installed(app), ocr_offer_dismissed: s.ocr_offer_dismissed }
}

/// Send the 8×8 probe to every model (gateway list + known models), one at a time, through
/// the per-minute quota. Results are cached in settings; errors that say nothing about the
/// model (gateway down, key) abort without caching.
pub async fn check_vision_all(app: &AppHandle) -> AppResult<VisionReport> {
    static RUNNING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = RUNNING.lock().await;
    let st = state(app);
    let gw = st.gateway()?;
    let mut ids: Vec<String> = gw.list_models().await?;
    for m in st.settings().models {
        if !ids.contains(&m.id) {
            ids.push(m.id);
        }
    }
    let total = ids.len();
    for (i, id) in ids.iter().enumerate() {
        crate::state::emit(app, "vision-check", VisionProgress { done: i, total, model: id.clone(), finished: false });
        let res = crate::llm::complete_quiet(app, &crate::llm::CallInfo::new("test"), &gw, &ask_core::gateway::vision_probe(id)).await;
        let (ok, detail) = ask_core::gateway::vision_verdict(res)?;
        st.update_settings(|s| s.set_vision(id, ok, &detail))?;
    }
    crate::state::emit(app, "vision-check", VisionProgress { done: total, total, model: String::new(), finished: true });
    Ok(vision_report(app))
}

#[tauri::command]
pub async fn check_vision(app: AppHandle) -> AppResult<VisionReport> {
    check_vision_all(&app).await
}

#[tauri::command]
pub fn vision_status(app: AppHandle) -> VisionReport {
    vision_report(&app)
}

#[tauri::command]
pub fn dismiss_ocr_offer(app: AppHandle) -> AppResult<()> {
    state(&app).update_settings(|s| s.ocr_offer_dismissed = true)?;
    Ok(())
}
