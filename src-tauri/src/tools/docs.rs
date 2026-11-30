//! Document tools. The bot sends *structured JSON* (never raw file bytes) and Rust builds the
//! file: CSV (UTF-8 BOM so Excel shows Thai), XLSX (rust_xlsxwriter: sheets, formulas, frozen
//! header, auto column width), DOCX (docx-rs: headings, paragraphs, lists, tables, Thai font)
//! and PDF (HTML printed by WebView2's PrintToPdf so Thai shapes correctly).

use super::*;
use std::path::{Path, PathBuf};

pub const THAI_DOC_FONT: &str = "Leelawadee UI";

/// Resolve the output path: a bare name goes into the work folder; the extension is enforced.
fn out_path(ctx: &ToolCtx, args: &Value, ext: &str) -> AppResult<PathBuf> {
    let mut p = arg_str(args, "path")?;
    if !p.to_lowercase().ends_with(&format!(".{ext}")) {
        p.push('.');
        p.push_str(ext);
    }
    let path = ctx.resolve(&p)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(path)
}

pub fn file_meta(ctx: &ToolCtx, path: &Path) -> Value {
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    let app = crate::apps::app_for_ext(&ctx.app, &ext).map(|a| a.name);
    json!({"file": {"path": path.to_string_lossy(), "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), "app": app}})
}

fn done(ctx: &ToolCtx, path: &Path, what: &str) -> ToolOutput {
    ToolOutput {
        text: format!("สร้าง{what}แล้ว: {}", path.display()),
        meta: Some(file_meta(ctx, path)),
        changed: vec![path.to_string_lossy().into_owned()],
        ..Default::default()
    }
}

fn cell_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn rows_of(v: Option<&Value>) -> Vec<Vec<Value>> {
    v.and_then(Value::as_array)
        .map(|rows| rows.iter().map(|r| r.as_array().cloned().unwrap_or_else(|| vec![r.clone()])).collect())
        .unwrap_or_default()
}

/// `rows_from`: take headers + rows from a CSV/Excel file (e.g. `summarize_rows` output) so the
/// model doesn't have to repeat every row in its answer. Optional `columns` picks and orders.
/// (headers, rows)
type FileRows = (Vec<String>, Vec<Vec<Value>>);

fn rows_from_file(ctx: &ToolCtx, spec: &Value, limit: usize) -> AppResult<Option<FileRows>> {
    let Some(src) = spec.get("rows_from").and_then(Value::as_str).filter(|s| !s.is_empty()) else { return Ok(None) };
    let path = ctx.resolve_read(src)?;
    let tables = super::docread::tables(&path)?;
    let t = super::docread::pick_sheet(&tables, spec.get("from_sheet").and_then(Value::as_str))?;
    let wanted = strings(spec.get("columns"));
    let idx: Vec<usize> = if wanted.is_empty() { (0..t.header.len()).collect() } else { super::docread::resolve_columns(t, &wanted)? };
    let headers = idx.iter().map(|i| t.header[*i].clone()).collect();
    let rows = t
        .rows
        .iter()
        .take(limit)
        .map(|r| {
            idx.iter()
                .map(|i| {
                    let s = &r[*i];
                    // numbers become numbers, but codes with a leading zero stay text
                    match s.parse::<f64>() {
                        Ok(n) if !(s.len() > 1 && s.starts_with('0') && !s.starts_with("0.")) && n.is_finite() => json!(n),
                        _ => Value::String(s.clone()),
                    }
                })
                .collect()
        })
        .collect();
    Ok(Some((headers, rows)))
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().map(cell_text).collect()).unwrap_or_default()
}

async fn write_assess(ctx: &ToolCtx, args: &Value, ext: &str, what: &str) -> Assessment {
    match out_path(ctx, args, ext) {
        Ok(p) => Assessment {
            title: format!("สร้าง{what}"),
            context: if p.exists() { format!("เขียนทับ {}", p.display()) } else { p.display().to_string() },
            ..Default::default()
        },
        Err(e) => Assessment { title: format!("สร้าง{what}"), context: e.message, will_fail: true, ..Default::default() },
    }
}

// ---------------------------------------------------------------- CSV

pub struct CreateCsv;

#[async_trait]
impl Tool for CreateCsv {
    fn name(&self) -> &'static str {
        "create_csv"
    }
    fn description(&self) -> String {
        "สร้างไฟล์ CSV (UTF-8 BOM เปิดใน Excel แล้วภาษาไทยไม่เพี้ยน) จาก headers + rows".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string","description":"ชื่อไฟล์หรือ path (.csv)"},
            "headers":{"type":"array","items":{"type":"string"}},
            "rows":{"type":"array","items":{"type":"array","items":{}}}},"required":["path","rows"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("สร้าง CSV {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        write_assess(ctx, args, "csv", "ไฟล์ CSV").await
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = out_path(ctx, &args, "csv")?;
        crate::snapshots::before_change(ctx, &path)?;
        let mut buf: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
        {
            let mut w = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(&mut buf);
            let headers = strings(args.get("headers"));
            if !headers.is_empty() {
                w.write_record(&headers).map_err(|e| AppError::new("csv", e.to_string()))?;
            }
            for r in rows_of(args.get("rows")) {
                w.write_record(r.iter().map(cell_text)).map_err(|e| AppError::new("csv", e.to_string()))?;
            }
            w.flush()?;
        }
        std::fs::write(&path, buf)?;
        Ok(done(ctx, &path, "ไฟล์ CSV"))
    }
}

// ---------------------------------------------------------------- XLSX

pub struct CreateXlsx;

#[async_trait]
impl Tool for CreateXlsx {
    fn name(&self) -> &'static str {
        "create_xlsx"
    }
    fn description(&self) -> String {
        "สร้างไฟล์ Excel (.xlsx) หลายชีตได้ ค่าที่ขึ้นต้นด้วย = เป็นสูตร (เช่น \"=SUM(B2:B10)\") ตัวเลขส่งเป็น number หัวตารางตรึงไว้และกว้างคอลัมน์อัตโนมัติ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "sheets":{"type":"array","items":{"type":"object","properties":{
                "name":{"type":"string"},
                "headers":{"type":"array","items":{"type":"string"}},
                "rows":{"type":"array","items":{"type":"array","items":{}}},
                "rows_from":{"type":"string","description":"เอาหัวตาราง+แถวจากไฟล์ CSV/Excel แทน rows (เช่น ไฟล์ผลของ summarize_rows)"},
                "columns":{"type":"array","items":{"type":"string"},"description":"ใช้กับ rows_from: เลือกคอลัมน์"},
                "freeze_header":{"type":"boolean","description":"ค่าเริ่มต้น true"}},"required":["name"]}}},"required":["path","sheets"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("สร้าง Excel {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        write_assess(ctx, args, "xlsx", "ไฟล์ Excel").await
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        use rust_xlsxwriter::{Color, Format, FormatBorder, Workbook};
        let path = out_path(ctx, &args, "xlsx")?;
        let sheets = args.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
        if sheets.is_empty() {
            return Err(AppError::new("bad_args", "ต้องมีอย่างน้อย 1 ชีต"));
        }
        let xe = |e: rust_xlsxwriter::XlsxError| AppError::new("xlsx", e.to_string());
        let mut wb = Workbook::new();
        let head = Format::new().set_bold().set_background_color(Color::RGB(0xE8EEF7)).set_border_bottom(FormatBorder::Thin).set_font_name(THAI_DOC_FONT);
        let body = Format::new().set_font_name(THAI_DOC_FONT);
        for (i, sh) in sheets.iter().enumerate() {
            let ws = wb.add_worksheet();
            let mut name: String = sh.get("name").and_then(Value::as_str).unwrap_or("Sheet").chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
            if name.trim().is_empty() {
                name = format!("Sheet{}", i + 1);
            }
            ws.set_name(&name).map_err(xe)?;
            let from = rows_from_file(ctx, sh, 1_000_000)?;
            let headers = match &from {
                Some((h, _)) if strings(sh.get("headers")).is_empty() => h.clone(),
                _ => strings(sh.get("headers")),
            };
            let rows = match from {
                Some((_, r)) => r,
                None => rows_of(sh.get("rows")),
            };
            let mut r0 = 0u32;
            if !headers.is_empty() {
                for (c, h) in headers.iter().enumerate() {
                    ws.write_string_with_format(0, c as u16, h, &head).map_err(xe)?;
                }
                r0 = 1;
                if sh.get("freeze_header").and_then(Value::as_bool).unwrap_or(true) {
                    ws.set_freeze_panes(1, 0).map_err(xe)?;
                }
            }
            for (ri, row) in rows.iter().enumerate() {
                let r = r0 + ri as u32;
                for (c, v) in row.iter().enumerate() {
                    let c = c as u16;
                    match v {
                        Value::Number(n) => {
                            ws.write_number_with_format(r, c, n.as_f64().unwrap_or(0.0), &body).map_err(xe)?;
                        }
                        Value::Bool(b) => {
                            ws.write_boolean_with_format(r, c, *b, &body).map_err(xe)?;
                        }
                        Value::Null => {}
                        Value::String(s) if s.starts_with('=') && s.len() > 1 => {
                            ws.write_formula_with_format(r, c, s.as_str(), &body).map_err(xe)?;
                        }
                        // strings stay text (IDs / phone numbers keep their leading zeros)
                        Value::String(s) => {
                            ws.write_string_with_format(r, c, s, &body).map_err(xe)?;
                        }
                        other => {
                            ws.write_string_with_format(r, c, other.to_string(), &body).map_err(xe)?;
                        }
                    }
                }
            }
            ws.autofit();
        }
        crate::snapshots::before_change(ctx, &path)?;
        wb.save(&path).map_err(xe)?;
        Ok(done(ctx, &path, "ไฟล์ Excel"))
    }
}

