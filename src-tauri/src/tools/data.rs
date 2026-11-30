//! Look first, then read only what is needed: `inspect_file`, `read_columns`, `read_rows`,
//! `read_pages`. Thin wrappers over `docread`; all read-only and size-capped.

use super::docread;
use super::*;

/// OCR on CPU takes a while per page: at most this many scanned pages per read_pages call.
const OCR_PAGES_PER_CALL: usize = 3;

fn is_image(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"].contains(&e.to_string_lossy().to_lowercase().as_str()))
}

fn path_arg(ctx: &ToolCtx, args: &Value) -> AppResult<std::path::PathBuf> {
    let p = ctx.resolve_read(&arg_str(args, "path")?)?;
    if p.is_dir() {
        return Err(AppError::new("is_dir", "path นี้เป็นโฟลเดอร์ — ใช้ list แทน"));
    }
    Ok(p)
}

fn str_list(args: &Value, k: &str) -> Vec<String> {
    match args.get(k) {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))).collect(),
        Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    }
}

// ---------------------------------------------------------------- inspect_file

pub struct InspectFile;

#[async_trait]
impl Tool for InspectFile {
    fn name(&self) -> &'static str {
        "inspect_file"
    }
    fn description(&self) -> String {
        "ดูโครงสร้างไฟล์ก่อนอ่าน (ไม่คืนเนื้อหาทั้งไฟล์): Excel/CSV = ชีต คอลัมน์ ชนิดข้อมูล จำนวนแถว ตัวอย่าง 3 แถว · PDF/Word = จำนวนหน้า หัวข้อ สารบัญ · ไฟล์ข้อความ = ขนาดและบรรทัดแรก ใช้ก่อนอ่านไฟล์ที่ไม่รู้ขนาดเสมอ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("ดูโครงสร้าง {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let p = path_arg(ctx, &args)?;
        let out = tokio::task::spawn_blocking(move || docread::inspect(&p)).await.map_err(|e| AppError::new("join", e.to_string()))??;
        Ok(ToolOutput::text(out))
    }
}

// ---------------------------------------------------------------- read_columns / read_rows

pub struct ReadColumns;

#[async_trait]
impl Tool for ReadColumns {
    fn name(&self) -> &'static str {
        "read_columns"
    }
    fn description(&self) -> String {
        "อ่านเฉพาะคอลัมน์ที่เลือกจาก Excel/CSV (ชื่อหัวคอลัมน์ ตัวอักษร A/B หรือเลข 1,2…) ทีละช่วงแถว ผลมีเลขแถวและบอก start ของช่วงถัดไป".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "columns":{"type":"array","items":{"type":"string"},"description":"คอลัมน์ที่ต้องการ"},
            "sheet":{"type":"string","description":"ชื่อชีต (ไม่ใส่ = ชีตแรกที่มีข้อมูล)"},
            "start":{"type":"integer","description":"แถวข้อมูลเริ่ม นับจาก 1"},
            "count":{"type":"integer","description":"จำนวนแถว (สูงสุดตามขนาดผลต่อครั้ง)"}},"required":["path","columns"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("อ่านคอลัมน์ {} จาก {}", str_list(args, "columns").join(", "), opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let cols = str_list(&args, "columns");
        if cols.is_empty() {
            return Err(AppError::new("bad_args", "ระบุ columns อย่างน้อย 1 คอลัมน์ (ดูชื่อด้วย inspect_file)"));
        }
        read_table(ctx, args, cols).await
    }
}

pub struct ReadRows;

#[async_trait]
impl Tool for ReadRows {
    fn name(&self) -> &'static str {
        "read_rows"
    }
    fn description(&self) -> String {
        "อ่านช่วงแถวจาก Excel/CSV (ทุกคอลัมน์ หรือเฉพาะ columns) ผลมีเลขแถวและบอก start ของช่วงถัดไป".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "sheet":{"type":"string"},
            "start":{"type":"integer","description":"แถวข้อมูลเริ่ม นับจาก 1"},
            "count":{"type":"integer"},
            "columns":{"type":"array","items":{"type":"string"}}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("อ่านแถว {}+ จาก {}", opt_u64(args, "start").unwrap_or(1), opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let cols = str_list(&args, "columns");
        read_table(ctx, args, cols).await
    }
}

async fn read_table(ctx: &ToolCtx, args: Value, cols: Vec<String>) -> AppResult<ToolOutput> {
    let p = path_arg(ctx, &args)?;
    if docread::kind_of(&p) != Some(docread::Kind::Table) {
        return Err(AppError::new("docread", "ใช้กับ .xlsx .xls .csv .tsv .ods — PDF/Word ใช้ read_pages ไฟล์ข้อความใช้ read"));
    }
    let sheet = opt_str(&args, "sheet");
    let start = opt_u64(&args, "start").unwrap_or(1) as usize;
    let count = opt_u64(&args, "count").unwrap_or(200) as usize;
    tokio::task::spawn_blocking(move || {
        let tables = docread::tables(&p)?;
        let t = docread::pick_sheet(&tables, sheet.as_deref())?;
        let idx = docread::resolve_columns(t, &cols)?;
        Ok(ToolOutput::text(docread::read_rows(t, start, count, &idx)))
    })
    .await
    .map_err(|e| AppError::new("join", e.to_string()))?
}

// ---------------------------------------------------------------- read_pages

pub struct ReadPages;

