# BotAsk

agent บน Windows ที่สั่งงานผ่านแชท บอทใช้เครื่องมือบนเครื่องให้ (ไฟล์, PowerShell, เอกสาร, Chrome, แอปบน Windows)
สมองคือ **LiteLLM gateway ขององค์กร** และข้อมูลออกไปที่ gateway เท่านั้น

แอปตระกูลเดียวกับ DocAsk, IncAsk และ CaseAsk (Tauri 2 + Rust, React + Vite + TypeScript, SQLite, Windows Credential Manager)

---

## ติดตั้ง

1. ดาวน์โหลด `BotAsk_<เวอร์ชัน>_x64-setup.exe` จากหน้า Releases แล้วติดตั้ง (ติดตั้งเฉพาะผู้ใช้ ไม่ต้องใช้สิทธิ์ admin)
   หรือใช้ไฟล์ `.msi` สำหรับติดตั้งผ่านระบบขององค์กร
2. รองรับ Windows 10/11 x64 ต้องมี WebView2 (ตัวติดตั้งจะลงให้ถ้ายังไม่มี)
3. เบราว์เซอร์ของบอทใช้ Google Chrome (ถ้าไม่มีจะใช้ Microsoft Edge แทน)
4. อัปเดต: ตั้งค่า › เกี่ยวกับ › ตรวจหาอัปเดต — ไฟล์อัปเดตมีลายเซ็น แอปตรวจลายเซ็นก่อนติดตั้งทุกครั้ง

## ตั้งค่าครั้งแรก

ตัวช่วยตั้งค่า 4 ขั้น:

1. **Gateway URL** — ใส่ได้ทั้งแบบ `https://gw.example.co.th` และ `https://gw.example.co.th/v1`
2. **Virtual key** — เก็บใน Windows Credential Manager เท่านั้น (ไม่เขียนลงไฟล์ ไม่ลง log หน้าจอแสดงแค่ 4 ตัวท้าย)
3. **โมเดล** — ดึงรายชื่อจาก `/v1/models` หรือ "นำเข้าจาก VS Code" (`chatLanguageModels.json`)
4. **ทดสอบ** — เชื่อมต่อ (ms), key, tool calling และ vision ถ้าโมเดลอ่านรูปไม่ได้ แอปใช้โหมดข้อความและซ่อนเครื่องมือ `screenshot`

หลังตั้งค่าจะได้ "ผู้ช่วยหลัก" (บอทหลัก ★) สร้างบอทเพิ่มได้จากปุ่ม + มุมซ้ายบน
(แม่แบบ Marketing, Researcher, Content Creator, Project Manager, Dev, Tester, ว่างเปล่า)
บอทแต่ละตัวตั้งโมเดลหลักและโมเดลสำรองได้ — ถ้าหลักล่มหรือโดน 429 นาน แอปสลับไปสำรองให้อัตโนมัติ

## ใช้งาน

| หน้าจอ | ทำอะไรได้ |
| --- | --- |
| แชท | สั่งงาน (คิวได้ตอนบอทยุ่ง) แนบไฟล์ ดูขั้นตอน อนุมัติ/ปฏิเสธ ตอบคำถาม (`ask_user`) หยุดบอท เลือกโฟลเดอร์งาน |
| คอมของบอท (แผงขวา) | URL และ "สิ่งที่บอทเห็น" (ข้อความ ไม่ใช่ภาพ) ขั้นต่อไป ปุ่มหยุดบอท / เปิด Chrome ของบอท |
| งานโค้ด | แผนงาน (todo), ไฟล์ที่เปลี่ยน, จุดย้อนกลับ (undo ทั้งงาน), token ที่ใช้ |
| แชทกลุ่ม | บอท 2–6 ตัว เรียกด้วย `@ชื่อบอท` บอทส่งงานต่อกันด้วย `handoff` |
| Routine | ให้บอททำงานตามเวลา (ทุกวัน / วันในสัปดาห์ / ทุก N ชั่วโมงในช่วงเวลา) ทำงานเบื้องหลังขณะอยู่ใน tray |
| รออนุมัติ | งานที่บอทขออนุญาตหรือมีคำถามค้างไว้ (เช่นจาก Routine ตอนคุณไม่อยู่) |
| Connect | แอปในเครื่อง · ปลั๊กอิน MCP · เครื่อง RDP · เว็บที่ Chrome ของบอท login ไว้ |
| ตั้งค่า | Gateway, การใช้ token + งบของ key, ความปลอดภัย, เปิดพร้อม Windows / tray, อัปเดต |
| Provider ต่อบอท | ค่าเริ่มต้น Gateway (LiteLLM) · หรือ Cursor Agent (ACP) / Claude Code (CLI) แบบ OpenBot |

