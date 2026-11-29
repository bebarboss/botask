//! Desktop tools (Windows UI Automation, OCR fallback). The whole group defaults to `ask` and
//! must be turned on per bot first. `screenshot` only exists when the model supports vision.

use super::*;
use crate::browser::is_send_like;
use crate::desktop::{self, DesktopView};
use crate::state::{emit, state};

fn view(ctx: &ToolCtx, window: &str, tree: &str, highlight: Option<u32>) {
    emit(&ctx.app, "desktop-view", DesktopView { window: window.into(), tree: tree.into(), highlight });
}

fn u32_arg(args: &Value, k: &str) -> AppResult<u32> {
    args.get(k)
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches("ref=").parse().ok())))
        .map(|v| v as u32)
        .ok_or_else(|| AppError::new("bad_args", format!("ต้องระบุ {k} (ตัวเลข)")))
}

fn window_title(hwnd: u32) -> String {
    desktop::list_windows().ok().and_then(|ws| ws.into_iter().find(|w| w.hwnd == hwnd)).map(|w| w.title).unwrap_or_else(|| format!("หน้าต่าง {hwnd}"))
}

/// OCR a window → readable lines for the model.
async fn ocr_text(hwnd: u32) -> AppResult<String> {
    let lines = tokio::task::spawn_blocking(move || -> AppResult<Vec<String>> {
        let (img, x, y) = desktop::capture(Some(hwnd))?;
        Ok(desktop::ocr(&img, x, y)?.1)
    })
    .await
    .map_err(|e| AppError::new("ocr", e.to_string()))??;
    if lines.is_empty() {
        return Ok("(OCR ไม่พบข้อความ)".into());
    }
    Ok(format!("ข้อความจาก OCR (x,y บนจอ) — ใช้ click_text เพื่อคลิกตามข้อความ:\n{}", lines.join("\n")))
}

macro_rules! dtool {
    ($t:ident) => {
        pub struct $t;
    };
}
dtool!(ListWindows);
dtool!(WindowSnapshot);
dtool!(UiAction);
dtool!(SendKeys);
dtool!(OcrWindow);
dtool!(ClickText);
dtool!(Screenshot);

#[async_trait]
impl Tool for ListWindows {
    fn name(&self) -> &'static str {
        "list_windows"
    }
    fn description(&self) -> String {
        "รายการหน้าต่างที่เปิดอยู่บนเครื่อง (window = เลขหน้าต่าง ใช้กับ window_snapshot / ocr_window)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{}})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, _a: &Value) -> String {
        "ดูหน้าต่างที่เปิดอยู่".into()
    }
    async fn assess(&self, _ctx: &ToolCtx, _a: &Value) -> Assessment {
        Assessment { title: "ดูรายการหน้าต่างบนเครื่อง".into(), ..Default::default() }
    }
    async fn execute(&self, _ctx: &ToolCtx, _a: Value) -> AppResult<ToolOutput> {
        let ws = tokio::task::spawn_blocking(desktop::list_windows).await.map_err(|e| AppError::new("windows", e.to_string()))??;
        let mut out = String::from("หน้าต่างที่เปิดอยู่:\n");
        for w in ws.iter().filter(|w| !w.title.contains("BotAsk")) {
            out.push_str(&format!("window={} · {} · {}{}\n", w.hwnd, w.title, w.app, if w.minimized { " (ย่ออยู่)" } else { "" }));
        }
        Ok(ToolOutput::text(out))
    }
}

#[async_trait]
impl Tool for WindowSnapshot {
    fn name(&self) -> &'static str {
        "window_snapshot"
    }
    fn description(&self) -> String {
        "อ่านโครงหน้าต่างผ่าน UI Automation: [ref=N] ControlType \"ชื่อ\" id=automationId ถ้าโครงว่างจะใช้ OCR ให้อัตโนมัติ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"window":{"type":"integer"}},"required":["window"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, a: &Value) -> String {
        format!("อ่านหน้าต่าง {}", a.get("window").map(|v| v.to_string()).unwrap_or_default())
    }
    async fn assess(&self, _ctx: &ToolCtx, a: &Value) -> Assessment {
        let t = u32_arg(a, "window").map(window_title).unwrap_or_default();
        Assessment { title: format!("อ่านหน้าต่าง \"{t}\""), ..Default::default() }
    }
    async fn execute(&self, ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let hwnd = u32_arg(&a, "window")?;
        let (tree, useful) = state(&ctx.app).desktop.run(move |s| s.snapshot(hwnd)).await?;
        let title = window_title(hwnd);
        view(ctx, &title, &tree, None);
        if useful < 3 {
            let o = ocr_text(hwnd).await.unwrap_or_else(|e| format!("(OCR ใช้ไม่ได้: {})", e.message));
            return Ok(ToolOutput::text(format!("หน้าต่าง \"{title}\" แทบไม่มีโครง UI Automation จึงอ่านด้วย OCR แทน\n{tree}\n\n{o}")));
        }
        Ok(ToolOutput::text(format!("หน้าต่าง \"{title}\"\n{tree}")))
    }
}

