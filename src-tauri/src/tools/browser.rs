//! Browser tools on the bot's own Chrome: browser_open, navigate, snapshot, click, type, press,
//! scroll, select_option, get_text, wait_for, tabs, back.
//! * sites outside the allowlist (bot's domains + Connect's list) need approval
//! * clicking a button whose name means send/post/reply/confirm/buy/pay/delete is External
//! * after each action the bot gets only what changed in the page (token saving)

use super::*;
use crate::browser::{self, publish_view, Browser};
use crate::state::state;
use std::time::Duration;

type Guard<'a> = tokio::sync::MutexGuard<'a, Option<Browser>>;

async fn ensure<'a>(ctx: &'a ToolCtx) -> AppResult<Guard<'a>> {
    let st = state(&ctx.app).inner();
    let mut g = st.browser.lock().await;
    let alive = g.as_ref().map(|b| !b.cdp.is_closed()).unwrap_or(false);
    if !alive {
        *g = Some(Browser::launch(&st.chrome_profile_dir()).await?);
    }
    Ok(g)
}

fn b<'a>(g: &'a mut Guard<'_>) -> &'a mut Browser {
    g.as_mut().expect("browser")
}

/// Refresh the side panel from the browser's current state.
async fn show(ctx: &ToolCtx, br: &Browser, highlight: Option<i64>, next: &str) {
    let (url, title) = br.url_title().await;
    let tree = br.last_full();
    let tabs = br.tabs().await.map(|t| t.len()).unwrap_or(1);
    publish_view(&ctx.app, |v| {
        v.running = true;
        v.url = url;
        v.title = title;
        v.tree = tree;
        v.highlight = highlight;
        v.next = next.to_string();
        v.tabs = tabs;
    });
}

/// Is this URL allowed without asking? → (allowed, why-not)
fn url_allowed(ctx: &ToolCtx, url: &str) -> (bool, String) {
    let Some(host) = browser::host_of(url) else {
        return (false, "เปิดได้เฉพาะ http/https".into());
    };
    let bot_ok = ctx.bot.domains.iter().any(|d| browser::domain_matches(&host, d));
    if bot_ok {
        return (true, String::new());
    }
    let s = &ctx.settings;
    let site_ok = s
        .web_sites
        .iter()
        .filter(|w| w.bots.is_empty() || w.bots.contains(&ctx.bot.id))
        .any(|w| w.domains.iter().any(|d| browser::domain_matches(&host, d)));
    if s.web_allowlist_only {
        if site_ok {
            (true, String::new())
        } else {
            (false, format!("{host} ไม่อยู่ในรายการเว็บที่อนุญาต"))
        }
    } else if !ctx.bot.domains.is_empty() && !site_ok {
        (false, format!("{host} ไม่อยู่ในโดเมนที่อนุญาตของบอทนี้"))
    } else {
        (true, String::new())
    }
}

fn nav_assess(ctx: &ToolCtx, url: Option<String>) -> Assessment {
    let Some(url) = url else { return Assessment::default() };
    if browser::host_of(&url).is_none() {
        return Assessment { will_fail: true, ..Default::default() };
    }
    let (ok, why) = url_allowed(ctx, &url);
    Assessment { must_ask: !ok, title: "เปิดเว็บนอกรายการที่อนุญาต".into(), context: format!("{url}\n{why}"), ..Default::default() }
}

fn ref_of(args: &Value) -> AppResult<i64> {
    args.get("ref")
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches("ref=").parse().ok())))
        .ok_or_else(|| AppError::new("bad_args", "ต้องระบุ ref (ตัวเลขจาก snapshot)"))
}

async fn after_action(ctx: &ToolCtx, g: &mut Guard<'_>, done: &str) -> AppResult<ToolOutput> {
    let br = b(g);
    br.wait_loaded(Duration::from_secs(8)).await;
    let snap = br.snapshot(false).await?;
    show(ctx, br, None, "").await;
    Ok(ToolOutput::text(format!("{done}\n\n{snap}")))
}

macro_rules! simple_tool {
    ($t:ident, $name:expr, $risk:expr) => {
        pub struct $t;
        impl $t {
            const NAME: &'static str = $name;
            const RISK: Risk = $risk;
        }
    };
}

