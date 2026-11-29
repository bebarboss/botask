# DECISIONS — BotAsk

บันทึกการตัดสินใจที่ prompt ไม่ได้กำหนดไว้ชัด เลือกทางที่สมเหตุสมผลที่สุดแล้วจดไว้ที่นี่

## M1 โครงโปรเจกต์ + Setup + Gateway
- **Workspace** อยู่ที่ root (`Cargo.toml`) มีสมาชิก `crates/ask_core` และ `src-tauri`
  `ask_core` รวม gateway client, credentials (keyring), updater, paths, VS Code import, redact และ `AppError`
  ที่แอปตระกูลเดียวกันใช้ซ้ำได้ (`AppError` แปลง error ของ rusqlite/tauri ได้ด้วย จึงให้ ask_core พึ่ง rusqlite)
- **Base URL**: ตัด `/` และ `/v1` ท้ายออกเสมอ แล้วต่อ `/v1/...` เอง จึงรับได้ทั้งสองแบบ
- **Pause/resume เมื่อ gateway ล่ม**: error ประเภท unreachable / 5xx / timeout / stream หลุด → แจ้งสถานะ
  `paused` แล้ว probe `/v1/models` ทุก 5→60 วินาที (เพิ่มเท่าตัว) เมื่อกลับมาก็ `resumed` และส่งคำขอเดิมซ้ำ
  รอนานสุด 30 นาทีแล้วหยุดงาน ส่วน 429 retry สูงสุด 5 ครั้ง (2,4,8,16,32 วินาที)
- **Stream ขาดกลางทาง**: ส่ง event `Reset` ให้ UI ล้างข้อความที่ stream มาแล้วก่อนส่งคำขอใหม่ทั้งก้อน
- **ทดสอบ vision**: ส่ง PNG สีแดง 16×16 ถามสี ถ้าตอบ "red" ถือว่ารองรับ, ถ้า gateway ตอบ 400 ถือว่าไม่รองรับ
- **ทดสอบ tool calling**: ส่ง tool `get_time` แล้วเช็คว่ามี `tool_calls` กลับมา
- **นำเข้าจาก VS Code**: อ่าน `%APPDATA%\Code\User\chatLanguageModels.json` (หรือ Insiders) อัตโนมัติ
  ถ้าไม่เจอให้ผู้ใช้เลือกไฟล์เอง ข้าม `apiKey` เสมอ (เหมือน DocAsk)
- **Updater signing key**: สร้าง key คู่ใหม่ที่ `%USERPROFILE%\.tauri\botask-updater.key` (ไม่มีรหัสผ่าน)
  ใส่ public key ใน `tauri.conf.json` ต้องเอา private key ไปใส่ใน GitHub secret `TAURI_SIGNING_PRIVATE_KEY`
- **ฟอนต์**: ใช้ `@fontsource/ibm-plex-sans-thai` และ `@fontsource/ibm-plex-mono` ซึ่ง bundle เป็นไฟล์ในแอป
  (`assetsInlineLimit: 0`) ไม่โหลดจากเน็ต
- **CSP**: `connect-src ipc: http://ipc.localhost` เท่านั้น frontend ต่อ network ไม่ได้

## M2 แชท + บอท + agent loop + อนุมัติ
- **Agent loop ใน Rust** (`agent/mod.rs`) ส่ง event ช่อง `agent` (started, text_delta, text_reset, message,
  step_started/finished, todo, file_changed, usage, gateway, done, chat_idle) และ `approval`, `approvals-changed`
- **อักษรย่อ avatar**: ตัวแรก + พยัญชนะตัวถัดไป (ข้ามสระ/วรรณยุกต์ไทยและสระอังกฤษ) เช่น Researcher→RS, ผู้ช่วยหลัก→ผช
- **สิทธิ์**: เก็บรายเครื่องมือ (`auto/ask/deny`) ที่ไม่ได้ตั้ง = ค่าเริ่มต้นตาม risk หน้า UI แสดงเป็น preset ต่อหมวด
  (เช่น "อ่านเอง · ถามก่อนเขียน") และมี "ตั้งรายเครื่องมือ (ขั้นสูง)" เครื่องมือ desktop ค่าเริ่มต้น `ask` แม้เป็นการอ่าน
