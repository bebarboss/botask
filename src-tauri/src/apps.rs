//! Apps on this machine (WordCraft, GridCraft, PdfCraft, …) and "open with".

use crate::state::state;
use ask_core::{AppError, AppResult};
use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub name: String,
    pub exe: Option<String>,
    pub found: bool,
    pub extra: serde_json::Value,
    pub scanned_at: i64,
}

pub fn list(app: &AppHandle) -> Vec<AppEntry> {
    let st = state(app);
    let conn = st.db.lock();
    let Ok(mut s) = conn.prepare("SELECT name, exe, found, extra, scanned_at FROM apps ORDER BY name") else { return vec![] };
    s.query_map([], |r| {
        Ok(AppEntry {
            name: r.get(0)?,
            exe: r.get(1)?,
            found: r.get::<_, i64>(2)? != 0,
            extra: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
            scanned_at: r.get(4)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn find(app: &AppHandle, name: &str) -> Option<AppEntry> {
    list(app).into_iter().find(|a| a.name.eq_ignore_ascii_case(name) && a.found && a.exe.is_some())
}

/// The installed app configured for an extension (".docx" → WordCraft), if any.
pub fn app_for_ext(app: &AppHandle, ext: &str) -> Option<AppEntry> {
    let name = state(app).settings.read().open_with.get(&ext.to_lowercase()).cloned()?;
    find(app, &name)
}

/// Open a file with the configured app, else the Windows default.
pub fn open_path(app: &AppHandle, path: &Path) -> AppResult<String> {
    if !path.exists() {
        return Err(AppError::new("no_file", format!("ไม่พบไฟล์ {}", path.display())));
    }
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    if let Some(a) = app_for_ext(app, &ext) {
        if let Some(exe) = &a.exe {
            std::process::Command::new(exe).arg(path).spawn().map_err(|e| AppError::new("open", format!("เปิด {} ไม่ได้: {e}", a.name)))?;
            return Ok(a.name);
        }
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open", format!("เปิดไฟล์ไม่ได้: {e}")))?;
    Ok("แอปเริ่มต้น".into())
}

#[tauri::command]
pub fn open_file(app: AppHandle, path: String) -> AppResult<String> {
    open_path(&app, Path::new(&path))
}

#[tauri::command]
pub fn reveal_file(app: AppHandle, path: String) -> AppResult<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(AppError::new("no_file", "ไม่พบไฟล์นี้แล้ว"));
    }
    app.opener().reveal_item_in_dir(p).map_err(|e| AppError::new("open", format!("เปิดโฟลเดอร์ไม่ได้: {e}")))
}