// ---------------------------------------------------------------- blocks shared by DOCX and PDF

fn doc_schema() -> Value {
    json!({"type":"object","properties":{
        "path":{"type":"string"},
        "title":{"type":"string"},
        "blocks":{"type":"array","items":{"type":"object","properties":{
            "type":{"type":"string","enum":["heading","paragraph","bullets","numbered","table"]},
            "text":{"type":"string"},
            "level":{"type":"integer","description":"หัวข้อระดับ 1-3"},
            "items":{"type":"array","items":{"type":"string"}},
            "headers":{"type":"array","items":{"type":"string"}},
            "rows":{"type":"array","items":{"type":"array","items":{}}},
            "rows_from":{"type":"string","description":"table: เอาแถวจากไฟล์ CSV/Excel (สูงสุด 500 แถว)"},
            "columns":{"type":"array","items":{"type":"string"}}},"required":["type"]}}},"required":["path","blocks"]})
}

pub struct CreateDocx;

#[async_trait]
impl Tool for CreateDocx {
    fn name(&self) -> &'static str {
        "create_docx"
    }
    fn description(&self) -> String {
        "สร้างเอกสาร Word (.docx) ฟอนต์ไทย จาก title + blocks (heading, paragraph, bullets, numbered, table) ใช้ **ตัวหนา** ในข้อความได้".into()
    }
    fn schema(&self) -> Value {
        doc_schema()
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("สร้าง Word {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        write_assess(ctx, args, "docx", "เอกสาร Word").await
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        use docx_rs::*;
        let path = out_path(ctx, &args, "docx")?;
        let fonts = || RunFonts::new().ascii(THAI_DOC_FONT).hi_ansi(THAI_DOC_FONT).east_asia(THAI_DOC_FONT).cs(THAI_DOC_FONT);
        let runs = |text: &str, size: usize, bold: bool| -> Vec<Run> {
            text.split("**")
                .enumerate()
                .filter(|(_, s)| !s.is_empty())
                .map(|(i, s)| {
                    let r = Run::new().add_text(s).fonts(fonts()).size(size);
                    if bold || i % 2 == 1 {
                        r.bold()
                    } else {
                        r
                    }
                })
                .collect()
        };
        let para = |text: &str, size: usize, bold: bool| {
            let mut p = Paragraph::new();
            for r in runs(text, size, bold) {
                p = p.add_run(r);
            }
            p
        };
        let mut doc = Docx::new().default_fonts(fonts()).default_size(28);
        if let Some(t) = opt_str(&args, "title") {
            doc = doc.add_paragraph(para(&t, 44, true).align(AlignmentType::Center));
        }
        let blocks = args.get("blocks").and_then(Value::as_array).cloned().unwrap_or_default();
        for b in &blocks {
            let text = b.get("text").and_then(Value::as_str).unwrap_or_default();
            match b.get("type").and_then(Value::as_str).unwrap_or("paragraph") {
                "heading" => {
                    let level = b.get("level").and_then(Value::as_u64).unwrap_or(1).clamp(1, 3) as usize;
                    let size = [36, 32, 30][level - 1];
                    doc = doc.add_paragraph(para(text, size, true));
                }
                "bullets" | "numbered" => {
                    let numbered = b["type"] == "numbered";
                    for (i, it) in strings(b.get("items")).iter().enumerate() {
                        let prefix = if numbered { format!("{}. ", i + 1) } else { "• ".to_string() };
                        doc = doc.add_paragraph(para(&format!("{prefix}{it}"), 28, false).indent(Some(360), None, None, None));
                    }
                }
                "table" => {
                    // a Word table from a file stays readable up to a few hundred rows
                    let from = rows_from_file(ctx, b, 500)?;
                    let headers = match &from {
                        Some((h, _)) if strings(b.get("headers")).is_empty() => h.clone(),
                        _ => strings(b.get("headers")),
                    };
                    let body_rows = match from {
                        Some((_, r)) => r,
                        None => rows_of(b.get("rows")),
                    };
                    let mut rows = Vec::new();
                    if !headers.is_empty() {
                        rows.push(TableRow::new(headers.iter().map(|h| TableCell::new().add_paragraph(para(h, 26, true)).shading(Shading::new().fill("E8EEF7"))).collect()));
                    }
                    for r in body_rows {
                        rows.push(TableRow::new(r.iter().map(|c| TableCell::new().add_paragraph(para(&cell_text(c), 26, false))).collect()));
                    }
                    if !rows.is_empty() {
                        doc = doc.add_table(Table::new(rows));
                        doc = doc.add_paragraph(Paragraph::new());
                    }
                }
                _ => {
                    for line in text.split('\n') {
                        doc = doc.add_paragraph(para(line, 28, false));
                    }
                }
            }
        }
        crate::snapshots::before_change(ctx, &path)?;
        let file = std::fs::File::create(&path)?;
        doc.build().pack(file).map_err(|e| AppError::new("docx", e.to_string()))?;
        Ok(done(ctx, &path, "เอกสาร Word"))
    }
}