- **กฎอนุมัติ** (`approval::gate`): deny → ปฏิเสธ; external → ถามเสมอ ยกเว้นผู้ใช้กด "อนุญาตเสมอสำหรับงานนี้"
  ในงานเดียวกัน (การกดของผู้ใช้เองไม่ใช่การอนุมัติอัตโนมัติ); must_ask (เช่นเว็บนอก allowlist) → ถาม;
  Auto review ปิด → ที่ไม่ใช่ read ทำได้เลย; mode auto → ทำเลย; นอกนั้นถาม
- **"1 จาก 3"**: ประเมินทุก tool call ในรอบเดียวกันก่อน แล้วนับเฉพาะตัวที่ต้องถาม
- **"ข้าม"** = ปฏิเสธโดยไม่มีเหตุผล, "ปฏิเสธพร้อมเหตุผล" ส่งเหตุผลกลับให้บอทเป็นผลของเครื่องมือ
- **แก้ข้อความก่อนอนุญาต**: เครื่องมือบอกชื่อ argument ที่แก้ได้ (`Preview::Text.field`) แอปแทนค่าก่อนรัน
- **การอนุมัติค้างตอนปิดแอป** ถูกตั้งเป็น `expired` ตอนเปิดแอปครั้งถัดไป (งานนั้นจบไปแล้ว ตอบไม่ได้)
- **Context**: ประมาณ token เอง (ASCII ≈ 4 ตัว/token, ไทย ≈ 1.25 ตัว/token) ไม่ต้องโหลด tokenizer ใช้ค่า
  `usage` จาก gateway เมื่อมี; ย่อประวัติเมื่อเกิน 75% ของ context window (เก็บส่วนท้าย ≈35%) โดยให้โมเดลสรุป
  แล้วเก็บสรุปใน `kv['summary:<chat>']` และตั้ง `hidden=1` ให้ข้อความเก่า (ยังแสดงใน UI); output เครื่องมือยาวเกิน
  16,000 ตัวอักษรตัดเหลือหัว 12,000 + ท้าย 3,000; จำกัด 80 รอบต่องาน
- **Prompt injection**: ผลของเครื่องมือและไฟล์แนบทุกชิ้นห่อด้วย `<<<ข้อมูลภายนอก source="…">>> … <<<จบข้อมูลภายนอก>>>`
  และแปลง `<<<`/`>>>` ในเนื้อหาเป็น `‹‹‹`/`›››` กันปลอม marker กฎเขียนไว้ใน system prompt
- **แชทกลุ่ม/1:1 กับ @mention**: บอทที่ถูก @ ตอบตามลำดับที่พิมพ์ ถ้าไม่มี @ ในกลุ่มให้บอทหลัก (ถ้าอยู่ในกลุ่ม)
  หรือตัวแรกตอบ ข้อความของบอทอื่นส่งให้โมเดลเป็น `[ข้อความจาก <ชื่อ>]` (ไม่ส่ง tool call ของบอทอื่น)
- **ไฟล์แนบ**: ไฟล์ข้อความอ่านสูงสุด 60,000 ตัวอักษร รูปภาพ (<5 MB) ส่งเป็น image_url เมื่อโมเดลรองรับ vision
  ไฟล์ไบนารีส่งเฉพาะ path ให้บอทใช้เครื่องมืออ่านเอง (การแนบคือผู้ใช้อนุญาตให้อ่านไฟล์นั้น)
- **งานหลายแบบ (grid 3 คอลัมน์)**: ถ้าคำตอบมีหัวข้อ "แบบที่ N" ≥ 2 หัวข้อ แสดงเป็นการ์ด ตัวที่กำลัง stream เป็นเส้นประ
- **Log**: `tool_logs` ตัด args/result เหลือ 4,000 ตัวอักษรและ redact key ลบอายุเกิน 30 วันตอนเปิดแอป

## M3 เครื่องมือไฟล์และโค้ด
- **หมวดเครื่องมือ**: `files` = read, list, write, edit · `code` = glob, grep · `terminal` = powershell ·
  `core` (ทุกบอทมี) = todo (+ handoff ในแชทกลุ่ม)
