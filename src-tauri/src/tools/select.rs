//! Send only the tools a task needs. Every tool definition is re-sent with every request, so a
//! bot with browser + desktop + terminal + code tools pays for ~40 definitions per round even
//! when it is only summarising a spreadsheet.
//!
//! The first round gets the groups the task points at (words in the request, attached file
//! types, the chat's project folder, tools used earlier in the chat). The model can add the
//! other groups it is allowed with `load_tools`; calling a tool of an unloaded group also
//! loads it, so nothing the bot may use is out of reach.

use super::*;
use parking_lot::Mutex;
use std::collections::BTreeSet;

pub type ActiveGroups = Arc<Mutex<BTreeSet<String>>>;

/// Short Thai labels (for `load_tools`).
pub fn group_label(g: &str) -> &'static str {
    match g {
        "files" => "ไฟล์และข้อมูล (อ่าน/เขียน/ค้นไฟล์, Excel/CSV/PDF/Word)",
        "docs" => "สร้างเอกสาร (Excel, Word, PDF, CSV) และแอปเอกสาร",
        "browser" => "เบราว์เซอร์ (เปิดเว็บ คลิก กรอก)",
        "desktop" => "แอปบนเครื่อง (หน้าต่าง คลิก พิมพ์ OCR)",
        "terminal" => "PowerShell",
        "code" => "งานโค้ดในโฟลเดอร์โปรเจกต์",
        "mcp" => "ปลั๊กอิน MCP ที่เปิดไว้ใน Connect",
        "rdp" => "RDP แบบไม่แสดงหน้าจอ (เชื่อมต่อ / รันคำสั่ง)",
        _ => "",
    }
}

/// English keywords match whole words only ("script" must not hit "InteractDescription");
/// Thai has no spaces, so Thai keywords match anywhere.
fn has_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        let w = w.trim();
        if !w.chars().any(|c| c.is_ascii_alphabetic()) {
            return text.contains(w);
        }
        let word_char = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
        text.match_indices(w).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + w.len()..].chars().next();
            // keywords that start/end with punctuation ("www.", ".com") need no boundary there
            (!w.starts_with(|c: char| c.is_ascii_alphanumeric()) || !word_char(before))
                && (!w.ends_with(|c: char| c.is_ascii_alphanumeric()) || !word_char(after))
        })
    })
}

/// Groups the task points at. `enabled` = the bot's groups; the result is a subset.
pub fn initial_groups(text: &str, attachment_exts: &[String], has_workspace: bool, used_groups: &[String], enabled: &[String]) -> BTreeSet<String> {
    let t = text.to_lowercase();
    let mut g: BTreeSet<&str> = BTreeSet::new();
    // reading/writing files is part of almost every task and cheap to define
    g.insert("files");
    let doc_ext = attachment_exts.iter().any(|e| ["xlsx", "xls", "csv", "pdf", "docx", "doc", "pptx"].contains(&e.as_str()));
    if doc_ext
        || has_any(&t, &["excel", "xlsx", "word", "docx", "pdf", "csv", "รายงาน", "เอกสาร", "ตาราง", "สร้างไฟล์", "สรุปเป็น", "สไลด์", "docask", "incask", "ticket"])
    {
        g.insert("docs");
    }
    if has_any(&t, &["http://", "https://", "www.", ".com", ".co.th", "เว็บ", "เว็ป", "website", "browser", "เบราว์เซอร์", "chrome", "google", "ค้นหาข้อมูล", "login", "ล็อกอิน", "เข้าสู่ระบบ", "เปิดหน้า", "facebook", "โพสต์", "ออนไลน์"])
    {
        g.insert("browser");
    }
    if has_any(&t, &["แอป", "โปรแกรม", "หน้าต่าง", "คลิก", "หน้าจอ", "screen", "window", "outlook", "teams", "line ", "ไลน์"]) {
        g.insert("desktop");
    }
    if has_any(&t, &["powershell", "cmd", "คำสั่ง", "สคริปต์", "script", "build", "test", "รัน", "ติดตั้ง", "install", "git ", "npm", "cargo", "python"]) {
        g.insert("terminal");
    }
    if has_workspace || has_any(&t, &["โค้ด", "code", "bug", "บั๊ก", "function", "ฟังก์ชัน", "โปรเจกต์", "repo"]) {
        g.insert("code");
        if has_workspace {
            g.insert("terminal");
        }
    }
    if has_any(&t, &["mcp", "ปลั๊กอิน", "plugin"]) {
        g.insert("mcp");
    }
    if has_any(&t, &["rdp", "remote desktop", "เดสก์ท็อประยะไกล", "เครื่องปลายทาง"]) {
        g.insert("rdp");
    }
    let mut out: BTreeSet<String> = g.into_iter().map(str::to_string).collect();
    out.extend(used_groups.iter().cloned());
    out.retain(|x| enabled.iter().any(|e| e == x));
    out
}