/// invoke / set_value / toggle / expand / select / focus on a ref
#[async_trait]
impl Tool for UiAction {
    fn name(&self) -> &'static str {
        "ui_action"
    }
    fn description(&self) -> String {
        "สั่ง element ตาม ref จาก window_snapshot: action = invoke (กด) | set_value (ใส่ข้อความ, ใช้ value) | toggle | expand | select | focus".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "ref":{"type":"integer"},
            "action":{"type":"string","enum":["invoke","set_value","toggle","expand","select","focus"]},
            "value":{"type":"string"},
            "purpose":{"type":"string","description":"ทำเพื่ออะไร (แสดงบนการ์ดขออนุมัติ)"}},"required":["ref","action"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, a: &Value) -> String {
        format!("{} ref={}", opt_str(a, "action").unwrap_or_default(), a.get("ref").map(|v| v.to_string()).unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, a: &Value) -> Assessment {
        let Ok(r) = u32_arg(a, "ref") else { return Assessment { will_fail: true, ..Default::default() } };
        let action = opt_str(a, "action").unwrap_or_default();
        let info = state(&ctx.app).desktop.run(move |s| s.element(r).map(|(_, ct, n)| (ct.clone(), n.clone()))).await;
        let Ok((ct, name)) = info else { return Assessment { will_fail: true, ..Default::default() } };
        let external = action == "invoke" && is_send_like(&name);
        let preview = if action == "set_value" {
            Preview::Text { field: "value".into(), label: "ข้อความที่จะใส่".into(), value: opt_str(a, "value").unwrap_or_default() }
        } else {
            Preview::None
        };
        Assessment {
            risk: external.then_some(Risk::External),
            title: opt_str(a, "purpose").unwrap_or_else(|| format!("{action} {ct} \"{name}\"")),
            context: format!("แอปบนเดสก์ท็อป · {ct} \"{name}\""),
            preview,
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let r = u32_arg(&a, "ref")?;
        let action = arg_str(&a, "action")?;
        let value = opt_str(&a, "value");
        let act = action.clone();
        let label = state(&ctx.app).desktop.run(move |s| s.act(r, &act, value.as_deref())).await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        Ok(ToolOutput::text(format!("{action} {label} แล้ว — เรียก window_snapshot เพื่อดูผล")))
    }
}

#[async_trait]
impl Tool for SendKeys {
    fn name(&self) -> &'static str {
        "send_keys"
    }
    fn description(&self) -> String {
        "พิมพ์/กดปุ่มไปที่หน้าต่าง (หรือ ref) รูปแบบปุ่มพิเศษ: {enter} {tab} {esc} {ctrl}(s) {alt}{f4}".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"window":{"type":"integer"},"ref":{"type":"integer"},"keys":{"type":"string"}},"required":["keys"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, a: &Value) -> String {
        let k: String = opt_str(a, "keys").unwrap_or_default().chars().take(50).collect();
        format!("ส่งปุ่ม {k}")
    }
    async fn assess(&self, _ctx: &ToolCtx, a: &Value) -> Assessment {
        let keys = opt_str(a, "keys").unwrap_or_default();
        let sending = keys.to_lowercase().contains("{enter}");
        Assessment {
            risk: sending.then_some(Risk::External),
            title: "พิมพ์ลงแอปบนเดสก์ท็อป".into(),
            context: if sending { "มี {enter} ซึ่งอาจเป็นการส่ง".into() } else { String::new() },
            preview: Preview::Text { field: "keys".into(), label: "ปุ่ม/ข้อความ".into(), value: keys },
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let keys = arg_str(&a, "keys")?;
        let k2 = keys.clone();
        match (u32_arg(&a, "ref"), u32_arg(&a, "window")) {
            (Ok(r), _) => {
                state(&ctx.app).desktop.run(move |s| s.act(r, "send_keys", Some(&k2))).await?;
            }
            (_, Ok(w)) => state(&ctx.app).desktop.run(move |s| s.send_keys_window(w, &k2)).await?,
            _ => return Err(AppError::new("bad_args", "ต้องระบุ window หรือ ref")),
        }
        Ok(ToolOutput::text(format!("ส่ง {keys} แล้ว")))
    }
}

#[async_trait]
impl Tool for OcrWindow {
    fn name(&self) -> &'static str {
        "ocr_window"
    }
    fn description(&self) -> String {
        "จับภาพหน้าต่างแล้วอ่านข้อความด้วย OCR (ไทย/อังกฤษ) พร้อมตำแหน่ง ใช้เมื่อ window_snapshot หา element ไม่เจอ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"window":{"type":"integer"}},"required":["window"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, a: &Value) -> String {
        format!("อ่านหน้าต่าง {} ด้วย OCR", a.get("window").map(|v| v.to_string()).unwrap_or_default())
    }
    async fn assess(&self, _ctx: &ToolCtx, a: &Value) -> Assessment {
        let t = u32_arg(a, "window").map(window_title).unwrap_or_default();
        Assessment { title: format!("จับภาพและอ่านข้อความหน้าต่าง \"{t}\""), ..Default::default() }
    }
    async fn execute(&self, ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let hwnd = u32_arg(&a, "window")?;
        let text = ocr_text(hwnd).await?;
        view(ctx, &window_title(hwnd), &text, None);
        Ok(ToolOutput::text(text))
    }
}