- **edit**: ถ้าไฟล์ใช้ CRLF แต่ old_string เป็น LF จะลองแปลงเป็น CRLF ให้ก่อน (โมเดลมักส่ง LF) ถ้ายังไม่เจอ
  หรือเจอซ้ำจะ error พร้อมบอกวิธีแก้ (`replace_all` สำหรับแทนทุกแห่ง)
- **การ์ดอนุมัติไม่ขึ้น** ถ้าคำสั่งจะล้มอยู่แล้ว (`Assessment.will_fail` เช่น path นอก sandbox, old_string ไม่พบ,
  คำสั่งอยู่ใน deny list) ให้ error กลับไปที่บอททันที ไม่รบกวนผู้ใช้
- **Path sandbox**: canonicalize ด้วย `dunce` (resolve symlink/junction) ถ้า path ยังไม่มีให้ canonicalize
  บรรพบุรุษที่มีอยู่แล้วต่อชื่อที่เหลือ ห้าม `..` ในส่วนที่ยังไม่มี เทียบแบบไม่สนตัวพิมพ์ (Windows)
  โฟลเดอร์งานที่ผู้ใช้เลือกในหัวแชทถือว่าอนุญาตด้วย
- **PowerShell**: เพิ่ม `-ExecutionPolicy Bypass` (เฉพาะ process นั้น) และตั้ง UTF-8 ก่อนรันเพื่อให้ภาษาไทยไม่เพี้ยน;
  timeout/ยกเลิก → `taskkill /T /F` ทั้ง process tree; เก็บ output ท้ายสุด 30,000 ตัวอักษร; deny list เทียบแบบ
  ไม่สนตัวพิมพ์และช่องว่าง
- **Undo**: สำรองไฟล์ครั้งแรกที่ถูกแก้ในแต่ละงานไปที่ `snapshots\<task>\NNNN-ชื่อไฟล์` ไฟล์ที่บอทสร้างใหม่
  บันทึก backup เป็น NULL → ย้อนกลับ = ลบทิ้ง ย้อนกลับเรียงจากล่าสุดไปเก่าสุด
- **"อนุญาตแก้ไฟล์ในโปรเจกต์นี้เสมอ"** จำโฟลเดอร์งานไว้ใน settings (`alwaysAllowEditWorkspaces`) ใช้กับ write/edit
- **แผงขวา**: แชทที่มีโฟลเดอร์งานแสดงแผงงานโค้ด (todo, ไฟล์ที่เปลี่ยน, จุดย้อนกลับ, token) นอกนั้นแสดง "คอมของบอท"

## M4 สร้างเอกสาร
- **ที่เก็บไฟล์**: ชื่อไฟล์เปล่าๆ จะไปอยู่ในโฟลเดอร์งาน หรือโฟลเดอร์แรกที่อนุญาต (`Documents\BotAsk`) ผ่าน sandbox
  เดียวกับเครื่องมือไฟล์ เติมนามสกุลให้อัตโนมัติ และสำรองไฟล์เดิมก่อนเขียนทับ (ย้อนกลับได้)
- **การสร้างเอกสารเป็น risk `write`** → ค่าเริ่มต้นถามก่อน (หน้าบอทตั้ง "สร้างได้เลย" ได้)
- **XLSX**: ตัวเลขต้องส่งเป็น number, ข้อความที่ขึ้นต้นด้วย `=` เป็นสูตร, ข้อความอื่นคงเป็นข้อความ
  (กันเลขนำหน้า 0 ของรหัส/เบอร์โทรหาย) ตรึงหัวตารางเป็นค่าเริ่มต้น ใช้ `autofit()`
