//! Look at a document's structure first, then read only the parts that matter.
//!
//! * tables — .xlsx .xlsm .xls .ods (calamine), .csv .tsv: sheets, columns with their data
//!   types, row counts, a few sample rows; then chosen columns or a range of rows
//! * pages — .pdf (pdf-extract per page, lopdf outline), .docx (page breaks Word saved,
//!   heading styles): page count, headings, table of contents; then a range of pages
//!
//! Nothing here returns a whole file: every reader stops at `OUT_CHARS` and says where to
//! continue. Parsed files are cached by path + modified time, so paging through a big workbook
//! doesn't re-parse it on every call.

use ask_core::{AppError, AppResult};
use parking_lot::Mutex;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Max characters one reader call returns.
pub const OUT_CHARS: usize = 6_000;
/// Max characters of one cell in row/column output.
const CELL_CHARS: usize = 600;
/// Max characters of one cell in the inspect sample.
const SAMPLE_CELL_CHARS: usize = 60;

// ---------------------------------------------------------------- kinds

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Table,
    Pages,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "xlsx" | "xlsm" | "xls" | "ods" | "csv" | "tsv" => Some(Kind::Table),
        "pdf" | "docx" => Some(Kind::Pages),
        _ => None,
    }
}

fn err(path: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::new("docread", format!("อ่าน {} ไม่ได้: {e}", path.display()))
}

// ---------------------------------------------------------------- tables

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub name: String,
    pub header: Vec<String>,
    /// data rows (after the header), each as long as the header
    pub rows: Vec<Vec<String>>,
    /// 1-based row number of the header in the source sheet (data row i is at header_row + 1 + i)
    pub header_row: usize,
}

fn cell_text(c: &calamine::Data) -> String {
    use calamine::{Data, DataType};
    match c {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::Float(f) => format!("{f}"),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
        Data::DateTime(_) => c
            .as_datetime()
            .map(|d| if d.time() == chrono::NaiveTime::MIN { d.format("%Y-%m-%d").to_string() } else { d.format("%Y-%m-%d %H:%M").to_string() })
            .unwrap_or_else(|| c.to_string()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

/// First non-empty row is the header; blank header cells get their column letter.
fn to_table(name: String, grid: Vec<Vec<String>>) -> Table {
    let width = grid.iter().map(|r| r.len()).max().unwrap_or(0);
    let Some(h) = grid.iter().position(|r| r.iter().any(|c| !c.is_empty())) else {
        return Table { name, ..Default::default() };
    };
    let mut header: Vec<String> = grid[h].clone();
    header.resize(width, String::new());
    for (i, c) in header.iter_mut().enumerate() {
        if c.is_empty() {
            *c = col_letter(i);
        }
    }
    let rows = grid
        .into_iter()
        .skip(h + 1)
        .map(|mut r| {
            r.resize(width, String::new());
            r
        })
        // trailing blank rows are noise
        .collect::<Vec<_>>();
    let last = rows.iter().rposition(|r| r.iter().any(|c| !c.is_empty())).map(|i| i + 1).unwrap_or(0);
    Table { name, header, rows: rows.into_iter().take(last).collect(), header_row: h + 1 }
}

fn load_tables_uncached(path: &Path) -> AppResult<Vec<Table>> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "csv" || ext == "tsv" {
        let bytes = std::fs::read(path).map_err(|e| err(path, e))?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let delim = if ext == "tsv" { b'\t' } else { sniff_delimiter(text) };
        let mut rdr = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delim).from_reader(text.as_bytes());
        let grid: Vec<Vec<String>> = rdr.records().filter_map(Result::ok).map(|r| r.iter().map(|c| c.trim().to_string()).collect()).collect();
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(vec![to_table(name, grid)]);
    }
    use calamine::{open_workbook_auto, Reader};
    let mut wb = open_workbook_auto(path).map_err(|e| err(path, e))?;
    let mut out = Vec::new();
    for name in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let grid: Vec<Vec<String>> = range.rows().map(|r| r.iter().map(cell_text).collect()).collect();
        out.push(to_table(name, grid));
    }
    Ok(out)
}

