//! File and code tools in the style of OpenCode: read (line numbers, offset/limit), write,
//! edit (exact, unique `old_string`), list, glob, grep (respects .gitignore). Every path goes
//! through the sandbox; every change is snapshotted first.

use super::*;
use crate::snapshots;
use std::path::Path;

const MAX_READ_LINES: usize = 2000;
const MAX_LINE_CHARS: usize = 2000;

fn read_text(path: &Path) -> AppResult<String> {
    let bytes = std::fs::read(path).map_err(|e| AppError::new("io", format!("อ่านไฟล์ไม่ได้ {}: {e}", path.display())))?;
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return Err(AppError::new("binary", format!("{} เป็นไฟล์ไบนารี อ่านเป็นข้อความไม่ได้", path.display())));
    }
    let s = String::from_utf8_lossy(&bytes).into_owned();
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

fn diff_preview(path: &Path, old: &str, new: &str) -> Preview {
    let (lines, added, removed) = snapshots::diff_lines(old, new);
    Preview::Diff { path: path.to_string_lossy().into_owned(), lines, added, removed }
}

fn display(ctx: &ToolCtx, p: &Path) -> String {
    if let Some(w) = &ctx.workspace {
        if let Ok(r) = p.strip_prefix(w) {
            return r.to_string_lossy().into_owned();
        }
    }
    p.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------- read

pub struct Read;

#[async_trait]
impl Tool for Read {
    fn name(&self) -> &'static str {
        "read"
    }
    fn description(&self) -> String {
        "อ่านไฟล์ข้อความ คืนเนื้อหาพร้อมเลขบรรทัด (รูปแบบ `เลขบรรทัด<TAB>ข้อความ`) ใช้ offset (บรรทัดเริ่ม, นับจาก 1) และ limit (จำนวนบรรทัด, สูงสุด 2000) กับไฟล์ยาว".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string","description":"path ของไฟล์ (สัมพัทธ์กับโฟลเดอร์งาน หรือ path เต็ม)"},
            "offset":{"type":"integer","description":"บรรทัดเริ่ม (นับจาก 1)"},
            "limit":{"type":"integer","description":"จำนวนบรรทัด"}},"required":["path"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("อ่านไฟล์ {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve_read(&arg_str(&args, "path")?)?;
        if path.is_dir() {
            return Err(AppError::new("is_dir", "path นี้เป็นโฟลเดอร์ — ใช้ list แทน"));
        }
        let text = read_text(&path)?;
        let offset = opt_u64(&args, "offset").unwrap_or(1).max(1) as usize;
        let limit = (opt_u64(&args, "limit").unwrap_or(MAX_READ_LINES as u64) as usize).clamp(1, MAX_READ_LINES);
        let total = text.lines().count();
        let mut out = String::new();
        for (i, line) in text.lines().enumerate().skip(offset - 1).take(limit) {
            let l: String = line.chars().take(MAX_LINE_CHARS).collect();
            out.push_str(&format!("{:>6}\t{}\n", i + 1, l));
        }
        let end = (offset - 1 + limit).min(total);
        if total == 0 {
            out.push_str("(ไฟล์ว่าง)\n");
        } else if end < total || offset > 1 {
            out.push_str(&format!("\n(แสดงบรรทัด {offset}–{end} จาก {total} — ใช้ offset เพื่ออ่านส่วนอื่น)\n"));
        }
        Ok(ToolOutput::text(out))
    }
}

// ---------------------------------------------------------------- write

pub struct Write;

#[async_trait]
impl Tool for Write {
    fn name(&self) -> &'static str {
        "write"
    }
    fn description(&self) -> String {
        "เขียนไฟล์ทั้งไฟล์ (สร้างใหม่หรือเขียนทับ) ใช้กับไฟล์ใหม่ หรือเมื่อต้องเปลี่ยนทั้งไฟล์ — ถ้าแก้บางส่วนให้ใช้ edit".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "content":{"type":"string","description":"เนื้อหาทั้งหมดของไฟล์"}},"required":["path","content"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("เขียนไฟล์ {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let p = opt_str(args, "path").unwrap_or_default();
        let new = opt_str(args, "content").unwrap_or_default();
        match ctx.resolve(&p) {
            Ok(path) => {
                let old = if path.is_file() { read_text(&path).unwrap_or_default() } else { String::new() };
                Assessment {
                    title: if path.is_file() { "เขียนทับไฟล์".into() } else { "สร้างไฟล์".into() },
                    preview: diff_preview(&path, &old, &new),
                    ..Default::default()
                }
            }
            Err(e) => Assessment { title: "เขียนไฟล์".into(), context: e.message, ..Default::default() },
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve(&arg_str(&args, "path")?)?;
        let content = arg_str(&args, "content")?;
        if path.is_dir() {
            return Err(AppError::new("is_dir", "path นี้เป็นโฟลเดอร์"));
        }
        snapshots::before_change(ctx, &path)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content.as_bytes())?;
        let p = path.to_string_lossy().into_owned();
        Ok(ToolOutput { text: format!("เขียนไฟล์ {} แล้ว ({} บรรทัด)", display(ctx, &path), content.lines().count()), changed: vec![p], ..Default::default() })
    }
}

// ---------------------------------------------------------------- edit

pub struct Edit;

/// Exact, unique replacement. Falls back to CRLF line endings when the file uses them.
fn apply_edit(text: &str, old: &str, new: &str, all: bool) -> AppResult<String> {
    if old.is_empty() {
        return Err(AppError::new("edit", "old_string ว่างไม่ได้ — ถ้าจะสร้างไฟล์ใหม่ใช้ write"));
    }
    if old == new {
        return Err(AppError::new("edit", "old_string กับ new_string เหมือนกัน ไม่มีอะไรเปลี่ยน"));
    }
    let try_one = |o: &str, n: &str| -> Option<AppResult<String>> {
        let count = text.matches(o).count();
        match count {
            0 => None,
            1 => Some(Ok(text.replacen(o, n, 1))),
            _ if all => Some(Ok(text.replace(o, n))),
            c => Some(Err(AppError::new(
                "edit_ambiguous",
                format!("พบ old_string {c} แห่ง (ต้องไม่ซ้ำ) — ใส่บรรทัดรอบๆ เพิ่มให้ old_string ไม่ซ้ำ หรือใช้ replace_all: true ถ้าต้องการแทนทุกแห่ง"),
            ))),
        }
    };
    if let Some(r) = try_one(old, new) {
        return r;
    }
    if text.contains("\r\n") && !old.contains("\r\n") {
        let (o, n) = (old.replace('\n', "\r\n"), new.replace('\n', "\r\n"));
        if let Some(r) = try_one(&o, &n) {
            return r;
        }
    }
    Err(AppError::new(
        "edit_not_found",
        "ไม่พบ old_string ในไฟล์ (ต้องตรงทุกตัวอักษร รวมช่องว่างและการเยื้อง) — อ่านไฟล์ด้วย read อีกครั้งแล้วคัดลอกข้อความจริงมา",
    ))
}

#[async_trait]
impl Tool for Edit {
    fn name(&self) -> &'static str {
        "edit"
    }
    fn description(&self) -> String {
        "แก้ไฟล์โดยแทน old_string ด้วย new_string — old_string ต้องตรงกับในไฟล์ทุกตัวอักษรและต้องมีแห่งเดียว (ไม่ต้องใส่เลขบรรทัดจาก read) ถ้าไม่พบหรือพบซ้ำจะ error ใช้ replace_all: true เมื่อต้องการแทนทุกแห่ง".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string"},
            "old_string":{"type":"string"},
            "new_string":{"type":"string"},
            "replace_all":{"type":"boolean"}},"required":["path","old_string","new_string"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("แก้ไฟล์ {}", opt_str(args, "path").unwrap_or_default())
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let p = opt_str(args, "path").unwrap_or_default();
        let res = ctx.resolve(&p).and_then(|path| {
            let text = read_text(&path)?;
            let new = apply_edit(&text, &opt_str(args, "old_string").unwrap_or_default(), args.get("new_string").and_then(Value::as_str).unwrap_or_default(), opt_bool(args, "replace_all").unwrap_or(false))?;
            Ok(diff_preview(&path, &text, &new))
        });
        match res {
            Ok(preview) => Assessment { title: "แก้ไฟล์".into(), preview, ..Default::default() },
            // an edit that would fail anyway needs no approval card: let it fail with the message
            Err(e) => Assessment { title: "แก้ไฟล์".into(), context: e.message, ..Default::default() },
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve(&arg_str(&args, "path")?)?;
        let text = read_text(&path)?;
        let old = arg_str(&args, "old_string")?;
        let new = args.get("new_string").and_then(Value::as_str).unwrap_or_default();
        let out = apply_edit(&text, &old, new, opt_bool(&args, "replace_all").unwrap_or(false))?;
        snapshots::before_change(ctx, &path)?;
        std::fs::write(&path, out.as_bytes())?;
        let (_, added, removed) = snapshots::diff_lines(&text, &out);
        Ok(ToolOutput {
            text: format!("แก้ {} แล้ว (+{added} −{removed} บรรทัด)", display(ctx, &path)),
            changed: vec![path.to_string_lossy().into_owned()],
            ..Default::default()
        })
    }
}

// ---------------------------------------------------------------- list

pub struct List;

#[async_trait]
impl Tool for List {
    fn name(&self) -> &'static str {
        "list"
    }
    fn description(&self) -> String {
        "แสดงรายการไฟล์และโฟลเดอร์ในโฟลเดอร์ (ไม่ลงไปชั้นย่อย) พร้อมขนาด".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string","description":"ว่าง = โฟลเดอร์งาน"}}})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Files
    }
    fn title(&self, args: &Value) -> String {
        format!("ดูรายการไฟล์ {}", opt_str(args, "path").unwrap_or_else(|| ".".into()))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let path = ctx.resolve(&opt_str(&args, "path").unwrap_or_else(|| ".".into()))?;
        let mut entries: Vec<(bool, String, u64)> = std::fs::read_dir(&path)?
            .filter_map(|e| e.ok())
            .map(|e| {
                let md = e.metadata().ok();
                (md.as_ref().map(|m| m.is_dir()).unwrap_or(false), e.file_name().to_string_lossy().into_owned(), md.map(|m| m.len()).unwrap_or(0))
            })
            .collect();
        entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
        let total = entries.len();
        let mut out = format!("{}\n", path.display());
        for (dir, name, size) in entries.into_iter().take(500) {
            if dir {
                out.push_str(&format!("  {name}\\\n"));
            } else {
                out.push_str(&format!("  {name}  ({size} B)\n"));
            }
        }
        if total > 500 {
            out.push_str(&format!("… และอีก {} รายการ\n", total - 500));
        }
        Ok(ToolOutput::text(out))
    }
}

