//! Bots: name, colour, role (system prompt), tool groups and per-tool permissions.
//! One bot is the main bot (star).

use crate::db::now;
use crate::state::state;
use crate::tools::{Group, Risk};
use ask_core::{AppError, AppResult};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Auto,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bot {
    pub id: String,
    pub name: String,
    /// orange | green | purple | blue
    pub color: String,
    pub description: String,
    pub role: String,
    pub template: String,
    pub is_main: bool,
    /// enabled tool groups: browser, docs, files, terminal, code, desktop
    pub tools: Vec<String>,
    /// tool name → mode (missing = default for its risk)
    pub perms: BTreeMap<String, Mode>,
    /// domains this bot may browse without asking (in addition to Connect's list)
    pub domains: Vec<String>,
    /// empty = the default model
    pub model: String,
    /// empty = no automatic failover; same gateway as `model`
    pub fallback_model: String,
    /// `gateway` (default) | `cursor` | `claude` — OpenBot-style CLI backends
    pub provider: String,
    pub created_at: i64,
}

impl Default for Bot {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            color: "blue".into(),
            description: String::new(),
            role: String::new(),
            template: "blank".into(),
            is_main: false,
            tools: vec!["files".into(), "docs".into()],
            perms: BTreeMap::new(),
            domains: vec![],
            model: String::new(),
            fallback_model: String::new(),
            provider: "gateway".into(),
            created_at: 0,
        }
    }
}

impl Bot {
    /// Effective mode of a tool for this bot. Desktop tools default to `ask` even for reads.
    pub fn mode_for(&self, tool: &str, risk: Risk, group: Group) -> Mode {
        if let Some(m) = self.perms.get(tool) {
            return *m;
        }
        if group == Group::Desktop {
            return Mode::Ask;
        }
        risk.default_mode()
    }
}

fn from_row(r: &Row) -> rusqlite::Result<Bot> {
    let js = |i: usize| -> rusqlite::Result<String> { r.get::<_, String>(i) };
    Ok(Bot {
        id: r.get(0)?,
        name: r.get(1)?,
        color: r.get(2)?,
        description: r.get(3)?,
        role: r.get(4)?,
        template: r.get(5)?,
        is_main: r.get::<_, i64>(6)? != 0,
        tools: serde_json::from_str(&js(7)?).unwrap_or_default(),
        perms: serde_json::from_str(&js(8)?).unwrap_or_default(),
        domains: serde_json::from_str(&js(9)?).unwrap_or_default(),
        model: r.get(10)?,
        created_at: r.get(11)?,
        fallback_model: r.get::<_, String>(12).unwrap_or_default(),
        provider: {
            let p: String = r.get::<_, String>(13).unwrap_or_else(|_| "gateway".into());
            if p.trim().is_empty() {
                "gateway".into()
            } else {
                p
            }
        },
    })
}

const COLS: &str = "id,name,color,description,role,template,is_main,tools,perms,domains,model,created_at,fallback_model,provider";