simple_tool!(BrowserOpen, "browser_open", Risk::Read);
simple_tool!(Navigate, "navigate", Risk::Read);
simple_tool!(Snapshot, "snapshot", Risk::Read);
simple_tool!(Click, "click", Risk::Read);
simple_tool!(TypeText, "type", Risk::Read);
simple_tool!(Press, "press", Risk::Read);
simple_tool!(Scroll, "scroll", Risk::Read);
simple_tool!(SelectOption, "select_option", Risk::Read);
simple_tool!(GetText, "get_text", Risk::Read);
simple_tool!(WaitFor, "wait_for", Risk::Read);
simple_tool!(Tabs, "tabs", Risk::Read);
simple_tool!(Back, "back", Risk::Read);

const PURPOSE: &str = "อธิบายสั้นๆ ว่าทำเพื่ออะไร เช่น \"ตอบคอมเมนต์\" (แสดงบนการ์ดขออนุมัติ)";

#[async_trait]
impl Tool for BrowserOpen {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "เปิด Chrome ของบอท (โปรไฟล์แยกจากของผู้ใช้ login ค้างไว้ได้) และไปที่ url ถ้าระบุ คืนสิ่งที่เห็นบนหน้าเป็นข้อความ (accessibility tree) — ใช้ ref ในรอบถัดไป".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"url":{"type":"string"}}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        match opt_str(args, "url") {
            Some(u) => format!("เปิด Chrome (โปรไฟล์บอท) ไปที่ {u}"),
            None => "เปิด Chrome (โปรไฟล์บอท)".into(),
        }
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        nav_assess(ctx, opt_str(args, "url"))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        if let Some(u) = opt_str(&args, "url") {
            br.navigate(&u).await?;
        }
        let snap = br.snapshot(true).await?;
        show(ctx, br, None, "").await;
        Ok(ToolOutput::text(snap))
    }
}

#[async_trait]
impl Tool for Navigate {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "ไปที่ URL ในแท็บปัจจุบันของ Chrome บอท แล้วคืน snapshot ของหน้า".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"url":{"type":"string"}},"required":["url"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("ไปที่ {}", opt_str(args, "url").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        nav_assess(ctx, opt_str(args, "url"))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let url = arg_str(&args, "url")?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        br.navigate(&url).await?;
        let snap = br.snapshot(true).await?;
        show(ctx, br, None, "").await;
        Ok(ToolOutput::text(snap))
    }
}

#[async_trait]
impl Tool for Snapshot {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "อ่านหน้าเว็บปัจจุบันเป็นข้อความ: เฉพาะสิ่งที่กด/กรอกได้ ([ref=N] role \"ชื่อ\") และข้อความสำคัญ ค่าเริ่มต้นส่งเฉพาะส่วนที่เปลี่ยนจากรอบก่อน ใช้ full: true เพื่อขอทั้งหน้า".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"full":{"type":"boolean"}}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, _args: &Value) -> String {
        "อ่านหน้าเว็บ (accessibility tree)".into()
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        let snap = br.snapshot(opt_bool(&args, "full").unwrap_or(false)).await?;
        let n = br.nodes.len();
        show(ctx, br, None, "").await;
        Ok(ToolOutput { text: snap, meta: Some(json!({"items": n})), ..Default::default() })
    }
}