/// `,` unless `;` or tab is clearly the separator of the first line.
fn sniff_delimiter(text: &str) -> u8 {
    let first = text.lines().next().unwrap_or_default();
    let count = |c: char| first.matches(c).count();
    let (comma, semi, tab) = (count(','), count(';'), count('\t'));
    if tab > comma && tab >= semi {
        b'\t'
    } else if semi > comma {
        b';'
    } else {
        b','
    }
}

pub fn col_letter(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}

fn letter_index(s: &str) -> Option<usize> {
    if s.is_empty() || s.len() > 3 || !s.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut n = 0usize;
    for c in s.to_ascii_uppercase().bytes() {
        n = n * 26 + (c - b'A' + 1) as usize;
    }
    Some(n - 1)
}

/// A column by header name (exact, then case-insensitive, then "contains"), letter (A, AB)
/// or 1-based number.
pub fn find_column(t: &Table, wanted: &str) -> Option<usize> {
    let w = wanted.trim();
    if let Some(i) = t.header.iter().position(|h| h == w) {
        return Some(i);
    }
    let wl = w.to_lowercase();
    if let Some(i) = t.header.iter().position(|h| h.to_lowercase() == wl) {
        return Some(i);
    }
    if let Ok(n) = w.parse::<usize>() {
        if n >= 1 && n <= t.header.len() {
            return Some(n - 1);
        }
    }
    if let Some(i) = letter_index(w).filter(|i| *i < t.header.len()) {
        return Some(i);
    }
    let hits: Vec<usize> = t.header.iter().enumerate().filter(|(_, h)| h.to_lowercase().contains(&wl)).map(|(i, _)| i).collect();
    (hits.len() == 1).then(|| hits[0])
}

pub fn pick_sheet<'a>(tables: &'a [Table], sheet: Option<&str>) -> AppResult<&'a Table> {
    match sheet.map(str::trim).filter(|s| !s.is_empty()) {
        None => tables.iter().find(|t| !t.rows.is_empty()).or(tables.first()).ok_or_else(|| AppError::new("docread", "ไฟล์นี้ไม่มีชีต")),
        Some(s) => tables
            .iter()
            .find(|t| t.name == s || t.name.eq_ignore_ascii_case(s))
            .ok_or_else(|| AppError::new("docread", format!("ไม่พบชีต \"{s}\" — มี: {}", tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")))),
    }
}

/// "ตัวเลข" | "วันที่" | "จริง/เท็จ" | "ข้อความ" | "ว่าง" | "ผสม (…)"
pub fn infer_type<'a>(values: impl Iterator<Item = &'a str>) -> String {
    let (mut num, mut date, mut boolean, mut text, mut total) = (0, 0, 0, 0, 0);
    for v in values.filter(|v| !v.trim().is_empty()).take(500) {
        total += 1;
        let v = v.trim();
        if v.replace([',', ' '], "").parse::<f64>().is_ok() {
            num += 1;
        } else if looks_like_date(v) {
            date += 1;
        } else if matches!(v.to_lowercase().as_str(), "true" | "false" | "yes" | "no" | "ใช่" | "ไม่ใช่") {
            boolean += 1;
        } else {
            text += 1;
        }
    }
    if total == 0 {
        return "ว่าง".into();
    }
    let kinds = [(num, "ตัวเลข"), (date, "วันที่"), (boolean, "จริง/เท็จ"), (text, "ข้อความ")];
    let (top, name) = kinds.iter().copied().max_by_key(|(n, _)| *n).unwrap_or((0, "ข้อความ"));
    if top * 10 >= total * 9 {
        name.into()
    } else {
        let mixed: Vec<&str> = kinds.iter().filter(|(n, _)| *n > 0).map(|(_, k)| *k).collect();
        format!("ผสม ({})", mixed.join("/"))
    }
}

fn looks_like_date(v: &str) -> bool {
    static RE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
        regex::Regex::new(r"^(\d{4}[-/.]\d{1,2}[-/.]\d{1,2}|\d{1,2}[-/.]\d{1,2}[-/.]\d{2,4})([ T]\d{1,2}:\d{2}(:\d{2})?)?$").unwrap()
    });
    RE.is_match(v)
}