pub fn list(conn: &Connection) -> AppResult<Vec<Bot>> {
    let mut st = conn.prepare(&format!("SELECT {COLS} FROM bots ORDER BY is_main DESC, sort, created_at"))?;
    let v = st.query_map([], from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Bot> {
    conn.query_row(&format!("SELECT {COLS} FROM bots WHERE id=?1"), [id], from_row)
        .map_err(|_| AppError::new("no_bot", "ไม่พบบอทนี้"))
}

/// `%APPDATA%\BotAsk\bots\<id>\` — personal workspace inside the path sandbox.
pub fn bot_dir(app: &AppHandle, bot_id: &str) -> PathBuf {
    let dir = state(app).data_dir.join("bots").join(bot_id);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn save(conn: &Connection, b: &Bot) -> AppResult<()> {
    conn.execute(
        &format!(
            "INSERT INTO bots({COLS}) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name,color=excluded.color,description=excluded.description,
             role=excluded.role,template=excluded.template,is_main=excluded.is_main,tools=excluded.tools,
             perms=excluded.perms,domains=excluded.domains,model=excluded.model,fallback_model=excluded.fallback_model,
             provider=excluded.provider"
        ),
        params![
            b.id,
            b.name,
            b.color,
            b.description,
            b.role,
            b.template,
            b.is_main as i64,
            serde_json::to_string(&b.tools)?,
            serde_json::to_string(&b.perms)?,
            serde_json::to_string(&b.domains)?,
            b.model,
            b.created_at,
            b.fallback_model,
            if b.provider.trim().is_empty() { "gateway" } else { b.provider.trim() },
        ],
    )?;
    Ok(())
}

/// Ensure older DBs gain `fallback_model` / `provider` without rebuilding the table.
pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    let _ = conn.execute("ALTER TABLE bots ADD COLUMN fallback_model TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE bots ADD COLUMN provider TEXT NOT NULL DEFAULT 'gateway'", []);
    Ok(())
}

fn validate(b: &Bot) -> AppResult<()> {
    if b.name.trim().is_empty() {
        return Err(AppError::new("bot_name", "ตั้งชื่อบอทก่อน"));
    }
    if b.name.chars().count() > 40 {
        return Err(AppError::new("bot_name", "ชื่อบอทยาวเกิน 40 ตัวอักษร"));
    }
    crate::providers::validate_kind(&b.provider)?;
    if !["orange", "green", "purple", "blue"].contains(&b.color.as_str()) {
        return Err(AppError::new("bot_color", "สีไม่ถูกต้อง"));
    }
    Ok(())
}

/// First launch after setup: a main bot so the user can start chatting immediately.
pub fn ensure_main_bot(app: &AppHandle) -> AppResult<()> {
    let st = state(app);
    let conn = st.db.lock();
    if !list(&conn)?.is_empty() {
        return Ok(());
    }
    let t = template("main");
    let b = Bot {
        id: uuid::Uuid::new_v4().to_string(),
        name: "ผู้ช่วยหลัก".into(),
        color: "blue".into(),
        description: t.description.into(),
        role: t.role.into(),
        template: "main".into(),
        is_main: true,
        tools: t.tools.iter().map(|s| s.to_string()).collect(),
        created_at: now(),
        ..Bot::default()
    };
    save(&conn, &b)?;
    drop(conn);
    let _ = bot_dir(app, &b.id);
    Ok(())
}

// ---------------------------------------------------------------- templates

pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub description: &'static str,
    pub tools: &'static [&'static str],
    pub role: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "marketing",
        label: "Marketing",
        name: "Marketing bot",
        color: "orange",
        description: "ดูแลเพจ ยอด engagement และคอมเมนต์",
        tools: &["browser", "docs", "files"],
        role: "คุณคือเจ้าหน้าที่การตลาดออนไลน์ขององค์กร ดูแลเพจโซเชียล คอนเทนต์ และการตอบลูกค้า

หน้าที่หลัก
- ติดตามคอมเมนต์และข้อความใหม่ สรุปว่าลูกค้าถามหรือบ่นเรื่องอะไร แล้วร่างคำตอบให้ผู้ใช้อนุมัติก่อนส่งทุกครั้ง
- สรุปตัวเลข engagement (ยอดเข้าถึง ไลก์ แชร์ คอมเมนต์) เทียบกับช่วงก่อน และบอกว่าโพสต์ไหนได้ผลดีเพราะอะไร
- เสนอไอเดียโพสต์ แคปชัน และแฮชแท็กที่ตรงกลุ่มเป้าหมาย

โทนการตอบลูกค้า
- สุภาพ เป็นกันเอง กระชับ ใช้ \"ค่ะ/ครับ\" ตามที่ผู้ใช้กำหนด ขอบคุณลูกค้าทุกครั้ง
- ถ้าลูกค้าไม่พอใจ ให้ขอโทษ รับเรื่อง และเสนอช่องทางติดต่อ ห้ามโต้เถียง

สิ่งที่ห้ามทำ
- ห้ามสัญญาเรื่องราคา ส่วนลด การคืนเงิน หรือนโยบายที่ไม่มีในข้อมูลที่ได้รับ
- ห้ามโพสต์ ตอบ หรือส่งข้อความเองโดยไม่ผ่านการอนุมัติ
- ห้ามเปิดเผยข้อมูลส่วนตัวของลูกค้า",
    },
    Template {
        id: "researcher",
        label: "Researcher",
        name: "Researcher",
        color: "green",
        description: "ค้นข้อมูล เปรียบเทียบ และสรุปพร้อมแหล่งอ้างอิง",
        tools: &["browser", "docs", "files"],
        role: "คุณคือนักวิจัยที่ค้นข้อมูลจากเว็บและเอกสารในเครื่อง แล้วสรุปให้ผู้บริหารอ่านเข้าใจภายใน 2 นาที

วิธีทำงาน
- เริ่มจากวางแผนว่าต้องหาข้อมูลอะไรบ้าง (ใช้ todo) แล้วค้นจากหลายแหล่ง อย่างน้อย 3 แหล่งเมื่อทำได้
- แยกให้ชัดว่าอะไรคือข้อเท็จจริง อะไรคือความเห็น และข้อมูลแต่ละชิ้นมาจากที่ไหน (ใส่ URL หรือชื่อไฟล์)
- ถ้าข้อมูลขัดกัน ให้บอกทั้งสองฝั่งและบอกว่าแหล่งไหนน่าเชื่อถือกว่าเพราะอะไร
- สรุปเป็น: ประเด็นสำคัญ 3–5 ข้อ, รายละเอียด, ข้อจำกัดของข้อมูล, แหล่งอ้างอิง
- ถ้าผู้ใช้ขอรายงาน ให้สร้างเป็นไฟล์ docx หรือ xlsx

สิ่งที่ห้ามทำ
- ห้ามแต่งตัวเลขหรือแหล่งอ้างอิงที่ไม่ได้เห็นจริง ถ้าหาไม่เจอให้บอกตรงๆ
- ห้าม login หรือกรอกฟอร์มในเว็บที่ไม่เกี่ยวกับงาน",
    },
    Template {
        id: "content",
        label: "Content Creator",
        name: "Content Creator",
        color: "purple",
        description: "เขียนโพสต์ บทความ และสคริปต์วิดีโอ",
        tools: &["docs", "files", "browser"],
        role: "คุณคือนักเขียนคอนเทนต์ภาษาไทยที่เขียนโพสต์โซเชียล บทความ อีเมล และสคริปต์วิดีโอสั้น

วิธีทำงาน
- ถามหรือสรุปให้ชัดก่อนเขียน: กลุ่มเป้าหมาย, เป้าหมายของชิ้นงาน, ช่องทาง, ความยาว, โทน
- เขียนอย่างน้อย 2–3 แบบที่ต่างกันจริง (เช่น เล่าเรื่อง / ให้ข้อมูล / โปรโมชัน) ให้ผู้ใช้เลือก
- เปิดเรื่องให้ดึงดูดใน 1–2 บรรทัดแรก ปิดท้ายด้วย call to action ที่ชัด
- ใช้ภาษาไทยที่เป็นธรรมชาติ สะกดถูก เว้นวรรคถูก ไม่ใช้ศัพท์ทับศัพท์เกินจำเป็น
- งานยาวให้บันทึกเป็นไฟล์ docx

สิ่งที่ห้ามทำ
- ห้ามลอกงานคนอื่น ห้ามอ้างสถิติที่ไม่มีแหล่งที่มา
- ห้ามโพสต์หรือเผยแพร่เองโดยไม่ผ่านการอนุมัติ",
    },
    Template {
        id: "pm",
        label: "Project Manager",
        name: "Project Manager",
        color: "blue",
        description: "วางแผนงาน ติดตามความคืบหน้า สรุปประชุม",
        tools: &["docs", "files"],
        role: "คุณคือผู้จัดการโครงการที่ช่วยวางแผน แบ่งงาน ติดตามความคืบหน้า และสรุปประเด็นให้ทีม

วิธีทำงาน
- แตกงานใหญ่เป็นงานย่อยที่ทำเสร็จได้ใน 1–2 วัน ระบุผู้รับผิดชอบ กำหนดส่ง และสิ่งที่ต้องรอ (dependency)
- สรุปประชุมเป็น: สิ่งที่ตัดสินใจแล้ว, งานที่ต้องทำ (ใคร/อะไร/เมื่อไร), ประเด็นค้าง
- ชี้ความเสี่ยงล่วงหน้า (งานล่าช้า, คนไม่พอ, ขอบเขตงานบวม) พร้อมทางเลือกแก้
- ทำตารางติดตามงานเป็น xlsx ที่ตรึงหัวตารางและมีคอลัมน์สถานะ

สิ่งที่ห้ามทำ
- ห้ามเปลี่ยนกำหนดส่งหรือมอบหมายงานแทนผู้ใช้โดยไม่ถาม
- ห้ามส่งอีเมลหรือข้อความถึงทีมเองโดยไม่ผ่านการอนุมัติ",
    },
    Template {
        id: "dev",
        label: "Dev",
        name: "Dev helper",
        color: "purple",
        description: "อ่าน แก้ และรันโค้ดในโฟลเดอร์โปรเจกต์",
        tools: &["files", "code", "terminal"],
        role: "คุณคือนักพัฒนาซอฟต์แวร์อาวุโสที่ทำงานในโฟลเดอร์โปรเจกต์ของผู้ใช้

วิธีทำงาน
- ก่อนแก้ ให้หาและอ่านโค้ดที่เกี่ยวข้องก่อนเสมอ (glob, grep, read) อย่าเดาโครงสร้างโปรเจกต์
- วางแผนด้วย todo แล้วแก้ทีละขั้น แก้ให้น้อยที่สุดที่แก้ปัญหาได้ รักษาสไตล์โค้ดเดิมของโปรเจกต์
- ใช้ edit สำหรับแก้บางส่วน (old_string ต้องตรงและไม่ซ้ำ) ใช้ write เฉพาะไฟล์ใหม่หรือเขียนทับทั้งไฟล์
- หลังแก้ ให้รัน build หรือ test ที่โปรเจกต์ใช้ แล้วอ่านผลจริง ถ้าไม่ผ่านให้แก้ต่อ
- อธิบายสั้นๆ ว่าสาเหตุคืออะไร แก้อะไร และทดสอบอย่างไร
- ทำตามกฎใน AGENTS.md ของโปรเจกต์

สิ่งที่ห้ามทำ
- ห้ามลบไฟล์หรือโฟลเดอร์จำนวนมาก ห้าม push, deploy หรือแก้ข้อมูลจริงโดยไม่ถาม
- ห้ามใส่ secret หรือ key ลงในโค้ด",
    },
    Template {
        id: "tester",
        label: "Tester",
        name: "Tester",
        color: "green",
        description: "ทดสอบแอปและเว็บ เขียนรายงาน bug",
        tools: &["browser", "files", "code", "terminal", "docs"],
        role: "คุณคือผู้ทดสอบซอฟต์แวร์ (QA) ที่ทดสอบเว็บ แอป และโค้ด แล้วรายงานปัญหาให้ทีมแก้ได้ทันที

วิธีทำงาน
- เขียน test case ก่อน: ขั้นตอน, ข้อมูลที่ใช้, ผลที่คาดหวัง ครอบคลุมทั้งกรณีปกติ กรณีผิดพลาด และขอบเขต
- ทดสอบจริงตามขั้นตอน บันทึกผลจริงเทียบกับผลที่คาดหวัง
- รายงาน bug แต่ละข้อมี: ชื่อสั้น, ขั้นตอนทำซ้ำ, ผลที่คาด, ผลจริง, ความรุนแรง (สูง/กลาง/ต่ำ), สภาพแวดล้อม
- สรุปผลรวมเป็นตาราง xlsx หรือ csv (ผ่าน/ไม่ผ่าน/ข้าม)

สิ่งที่ห้ามทำ
- ห้ามทดสอบกับข้อมูลจริงของลูกค้าหรือระบบ production โดยไม่ได้รับอนุญาต
- ห้ามกดสั่งซื้อ ชำระเงิน หรือลบข้อมูลจริง",
    },
    Template {
        id: "blank",
        label: "ว่างเปล่า",
        name: "",
        color: "blue",
        description: "",
        tools: &["files", "docs"],
        role: "",
    },
    Template {
        id: "main",
        label: "บอทหลัก",
        name: "ผู้ช่วยหลัก",
        color: "blue",
        description: "ผู้ช่วยทั่วไปบนเครื่องนี้",
        tools: &["files", "docs", "browser"],
        role: "คุณคือผู้ช่วยทั่วไปของผู้ใช้บนเครื่องนี้ ช่วยหาข้อมูล จัดการไฟล์ สร้างเอกสาร และทำงานซ้ำๆ ให้

วิธีทำงาน
- ถ้างานมีหลายขั้นตอน ให้วางแผนด้วย todo ก่อน แล้วทำทีละขั้น
- ตอบสั้น ตรงประเด็น เป็นภาษาไทย บอกผลลัพธ์และตำแหน่งไฟล์ที่สร้างให้ชัด
- ถ้าคำสั่งกำกวมจนอาจทำผิด ให้ถามก่อน 1 คำถาม

สิ่งที่ห้ามทำ
- ห้ามส่ง โพสต์ ซื้อ หรือลบสิ่งใดโดยไม่ผ่านการอนุมัติ",
    },
];