// ---------------------------------------------------------------- PDF

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn inline_html(s: &str) -> String {
    esc(s).split("**").enumerate().map(|(i, p)| if i % 2 == 1 { format!("<b>{p}</b>") } else { p.to_string() }).collect::<String>().replace('\n', "<br>")
}

/// Structured blocks → printable HTML body.
pub fn blocks_to_html(title: Option<&str>, blocks: &[Value]) -> String {
    let mut h = String::new();
    if let Some(t) = title {
        h.push_str(&format!("<h1 class=\"title\">{}</h1>", inline_html(t)));
    }
    for b in blocks {
        let text = b.get("text").and_then(Value::as_str).unwrap_or_default();
        match b.get("type").and_then(Value::as_str).unwrap_or("paragraph") {
            "heading" => {
                let l = b.get("level").and_then(Value::as_u64).unwrap_or(1).clamp(1, 3) + 1;
                h.push_str(&format!("<h{l}>{}</h{l}>", inline_html(text)));
            }
            "bullets" | "numbered" => {
                let tag = if b["type"] == "numbered" { "ol" } else { "ul" };
                h.push_str(&format!("<{tag}>"));
                for it in strings(b.get("items")) {
                    h.push_str(&format!("<li>{}</li>", inline_html(&it)));
                }
                h.push_str(&format!("</{tag}>"));
            }
            "table" => {
                h.push_str("<table>");
                let headers = strings(b.get("headers"));
                if !headers.is_empty() {
                    h.push_str("<thead><tr>");
                    for x in headers {
                        h.push_str(&format!("<th>{}</th>", inline_html(&x)));
                    }
                    h.push_str("</tr></thead>");
                }
                h.push_str("<tbody>");
                for r in rows_of(b.get("rows")) {
                    h.push_str("<tr>");
                    for c in r {
                        h.push_str(&format!("<td>{}</td>", inline_html(&cell_text(&c))));
                    }
                    h.push_str("</tr>");
                }
                h.push_str("</tbody></table>");
            }
            _ => h.push_str(&format!("<p>{}</p>", inline_html(text))),
        }
    }
    h
}