#[async_trait]
impl Tool for Click {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "คลิก element ตาม ref จาก snapshot ปุ่มที่หมายถึงการส่ง/โพสต์/ตอบกลับ/ยืนยัน/ซื้อ/ชำระ/ลบ จะต้องรอผู้ใช้อนุมัติเสมอ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"ref":{"type":"integer"},"purpose":{"type":"string","description":PURPOSE}},"required":["ref"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("คลิก ref={}", args.get("ref").map(|v| v.to_string()).unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let Ok(r) = ref_of(args) else { return Assessment { will_fail: true, ..Default::default() } };
        let st = state(&ctx.app);
        let g = st.browser.lock().await;
        let Some(br) = g.as_ref() else { return Assessment { will_fail: true, ..Default::default() } };
        let (role, name) = br.nodes.get(&r).cloned().unwrap_or_default();
        let external = matches!(role.as_str(), "button" | "link" | "menuitem" | "") && browser::is_send_like(&name);
        let typed = br.typed.clone();
        let next = format!("คลิก ref={r} \"{name}\"{}", if external { " · รออนุมัติ" } else { "" });
        show(ctx, br, Some(r), &next).await;
        if !external {
            return Assessment { title: format!("คลิก \"{name}\""), ..Default::default() };
        }
        let (url, title) = br.url_title().await;
        let purpose = opt_str(args, "purpose").unwrap_or_else(|| format!("กด \"{name}\""));
        let preview = match typed {
            Some((_, text)) if !text.is_empty() => Preview::Text { field: "confirm_text".into(), label: "ข้อความที่จะส่ง".into(), value: text },
            _ => Preview::None,
        };
        Assessment {
            risk: Some(Risk::External),
            title: purpose,
            context: format!("จะกดปุ่ม \"{name}\" บน {title}\n{url}"),
            preview,
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let r = ref_of(&args)?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        // the user edited the text on the approval card → retype it first
        if let (Some(text), Some((tref, typed))) = (opt_str(&args, "confirm_text"), br.typed.clone()) {
            if text != typed {
                br.type_text(tref, &text, true).await?;
            }
        }
        let name = br.nodes.get(&r).map(|x| x.1.clone()).unwrap_or_default();
        br.click(r).await?;
        br.typed = None;
        after_action(ctx, &mut g, &format!("คลิก ref={r} \"{name}\" แล้ว")).await
    }
}

#[async_trait]
impl Tool for TypeText {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "พิมพ์ข้อความลงช่องตาม ref (ลบของเดิมก่อนเป็นค่าเริ่มต้น) ถ้า submit: true จะกด Enter เพื่อส่งด้วย ซึ่งต้องรออนุมัติ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "ref":{"type":"integer"},"text":{"type":"string"},
            "submit":{"type":"boolean","description":"กด Enter หลังพิมพ์ (ส่ง)"},
            "clear":{"type":"boolean","description":"ลบข้อความเดิมก่อน (ค่าเริ่มต้น true)"},
            "purpose":{"type":"string","description":PURPOSE}},"required":["ref","text"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        let t: String = opt_str(args, "text").unwrap_or_default().chars().take(60).collect();
        format!("พิมพ์ \"{t}\" ลง ref={}", args.get("ref").map(|v| v.to_string()).unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let Ok(r) = ref_of(args) else { return Assessment { will_fail: true, ..Default::default() } };
        let submit = opt_bool(args, "submit").unwrap_or(false);
        let st = state(&ctx.app);
        let g = st.browser.lock().await;
        if let Some(br) = g.as_ref() {
            let next = format!("พิมพ์ลง ref={r}{}", if submit { " แล้วส่ง · รออนุมัติ" } else { "" });
            show(ctx, br, Some(r), &next).await;
        }
        if !submit {
            return Assessment::default();
        }
        Assessment {
            risk: Some(Risk::External),
            title: opt_str(args, "purpose").unwrap_or_else(|| "พิมพ์และส่งข้อความ".into()),
            context: "จะพิมพ์ข้อความนี้แล้วกด Enter เพื่อส่ง".into(),
            preview: Preview::Text { field: "text".into(), label: "ข้อความที่จะส่ง".into(), value: opt_str(args, "text").unwrap_or_default() },
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let r = ref_of(&args)?;
        let text = arg_str(&args, "text")?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        br.type_text(r, &text, opt_bool(&args, "clear").unwrap_or(true)).await?;
        if opt_bool(&args, "submit").unwrap_or(false) {
            br.press("Enter").await?;
            br.typed = None;
        }
        after_action(ctx, &mut g, &format!("พิมพ์ลง ref={r} แล้ว")).await
    }
}

#[async_trait]
impl Tool for Press {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "กดปุ่มคีย์บอร์ดในหน้าเว็บ เช่น Enter, Tab, Escape, ArrowDown, Ctrl+A (Enter ในช่องข้อความอาจเป็นการส่ง — ใช้ type submit แทน)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"key":{"type":"string"}},"required":["key"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("กด {}", opt_str(args, "key").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        // Enter right after typing may submit a form → treat as sending
        let key = opt_str(args, "key").unwrap_or_default();
        let st = state(&ctx.app);
        let typed = st.browser.lock().await.as_ref().and_then(|b| b.typed.clone());
        if key.eq_ignore_ascii_case("enter") {
            if let Some((_, t)) = typed {
                return Assessment {
                    risk: Some(Risk::External),
                    title: "กด Enter เพื่อส่งข้อความ".into(),
                    context: "Enter หลังพิมพ์อาจเป็นการส่งข้อความ/ฟอร์ม".into(),
                    preview: Preview::Text { field: "confirm_text".into(), label: "ข้อความที่จะส่ง".into(), value: t },
                    ..Default::default()
                };
            }
        }
        Assessment::default()
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let key = arg_str(&args, "key")?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        if let (Some(text), Some((tref, typed))) = (opt_str(&args, "confirm_text"), br.typed.clone()) {
            if text != typed {
                br.type_text(tref, &text, true).await?;
            }
        }
        br.press(&key).await?;
        if key.eq_ignore_ascii_case("enter") {
            br.typed = None;
        }
        after_action(ctx, &mut g, &format!("กด {key} แล้ว")).await
    }
}