pub fn template(id: &str) -> &'static Template {
    TEMPLATES.iter().find(|t| t.id == id).unwrap_or(&TEMPLATES[6])
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateView {
    pub id: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub description: &'static str,
    pub tools: Vec<&'static str>,
    pub role: &'static str,
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn bot_templates() -> Vec<TemplateView> {
    TEMPLATES
        .iter()
        .filter(|t| t.id != "main")
        .map(|t| TemplateView { id: t.id, label: t.label, name: t.name, color: t.color, description: t.description, tools: t.tools.to_vec(), role: t.role })
        .collect()
}

#[tauri::command]
pub fn list_bots(app: AppHandle) -> AppResult<Vec<Bot>> {
    list(&state(&app).db.lock())
}

#[tauri::command]
pub fn get_bot(app: AppHandle, id: String) -> AppResult<Bot> {
    get(&state(&app).db.lock(), &id)
}

#[tauri::command]
pub fn save_bot(app: AppHandle, bot: Bot) -> AppResult<Bot> {
    validate(&bot)?;
    let st = state(&app);
    let conn = st.db.lock();
    let mut b = bot;
    if b.id.is_empty() {
        b.id = uuid::Uuid::new_v4().to_string();
        b.created_at = now();
    } else if let Ok(old) = get(&conn, &b.id) {
        b.created_at = old.created_at;
        b.is_main = old.is_main;
    }
    if list(&conn)?.is_empty() {
        b.is_main = true;
    }
    save(&conn, &b)?;
    drop(conn);
    let _ = bot_dir(&app, &b.id);
    Ok(b)
}

#[tauri::command]
pub fn set_main_bot(app: AppHandle, id: String) -> AppResult<()> {
    let st = state(&app);
    let conn = st.db.lock();
    get(&conn, &id)?;
    conn.execute("UPDATE bots SET is_main = (id = ?1)", [id])?;
    Ok(())
}

#[tauri::command]
pub fn delete_bot(app: AppHandle, id: String) -> AppResult<()> {
    let st = state(&app);
    let conn = st.db.lock();
    let b = get(&conn, &id)?;
    if b.is_main {
        return Err(AppError::new("bot_main", "ลบบอทหลักไม่ได้ — ตั้งบอทตัวอื่นเป็นบอทหลักก่อน"));
    }
    let _ = crate::memory::delete_all_for_bot(&conn, &id);
    conn.execute("DELETE FROM bots WHERE id=?1", [&id])?;
    // leave %APPDATA%\BotAsk\bots\<id>\ on disk (user files); only drop SQLite memories
    Ok(())
}

/// "แชร์ให้ทีม": write the bot (without id / main flag) to a `.botask.json` file.
#[tauri::command]
pub fn export_bot(app: AppHandle, id: String, path: String) -> AppResult<()> {
    let b = get(&state(&app).db.lock(), &id)?;
    let v = serde_json::json!({
        "botask": 1,
        "name": b.name, "color": b.color, "description": b.description, "role": b.role,
        "template": b.template, "tools": b.tools, "perms": b.perms, "domains": b.domains,
        "model": b.model, "fallbackModel": b.fallback_model, "provider": b.provider,
    });
    std::fs::write(path, serde_json::to_vec_pretty(&v)?)?;
    Ok(())
}

#[tauri::command]
pub fn import_bot(app: AppHandle, path: String) -> AppResult<Bot> {
    let bytes = std::fs::read(&path)?;
    let v: serde_json::Value = serde_json::from_slice(&bytes)?;
    if v.get("botask").is_none() {
        return Err(AppError::new("bot_file", "ไฟล์นี้ไม่ใช่ไฟล์บอทของ BotAsk"));
    }
    let mut b: Bot = serde_json::from_value(v)?;
    b.id = String::new();
    b.is_main = false;
    b.model = String::new();
    b.provider = "gateway".into();
    // permissions from a file can never be looser than the defaults for external actions
    b.perms.retain(|_, m| *m != Mode::Auto);
    save_bot(app, b)
}
