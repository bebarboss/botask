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

// ---------------------------------------------------------------- registry scan

/// Apps BotAsk knows: (name, words in the Uninstall DisplayName, exe file name, what it opens)
pub const KNOWN: &[(&str, &[&str], &str, &str)] = &[
    ("WordCraft", &["wordcraft"], "WordCraft.exe", "เปิด .docx ที่บอทสร้าง"),
    ("GridCraft", &["gridcraft"], "GridCraft.exe", "เปิด .xlsx ที่บอทสร้าง"),
    ("PdfCraft", &["pdfcraft"], "PdfCraft.exe", "เปิด .pdf ที่บอทสร้าง"),
    ("DeckCraft", &["deckcraft"], "DeckCraft.exe", "เปิดสไลด์"),
    ("WPS Office", &["wps office"], "wps.exe", "ตัวเลือกสำรองสำหรับเอกสาร"),
    ("VS Code", &["microsoft visual studio code"], "Code.exe", "เปิดโปรเจกต์ที่บอทแก้"),
    ("DocAsk", &["docask"], "DocAsk.exe", "ค้นเอกสารในเครื่อง"),
    ("IncAsk", &["incask"], "IncAsk.exe", "วิเคราะห์ ticket"),
    ("CaseAsk", &["caseask"], "CaseAsk.exe", "ยังไม่เชื่อมต่อ"),
];

#[derive(Default, Debug)]
struct RegApp {
    display: String,
    exe: Option<String>,
    location: Option<String>,
}

fn clean_exe(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('"');
    let s = s.split(',').next().unwrap_or(s).trim().trim_matches('"');
    if s.to_lowercase().ends_with(".exe") && Path::new(s).is_file() {
        Some(s.to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn read_registry() -> (Vec<(String, String)>, Vec<RegApp>) {
    use winreg::enums::*;
    use winreg::RegKey;
    let mut app_paths = Vec::new();
    let mut uninstall = Vec::new();
    let roots = [(HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY), (HKEY_CURRENT_USER, KEY_READ)];
    for (hive, flags) in roots {
        let root = RegKey::predef(hive);
        if let Ok(k) = root.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths", flags) {
            for name in k.enum_keys().flatten() {
                if let Ok(sub) = k.open_subkey_with_flags(&name, flags) {
                    if let Ok(v) = sub.get_value::<String, _>("") {
                        if let Some(exe) = clean_exe(&v) {
                            app_paths.push((name.to_lowercase(), exe));
                        }
                    }
                }
            }
        }
        if let Ok(k) = root.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", flags) {
            for name in k.enum_keys().flatten() {
                if let Ok(sub) = k.open_subkey_with_flags(&name, flags) {
                    let display: String = sub.get_value("DisplayName").unwrap_or_default();
                    if display.is_empty() {
                        continue;
                    }
                    let icon: String = sub.get_value("DisplayIcon").unwrap_or_default();
                    let loc: String = sub.get_value("InstallLocation").unwrap_or_default();
                    uninstall.push(RegApp { display, exe: clean_exe(&icon), location: Some(loc.trim().trim_matches('"').to_string()).filter(|l| !l.is_empty()) });
                }
            }
        }
    }
    (app_paths, uninstall)
}

#[cfg(not(windows))]
fn read_registry() -> (Vec<(String, String)>, Vec<RegApp>) {
    (vec![], vec![])
}

fn locate(name: &str, words: &[&str], exe_name: &str, app_paths: &[(String, String)], uninstall: &[RegApp]) -> Option<String> {
    let exe_l = exe_name.to_lowercase();
    if let Some((_, p)) = app_paths.iter().find(|(k, _)| *k == exe_l) {
        return Some(p.clone());
    }
    for u in uninstall {
        let d = u.display.to_lowercase();
        if !words.iter().any(|w| d.contains(w)) {
            continue;
        }
        if let Some(loc) = &u.location {
            let p = Path::new(loc).join(exe_name);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
        if let Some(e) = &u.exe {
            return Some(e.clone());
        }
    }
    // per-user NSIS installs (Tauri apps): %LOCALAPPDATA%\<Name>\<Name>.exe
    if let Some(local) = dirs::data_local_dir() {
        for dir in [local.join(name), local.join("Programs").join(name)] {
            let p = dir.join(exe_name);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}

#[tauri::command]
pub async fn scan_apps(app: AppHandle) -> AppResult<Vec<AppEntry>> {
    let (app_paths, uninstall) = tokio::task::spawn_blocking(read_registry).await.map_err(|e| AppError::new("scan", e.to_string()))?;
    let now = crate::db::now();
    {
        let st = state(&app);
        let conn = st.db.lock();
        for (name, words, exe_name, desc) in KNOWN {
            let exe = locate(name, words, exe_name, &app_paths, &uninstall);
            let mut extra = serde_json::json!({"desc": desc});
            if *name == "DocAsk" {
                if let Some(e) = &exe {
                    let cli = Path::new(e).with_file_name("docask-cli.exe");
                    if cli.is_file() {
                        extra["cli"] = serde_json::json!(cli.to_string_lossy());
                    }
                }
            }
            conn.execute(
                "INSERT INTO apps(name,exe,found,extra,scanned_at) VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(name) DO UPDATE SET exe=excluded.exe, found=excluded.found, extra=excluded.extra, scanned_at=excluded.scanned_at",
                rusqlite::params![name, exe, exe.is_some() as i64, extra.to_string(), now],
            )?;
        }
    }
    Ok(list(&app))
}

#[tauri::command]
pub fn list_apps(app: AppHandle) -> Vec<AppEntry> {
    list(&app)
}

#[tauri::command]
pub fn set_open_with(app: AppHandle, map: std::collections::BTreeMap<String, String>) -> AppResult<crate::settings::Settings> {
    let clean: std::collections::BTreeMap<String, String> = map
        .into_iter()
        .filter(|(k, v)| !v.trim().is_empty() && k.starts_with('.'))
        .map(|(k, v)| (k.to_lowercase(), v))
        .collect();
    state(&app).update_settings(|s| s.open_with = clean)
}

/// docask-cli.exe beside DocAsk.exe, if present.
pub fn docask_cli(app: &AppHandle) -> Option<String> {
    list(app).into_iter().find(|a| a.name == "DocAsk" && a.found).and_then(|a| a.extra.get("cli").and_then(|c| c.as_str()).map(str::to_string))
}