fn clip(s: &str, n: usize) -> String {
    let s = s.replace(['\r', '\n', '\t'], " ");
    if s.chars().count() <= n {
        s
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

pub fn inspect_tables(path: &Path, tables: &[Table]) -> String {
    let kind = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv") || e.eq_ignore_ascii_case("tsv")) { "CSV" } else { "ตาราง (Excel)" };
    let mut out = format!("ไฟล์ {} · {kind} · {} ชีต\n", file_name(path), tables.len());
    for t in tables {
        out.push_str(&format!("\n## ชีต \"{}\" · {} แถวข้อมูล · {} คอลัมน์ (หัวตารางอยู่แถว {})\n", t.name, t.rows.len(), t.header.len(), t.header_row));
        if t.header.is_empty() {
            out.push_str("(ชีตว่าง)\n");
            continue;
        }
        out.push_str("คอลัมน์:\n");
        for (i, h) in t.header.iter().enumerate() {
            let ty = infer_type(t.rows.iter().map(|r| r[i].as_str()));
            let filled = t.rows.iter().filter(|r| !r[i].is_empty()).count();
            out.push_str(&format!("- {} \"{}\" · {ty} · มีค่า {filled}/{} แถว\n", col_letter(i), clip(h, 80), t.rows.len()));
        }
        out.push_str("ตัวอย่าง 3 แถวแรก:\n");
        for (n, r) in t.rows.iter().take(3).enumerate() {
            let cells: Vec<String> = r.iter().map(|c| clip(c, SAMPLE_CELL_CHARS)).collect();
            out.push_str(&format!("แถว {}: {}\n", t.header_row + 1 + n, cells.join(" | ")));
        }
        if out.chars().count() > OUT_CHARS {
            break;
        }
    }
    out.push_str("\nอ่านต่อ: read_columns (เฉพาะคอลัมน์ที่ต้องใช้) หรือ read_rows (ช่วงแถว) · นับ/กรอง/จัดกลุ่ม: table_query");
    cap(out)
}

fn cap(s: String) -> String {
    if s.chars().count() <= OUT_CHARS + 400 {
        return s;
    }
    let mut t: String = s.chars().take(OUT_CHARS).collect();
    t.push_str("\n… (ตัดที่นี่ — ผลยาวเกินขีดจำกัดต่อครั้ง)");
    t
}

/// Rows `start`.. (1-based data rows) of the chosen columns, until `count` rows or the
/// output limit. Each row is `แถว N: a | b | c` with the source row number.
pub fn read_rows(t: &Table, start: usize, count: usize, cols: &[usize]) -> String {
    let cols: Vec<usize> = if cols.is_empty() { (0..t.header.len()).collect() } else { cols.to_vec() };
    let total = t.rows.len();
    let start = start.max(1);
    if start > total {
        return format!("(ไม่มีแถวที่ {start} — ชีต \"{}\" มี {total} แถวข้อมูล)", t.name);
    }
    let names: Vec<String> = cols.iter().map(|i| format!("{} \"{}\"", col_letter(*i), clip(&t.header[*i], 60))).collect();
    let mut out = format!("ชีต \"{}\" · คอลัมน์: {}\n", t.name, names.join(" | "));
    let mut last = start - 1;
    for (i, r) in t.rows.iter().enumerate().take(start - 1 + count.max(1)).skip(start - 1) {
        let line = format!("แถว {}: {}\n", i + 1, cols.iter().map(|c| clip(&r[*c], CELL_CHARS)).collect::<Vec<_>>().join(" | "));
        if last >= start && out.chars().count() + line.chars().count() > OUT_CHARS {
            break;
        }
        out.push_str(&line);
        last = i + 1;
    }
    if last < total {
        out.push_str(&format!("\n(แสดงแถวข้อมูล {start}–{last} จาก {total} — อ่านต่อด้วย start={})", last + 1));
    } else {
        out.push_str(&format!("\n(แสดงแถวข้อมูล {start}–{last} จาก {total} — ครบแล้ว)"));
    }
    out
}

pub fn resolve_columns(t: &Table, wanted: &[String]) -> AppResult<Vec<usize>> {
    wanted
        .iter()
        .map(|w| {
            find_column(t, w).ok_or_else(|| {
                AppError::new(
                    "docread",
                    format!("ไม่พบคอลัมน์ \"{w}\" ในชีต \"{}\" — มี: {}", t.name, t.header.iter().enumerate().map(|(i, h)| format!("{} {h}", col_letter(i))).collect::<Vec<_>>().join(", ")),
                )
            })
        })
        .collect()
}

// ---------------------------------------------------------------- pages

#[derive(Debug, Clone, Default)]
pub struct Paged {
    pub pages: Vec<String>,
    /// (page 1-based, level 1-based, title)
    pub headings: Vec<(usize, usize, String)>,
    /// from the document's own outline/TOC (PDF bookmarks)
    pub toc: Vec<(usize, usize, String)>,
    /// how pages were found ("หน้า PDF" / "ตัวแบ่งหน้าที่ Word บันทึกไว้" / …)
    pub page_source: &'static str,
}

fn load_pdf(path: &Path) -> AppResult<Paged> {
    let bytes = std::fs::read(path).map_err(|e| err(path, e))?;
    // pdf-extract can panic on unusual files: contain it
    let pages = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(&bytes))
        .map_err(|_| err(path, "รูปแบบ PDF ไม่รองรับ"))?
        .map_err(|e| err(path, e))?;
    let toc = lopdf::Document::load_mem(&bytes)
        .ok()
        .and_then(|d| d.get_toc().ok())
        .map(|t| t.toc.into_iter().map(|e| (e.page, e.level, e.title)).collect())
        .unwrap_or_default();
    let headings = pages.iter().enumerate().flat_map(|(i, p)| guess_headings(p).into_iter().map(move |h| (i + 1, 1, h))).collect();
    Ok(Paged { pages, headings, toc, page_source: "หน้า PDF" })
}

/// Short lines that look like titles: numbered ("1.", "2.3", "บทที่ 1") or all caps, not ending
/// like a sentence. A hint only — PDFs carry no heading markup.
fn guess_headings(page: &str) -> Vec<String> {
    static NUM: once_cell::sync::Lazy<regex::Regex> =
        once_cell::sync::Lazy::new(|| regex::Regex::new(r"^((\d+(\.\d+)*\.?)|(บทที่|ส่วนที่|หมวด(ที่)?)\s*\S+|[IVX]+\.)\s+\S").unwrap());
    page.lines()
        .map(str::trim)
        .filter(|l| {
            let n = l.chars().count();
            (3..=80).contains(&n)
                && !l.ends_with(['.', ',', ';', ':'])
                && (NUM.is_match(l) || (l.chars().any(|c| c.is_ascii_uppercase()) && !l.chars().any(|c| c.is_ascii_lowercase())))
        })
        .take(6)
        .map(str::to_string)
        .collect()
}

/// .docx: paragraphs with their style; pages split where Word saved a rendered page break
/// (`w:lastRenderedPageBreak`) or at manual page breaks.
fn load_docx(path: &Path) -> AppResult<Paged> {
    let f = std::fs::File::open(path).map_err(|e| err(path, e))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| err(path, e))?;
    let mut xml = String::new();
    z.by_name("word/document.xml").map_err(|e| err(path, e))?.read_to_string(&mut xml).map_err(|e| err(path, e))?;
    Ok(parse_docx_xml(&xml))
}