ปิดหน้าต่างแล้วแอปย่อลง tray (เมนู: เปิด, หยุดบอททั้งหมด, ออก) — ปิดได้ที่ ตั้งค่า › การเริ่มต้นและ tray

## สิทธิ์และความปลอดภัย

- **ข้อมูลออกไปที่ gateway เท่านั้น** network ทั้งหมดอยู่ใน Rust และไปได้เฉพาะ gateway URL ที่ตั้งไว้
  CSP ของหน้าจอห้ามต่อออกนอก ไม่มี telemetry / CDN / analytics ฟอนต์อยู่ในตัวแอป
  ข้อยกเว้น: Chrome ของบอท · MCP HTTP ตาม allowlist · RDP ไปโฮสต์ที่คุณบันทึกใน Connect
- **ระบบอนุมัติ**: เครื่องมือแต่ละตัวต่อบอทตั้งได้ `auto` / `ask` / `deny`
  ค่าเริ่มต้น อ่าน = ทำเลย, เขียน = ถามก่อน, ส่ง/โพสต์/ซื้อ/ลบ = ถามเสมอ (แม้ใน Routine และแม้ปิด Auto review)
  การ์ดอนุมัติมี: อนุญาตครั้งเดียว / อนุญาตเสมอสำหรับงานนี้ / ปฏิเสธพร้อมเหตุผล — การแก้ไฟล์แสดง diff
  ข้อความที่จะส่งแก้ได้ก่อนกดอนุญาต
- **Auto review** (สวิตช์บนหัวแชท): ปิดแล้วงานเขียน/แก้ทำได้เลย แต่การส่ง/โพสต์/ซื้อ/ลบยังถามเสมอ
- **Path sandbox**: บอทเข้าได้เฉพาะโฟลเดอร์ที่อนุญาต (ตั้งค่า › ความปลอดภัย) และโฟลเดอร์งานที่คุณเลือก
  ทุก path ถูก canonicalize กัน `..\`, symlink และ junction
- **PowerShell**: ไม่โหลด profile, มี timeout, หยุดทั้ง process tree, จำกัด output, มี deny list
  (ค่าเริ่มต้น `Format-Volume`, `Remove-Item -Recurse C:\`, `shutdown`, `reg delete`)
- **Undo**: แอปสำรองไฟล์ก่อนบอทแก้ทุกครั้งที่ `%APPDATA%\BotAsk\snapshots\<งาน>\` ย้อนกลับได้ทั้งงาน (ไม่ใช้ git)
- **Chrome ของบอท** ใช้โปรไฟล์แยก `%APPDATA%\BotAsk\chrome-profile` ไม่แตะ Chrome ส่วนตัวของคุณ
  ค่าเริ่มต้นย่อเบื้องหลัง (CDP ทำงานได้) · ปุ่มเปิด/ย่อในแผงคอมของบอท · ปิดเมื่อออกจาก BotAsk
  remote debugging ผูกกับ 127.0.0.1 port สุ่ม เว็บนอก allowlist ต้องขออนุมัติ
  หน้า Connect ดูแค่ว่ามี cookie หรือหมดอายุ ไม่อ่านค่า cookie
- **กัน prompt injection**: ข้อมูลจากไฟล์ หน้าเว็บ และแอป ถูกห่อด้วย marker และ system prompt สั่งให้ถือเป็นข้อมูล ไม่ใช่คำสั่ง
- **Log**: ทุก tool call บันทึกใน SQLite (ตัดความยาวและลบ key ออก) เก็บ 30 วัน ดูได้ที่ ตั้งค่า › ความปลอดภัย › ดู log
- ไม่อ่าน session หรือ cookie ของแอปอื่น (CaseAsk, Chrome ส่วนตัว)

## ข้อมูลในเครื่อง

```
%APPDATA%\BotAsk\
  botask.db         บอท แชท routine ความจำ log การตั้งค่า
  bots\<id>\        โฟลเดอร์ประจำบอท (อยู่ใน sandbox ของบอทนั้น)
  snapshots\        ไฟล์สำรองก่อนบอทแก้ (undo)
  chrome-profile\   โปรไฟล์ Chrome ของบอท
