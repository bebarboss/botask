//! Tools for the app family and local apps:
//! * `open_file` — open a file with the configured app (".docx" → WordCraft …)
//! * DocAsk (only when `docask-cli.exe` sits beside `DocAsk.exe`): `docask_services`,
//!   `docask_search` (search only — the main one), `docask_ask`
//! * IncAsk: `incask_open_tickets` (write a ticket CSV, open it in IncAsk) and
//!   `incask_read_export` (read the CSV / HTML that IncAsk exported)
//!
//! CaseAsk is not connected, and no tool ever reads another app's session or cookies.

use super::*;
use std::process::Stdio;
use std::time::Duration;

const BLOCKED_EXT: &[&str] = &["exe", "bat", "cmd", "ps1", "vbs", "js", "jse", "wsf", "msi", "lnk", "scr", "com", "hta", "reg", "cpl"];

pub struct OpenFile;

#[async_trait]
impl Tool for OpenFile {
    fn name(&self) -> &'static str {
        "open_file"
    }
    fn description(&self) -> String {
        "เปิดไฟล์ด้วยแอปที่ตั้งไว้ในหน้า Connect (เช่น .docx → WordCraft, .xlsx → GridCraft, .pdf → PdfCraft) ให้ผู้ใช้ดู ห้ามใช้เปิดโปรแกรม".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("เปิดไฟล์ {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let ok = opt_str(args, "path").map(|p| ctx.resolve(&p).is_ok()).unwrap_or(false);
        Assessment { title: "เปิดไฟล์".into(), will_fail: !ok, ..Default::default() }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve(&arg_str(&args, "path")?)?;
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if BLOCKED_EXT.contains(&ext.as_str()) {
            return Err(AppError::new("blocked", "เปิดไฟล์โปรแกรม/สคริปต์ไม่ได้ — ใช้ได้กับเอกสารเท่านั้น"));
        }
        let with = crate::apps::open_path(&ctx.app, &path)?;
        Ok(ToolOutput { text: format!("เปิด {} ด้วย {with} แล้ว", path.display()), meta: Some(super::docs::file_meta(ctx, &path)), ..Default::default() })
    }
}

// ---------------------------------------------------------------- DocAsk

async fn docask(ctx: &ToolCtx, args: &[&str]) -> AppResult<String> {
    let cli = crate::apps::docask_cli(&ctx.app).ok_or_else(|| AppError::new("docask", "ไม่พบ docask-cli.exe"))?;
    let mut c = tokio::process::Command::new(cli);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    let out = tokio::select! {
        o = tokio::time::timeout(Duration::from_secs(120), c.output()) => o.map_err(|_| AppError::new("docask", "DocAsk ตอบช้าเกิน 120 วินาที"))??,
        _ = ctx.cancel.cancelled() => return Err(AppError::cancelled()),
    };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::new("docask", format!("DocAsk error: {}", err.trim().chars().take(600).collect::<String>())));
    }
    Ok(text)
}

fn docask_available(ctx: &ToolCtx) -> bool {
    crate::apps::docask_cli(&ctx.app).is_some()
}

pub struct DocaskServices;

#[async_trait]
impl Tool for DocaskServices {
    fn name(&self) -> &'static str {
        "docask_services"
    }
    fn description(&self) -> String {
        "รายชื่อคลังเอกสาร (service) ใน DocAsk ของเครื่องนี้ ใช้ก่อน docask_search เพื่อรู้ชื่อ service".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{}})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        docask_available(ctx)
    }
    fn title(&self, _args: &Value) -> String {
        "ดูคลังเอกสารใน DocAsk".into()
    }
    async fn execute(&self, ctx: &ToolCtx, _args: Value) -> AppResult<ToolOutput> {
        Ok(ToolOutput::text(docask(ctx, &["services", "--json"]).await?))
    }
}

pub struct DocaskSearch;

#[async_trait]
impl Tool for DocaskSearch {
    fn name(&self) -> &'static str {
        "docask_search"
    }
    fn description(&self) -> String {
        "ค้นเอกสารในเครื่องผ่าน DocAsk (ค้นอย่างเดียว ไม่เรียก LLM) คืนข้อความที่เกี่ยวข้องพร้อมชื่อไฟล์และหน้า — ใช้เป็นหลักแทน docask_ask".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string"},
            "service":{"type":"string","description":"ชื่อคลังเอกสาร (จาก docask_services) ว่าง = ทุกคลัง"},
            "top":{"type":"integer","description":"จำนวนผล (ค่าเริ่มต้น 8)"}},"required":["query"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        docask_available(ctx)
    }
    fn title(&self, args: &Value) -> String {
        format!("ค้นใน DocAsk \"{}\"", opt_str(args, "query").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let q = arg_str(&args, "query")?;
        let top = opt_u64(&args, "top").unwrap_or(8).clamp(1, 30).to_string();
        let mut a = vec!["search", "--query", q.as_str(), "--top", top.as_str(), "--json"];
        let svc = opt_str(&args, "service");
        if let Some(s) = &svc {
            a.extend(["--service", s.as_str()]);
        }
        Ok(ToolOutput::text(docask(ctx, &a).await?))
    }
}