pub fn parse_docx_xml(xml: &str) -> Paged {
    let mut pages: Vec<String> = vec![String::new()];
    let mut headings = Vec::new();
    let mut para = String::new();
    let mut style = String::new();
    let mut in_text = false;
    let mut in_cell = false;
    let mut saw_rendered_break = false;
    let mut i = 0;
    let b = xml.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            let end = match xml[i..].find('>') {
                Some(e) => i + e,
                None => break,
            };
            let tag = &xml[i + 1..end];
            // closing tags first: "/w:t", "/w:p", "/w:tc"
            let name = if tag.starts_with('/') { tag } else { tag.split([' ', '/']).next().unwrap_or("") };
            match name {
                "w:t" => in_text = !tag.ends_with('/'),
                "/w:t" => in_text = false,
                // inside a table a row is one line: "a | b | c"
                "/w:p" if in_cell => para.push(' '),
                "/w:p" => flush_para(&mut pages, &mut headings, &mut para, &style),
                "w:tc" => in_cell = true,
                "/w:tc" => {
                    in_cell = false;
                    let t = para.trim_end().to_string();
                    para = t + " | ";
                }
                "/w:tr" => flush_para(&mut pages, &mut headings, &mut para, ""),
                "w:tab" if tag.ends_with('/') && !tag.contains("w:val") => para.push('\t'),
                "w:br" if tag.contains("w:type=\"page\"") => {
                    flush_para(&mut pages, &mut headings, &mut para, &style);
                    pages.push(String::new());
                }
                "w:br" => para.push('\n'),
                "w:lastRenderedPageBreak" => {
                    saw_rendered_break = true;
                    // the break sits inside the paragraph that starts the new page
                    if !para.trim().is_empty() {
                        flush_para(&mut pages, &mut headings, &mut para, &style);
                    }
                    if !pages.last().is_some_and(|p| p.trim().is_empty()) {
                        pages.push(String::new());
                    }
                }
                "w:pStyle" => style = attr(tag, "w:val").unwrap_or_default(),
                "w:p" if !tag.ends_with('/') => style.clear(),
                _ => {}
            }
            i = end + 1;
        } else {
            let next = xml[i..].find('<').map(|n| i + n).unwrap_or(b.len());
            if in_text {
                para.push_str(&unescape(&xml[i..next]));
            }
            i = next;
        }
    }
    flush_para(&mut pages, &mut headings, &mut para, &style);
    while pages.len() > 1 && pages.last().is_some_and(|p| p.trim().is_empty()) {
        pages.pop();
    }
    let page_source = if saw_rendered_break || pages.len() > 1 { "ตัวแบ่งหน้าที่ Word บันทึกไว้" } else { "ทั้งเอกสาร (Word ไม่ได้บันทึกตำแหน่งหน้าไว้)" };
    Paged { pages, headings, toc: vec![], page_source }
}