- **ฟอนต์ไทยใน Word/Excel**: `Leelawadee UI` (มีใน Windows 10/11 ทุกเครื่อง) ตั้งทั้ง ascii/hAnsi/eastAsia/cs
- **PDF**: หน้าต่างซ่อนโหลดหน้าแอปเอง (`index.html#print` → ไม่ render แอป แค่โหลดฟอนต์ที่ bundle ไว้)
  ใส่ HTML ด้วย `ExecuteScript` แล้ว `ICoreWebView2_7::PrintToPdf` ขนาด A4 ขอบ 0.7 นิ้ว label ของหน้าต่าง
  (`pdf-*`) ไม่ตรงกับ capability ใดจึงเรียกคำสั่งของแอปไม่ได้
- **การ์ดไฟล์**: "เปิดใน <แอป>" ใช้แอปที่ตั้งไว้ใน Connect (เช่น .docx→WordCraft) ถ้าไม่พบใช้แอปเริ่มต้นของ Windows

## M5 Connect + แอปตระกูลเดียวกัน
- **สแกนแอป**: อ่าน `App Paths` (HKLM 64/32-bit, HKCU) และ `Uninstall` (DisplayName, InstallLocation, DisplayIcon)
  แล้วสำรองด้วยตำแหน่งติดตั้งแบบ per-user ของ Tauri (`%LOCALAPPDATA%\<ชื่อ>\<ชื่อ>.exe`) สแกนตอนเปิดแอปและเมื่อกด "สแกนใหม่"
- **docask-cli**: prompt ไม่ได้ระบุ interface จึงสมมติเป็น
  `docask-cli services --json`, `docask-cli search --query Q [--service S] --top N --json`,
  `docask-cli ask --question Q [--service S] --json` (ส่ง argument ทีละตัว ไม่ผ่าน shell)
  ถ้าไม่พบ `docask-cli.exe` ข้าง `DocAsk.exe` เครื่องมือ DocAsk ทั้งหมดถูกซ่อน (`Tool::available`)
- **IncAsk**: `incask_open_tickets` = สร้าง CSV (UTF-8 BOM) แล้วเปิด `IncAsk.exe <ไฟล์>`; `incask_read_export`
  อ่าน CSV หรือ HTML (ตัด tag/script/style ออก) ที่ผู้ใช้ export จาก IncAsk ผ่าน sandbox ปกติ
- **open_file** ของบอท: risk `write` (ถามก่อน) และห้ามเปิดไฟล์ที่รันได้ (.exe .bat .ps1 .lnk .msi ฯลฯ)
- **CaseAsk**: แสดงในรายการเฉยๆ ไม่มีเครื่องมือ ไม่อ่าน session/cookie

## M6 Browser agent
- **CDP ต่อตรงด้วย websocket** (`tokio-tungstenite`) แทน chromiumoxide เพื่อลด dependency และคุมได้ว่าต่อ
  เฉพาะ `ws://127.0.0.1:*` เท่านั้น ใช้ flattened session (`Target.attachToTarget {flatten:true}`)
- **Port สุ่ม**: `--remote-debugging-port=0 --remote-debugging-address=127.0.0.1` แล้วอ่าน port จากไฟล์
  `DevToolsActivePort` ในโปรไฟล์บอท ถ้า Chrome ของบอทเปิดค้างอยู่จะต่อกับตัวเดิม
- **หา Chrome**: App Paths ของ chrome.exe → Program Files / LocalAppData ถ้าไม่มี Chrome ใช้ Edge (Chromium,
  โปรโตคอลเดียวกัน) เป็นตัวสำรอง Chrome ของบอทไม่ถูกปิดเมื่อปิด BotAsk (ผู้ใช้อาจใช้อยู่)
- **Tree แบบย่อ**: เก็บเฉพาะ role ที่กด/กรอกได้ (button, link, textbox, combobox, checkbox, …) พร้อม
  `[ref=backendDOMNodeId]`, heading, กลุ่มที่มีชื่อ (article, dialog, form, …) และข้อความ ≥ 2 ตัวอักษรที่ไม่ซ้ำ
  กับชื่อของ parent สูงสุด 700 บรรทัด
- **Delta**: URL เดิม → ส่งเฉพาะบรรทัดที่เพิ่ม/หาย (`+`/`−`) ถ้าเปลี่ยนน้อยกว่า 60% ของหน้า หลังทุก action
  (click/type/press/scroll/select/back/wait_for) ส่ง delta กลับให้บอทอัตโนมัติ