pub struct DocaskAsk;

#[async_trait]
impl Tool for DocaskAsk {
    fn name(&self) -> &'static str {
        "docask_ask"
    }
    fn description(&self) -> String {
        "ให้ DocAsk ตอบคำถามจากเอกสาร (DocAsk เรียก LLM เอง ใช้ token เพิ่ม) ใช้เฉพาะเมื่อ docask_search ไม่พอ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"question":{"type":"string"},"service":{"type":"string"}},"required":["question"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        docask_available(ctx)
    }
    fn title(&self, args: &Value) -> String {
        format!("ถาม DocAsk \"{}\"", opt_str(args, "question").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let q = arg_str(&args, "question")?;
        let mut a = vec!["ask", "--question", q.as_str(), "--json"];
        let svc = opt_str(&args, "service");
        if let Some(s) = &svc {
            a.extend(["--service", s.as_str()]);
        }
        Ok(ToolOutput::text(docask(ctx, &a).await?))
    }
}

// ---------------------------------------------------------------- IncAsk

pub struct IncaskOpenTickets;

#[async_trait]
impl Tool for IncaskOpenTickets {
    fn name(&self) -> &'static str {
        "incask_open_tickets"
    }
    fn description(&self) -> String {
        "สร้างไฟล์ CSV ของ ticket (UTF-8 BOM) แล้วเปิดใน IncAsk ให้ผู้ใช้วิเคราะห์ต่อ — headers ควรมีเลข ticket, หัวข้อ, รายละเอียด, วันที่, สถานะ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string","description":"ชื่อไฟล์ .csv"},
            "headers":{"type":"array","items":{"type":"string"}},
            "rows":{"type":"array","items":{"type":"array","items":{}}}},"required":["path","headers","rows"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn available(&self, ctx: &ToolCtx) -> bool {
        crate::apps::find(&ctx.app, "IncAsk").is_some()
    }
    fn title(&self, args: &Value) -> String {
        format!("ส่ง ticket ให้ IncAsk ({})", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, _ctx: &ToolCtx, args: &Value) -> Assessment {
        let n = args.get("rows").and_then(Value::as_array).map(|r| r.len()).unwrap_or(0);
        Assessment { title: "สร้าง CSV แล้วเปิดใน IncAsk".into(), context: format!("{n} ticket"), ..Default::default() }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let out = super::docs::CreateCsv.execute(ctx, args).await?;
        let path = out.changed.first().cloned().unwrap_or_default();
        let inc = crate::apps::find(&ctx.app, "IncAsk").and_then(|a| a.exe).ok_or_else(|| AppError::new("incask", "ไม่พบ IncAsk ในเครื่องนี้"))?;
        std::process::Command::new(inc).arg(&path).spawn().map_err(|e| AppError::new("incask", format!("เปิด IncAsk ไม่ได้: {e}")))?;
        Ok(ToolOutput { text: format!("{}\nเปิดใน IncAsk แล้ว — เมื่อผู้ใช้ export ผลออกมา ใช้ incask_read_export อ่านต่อได้", out.text), ..out })
    }
}

pub struct IncaskReadExport;

/// Visible text of an HTML export (tags, scripts and styles removed).
pub fn html_to_text(html: &str) -> String {
    let re_drop = regex::Regex::new(r"(?is)<(script|style)[^>]*>.*?</(script|style)>").unwrap();
    let re_br = regex::Regex::new(r"(?i)<(br|/p|/tr|/h[1-6]|/li|/div)[^>]*>").unwrap();
    let re_cell = regex::Regex::new(r"(?i)</t[dh]>").unwrap();
    let re_tag = regex::Regex::new(r"(?s)<[^>]+>").unwrap();
    let s = re_drop.replace_all(html, "");
    let s = re_br.replace_all(&s, "\n");
    let s = re_cell.replace_all(&s, " | ");
    let s = re_tag.replace_all(&s, "");
    let s = s.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[async_trait]
impl Tool for IncaskReadExport {
    fn name(&self) -> &'static str {
        "incask_read_export"
    }
    fn description(&self) -> String {
        "อ่านไฟล์ที่ IncAsk export ออกมา (.csv หรือ .html) เป็นข้อความเพื่อใช้ต่อ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("อ่านผลจาก IncAsk {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve_read(&arg_str(&args, "path")?)?;
        let bytes = std::fs::read(&path)?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_start_matches('\u{feff}');
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let body = if ext == "html" || ext == "htm" { html_to_text(text) } else { text.to_string() };
        Ok(ToolOutput::text(body))
    }
}