fn flush_para(pages: &mut [String], headings: &mut Vec<(usize, usize, String)>, para: &mut String, style: &str) {
    let text = para.trim().trim_end_matches('|').trim().to_string();
    para.clear();
    if text.is_empty() {
        return;
    }
    let page_no = pages.len();
    if let Some(level) = heading_level(style) {
        headings.push((page_no, level, clip(&text, 120)));
    }
    if let Some(p) = pages.last_mut() {
        p.push_str(&text);
        p.push('\n');
    }
}

/// Word's built-in style ids: Title, Heading1…Heading9 (also "heading 1" in some writers).
fn heading_level(style: &str) -> Option<usize> {
    let s = style.to_lowercase().replace(' ', "");
    if s == "title" {
        return Some(1);
    }
    s.strip_prefix("heading").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n))
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let k = format!("{name}=\"");
    let s = tag.find(&k)? + k.len();
    let e = tag[s..].find('"')? + s;
    Some(tag[s..e].to_string())
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub fn inspect_pages(path: &Path, p: &Paged) -> String {
    let chars: usize = p.pages.iter().map(|x| x.chars().count()).sum();
    let mut out = format!("ไฟล์ {} · {} หน้า ({}) · ประมาณ {} ตัวอักษร\n", file_name(path), p.pages.len(), p.page_source, chars);
    if chars < 20 * p.pages.len().max(1) {
        out.push_str("⚠ แทบไม่มีข้อความ — อาจเป็นภาพสแกน ต้องใช้ OCR\n");
    }
    if !p.toc.is_empty() {
        out.push_str("\nสารบัญ (จากไฟล์):\n");
        for (page, level, title) in p.toc.iter().take(60) {
            out.push_str(&format!("{}- {} (หน้า {page})\n", "  ".repeat(level.saturating_sub(1)), clip(title, 100)));
        }
    }
    if !p.headings.is_empty() {
        out.push_str(if p.toc.is_empty() { "\nหัวข้อ:\n" } else { "\nหัวข้อที่พบในเนื้อหา:\n" });
        for (page, level, title) in p.headings.iter().take(80) {
            out.push_str(&format!("{}- {} (หน้า {page})\n", "  ".repeat(level.saturating_sub(1)), title));
        }
    }
    out.push_str("\nอ่านต่อ: read_pages ระบุช่วงหน้า (from, to)");
    cap(out)
}