#[async_trait]
impl Tool for Scroll {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "เลื่อนหน้า (direction: down | up) หรือเลื่อนไปที่ ref".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"direction":{"type":"string","enum":["down","up"]},"ref":{"type":"integer"}}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("เลื่อนหน้า {}", opt_str(args, "direction").unwrap_or_else(|| "down".into()))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        if let Ok(r) = ref_of(&args) {
            br.send("DOM.scrollIntoViewIfNeeded", json!({"backendNodeId": r})).await?;
        } else {
            let dy = if opt_str(&args, "direction").as_deref() == Some("up") { -0.8 } else { 0.8 };
            br.eval(&format!("window.scrollBy(0, window.innerHeight*{dy}); true")).await?;
        }
        after_action(ctx, &mut g, "เลื่อนแล้ว").await
    }
}

#[async_trait]
impl Tool for SelectOption {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "เลือกตัวเลือกใน dropdown (<select>) ตาม ref ด้วย value หรือข้อความที่แสดง".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"ref":{"type":"integer"},"value":{"type":"string"}},"required":["ref","value"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("เลือก \"{}\"", opt_str(args, "value").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let r = ref_of(&args)?;
        let v = arg_str(&args, "value")?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        let res = br
            .call_on(
                r,
                "function(v){if(!this.options)return '__notselect';const o=[...this.options].find(o=>o.value===v||o.text.trim()===v);if(!o)return '__notfound';this.value=o.value;this.dispatchEvent(new Event('input',{bubbles:true}));this.dispatchEvent(new Event('change',{bubbles:true}));return o.text;}",
                vec![json!(v)],
            )
            .await?;
        match res.as_str() {
            Some("__notselect") => Err(AppError::new("select", "ref นี้ไม่ใช่ <select> — ลอง click แล้วเลือกจากรายการแทน")),
            Some("__notfound") => Err(AppError::new("select", format!("ไม่มีตัวเลือก \"{v}\""))),
            _ => after_action(ctx, &mut g, &format!("เลือก {v} แล้ว")).await,
        }
    }
}

#[async_trait]
impl Tool for GetText {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "อ่านข้อความทั้งหมดของหน้า (หรือของ element ตาม ref) ใช้เมื่อ snapshot ไม่พอ เช่นอ่านบทความ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"ref":{"type":"integer"}}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, _args: &Value) -> String {
        "อ่านข้อความในหน้า".into()
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        let v = match ref_of(&args) {
            Ok(r) => br.call_on(r, "function(){return this.innerText||this.value||this.textContent||''}", vec![]).await?,
            Err(_) => br.eval("document.body ? document.body.innerText : ''").await?,
        };
        let t: String = v.as_str().unwrap_or_default().chars().take(40_000).collect();
        Ok(ToolOutput::text(if t.trim().is_empty() { "(ไม่มีข้อความ)".into() } else { t }))
    }
}