// ---------------------------------------------------------------- glob

pub struct Glob;

#[async_trait]
impl Tool for Glob {
    fn name(&self) -> &'static str {
        "glob"
    }
    fn description(&self) -> String {
        "หาไฟล์ตามรูปแบบ glob เช่น `**/*.tsx` หรือ `src/**/login*` (เคารพ .gitignore) เรียงจากแก้ล่าสุด".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"pattern":{"type":"string"},"path":{"type":"string","description":"โฟลเดอร์เริ่มค้น (ว่าง = โฟลเดอร์งาน)"}},"required":["pattern"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Code
    }
    fn title(&self, args: &Value) -> String {
        format!("หาไฟล์ {}", opt_str(args, "pattern").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let root = ctx.resolve(&opt_str(&args, "path").unwrap_or_else(|| ".".into()))?;
        let pattern = arg_str(&args, "pattern")?;
        let glob = globset::GlobBuilder::new(&pattern)
            .literal_separator(false)
            .case_insensitive(true)
            .build()
            .map_err(|e| AppError::new("glob", format!("รูปแบบ glob ไม่ถูกต้อง: {e}")))?
            .compile_matcher();
        let root2 = root.clone();
        let cancel = ctx.cancel.clone();
        let found = tokio::task::spawn_blocking(move || {
            let mut v: Vec<(std::time::SystemTime, String)> = Vec::new();
            for e in ignore::WalkBuilder::new(&root2).hidden(false).build().flatten() {
                if cancel.is_cancelled() || v.len() > 5000 {
                    break;
                }
                if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    continue;
                }
                let rel = e.path().strip_prefix(&root2).unwrap_or(e.path());
                if rel.components().any(|c| c.as_os_str() == ".git") {
                    continue;
                }
                if glob.is_match(rel) || glob.is_match(e.file_name()) {
                    let t = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH);
                    v.push((t, rel.to_string_lossy().into_owned()));
                }
            }
            v.sort_by_key(|b| std::cmp::Reverse(b.0));
            v
        })
        .await
        .map_err(|e| AppError::new("glob", e.to_string()))?;
        if found.is_empty() {
            return Ok(ToolOutput::text(format!("ไม่พบไฟล์ที่ตรงกับ {pattern} ใน {}", root.display())));
        }
        let mut out = format!("พบ {} ไฟล์ใน {}\n", found.len(), root.display());
        for (_, p) in found.iter().take(300) {
            out.push_str(p);
            out.push('\n');
        }
        if found.len() > 300 {
            out.push_str(&format!("… และอีก {} ไฟล์ — ใช้ pattern ให้แคบลง\n", found.len() - 300));
        }
        Ok(ToolOutput::text(out))
    }
}