/// Specs for this round: core tools + tools of the active groups (+ `load_tools` while some
/// enabled group is still unloaded).
pub fn specs_for(tools: &[ToolRef], active: &BTreeSet<String>, enabled: &[String]) -> Vec<Value> {
    let unloaded: Vec<&String> = enabled.iter().filter(|g| !active.contains(*g) && !group_label(g).is_empty()).collect();
    let chosen: Vec<ToolRef> = tools
        .iter()
        .filter(|t| match t.group() {
            Group::Core => t.name() != "load_tools" || !unloaded.is_empty(),
            g => active.contains(g.key()),
        })
        .cloned()
        .collect();
    let mut specs = openai_specs(&chosen);
    // tell the model which groups it can still load
    if let Some(s) = specs.iter_mut().find(|s| s["function"]["name"] == "load_tools") {
        let list: Vec<String> = unloaded.iter().map(|g| format!("{g} = {}", group_label(g))).collect();
        s["function"]["description"] = json!(format!("เปิดเครื่องมือกลุ่มเพิ่ม (มีผลรอบถัดไป) — ที่ยังไม่ได้เปิด: {}", list.join(" · ")));
        s["function"]["parameters"]["properties"]["groups"]["items"]["enum"] = json!(unloaded);
    }
    specs
}

pub struct LoadTools;

#[async_trait]
impl Tool for LoadTools {
    fn name(&self) -> &'static str {
        "load_tools"
    }
    fn description(&self) -> String {
        "เปิดเครื่องมือกลุ่มเพิ่มสำหรับงานนี้ (มีผลรอบถัดไป)".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{"groups":{"type":"array","items":{"type":"string"}}},"required":["groups"]})
    }
    fn risk(&self) -> Risk {
        Risk::Read
    }
    fn group(&self) -> Group {
        Group::Core
    }
    fn title(&self, args: &Value) -> String {
        let g: Vec<String> = args.get("groups").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        format!("เปิดเครื่องมือ {}", g.join(", "))
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let wanted: Vec<String> = args.get("groups").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let mut added = vec![];
        let mut refused = vec![];
        {
            let mut active = ctx.active_groups.lock();
            for g in wanted {
                if ctx.bot.tools.contains(&g) {
                    if active.insert(g.clone()) {
                        added.push(g);
                    }
                } else {
                    refused.push(g);
                }
            }
        }
        let mut s = if added.is_empty() { "ไม่มีกลุ่มใหม่ที่เปิด".to_string() } else { format!("เปิดแล้ว: {} — ใช้ได้ตั้งแต่รอบถัดไป", added.join(", ")) };
        if !refused.is_empty() {
            s.push_str(&format!("\nบอทนี้ไม่มีสิทธิ์กลุ่ม: {} (ผู้ใช้ต้องเปิดในหน้าบอท)", refused.join(", ")));
        }
        Ok(ToolOutput::text(s))
    }
}