#[async_trait]
impl Tool for WaitFor {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "รอจนข้อความปรากฏบนหน้า (text) หรือรอเป็นวินาที (seconds, สูงสุด 30) แล้วคืนส่วนที่เปลี่ยน".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"text":{"type":"string"},"seconds":{"type":"number"}}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        match opt_str(args, "text") {
            Some(t) => format!("รอ \"{t}\""),
            None => "รอหน้าโหลด".into(),
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let secs = args.get("seconds").and_then(Value::as_f64).unwrap_or(10.0).clamp(0.5, 30.0);
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        let start = std::time::Instant::now();
        let mut found = false;
        match opt_str(&args, "text") {
            Some(t) => {
                let js = format!("document.body && document.body.innerText.includes({})", serde_json::to_string(&t)?);
                while start.elapsed().as_secs_f64() < secs {
                    if ctx.cancel.is_cancelled() {
                        return Err(AppError::cancelled());
                    }
                    if br.eval(&js).await.ok().and_then(|v| v.as_bool()).unwrap_or(false) {
                        found = true;
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                let msg = if found { format!("พบ \"{t}\" แล้ว") } else { format!("ไม่พบ \"{t}\" ภายใน {secs} วินาที") };
                after_action(ctx, &mut g, &msg).await
            }
            None => {
                tokio::time::sleep(Duration::from_secs_f64(secs)).await;
                after_action(ctx, &mut g, &format!("รอ {secs} วินาทีแล้ว")).await
            }
        }
    }
}

#[async_trait]
impl Tool for Tabs {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "จัดการแท็บ: action = list | switch (index) | new (url) | close (index)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"action":{"type":"string","enum":["list","switch","new","close"]},"index":{"type":"integer"},"url":{"type":"string"}},"required":["action"]})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, args: &Value) -> String {
        format!("แท็บ: {}", opt_str(args, "action").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        if opt_str(args, "action").as_deref() == Some("new") {
            return nav_assess(ctx, opt_str(args, "url"));
        }
        Assessment::default()
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let action = arg_str(&args, "action")?;
        let mut g = ensure(ctx).await?;
        let br = b(&mut g);
        let tabs = br.tabs().await?;
        let idx = opt_u64(&args, "index").map(|i| i as usize);
        match action.as_str() {
            "switch" | "close" => {
                let i = idx.ok_or_else(|| AppError::new("bad_args", "ต้องระบุ index"))?;
                let (tid, _, _) = tabs.get(i).cloned().ok_or_else(|| AppError::new("tabs", format!("ไม่มีแท็บที่ {i}")))?;
                if action == "close" {
                    br.cdp.call(None, "Target.closeTarget", json!({"targetId": tid})).await?;
                    if tid == br.target_id {
                        if let Some((other, _, _)) = br.tabs().await?.first().cloned() {
                            br.switch_to(&other).await?;
                        }
                    }
                } else {
                    br.switch_to(&tid).await?;
                }
            }
            "new" => {
                let url = opt_str(&args, "url").unwrap_or_else(|| "about:blank".into());
                let r = br.cdp.call(None, "Target.createTarget", json!({"url": url})).await?;
                let tid = r["targetId"].as_str().unwrap_or_default().to_string();
                br.switch_to(&tid).await?;
                br.wait_loaded(Duration::from_secs(15)).await;
            }
            _ => {}
        }
        let tabs = br.tabs().await?;
        let mut out = String::from("แท็บที่เปิดอยู่:\n");
        for (i, (tid, title, url)) in tabs.iter().enumerate() {
            out.push_str(&format!("{i}. {}{title} — {url}\n", if *tid == br.target_id { "▶ " } else { "" }));
        }
        if action != "list" {
            let snap = br.snapshot(true).await?;
            out.push('\n');
            out.push_str(&snap);
        }
        show(ctx, br, None, "").await;
        Ok(ToolOutput::text(out))
    }
}

#[async_trait]
impl Tool for Back {
    fn name(&self) -> &'static str {
        Self::NAME
    }
    fn description(&self) -> String {
        "ย้อนกลับหน้าก่อนหน้าในแท็บปัจจุบัน".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{}})
    }
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn group(&self) -> Group {
        Group::Browser
    }
    fn title(&self, _args: &Value) -> String {
        "ย้อนกลับ".into()
    }
    async fn execute(&self, ctx: &ToolCtx, _args: Value) -> AppResult<ToolOutput> {
        let mut g = ensure(ctx).await?;
        b(&mut g).eval("history.back(); true").await?;
        after_action(ctx, &mut g, "ย้อนกลับแล้ว").await
    }
}
