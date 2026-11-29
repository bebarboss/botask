//! Signed in-app updates via tauri-plugin-updater (same scheme as DocAsk / CaseAsk).
//! The app passes its own `latest.json` URL; the signature is checked against the public key
//! in `tauri.conf.json` before anything is installed.

use crate::errors::{AppError, AppResult};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, Url};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub done: bool,
}

fn err(e: impl std::fmt::Display) -> AppError {
    let t = e.to_string();
    let low = t.to_lowercase();
    if low.contains("connect") || low.contains("dns") || low.contains("timed out") || low.contains("resolve") {
        return AppError::new("update_unreachable", "ต่อ server อัปเดตไม่ได้ — ตรวจอินเทอร์เน็ตแล้วลองใหม่");
    }
    if low.contains("signature") {
        return AppError::new("update_signature", "ไฟล์อัปเดตมีลายเซ็นไม่ถูกต้อง — ไม่ติดตั้ง");
    }
    AppError::new("update", format!("อัปเดตไม่สำเร็จ: {t}"))
}

fn updater<R: Runtime>(app: &AppHandle<R>, url: &str) -> AppResult<tauri_plugin_updater::Updater> {
    let url: Url = url.parse().map_err(|_| AppError::new("update_url", "URL อัปเดตไม่ถูกต้อง"))?;
    app.updater_builder().endpoints(vec![url]).map_err(err)?.build().map_err(err)
}

pub async fn check<R: Runtime>(app: &AppHandle<R>, url: &str) -> AppResult<UpdateInfo> {
    let current = app.package_info().version.to_string();
    let found = updater(app, url)?.check().await.map_err(err)?;
    Ok(match found {
        Some(u) => UpdateInfo { available: true, current_version: current, version: Some(u.version.clone()), notes: u.body.clone() },
        None => UpdateInfo { available: false, current_version: current, version: None, notes: None },
    })
}

/// Download, verify, install (passive) and restart. Emits `update-progress`.
pub async fn install<R: Runtime>(app: &AppHandle<R>, url: &str) -> AppResult<()> {
    let Some(update) = updater(app, url)?.check().await.map_err(err)? else {
        return Err(AppError::new("update_none", "ไม่มีเวอร์ชันใหม่"));
    };
    let mut got: u64 = 0;
    let a = app.clone();
    let b = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let _ = a.emit("update-progress", UpdateProgress { downloaded: got, total, done: false });
            },
            move || {
                let _ = b.emit("update-progress", UpdateProgress { downloaded: 0, total: None, done: true });
            },
        )
        .await
        .map_err(err)?;
    app.restart();
}