/// Descriptions are sent every round: keep each one short.
pub fn trim_description(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    // end at the last sentence-ish break inside the limit
    match cut.rfind([' ', '·', '—', '(']) {
        Some(i) if i > max / 2 => cut[..i].trim_end().to_string(),
        _ => cut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<String> {
        ["browser", "docs", "files", "terminal", "code", "desktop", "mcp", "rdp"].map(String::from).to_vec()
    }

    #[test]
    fn mcp_keyword_loads_mcp_group() {
        let g = initial_groups("ใช้ปลั๊กอิน mcp ช่วยดึงข้อมูล", &[], false, &[], &all());
        assert!(g.contains("mcp") && g.contains("files"));
        let g = initial_groups("สรุปไฟล์", &[], false, &[], &all());
        assert!(!g.contains("mcp"));
    }

    #[test]
    fn a_spreadsheet_task_gets_files_and_docs_only() {
        let g = initial_groups("สรุปสาเหตุปัญหาแต่ละข้อจาก column InteractDescription", &["csv".into()], false, &[], &all());
        assert_eq!(g.into_iter().collect::<Vec<_>>(), vec!["docs", "files"]);
        assert!(has_any("run the build", &["build"]) && !has_any("rebuilding", &["build"]));
        assert!(has_any("ดู www.example.com", &["www.", ".com"]));
    }

    #[test]
    fn web_code_and_history_add_their_groups() {
        let g = initial_groups("เปิดเว็บ https://example.com แล้วกรอกฟอร์ม", &[], false, &[], &all());
        assert!(g.contains("browser") && !g.contains("desktop"));
        let g = initial_groups("แก้บั๊กหน้า login", &[], true, &[], &all());
        assert!(g.contains("code") && g.contains("terminal"));
        let g = initial_groups("ทำต่อ", &[], false, &["browser".into()], &all());
        assert!(g.contains("browser"), "groups used earlier in the chat stay");
    }

    #[test]
    fn never_more_than_the_bot_may_use() {
        let g = initial_groups("เปิดเว็บแล้วรันสคริปต์", &[], false, &[], &["files".into(), "docs".into()]);
        assert_eq!(g.into_iter().collect::<Vec<_>>(), vec!["files"]);
    }

    /// A stand-in tool: putting real tools in `Arc<dyn Tool>` links their `execute` (and the
    /// Tauri runtime behind it), which a unit-test binary without the app manifest can't load.
    struct Fake(&'static str, Group);

    #[async_trait]
    impl Tool for Fake {
        fn name(&self) -> &'static str {
            self.0
        }
        fn description(&self) -> String {
            format!("เครื่องมือ {} ", self.0).repeat(20)
        }
        fn schema(&self) -> Value {
            json!({"type":"object","properties":{"path":{"type":"string","description":"x ".repeat(80)}}})
        }
        fn risk(&self) -> Risk {
            Risk::Read
        }
        fn group(&self) -> Group {
            self.1
        }
        async fn execute(&self, _ctx: &ToolCtx, _args: Value) -> AppResult<ToolOutput> {
            Ok(ToolOutput::text(""))
        }
    }

    #[test]
    fn specs_include_only_active_groups_and_offer_the_rest() {
        let tools: Vec<ToolRef> = vec![
            Arc::new(Fake("todo", Group::Core)),
            Arc::new(LoadTools),
            Arc::new(Fake("read", Group::Files)),
            Arc::new(Fake("create_xlsx", Group::Docs)),
            Arc::new(Fake("navigate", Group::Browser)),
            Arc::new(Fake("click", Group::Browser)),
            Arc::new(Fake("ui_action", Group::Desktop)),
            Arc::new(Fake("powershell", Group::Terminal)),
            Arc::new(Fake("mcp_demo_ping", Group::Mcp)),
        ];
        let enabled = all();
        let active: BTreeSet<String> = ["files".to_string(), "docs".to_string()].into();
        let some = specs_for(&tools, &active, &enabled);
        let names: Vec<&str> = some.iter().map(|s| s["function"]["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["todo", "load_tools", "read", "create_xlsx"]);
        let d = some[1]["function"]["description"].as_str().unwrap();
        assert!(d.contains("browser =") && d.contains("desktop =") && d.contains("mcp =") && !d.contains("files ="), "{d}");
        let with_mcp: BTreeSet<String> = ["mcp".to_string()].into();
        let mcp_specs = specs_for(&tools, &with_mcp, &enabled);
        assert!(mcp_specs.iter().any(|s| s["function"]["name"] == "mcp_demo_ping"));
        // descriptions and property descriptions are trimmed
        assert!(some[2]["function"]["description"].as_str().unwrap().chars().count() <= 260);
        assert!(some[2]["function"]["parameters"]["properties"]["path"]["description"].as_str().unwrap().chars().count() <= 90);
        // everything loaded: no load_tools
        let full: BTreeSet<String> = enabled.iter().cloned().collect();
        assert!(!specs_for(&tools, &full, &enabled).iter().any(|s| s["function"]["name"] == "load_tools"));
    }

    /// Size of the real definitions (static calls only — see `Fake`).
    #[test]
    fn real_tool_definitions_by_group() {
        use super::super::*;
        macro_rules! spec {
            ($t:expr) => {{
                let t = $t;
                let mut p = t.schema();
                trim_property_descriptions(&mut p);
                (t.group().key(), ask_core::tokens::count(&json!({"name": t.name(), "description": trim_description(&t.description(), 260), "parameters": p}).to_string()))
            }};
        }
        let all = [
            spec!(todo::Todo), spec!(ask_user::AskUser), spec!(ask_bot::AskBot),
            spec!(memory::MemorySave), spec!(memory::MemorySearch), spec!(memory::MemoryList), spec!(memory::MemoryDelete),
            spec!(history::ReadHistory), spec!(history::RecallMessages),
            spec!(handoff::Handoff), spec!(LoadTools),
            spec!(fs::Read), spec!(fs::List), spec!(fs::Write), spec!(fs::Edit), spec!(fs::Glob), spec!(fs::Grep),
            spec!(data::InspectFile), spec!(data::ReadColumns), spec!(data::ReadRows), spec!(data::ReadPages),
            spec!(analyze::TableQuery), spec!(analyze::SummarizeRows), spec!(shell::PowerShell),
            spec!(docs::CreateCsv), spec!(docs::CreateXlsx), spec!(docs::CreateDocx), spec!(docs::CreatePdf),
            spec!(browser::BrowserOpen), spec!(browser::Navigate), spec!(browser::Snapshot), spec!(browser::Click),
            spec!(browser::TypeText), spec!(browser::Press), spec!(browser::Scroll), spec!(browser::SelectOption),
            spec!(browser::GetText), spec!(browser::WaitFor), spec!(browser::Tabs), spec!(browser::Back),
        ];
        let sum = |keep: &dyn Fn(&str) -> bool| all.iter().filter(|(g, _)| keep(g)).map(|(_, n)| n).sum::<u64>();
        let total = sum(&|_| true);
        let sheet_task = sum(&|g| ["core", "files", "docs"].contains(&g));
        eprintln!("tool definitions (without desktop/family): all {total} tokens · core+files+docs {sheet_task} tokens");
        assert!(sheet_task < total);
    }

    #[test]
    fn descriptions_are_trimmed_at_a_break() {
        assert_eq!(trim_description("short  text", 50), "short text");
        let long = "อ่านไฟล์ข้อความ พร้อมเลขบรรทัด ครั้งละไม่เกินเจ็ดพันตัวอักษร ไฟล์ยาวอ่านทีละท่อน";
        let t = trim_description(long, 40);
        assert!(t.chars().count() <= 40 && !t.ends_with(' '));
    }
}
