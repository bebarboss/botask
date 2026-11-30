//! Look first, then read only what is needed: `inspect_file`, `read_columns`, `read_rows`,
//! `read_pages`. Thin wrappers over `docread`; all read-only and size-capped.

use super::docread;
use super::*;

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
        tokio::task::spawn_blocking(move || {
            let paged = docread::pages(&p)?;
            Ok(ToolOutput::text(docread::read_pages(&paged, from, to)))
        })
        .await
        .map_err(|e| AppError::new("join", e.to_string()))?
    }
}
