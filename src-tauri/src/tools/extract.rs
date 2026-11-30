//! Plain text from office documents so `read` can page through them like text files:
//! .docx (paragraphs, tables as `a | b`), .xlsx/.xlsm/.xls/.ods (one tab-separated row per
//! line, a heading per sheet), .pdf (text layer only, no OCR).

use ask_core::{AppError, AppResult};
use std::io::Read as _;
use std::path::Path;

/// `Some(text)` for a supported document type, `None` for anything else (read it as text).
pub fn document_text(path: &Path) -> Option<AppResult<String>> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "docx" => Some(docx(path)),
        "xlsx" | "xlsm" | "xls" | "ods" => Some(sheet(path)),
        "pdf" => Some(pdf(path)),
        _ => None,
    }
}

fn err(path: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::new("extract", format!("อ่านเอกสาร {} ไม่ได้: {e}", path.display()))
}

fn docx(path: &Path) -> AppResult<String> {
    let f = std::fs::File::open(path).map_err(|e| err(path, e))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| err(path, e))?;
    let mut xml = String::new();
    z.by_name("word/document.xml").map_err(|e| err(path, e))?.read_to_string(&mut xml).map_err(|e| err(path, e))?;
    let xml = xml
        .replace("</w:p>", "\n")
        .replace("</w:tc>", " | ")
        .replace("</w:tr>", "\n")
        .replace("<w:tab/>", "\t")
        .replace("<w:br/>", "\n");
    let mut out = String::with_capacity(xml.len() / 4);
    let mut in_tag = false;
    for c in xml.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    // table rows end with a dangling " | "
    Ok(out.lines().map(|l| l.trim_end().trim_end_matches('|').trim_end()).collect::<Vec<_>>().join("\n"))
}

fn sheet(path: &Path) -> AppResult<String> {
    use calamine::{open_workbook_auto, Reader};
    let mut wb = open_workbook_auto(path).map_err(|e| err(path, e))?;
    let mut out = String::new();
    for name in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        out.push_str(&format!("## ชีต: {name} ({} แถว)\n", range.height()));
        for row in range.rows() {
            let cells: Vec<String> = row.iter().map(|c| c.to_string().replace(['\t', '\n', '\r'], " ")).collect();
            out.push_str(cells.join("\t").trim_end());
            out.push('\n');
        }
    }
    Ok(out)
}

fn pdf(path: &Path) -> AppResult<String> {
    let bytes = std::fs::read(path).map_err(|e| err(path, e))?;
    // pdf-extract can panic on unusual files: contain it
    let text = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
        .map_err(|_| err(path, "รูปแบบ PDF ไม่รองรับ"))?
        .map_err(|e| err(path, e))?;
    if text.trim().is_empty() {
        return Err(err(path, "PDF นี้ไม่มีข้อความ (อาจเป็นภาพสแกน) — เปิดไฟล์แล้วใช้ ocr_window แทน"));
    }
    Ok(text)
}