- **External**: ชื่อปุ่ม/ลิงก์ที่มีคำ ส่ง โพสต์ ตอบกลับ ยืนยัน ซื้อ ชำระ ลบ เผยแพร่ จ่าย แชร์ สั่งซื้อ โอนเงิน หรือ
  send post submit buy pay delete reply publish confirm checkout purchase remove share tweet order (ภาษาอังกฤษ
  เทียบทั้งคำ) → External; `type` ที่ `submit: true` และ `press Enter` หลังพิมพ์ก็นับเป็นการส่ง
- **แก้ข้อความก่อนส่ง**: การ์ดอนุมัติของปุ่มส่งแสดงข้อความที่บอทพิมพ์ล่าสุดให้แก้ได้ ถ้าแก้ แอปจะพิมพ์ใหม่ลงช่องเดิม
  ก่อนกด; มี argument `purpose` ให้บอทบอกชื่องาน (เช่น "ตอบคอมเมนต์") เพื่อใช้เป็นหัวการ์ด
- **Allowlist**: โดเมนของบอท ∪ เว็บในหน้า Connect (ที่อนุญาตบอทนั้น) ถ้าเปิดสวิตช์ "เฉพาะเว็บในรายการ"
  เว็บนอกรายการต้องขออนุมัติ (must_ask) ถ้าปิดสวิตช์แต่บอทมีโดเมนของตัวเอง ใช้โดเมนของบอทเป็น allowlist
  เปิดได้เฉพาะ http/https
- **สถานะ login**: ดูแค่ host + วันหมดอายุของ cookie (จาก CDP `Storage.getCookies` ถ้า Chrome เปิดอยู่ หรือจาก
  สำเนาไฟล์ `Default\Network\Cookies` ถ้าปิดอยู่) ไม่อ่าน/เก็บค่า cookie; มี cookie ที่ยังไม่หมดอายุ = ใช้ได้,
  มีแต่หมดอายุ = หมดอายุ, ไม่มี = ยังไม่ login "ออกจากระบบ" ลบ cookie ของโดเมนนั้น (ผ่าน CDP หรือ SQLite ตอนปิด)

## M7 Desktop agent
- **UI Automation บน thread เฉพาะ** (`botask-uia`) เพราะ COM element ต้องอยู่ thread เดียวกับที่สร้าง งานส่งผ่าน
  channel แล้วรอผลแบบ async; ref ของ element ใช้ได้จนกว่าจะ `window_snapshot` ครั้งถัดไป; window = HWND
- **ชื่อเครื่องมือ**: `list_windows`, `window_snapshot`, `ui_action` (action = invoke | set_value | toggle | expand |
  select | focus — รวมเป็นตัวเดียวเพื่อให้รายการเครื่องมือสั้น ลด token), `send_keys`, `ocr_window`, `click_text`,
  `screenshot` (เฉพาะโมเดลที่รองรับ vision)
- **OCR สำรองใช้ Windows.Media.Ocr** แทน PaddleOCR ONNX ของ DocAsk เพราะไม่ต้องแนบโมเดล ~20 MB + onnxruntime
  ในตัวติดตั้ง ใช้ภาษาไทยเมื่อเครื่องมี language pack ไทย (Settings › Time & language › Language › Thai › OCR)
  ไม่มีก็ใช้ภาษาของโปรไฟล์ผู้ใช้; `window_snapshot` ที่ได้โครงน้อยกว่า 3 รายการจะต่อ OCR ให้อัตโนมัติ
- **click_text** โฟกัสหน้าต่างก่อน จับภาพ (xcap) → OCR → หาคำ (รวมคำติดกันได้ 8 คำ เพราะ OCR แยกคำไทย)
  → คลิกกลางกรอบด้วย SendInput (uiautomation::inputs::Mouse)
- **ความเสี่ยง**: ทั้งหมวดค่าเริ่มต้น `ask` (แม้แต่การอ่าน เพราะเห็นข้อมูลของแอปอื่น) และปิดไว้จนกว่าจะเปิดหมวดให้บอท;
  `invoke`/`click_text` ที่ชื่อสื่อถึงการส่ง และ `send_keys` ที่มี `{enter}` = External