pub const PRINT_CSS: &str = r#"
html,body{background:#fff!important;color:#111!important;margin:0;padding:0}
body{font-family:'IBM Plex Sans Thai',sans-serif;font-size:11pt;line-height:1.6}
#root{display:none}
.doc{padding:0}
h1.title{font-size:20pt;text-align:center;margin:0 0 16pt}
h2{font-size:16pt;margin:16pt 0 6pt}h3{font-size:13pt;margin:12pt 0 4pt}h4{font-size:12pt;margin:10pt 0 4pt}
p{margin:0 0 6pt}ul,ol{margin:0 0 8pt 18pt;padding:0}
table{border-collapse:collapse;width:100%;margin:6pt 0 12pt;font-size:10pt}
th,td{border:1px solid #bbb;padding:4pt 6pt;text-align:left;vertical-align:top}
th{background:#e8eef7}
tr{page-break-inside:avoid}
"#;

pub struct CreatePdf;

#[async_trait]
impl Tool for CreatePdf {
    fn name(&self) -> &'static str {
        "create_pdf"
    }
    fn description(&self) -> String {
        "สร้างไฟล์ PDF (A4) ภาษาไทยถูกต้อง จาก title + blocks แบบเดียวกับ create_docx".into()
    }
    fn schema(&self) -> Value {
        doc_schema()
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Docs
    }
    fn title(&self, args: &Value) -> String {
        format!("สร้าง PDF {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        write_assess(ctx, args, "pdf", "ไฟล์ PDF").await
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = out_path(ctx, &args, "pdf")?;
        let mut blocks = args.get("blocks").and_then(Value::as_array).cloned().unwrap_or_default();
        // tables with rows_from: fill them from the file before rendering
        for b in blocks.iter_mut() {
            if let Some((headers, rows)) = rows_from_file(ctx, b, 500)? {
                if strings(b.get("headers")).is_empty() {
                    b["headers"] = json!(headers);
                }
                b["rows"] = json!(rows);
            }
        }
        let body = blocks_to_html(opt_str(&args, "title").as_deref(), &blocks);
        crate::snapshots::before_change(ctx, &path)?;
        crate::pdf::print_html_to_pdf(&ctx.app, PRINT_CSS, &body, &path).await?;
        Ok(done(ctx, &path, "ไฟล์ PDF"))
    }
}