/// Pages `from..=to` (1-based), stopping at the output limit.
pub fn read_pages(p: &Paged, from: usize, to: usize) -> String {
    let total = p.pages.len();
    let from = from.max(1);
    if from > total {
        return format!("(ไม่มีหน้า {from} — เอกสารมี {total} หน้า)");
    }
    let to = to.max(from).min(total);
    let mut out = String::new();
    let mut last = from - 1;
    for n in from..=to {
        let body = p.pages[n - 1].trim();
        let block = format!("--- หน้า {n} ---\n{}\n", if body.is_empty() { "(ไม่มีข้อความ)" } else { body });
        let room = OUT_CHARS.saturating_sub(out.chars().count());
        if block.chars().count() > room {
            if last < from {
                // a single long page: give its first part and say so
                out.push_str(&block.chars().take(room).collect::<String>());
                out.push_str(&format!("\n… (หน้า {n} ยาวเกินขีดจำกัดต่อครั้ง ตัดเหลือส่วนแรก)"));
                last = n;
            }
            break;
        }
        out.push_str(&block);
        last = n;
    }
    if last < total {
        out.push_str(&format!("\n(แสดงหน้า {from}–{last} จาก {total} — อ่านต่อด้วย from={})", last + 1));
    } else {
        out.push_str(&format!("\n(แสดงหน้า {from}–{last} จาก {total} — ครบแล้ว)"));
    }
    out
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

// ---------------------------------------------------------------- cache

#[derive(Clone)]
enum Parsed {
    Tables(Arc<Vec<Table>>),
    Pages(Arc<Paged>),
}

type CacheEntry = (PathBuf, Option<SystemTime>, Parsed);

static CACHE: once_cell::sync::Lazy<Mutex<Vec<CacheEntry>>> = once_cell::sync::Lazy::new(|| Mutex::new(Vec::new()));
const CACHE_FILES: usize = 4;

fn cached(path: &Path, load: impl FnOnce() -> AppResult<Parsed>) -> AppResult<Parsed> {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    if let Some((_, _, p)) = CACHE.lock().iter().find(|(p, m, _)| p == path && *m == mtime) {
        return Ok(p.clone());
    }
    let parsed = load()?;
    let mut c = CACHE.lock();
    c.retain(|(p, _, _)| p != path);
    c.push((path.to_path_buf(), mtime, parsed.clone()));
    if c.len() > CACHE_FILES {
        c.remove(0);
    }
    Ok(parsed)
}

pub fn tables(path: &Path) -> AppResult<Arc<Vec<Table>>> {
    match cached(path, || load_tables_uncached(path).map(|t| Parsed::Tables(Arc::new(t))))? {
        Parsed::Tables(t) => Ok(t),
        Parsed::Pages(_) => Err(err(path, "ไฟล์นี้ไม่ใช่ตาราง — ใช้ read_pages")),
    }
}

pub fn pages(path: &Path) -> AppResult<Arc<Paged>> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let load = || -> AppResult<Parsed> {
        let p = match ext.as_str() {
            "pdf" => load_pdf(path)?,
            "docx" => load_docx(path)?,
            _ => return Err(err(path, "read_pages ใช้กับ .pdf และ .docx — ไฟล์ข้อความใช้ read")),
        };
        Ok(Parsed::Pages(Arc::new(p)))
    };
    match cached(path, load)? {
        Parsed::Pages(p) => Ok(p),
        Parsed::Tables(_) => Err(err(path, "ไฟล์นี้เป็นตาราง — ใช้ read_rows / read_columns")),
    }
}