- **screenshot** ย่อภาพเหลือกว้างสุด 1600 px แล้วส่งเป็นข้อความ user ที่มี image_url ถัดจากผลของเครื่องมือ
  (tool message ส่งรูปไม่ได้ในหลาย gateway)

## M8 Routine + แชทกลุ่ม
- **ตารางเวลา** 3 แบบ: `daily {time}`, `weekly {days 1=จ…7=อา, time}`, `interval {hours, from, to, days?}`
  (เช่น ทุกชั่วโมง 09:00–18:00) scheduler ใน tokio เช็คทุก 30 วินาที
- **รอบที่พลาดตอนปิดเครื่อง/ปิดแอปจะข้าม** (ไม่รันย้อนหลังรวด) และไม่รันซ้อนถ้ารอบเดิมยังรันอยู่
- **แต่ละรอบสร้างแชทชนิด `routine`** (ไม่แสดงใน sidebar) เพื่อเก็บผล + log ของรอบนั้น เปิดดูได้จาก "ประวัติ"
  ปุ่ม "ทดสอบ" รันทันทีแบบเบื้องหลังเหมือนรอบจริง
- **Routine ไม่มีคนดู** (`unattended`): สิ่งที่ต้องอนุมัติรอใน "รออนุมัติ" + notification, งานเสร็จแจ้ง notification
- **บันทึกเป็น Routine**: แสดงท้ายแชทที่งานล่าสุดสำเร็จและมีการใช้เครื่องมือ ให้โมเดลสรุปเป็น JSON
  `{name, prompt}` แล้วเปิดหน้าแก้ก่อนบันทึก
- **handoff**: มีเฉพาะในแชทกลุ่ม คิวงานไว้แล้วบอทปลายทางเริ่มหลังบอทปัจจุบันตอบจบ จำกัด 6 ทอดต่อข้อความผู้ใช้
  (กันบอทส่งงานวนกันไม่จบ)

## M9 ตั้งค่า, tray, installer
- **Tray**: เมนู เปิด BotAsk / หยุดบอททั้งหมด / ออก, คลิกซ้ายที่ไอคอนเปิดหน้าต่าง
  ปิดหน้าต่าง = ซ่อนลง tray เมื่อเปิด "ปิดหน้าต่างแล้วย่อลง tray" (ค่าเริ่มต้นเปิด) ไม่งั้นหยุดบอทแล้วออก
- **เปิดพร้อม Windows**: `tauri-plugin-autostart` (registry Run ของผู้ใช้) ส่ง `--autostart` ให้เริ่มใน tray ไม่โชว์หน้าต่าง
  และถือว่า "ไม่มีคนดู" → การขออนุมัติแจ้งด้วย notification
- **โฟลเดอร์ที่อนุญาต**: ไม่รับทั้งไดรฟ์ (`C:\`) หรือ `C:\Windows`, `C:\Program Files` ค่าเริ่มต้น `Documents\BotAsk`
- **การใช้ token**: รวมจากตาราง `tasks` (วันนี้ / เดือนนี้ / บอทที่ใช้มากสุดเดือนนี้) แถบงบอ่าน `/key/info`
  ถ้า gateway ไม่เปิดให้ (400/401/403/404/405/501) จะซ่อนแถบ เพดาน token ต่องานค่าเริ่มต้น 500,000
- **อัปเดต**: URL ค่าเริ่มต้น `https://github.com/bebarboss/BotAsk/releases/latest/download/latest.json`
  เปลี่ยนตอน build ได้ด้วย env `BOTASK_UPDATE_URL` (workflow ตั้งให้ตาม repo ที่ build)
- **CI**: `ci.yml` (build หน้าจอ + clippy -D warnings ทุก push) และ `release.yml` (push tag `v*` → NSIS + MSI
  ที่เซ็นแล้ว + latest.json) ตรวจว่า tag ตรงกับ version ใน package.json
- **NSIS** ติดตั้งแบบ `currentUser` (ไม่ต้องใช้ admin) ภาษาไทย/อังกฤษ