#[async_trait]
impl Tool for ReadPages {
    fn name(&self) -> &'static str {
        "read_pages"
    }
    fn description(&self) -> String {
        "อ่านช่วงหน้าจาก PDF/Word (from–to นับจาก 1) ผลบอก from ของช่วงถัดไป ดูสารบัญ/หัวข้อด้วย inspect_file ก่อนแล้วอ่านเฉพาะหน้าที่เกี่ยวข้อง".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "from":{"type":"integer"},
            "to":{"type":"integer"}},"required":["path","from"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        let from = opt_u64(args, "from").unwrap_or(1);
        format!("อ่านหน้า {from}–{} ของ {}", opt_u64(args, "to").unwrap_or(from), opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let p = path_arg(ctx, &args)?;
        let from = opt_u64(&args, "from").unwrap_or(1) as usize;
        let to = opt_u64(&args, "to").map(|t| t as usize).unwrap_or(from);
        // an image file is one page: its text comes from OCR on this machine
        if is_image(&p) {
            if !crate::ocr::installed(&ctx.app) {
                return Err(AppError::new("ocr_missing", "ไฟล์นี้เป็นรูปภาพ — ต้องติดตั้ง Typhoon OCR (ตั้งค่า › การอ่านรูปภาพ) ถึงจะอ่านข้อความได้".to_string() + if ctx.vision { " หรือใช้ view_page ให้โมเดลดูรูป" } else { "" }));
            }
            let bytes = std::fs::read(&p)?;
            let text = crate::ocr::ocr_image(&ctx.app, bytes, &ctx.cancel).await?;
            let paged = docread::Paged { pages: vec![text], page_source: "รูปภาพ (OCR บนเครื่อง)", ..Default::default() };
            return Ok(ToolOutput::text(docread::read_pages(&paged, 1, 1)));
        }
        let path = p.clone();
        let paged = tokio::task::spawn_blocking(move || docread::pages(&path)).await.map_err(|e| AppError::new("join", e.to_string()))??;
        let mut paged = (*paged).clone();
        // scanned PDF pages (no text layer): OCR the requested ones, a few per call
        let is_pdf = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        let empty: Vec<usize> = (from.max(1)..=to.max(from).min(paged.pages.len())).filter(|n| paged.pages[n - 1].trim().chars().count() < 20).collect();
        let mut note = String::new();
        if is_pdf && !empty.is_empty() {
            if crate::ocr::installed(&ctx.app) {
                for n in empty.iter().take(OCR_PAGES_PER_CALL) {
                    let (path, page) = (p.clone(), *n);
                    let png = tokio::task::spawn_blocking(move || crate::ocr::render_pdf_page(&path, page)).await.map_err(|e| AppError::new("join", e.to_string()))??;
                    let text = crate::ocr::ocr_image(&ctx.app, png, &ctx.cancel).await?;
                    paged.pages[n - 1] = format!("(OCR บนเครื่อง)
{text}");
                }
                if empty.len() > OCR_PAGES_PER_CALL {
                    note = format!("
(หน้าที่เป็นภาพสแกน OCR ได้ครั้งละ {OCR_PAGES_PER_CALL} หน้า — อ่านช่วงถัดไปแยกอีกครั้ง)");
                }
            } else {
                note = format!(
                    "
(หน้า {} ไม่มีข้อความ น่าจะเป็นภาพสแกน — ติดตั้ง Typhoon OCR ที่ ตั้งค่า › การอ่านรูปภาพ เพื่ออ่านหน้าเหล่านี้{})",
                    empty.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", "),
                    if ctx.vision { " หรือใช้ view_page ให้โมเดลดูทีละหน้า" } else { "" }
                );
            }
        }
        Ok(ToolOutput::text(docread::read_pages(&paged, from, to) + &note))
    }
}

// ---------------------------------------------------------------- view_page (vision models only)

pub struct ViewPage;

#[async_trait]
impl Tool for ViewPage {
    fn name(&self) -> &'static str {
        "view_page"
    }
    fn description(&self) -> String {
        "ส่งภาพของหน้า PDF หนึ่งหน้า หรือไฟล์รูป ให้โมเดลดู — ใช้เฉพาะเมื่อต้องเห็นภาพจริง (แผนภาพ ลายมือ หน้าที่ OCR อ่านไม่ได้) ปกติให้อ่านข้อความด้วย read_pages ก่อน".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string"},"page":{"type":"integer","description":"หน้า PDF (นับจาก 1) ไม่ต้องใส่สำหรับไฟล์รูป"}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    /// only for models that accept images
    fn available(&self, ctx: &ToolCtx) -> bool {
        ctx.vision
    }
    fn title(&self, args: &Value) -> String {
        format!("ดูภาพหน้า {} ของ {}", opt_u64(args, "page").unwrap_or(1), opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let p = path_arg(ctx, &args)?;
        let page = opt_u64(&args, "page").unwrap_or(1).max(1) as usize;
        let bytes = if is_image(&p) {
            std::fs::read(&p)?
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            let path = p.clone();
            tokio::task::spawn_blocking(move || crate::ocr::render_pdf_page(&path, page)).await.map_err(|e| AppError::new("join", e.to_string()))??
        } else {
            return Err(AppError::new("bad_args", "view_page ใช้กับ PDF หรือไฟล์รูป"));
        };
        // keep the image modest: the gateway charges by image size
        let png = tokio::task::spawn_blocking(move || crate::ocr::fit_image(&bytes, 1600)).await.map_err(|e| AppError::new("join", e.to_string()))??;
        use base64::Engine;
        let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
        Ok(ToolOutput { text: format!("ส่งภาพหน้า {page} ให้ดูแล้ว (ข้อความถัดไป)"), image: Some(url), ..Default::default() })
    }
}