Windows Credential Manager: "BotAsk/LiteLLM Gateway" (virtual key)
  "BotAsk/MCP/<id>/<ENV>" (secret ของปลั๊กอิน)
  "BotAsk/RDP/<host>/<user>" (รหัสผ่าน RDP)
```

## ข้อจำกัด

- Routine ทำงานเฉพาะตอนเปิดเครื่องและเปิดแอปไว้ (ย่อลง tray ได้) รอบที่พลาดตอนปิดเครื่องจะข้าม
- OCR สำรองของแอปบนเดสก์ท็อปใช้ Windows.Media.Ocr ถ้าจะอ่านภาษาไทยต้องลง language pack ไทย
  (Settings › Time & language › Language › เพิ่ม Thai)
- จำนวน token เป็นค่าประมาณเมื่อ gateway ไม่ส่ง `usage` กลับมา
- เครื่องมือ DocAsk ใช้ได้เมื่อมี `docask-cli.exe` อยู่ข้าง `DocAsk.exe` เท่านั้น
- CaseAsk ยังไม่เชื่อมต่อ
- RDP: ใช้ IronRDP แบบไม่มีหน้าจอ (พิมพ์คำสั่งผ่าน Win+R + คลิปบอร์ด) · ต้องล็อกอินเดสก์ท็อปได้ · ทดสอบโดยไม่ต่อเครื่องจริงตั้ง `BOTASK_RDP_MOCK=1`
- Provider Cursor/Claude: ต้องติดตั้ง `cursor-agent` หรือ `claude` ในเครื่อง · เครื่องมือของ CLI ไม่ผ่านระบบอนุมัติของ BotAsk

## โครงสร้างโค้ด

```
Cargo.toml                 workspace
crates/ask_core/           ส่วนที่แอปตระกูลเดียวกันใช้ร่วม
  gateway.rs               LiteLLM client: SSE + tool calls, retry 429 ×5, pause/resume เมื่อ gateway ล่ม
  credentials.rs           Windows Credential Manager
  updater.rs               อัปเดตที่เซ็นแล้ว
  paths.rs vscode.rs redact.rs errors.rs
src-tauri/src/
  lib.rs                   setup, tray, ปิดลง tray, autostart, รายการคำสั่ง
  agent/                   agent loop (Rust), system prompt, context/token
  approval.rs              กฎอนุมัติ + การ์ด + หน้า "รออนุมัติ"
  tools/                   trait Tool + registry
    ask_user.rs ask_bot.rs ถามผู้ใช้ / ส่งงานย่อยให้บอทอื่น
    memory.rs history.rs   ความจำบอท + อ่านประวัติที่ย่อแล้ว
    fs.rs                  read write edit list glob grep
    shell.rs               powershell
    todo.rs handoff.rs
    select.rs              เลือกหมวดเครื่องมือต่อรอบ
  memory.rs                ความจำ SQLite ต่อบอท
  queue.rs                 คิวงานต่อบอท (FIFO + จัดลำดับ)
    docs.rs                create_csv / xlsx / docx / pdf
    family.rs              open_file, DocAsk, IncAsk
    browser.rs             เครื่องมือเบราว์เซอร์ (CDP)
    desktop.rs             UI Automation + OCR + screenshot
    sandbox.rs             path sandbox
  browser/                 Chrome ของบอท, CDP client, tree แบบย่อ, cookie ของ Connect
  desktop.rs               UI Automation thread, OCR
  pdf.rs                   HTML → PDF ด้วย WebView2 PrintToPdf
  routines.rs              ตารางเวลาและ scheduler
  bots.rs chats.rs db.rs settings.rs snapshots.rs apps.rs logs.rs notify.rs cmd_*.rs
src/                       React UI (ภาษาไทยทั้งหมด)
  pages/ components/ lib/ styles/theme.css
```

## พัฒนา

```powershell
npm ci
npm run tauri dev       # รันแอป
npm run build           # ตรวจ TypeScript + build หน้าจอ
cargo clippy --workspace
npm run tauri build     # ตัวติดตั้ง NSIS + MSI (ต้องตั้ง TAURI_SIGNING_PRIVATE_KEY)
```

ออกเวอร์ชัน: แก้ `version` ใน `package.json` แล้ว push tag `v<เวอร์ชัน>` — GitHub Actions จะ build, เซ็น
และออก Release พร้อม `latest.json` สำหรับ auto-update (ต้องตั้ง secret `TAURI_SIGNING_PRIVATE_KEY`)
การตัดสินใจระหว่างพัฒนาอยู่ใน [DECISIONS.md](DECISIONS.md)
