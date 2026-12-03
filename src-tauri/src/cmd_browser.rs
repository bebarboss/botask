//! UI commands for the bot's Chrome and the Connect "logged-in sites" section.

use crate::browser::{self, publish_view, BrowserView, SiteStatus};
use crate::settings::WebSite;
use crate::state::state;
use ask_core::{AppError, AppResult};
use serde_json::json;
use tauri::AppHandle;

async fn ensure(app: &AppHandle) -> AppResult<()> {
    browser::ensure_browser(app).await
}

async fn open_tab(app: &AppHandle, url: &str) -> AppResult<()> {
    ensure(app).await?;
    let st = state(app);
    let mut g = st.browser.lock().await;
    let b = g.as_mut().expect("browser");
    let r = b.cdp.call(None, "Target.createTarget", json!({"url": url})).await?;
    if let Some(t) = r["targetId"].as_str() {
        let t = t.to_string();
        b.switch_to(&t).await?;
    }
    let (u, title) = b.url_title().await;
    publish_view(app, |v| {
        v.running = true;
        v.url = u;
        v.title = title;
    });
    Ok(())
}

#[tauri::command]
pub fn browser_view(app: AppHandle) -> BrowserView {
    state(&app).browser_view.lock().clone()
}

/// "เปิด Chrome ของบอท": show the window so the user can log in or take over by hand.
#[tauri::command]
pub async fn open_bot_chrome(app: AppHandle) -> AppResult<()> {
    ensure(&app).await?;
    let st = state(&app);
    let g = st.browser.lock().await;
    if let Some(b) = g.as_ref() {
        let _ = b.set_visible(true).await;
        let (u, t) = b.url_title().await;
        publish_view(&app, |v| {
            v.running = true;
            v.url = u;
            v.title = t;
        });
    }
    Ok(())
}

/// Minimize the bot's Chrome — CDP keeps working in the background until BotAsk exits.
#[tauri::command]
pub async fn hide_bot_chrome(app: AppHandle) -> AppResult<()> {
    ensure(&app).await?;
    let st = state(&app);
    let g = st.browser.lock().await;
    if let Some(b) = g.as_ref() {
        let _ = b.set_visible(false).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn web_sites(app: AppHandle) -> Vec<SiteStatus> {
    browser::site_statuses(&app).await
}

fn clean_domains(domains: Vec<String>) -> Vec<String> {
    domains
        .into_iter()
        .map(|d| d.trim().to_lowercase().trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or("").to_string())
        .filter(|d| !d.is_empty() && d.contains('.'))
        .collect()
}

/// "+ เพิ่มเว็บ (เปิดเพื่อ login)": add to the list and open its page in the bot's Chrome.
#[tauri::command]
pub async fn add_web_site(app: AppHandle, name: String, domains: Vec<String>, bots: Vec<String>) -> AppResult<()> {
    let domains = clean_domains(domains);
    if domains.is_empty() {
        return Err(AppError::new("site", "ใส่โดเมนอย่างน้อย 1 รายการ เช่น facebook.com"));
    }
    let name = if name.trim().is_empty() { domains[0].clone() } else { name.trim().to_string() };
    let first = domains[0].clone();
    state(&app).update_settings(|s| {
        s.web_sites.retain(|w| w.name != name);
        s.web_sites.push(WebSite { name, domains, bots });
    })?;
    open_tab(&app, &format!("https://{first}")).await?;
    // login needs a visible window
    if let Some(b) = state(&app).browser.lock().await.as_ref() {
        let _ = b.set_visible(true).await;
    }
    Ok(())
}

#[tauri::command]
pub fn update_web_site(app: AppHandle, name: String, domains: Vec<String>, bots: Vec<String>) -> AppResult<()> {
    let domains = clean_domains(domains);
    state(&app).update_settings(|s| {
        if let Some(w) = s.web_sites.iter_mut().find(|w| w.name == name) {
            w.domains = domains;
            w.bots = bots;
        }
    })?;
    Ok(())
}

#[tauri::command]
pub fn remove_web_site(app: AppHandle, name: String) -> AppResult<()> {
    state(&app).update_settings(|s| s.web_sites.retain(|w| w.name != name))?;
    Ok(())
}

#[tauri::command]
pub async fn open_site_login(app: AppHandle, name: String) -> AppResult<()> {
    let site = state(&app).settings.read().web_sites.iter().find(|w| w.name == name).cloned().ok_or_else(|| AppError::new("site", "ไม่พบเว็บนี้"))?;
    let d = site.domains.first().cloned().unwrap_or_default();
    open_tab(&app, &format!("https://{d}")).await?;
    if let Some(b) = state(&app).browser.lock().await.as_ref() {
        let _ = b.set_visible(true).await;
    }
    Ok(())
}

/// "ออกจากระบบ": delete that site's cookies from the bot profile only.
#[tauri::command]
pub async fn logout_site(app: AppHandle, name: String) -> AppResult<usize> {
    let site = state(&app).settings.read().web_sites.iter().find(|w| w.name == name).cloned().ok_or_else(|| AppError::new("site", "ไม่พบเว็บนี้"))?;
    browser::logout(&app, &site.domains).await
}

#[tauri::command]
pub fn set_web_allowlist_only(app: AppHandle, on: bool) -> AppResult<crate::settings::Settings> {
    state(&app).update_settings(|s| s.web_allowlist_only = on)
}