pub fn inspect(path: &Path) -> AppResult<String> {
    match kind_of(path) {
        Some(Kind::Table) => {
            let t = tables(path)?;
            Ok(inspect_tables(path, &t))
        }
        Some(Kind::Pages) => {
            let p = pages(path)?;
            Ok(inspect_pages(path, &p))
        }
        None => {
            // plain text: size and the first lines are the structure
            let meta = std::fs::metadata(path).map_err(|e| err(path, e))?;
            let bytes = std::fs::read(path).map_err(|e| err(path, e))?;
            if bytes.iter().take(8192).any(|&b| b == 0) {
                return Err(err(path, "ไฟล์ไบนารีที่ยังไม่รองรับ"));
            }
            let text = String::from_utf8_lossy(&bytes);
            let lines = text.lines().count();
            let head: Vec<&str> = text.lines().take(8).collect();
            Ok(cap(format!(
                "ไฟล์ {} · ข้อความ · {} บรรทัด · {} ไบต์\nบรรทัดแรก:\n{}\n\nอ่านต่อ: read (offset/limit) หรือ grep เพื่อค้นก่อน",
                file_name(path),
                lines,
                meta.len(),
                head.iter().map(|l| clip(l, 200)).collect::<Vec<_>>().join("\n")
            )))
        }
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("botask-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    pub fn sample_xlsx(path: &Path, rows: usize) {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let ws = wb.add_worksheet();
        ws.set_name("Tickets").unwrap();
        for (c, h) in ["Ticket", "Opened", "Count", "InteractDescription", "Solution"].iter().enumerate() {
            ws.write_string(0, c as u16, *h).unwrap();
        }
        for r in 1..=rows as u32 {
            ws.write_string(r, 0, format!("S{:04}", r)).unwrap();
            ws.write_string(r, 1, format!("2026-11-{:02}", 1 + r % 25)).unwrap();
            ws.write_number(r, 2, f64::from(r % 7)).unwrap();
            ws.write_string(r, 3, if r % 3 == 0 { "เข้าระบบไม่ได้ ลืมรหัสผ่าน" } else { "เครื่องพิมพ์ไม่ทำงาน" }).unwrap();
            ws.write_string(r, 4, "รีเซ็ตแล้ว").unwrap();
        }
        wb.add_worksheet().set_name("Empty").unwrap();
        wb.save(path).unwrap();
    }

    #[test]
    fn xlsx_inspect_shows_structure_not_content() {
        let p = tmp("t.xlsx");
        sample_xlsx(&p, 286);
        let out = inspect(&p).unwrap();
        assert!(out.contains("ชีต \"Tickets\" · 286 แถวข้อมูล · 5 คอลัมน์"), "{out}");
        assert!(out.contains("A \"Ticket\" · ข้อความ"));
        assert!(out.contains("B \"Opened\" · วันที่"));
        assert!(out.contains("C \"Count\" · ตัวเลข"));
        assert!(out.contains("แถว 2: S0001"));
        assert!(!out.contains("S0004"), "only 3 sample rows");
        assert!(out.contains("ชีต \"Empty\""));
    }

    #[test]
    fn columns_by_name_letter_number_and_contains() {
        let p = tmp("c.xlsx");
        sample_xlsx(&p, 5);
        let t = tables(&p).unwrap();
        let t = pick_sheet(&t, None).unwrap();
        assert_eq!(find_column(t, "Solution"), Some(4));
        assert_eq!(find_column(t, "solution"), Some(4));
        assert_eq!(find_column(t, "D"), Some(3));
        assert_eq!(find_column(t, "2"), Some(1));
        assert_eq!(find_column(t, "Interact"), Some(3));
        assert!(resolve_columns(t, &["Nope".into()]).is_err());
    }

    #[test]
    fn read_rows_pages_with_a_continue_marker() {
        let p = tmp("r.xlsx");
        sample_xlsx(&p, 400);
        let tabs = tables(&p).unwrap();
        let t = pick_sheet(&tabs, Some("tickets")).unwrap();
        let cols = resolve_columns(t, &["Ticket".into(), "InteractDescription".into()]).unwrap();
        let out = read_rows(t, 1, 10_000, &cols);
        assert!(out.chars().count() <= OUT_CHARS + 200, "capped: {}", out.chars().count());
        assert!(out.contains("แถว 1: S0001 | "));
        assert!(out.contains("อ่านต่อด้วย start="), "{}", &out[out.len().saturating_sub(200)..]);
        assert!(!out.contains("Solution"), "only the chosen columns");
        let tail = read_rows(t, 399, 5, &cols);
        assert!(tail.contains("แถว 400: S0400") && tail.contains("ครบแล้ว"));
        assert!(read_rows(t, 401, 5, &cols).contains("มี 400 แถวข้อมูล"));
    }

    #[test]
    fn csv_with_bom_and_semicolons() {
        let p = tmp("s.csv");
        std::fs::write(&p, "\u{feff}id;name;amount\n1;ก;10\n2;ข;20\n\n").unwrap();
        let t = tables(&p).unwrap();
        assert_eq!(t[0].header, vec!["id", "name", "amount"]);
        assert_eq!(t[0].rows.len(), 2, "trailing blank line dropped");
        assert!(inspect(&p).unwrap().contains("\"amount\" · ตัวเลข"));
    }

    #[test]
    fn infer_types() {
        assert_eq!(infer_type(["1", "2,000", "3.5"].into_iter()), "ตัวเลข");
        assert_eq!(infer_type(["2026-01-02", "1/2/2026 10:30"].into_iter()), "วันที่");
        assert_eq!(infer_type(["", " "].into_iter()), "ว่าง");
        assert!(infer_type(["1", "a", "b", "2"].into_iter()).starts_with("ผสม"));
        assert_eq!(col_letter(0), "A");
        assert_eq!(col_letter(27), "AB");
        assert_eq!(letter_index("AB"), Some(27));
    }

    #[test]
    fn docx_pages_headings_and_tables() {
        let xml = r#"<w:document><w:body>
            <w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>รายงาน</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>1. บทนำ</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">ข้อความ &amp; รายละเอียด</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:r><w:lastRenderedPageBreak/><w:t>หน้าสอง</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>1.1 ขอบเขต</w:t></w:r></w:p>
            <w:p><w:r><w:br w:type="page"/></w:r></w:p>
            <w:p><w:r><w:t>หน้าสาม</w:t></w:r></w:p>
        </w:body></w:document>"#;
        let p = parse_docx_xml(xml);
        assert_eq!(p.pages.len(), 3, "{:?}", p.pages);
        assert!(p.pages[0].contains("ข้อความ & รายละเอียด"));
        assert!(p.pages[0].contains("\na | b\n"), "{:?}", p.pages[0]);
        assert!(p.pages[1].starts_with("หน้าสอง"));
        assert!(p.pages[2].contains("หน้าสาม"));
        assert_eq!(p.headings, vec![(1, 1, "รายงาน".into()), (1, 1, "1. บทนำ".into()), (2, 2, "1.1 ขอบเขต".into())]);
        let out = read_pages(&p, 2, 3);
        assert!(out.contains("--- หน้า 2 ---") && out.contains("--- หน้า 3 ---") && out.contains("ครบแล้ว"));
    }

    #[test]
    fn docx_file_via_docx_rs() {
        use docx_rs::*;
        let p = tmp("d.docx");
        let f = std::fs::File::create(&p).unwrap();
        Docx::new()
            .add_paragraph(Paragraph::new().add_run(Run::new().add_text("หัวเรื่อง")).style("Heading1"))
            .add_paragraph(Paragraph::new().add_run(Run::new().add_text("เนื้อหาหน้าแรก")))
            .add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page).add_text("เนื้อหาหน้าสอง")))
            .build()
            .pack(f)
            .unwrap();
        let out = inspect(&p).unwrap();
        assert!(out.contains("2 หน้า"), "{out}");
        assert!(out.contains("- หัวเรื่อง (หน้า 1)"), "{out}");
        assert!(read_pages(&pages(&p).unwrap(), 2, 2).contains("เนื้อหาหน้าสอง"));
    }

    #[test]
    fn pdf_pages_and_outline() {
        let p = tmp("p.pdf");
        write_pdf(&p, &["Chapter one text", "Second page body"]);
        let paged = pages(&p).unwrap();
        assert_eq!(paged.pages.len(), 2);
        assert!(paged.pages[1].contains("Second page"), "{:?}", paged.pages);
        let out = inspect(&p).unwrap();
        assert!(out.contains("2 หน้า (หน้า PDF)"), "{out}");
        let one = read_pages(&paged, 1, 1);
        assert!(one.contains("Chapter one") && !one.contains("Second page") && one.contains("from=2"));
    }

    #[test]
    fn long_page_is_cut_not_dropped() {
        let p = Paged { pages: vec!["x".repeat(OUT_CHARS * 2), "short".into()], ..Default::default() };
        let out = read_pages(&p, 1, 2);
        assert!(out.contains("ตัดเหลือส่วนแรก") && out.contains("from=2"));
    }

    /// A minimal text PDF (Helvetica), one line per page.
    pub fn write_pdf(path: &Path, lines: &[&str]) {
        use lopdf::content::{Content, Operation};
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"});
        let resources_id = doc.add_object(dictionary! {"Font" => dictionary! {"F1" => font_id}});
        let mut kids: Vec<Object> = vec![];
        for line in lines {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 24.into()]),
                    Operation::new("Td", vec![72.into(), 700.into()]),
                    Operation::new("Tj", vec![Object::string_literal(*line)]),
                    Operation::new("ET", vec![]),
                ],
            };
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
            let page_id = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages_id, "Contents" => content_id});
            kids.push(page_id.into());
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => count, "Resources" => resources_id, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()]}),
        );
        let catalog_id = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", catalog_id);
        doc.save(path).unwrap();
    }
}