// ---------------------------------------------------------------- grep

pub struct Grep;

#[async_trait]
impl Tool for Grep {
    fn name(&self) -> &'static str {
        "grep"
    }
    fn description(&self) -> String {
        "ค้นข้อความในไฟล์ด้วย regex (เคารพ .gitignore) คืน `path:บรรทัด: ข้อความ` ใช้ include เพื่อจำกัดไฟล์ เช่น `*.ts`".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "pattern":{"type":"string","description":"regular expression"},
            "path":{"type":"string"},
            "include":{"type":"string","description":"glob ของชื่อไฟล์ เช่น *.rs"},
            "ignore_case":{"type":"boolean"}},"required":["pattern"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Code
    }
    fn title(&self, args: &Value) -> String {
        format!("ค้น \"{}\"", opt_str(args, "pattern").unwrap_or_default())
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        use grep_regex::RegexMatcherBuilder;
        use grep_searcher::{sinks::UTF8, BinaryDetection, SearcherBuilder};
        let root = ctx.resolve(&opt_str(&args, "path").unwrap_or_else(|| ".".into()))?;
        let pattern = arg_str(&args, "pattern")?;
        let matcher = RegexMatcherBuilder::new()
            .case_insensitive(opt_bool(&args, "ignore_case").unwrap_or(false))
            .build(&pattern)
            .map_err(|e| AppError::new("grep", format!("regex ไม่ถูกต้อง: {e}")))?;
        let include = match opt_str(&args, "include") {
            Some(g) => Some(globset::Glob::new(&g).map_err(|e| AppError::new("grep", format!("include ไม่ถูกต้อง: {e}")))?.compile_matcher()),
            None => None,
        };
        let root2 = root.clone();
        let cancel = ctx.cancel.clone();
        let (hits, files) = tokio::task::spawn_blocking(move || {
            let mut hits: Vec<String> = Vec::new();
            let mut files = 0usize;
            let mut searcher = SearcherBuilder::new().binary_detection(BinaryDetection::quit(0)).line_number(true).build();
            for e in ignore::WalkBuilder::new(&root2).build().flatten() {
                if cancel.is_cancelled() || hits.len() >= 300 {
                    break;
                }
                if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    continue;
                }
                if let Some(inc) = &include {
                    if !inc.is_match(e.file_name()) {
                        continue;
                    }
                }
                let rel = e.path().strip_prefix(&root2).unwrap_or(e.path()).to_string_lossy().into_owned();
                let before = hits.len();
                let _ = searcher.search_path(
                    &matcher,
                    e.path(),
                    UTF8(|ln, line| {
                        let l: String = line.trim_end().chars().take(300).collect();
                        hits.push(format!("{rel}:{ln}: {l}"));
                        Ok(hits.len() < 300)
                    }),
                );
                if hits.len() > before {
                    files += 1;
                }
            }
            (hits, files)
        })
        .await
        .map_err(|e| AppError::new("grep", e.to_string()))?;
        if hits.is_empty() {
            return Ok(ToolOutput::text(format!("ไม่พบ \"{pattern}\" ใน {}", root.display())));
        }
        let mut out = format!("พบ {} บรรทัดใน {files} ไฟล์\n", hits.len());
        out.push_str(&hits.join("\n"));
        if hits.len() >= 300 {
            out.push_str("\n… (หยุดที่ 300 บรรทัด — ค้นให้แคบลง)");
        }
        Ok(ToolOutput::text(out))
    }
}
