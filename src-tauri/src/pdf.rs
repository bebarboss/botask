//! HTML → PDF through WebView2's `PrintToPdf`, so Thai text is shaped by the same engine that
//! renders the app (bundled IBM Plex Sans Thai). A hidden window loads the app's own page
//! (`#print`), the HTML is injected with `ExecuteScript`, then printed to an A4 PDF.
//! The hidden window's label matches no capability, so it cannot call any command.

use ask_core::{AppError, AppResult};
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

#[cfg(windows)]
pub async fn print_html_to_pdf(app: &AppHandle, css: &str, body_html: &str, out: &Path) -> AppResult<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment6, ICoreWebView2_7, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT};
    use webview2_com::{ExecuteScriptCompletedHandler, PrintToPdfCompletedHandler};
    use windows::core::{Interface, HSTRING, PCWSTR};

    let label = format!("pdf-{}", uuid::Uuid::new_v4().simple());
    let (load_tx, load_rx) = tokio::sync::oneshot::channel::<()>();
    let load_tx = std::sync::Mutex::new(Some(load_tx));
    let win = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html#print".into()))
        .visible(false)
        .title("BotAsk PDF")
        .on_page_load(move |_w, p| {
            if p.event() == tauri::webview::PageLoadEvent::Finished {
                if let Some(tx) = load_tx.lock().ok().and_then(|mut g| g.take()) {
                    let _ = tx.send(());
                }
            }
        })
        .build()
        .map_err(|e| AppError::new("pdf", format!("เปิดตัวพิมพ์ PDF ไม่ได้: {e}")))?;

    let result = async {
        tokio::time::timeout(Duration::from_secs(20), load_rx).await.map_err(|_| AppError::new("pdf", "โหลดหน้าพิมพ์ไม่ทัน"))?.ok();

        // inject the document
        let payload = serde_json::json!({"css": css, "body": body_html}).to_string();
        let script = HSTRING::from(format!(
            "(function(p){{document.getElementById('root')&&(document.getElementById('root').style.display='none');\
             var s=document.createElement('style');s.textContent=p.css;document.head.appendChild(s);\
             var d=document.createElement('div');d.className='doc';d.innerHTML=p.body;document.body.appendChild(d);return 'ok';}})({payload})"
        ));
        let (stx, srx) = tokio::sync::oneshot::channel::<()>();
        win.with_webview(move |pw| unsafe {
            if let Ok(core) = pw.controller().CoreWebView2() {
                let handler = ExecuteScriptCompletedHandler::create(Box::new(move |_e, _r: String| {
                    let _ = stx.send(());
                    Ok(())
                }));
                let _ = core.ExecuteScript(PCWSTR(script.as_ptr()), &handler);
            }
        })
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
        tokio::time::timeout(Duration::from_secs(10), srx).await.map_err(|_| AppError::new("pdf", "ใส่เนื้อหาไม่ทัน"))?.ok();
        // let fonts and layout settle
        tokio::time::sleep(Duration::from_millis(700)).await;

        let target = HSTRING::from(out.to_string_lossy().as_ref());
        let (ptx, prx) = tokio::sync::oneshot::channel::<bool>();
        win.with_webview(move |pw| unsafe {
            let run = || -> windows::core::Result<()> {
                let core = pw.controller().CoreWebView2()?;
                let core7: ICoreWebView2_7 = core.cast()?;
                let env6: ICoreWebView2Environment6 = pw.environment().cast()?;
                let ps = env6.CreatePrintSettings()?;
                ps.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
                ps.SetPageWidth(8.27)?;
                ps.SetPageHeight(11.69)?;
                ps.SetMarginTop(0.7)?;
                ps.SetMarginBottom(0.7)?;
                ps.SetMarginLeft(0.7)?;
                ps.SetMarginRight(0.7)?;
                ps.SetShouldPrintBackgrounds(true)?;
                ps.SetShouldPrintHeaderAndFooter(false)?;
                let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
                    let _ = ptx.send(hr.is_ok() && ok);
                    Ok(())
                }));
                core7.PrintToPdf(PCWSTR(target.as_ptr()), &ps, &handler)
            };
            if let Err(e) = run() {
                log::warn!("PrintToPdf: {e}");
            }
        })
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
        let ok = tokio::time::timeout(Duration::from_secs(60), prx).await.map_err(|_| AppError::new("pdf", "พิมพ์ PDF ไม่ทัน"))?.unwrap_or(false);
        if !ok {
            return Err(AppError::new("pdf", "WebView2 พิมพ์ PDF ไม่สำเร็จ"));
        }
        Ok(())
    }
    .await;
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
    result
}

#[cfg(not(windows))]
pub async fn print_html_to_pdf(_app: &AppHandle, _css: &str, _body: &str, _out: &Path) -> AppResult<()> {
    Err(AppError::new("pdf", "สร้าง PDF ได้เฉพาะบน Windows"))
}