#[async_trait]
impl Tool for ClickText {
    fn name(&self) -> &'static str {
        "click_text"
    }
    fn description(&self) -> String {
        "คลิกข้อความที่มองเห็นบนหน้าต่าง (หาตำแหน่งด้วย OCR แล้วคลิกด้วยเมาส์) เช่น click_text(window, \"Export\")".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"window":{"type":"integer"},"text":{"type":"string"},"purpose":{"type":"string"}},"required":["window","text"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn title(&self, a: &Value) -> String {
        format!("คลิกข้อความ \"{}\"", opt_str(a, "text").unwrap_or_default())
    }
    async fn assess(&self, _ctx: &ToolCtx, a: &Value) -> Assessment {
        let text = opt_str(a, "text").unwrap_or_default();
        let w = u32_arg(a, "window").map(window_title).unwrap_or_default();
        Assessment {
            risk: is_send_like(&text).then_some(Risk::External),
            title: opt_str(a, "purpose").unwrap_or_else(|| format!("คลิก \"{text}\"")),
            context: format!("ในหน้าต่าง \"{w}\""),
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let hwnd = u32_arg(&a, "window")?;
        let text = arg_str(&a, "text")?;
        let _ = state(&ctx.app).desktop.run(move |s| s.focus_window(hwnd)).await;
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let t2 = text.clone();
        let pos = tokio::task::spawn_blocking(move || -> AppResult<Option<(i32, i32)>> {
            let (img, x, y) = desktop::capture(Some(hwnd))?;
            let (words, _) = desktop::ocr(&img, x, y)?;
            Ok(desktop::find_text(&words, &t2))
        })
        .await
        .map_err(|e| AppError::new("ocr", e.to_string()))??;
        let Some((x, y)) = pos else {
            return Err(AppError::new("not_found", format!("ไม่พบข้อความ \"{text}\" บนหน้าต่าง (ลอง ocr_window ดูข้อความที่อ่านได้)")));
        };
        state(&ctx.app).desktop.run(move |_| desktop::click_at(x, y)).await?;
        Ok(ToolOutput::text(format!("คลิก \"{text}\" ที่ ({x},{y}) แล้ว")))
    }
}

#[async_trait]
impl Tool for Screenshot {
    fn name(&self) -> &'static str {
        "screenshot"
    }
    fn description(&self) -> String {
        "จับภาพหน้าต่าง (หรือทั้งจอถ้าไม่ระบุ window) ส่งให้โมเดลดู ใช้เมื่อข้อความไม่พอ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"window":{"type":"integer"}}})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Desktop
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        ctx.vision
    }
    fn title(&self, _a: &Value) -> String {
        "จับภาพหน้าจอ".into()
    }
    async fn assess(&self, _ctx: &ToolCtx, a: &Value) -> Assessment {
        let ctx = match u32_arg(a, "window") {
            Ok(w) => format!("หน้าต่าง \"{}\"", window_title(w)),
            Err(_) => "ทั้งจอหลัก — อาจเห็นข้อมูลอื่นบนจอ".into(),
        };
        Assessment { title: "จับภาพหน้าจอส่งให้โมเดล".into(), context: ctx, ..Default::default() }
    }
    async fn execute(&self, _ctx: &ToolCtx, a: Value) -> AppResult<ToolOutput> {
        let hwnd = u32_arg(&a, "window").ok();
        let url = tokio::task::spawn_blocking(move || -> AppResult<String> {
            let (img, _, _) = desktop::capture(hwnd)?;
            desktop::to_data_url(img, 1600)
        })
        .await
        .map_err(|e| AppError::new("capture", e.to_string()))??;
        Ok(ToolOutput { text: "จับภาพแล้ว (ภาพแนบในข้อความถัดไป)".into(), image: Some(url), ..Default::default() })
    }
}
