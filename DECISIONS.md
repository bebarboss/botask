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

## M10 โควตาต่อนาที, อ่านไฟล์แบบเลือกส่วน, ลด token, OCR บนเครื่อง

### โควตา token ต่อนาที (key มีลิมิต 50,000 TPM)
- ทุกการเรียกโมเดลผ่าน `llm.rs` ที่เดียว: รอบของบอท, ย่อประวัติ, `summarize_rows`, ทดสอบโมเดล
- ตัวนับ sliding window 60 วินาที (`ask_core::quota`) จองไว้ก่อนส่ง = prompt (tiktoken o200k) + `max_tokens`
  แล้วปรับเป็นค่าจริงจาก `usage` หลังได้คำตอบ ถ้าเกินเกณฑ์ (ค่าเริ่มต้น 90%) ให้รอ — คำขอที่ใหญ่กว่าเกณฑ์เอง
  ต้องรอให้หน้าต่างว่าง
- tiktoken นับต่างจาก tokenizer ของโมเดลบน gateway ได้ จึงใช้แค่ประมาณ ส่วนการตัดสินใจย่อประวัติยังปรับตาม
  `usage` จริงทุกรอบ (calib)
- **429**: gateway client คืน error ทันทีพร้อม `Retry-After` แล้ว `llm.rs` ปิดหน้าต่างไว้ตามนั้นแล้วส่งคำขอเดิมซ้ำ
  agent ไม่เห็น 429 เลย (ไม่วางแผนใหม่ด้วยบริบทเดิม) ไม่มี Retry-After ใช้ 20 → 40 → 60 วินาที
  **ทางปลอดภัย**: 429 ต่อเนื่องรวมเกิน 30 นาที งานหยุดพร้อม checkpoint (ไม่รอไม่สิ้นสุด เผื่อเป็นงบหมด)
- หน้าต่างนับอยู่ในหน่วยความจำ เปิดแอปใหม่เริ่มนับจากศูนย์ ถ้าเพิ่งใช้หนักแล้วเปิดใหม่ทันทีอาจโดน 429 ซึ่งเข้า flow รอเดิม
  แอปอื่นที่ใช้ key เดียวกันก็มองไม่เห็นเช่นกัน — เกณฑ์ 90% เผื่อไว้ให้
- `max_tokens` ของรอบบอทลดเป็น 8,192 (ถูกจองล่วงหน้า) คำตอบยาวกว่านั้นต่อในรอบถัดไปได้อยู่แล้ว
- ความจำต่อรอบค่าเริ่มต้น 32k — ย้ายค่าให้ครั้งเดียวเฉพาะคนที่ยังเป็นค่าเริ่มต้นเดิม 48k (`settings_rev`)
- สถานะ "กำลังรอโควตา" ส่งเป็น event ไปที่ UI เท่านั้น ไม่บันทึกลงประวัติแชท
- log ทุกคำขอ (`llm_logs`): ประมาณ, ใช้จริง, เวลารอ, จำนวน 429 ดูได้ในตั้งค่า เก็บ 30 วัน

### Checkpoint / ทำต่อ
- หนึ่ง checkpoint ต่อแชท บันทึกก่อนทุกคำขอและตอนเริ่มรอ: รอบ, ขั้นตอน, แผนที่เสร็จ/ค้าง, คำขอถัดไป,
  ไฟล์บันทึกที่บอทเขียนแบบ append (ต่อยอด v0.1.4)
- เปิดแอปใหม่: checkpoint ที่ค้างเปลี่ยนเป็น `interrupted` แชทแสดงการ์ด "ทำต่อ"
- **ทางปลอดภัย**: ไม่ทำต่อเองหลังเปิดแอป ให้ผู้ใช้กด เพราะงานอาจมีขั้นที่ต้องอนุมัติ และผู้ใช้อาจไม่ได้อยู่หน้าเครื่อง
  แอปไม่เขียนลงไฟล์บันทึกของผู้ใช้เอง แค่บอกบอทให้อ่านไฟล์นั้นก่อน
- ทำต่อ = งานใหม่ในแชทเดิม (ประวัติอยู่ครบใน DB) + ข้อความระบบที่ไม่แสดงในแชทบอกว่าหยุดตรงไหน

### อ่านไฟล์แบบเลือกส่วน
- `inspect_file` คืนแต่โครงสร้าง, `read_columns`/`read_rows`/`read_pages` อ่านเฉพาะส่วน ทุกตัวตัดที่ 6,000 ตัวอักษร
  และบอกจุดอ่านต่อ ผลเครื่องมือทุกตัวตัดที่ 8,000 `read` ไม่คืนเนื้อหาเอกสาร/ตาราง
- Word: แบ่งหน้าตาม `w:lastRenderedPageBreak` ที่ Word บันทึกไว้ + ตัวแบ่งหน้าเอง หัวข้อจาก style Title/Heading
  ใช้ zip + สแกน XML เองแทนตัวอ่านของ docx-rs เพราะต้องได้ตำแหน่งตัดหน้า; สร้างไฟล์ยังใช้ docx-rs
- PDF: ข้อความต่อหน้าจาก pdf-extract, สารบัญจาก bookmark ด้วย lopdf (เวอร์ชันเดียวกับที่ pdf-extract ใช้)

### ลดงานของโมเดล
- `table_query` กรอง/นับ/จัดกลุ่มใน Rust ไม่เรียกโมเดล
- `summarize_rows`: รวมข้อความที่ซ้ำ (ไม่สนตัวพิมพ์ ตัวเลข/รหัส เครื่องหมาย) → ชุดละ ≤ 25 รายการ / 6,000 ตัวอักษร
  แต่ละชุดเป็นคำขอใหม่ (ไม่มีประวัติ agent) คำตอบ JSON รูปแบบตายตัว `max_tokens` ตามขนาดชุด แคชตาม SHA-256
  (เวอร์ชัน prompt + โมเดล + prompt + ข้อมูล) เฉพาะคำตอบที่ครบ เขียนผลรายแถวลง CSV ทุกชุด คืนให้บอทแค่ยอดรวม
- สร้างไฟล์: เครื่องมือรับ JSON แล้ว Rust สร้างไฟล์อยู่แล้ว เพิ่ม `rows_from` ให้ Excel/Word/PDF ดึงแถวจากไฟล์ผล
  แทนให้โมเดลพิมพ์ทุกแถว (ไม่ได้เพิ่ม typst/printpdf: PDF ยังพิมพ์ผ่าน WebView2 ที่วางตัวอักษรไทยถูก)

### จุดเปลือง token อื่น
- ส่งนิยามเครื่องมือเฉพาะกลุ่มที่เกี่ยว (ดูจากคำสั่ง, ชนิดไฟล์แนบ, โฟลเดอร์งาน, เครื่องมือที่เคยใช้ในแชท)
  `load_tools` เปิดกลุ่มเพิ่ม และการเรียกเครื่องมือของกลุ่มที่ยังไม่เปิดก็เปิดให้อัตโนมัติ
  วัดได้: core+files+docs ≈ 2,546 token เทียบทุกกลุ่ม (ไม่รวม desktop/family) ≈ 3,794 · system prompt ≈ 860 token
- เพดานรอบต่องานเป็นค่าตั้ง (ค่าเริ่มต้น 40) หยุดเมื่อ error เดิมของเครื่องมือเดิม (ไม่นับตัวเลข) เกิดครั้งที่ 2
  **ทางปลอดภัย**: ตีความ "ซ้ำ 2 ครั้ง" เป็นเกิดครั้งที่สองแล้วหยุด (เปลือง token น้อยกว่า) กด "ทำต่อ" ได้
- ผล build/test ใน PowerShell เหลือบรรทัด error + บริบท + บรรทัดสรุป
- ย่อประวัติที่ 85% เหลือ 25% (เดิม 75%/35%) → ย่อน้อยครั้งแต่ก้อนใหญ่

### ตรวจวิชั่น + Typhoon OCR
- ตรวจทุกโมเดลจาก `/v1/models` ทีละตัว ด้วยรูป 8×8 `max_tokens: 1` ตอบสำเร็จ = รองรับ, error ของโมเดล = ไม่รองรับ
  error ที่ไม่เกี่ยวกับโมเดล (key, gateway ล่ม, 429) ไม่แคช ล้างแคชและตรวจใหม่เมื่อเปลี่ยน key
  ระหว่างใช้งานถ้าส่งรูปแล้ว 400 → บันทึกว่าไม่รองรับ แล้วทำรอบเดิมใหม่ด้วยข้อความ OCR
- โมเดล: `typhoon-ai/typhoon-ocr2-0.8b-GGUF` ไฟล์ Q8_0 (การ์ดแนะนำ คะแนนเท่า f16) + mmproj f16 รวม ~1.02 GB
  ตรึง revision `14d8f99` และตรวจ SHA-256 ดาวน์โหลดเฉพาะเมื่อผู้ใช้กด ต่อจากไฟล์ที่ค้างได้
  redirect ไปได้เฉพาะโดเมน Hugging Face (เป็นข้อยกเว้นเดียวของกฎ "network ไป gateway เท่านั้น" และเกิดเมื่อผู้ใช้สั่ง)
- prompt ตรงตามการ์ดทุกตัวอักษร (มีเทสต์) ขยายรูปให้ด้านยาว ≥ 1,600 px (Lanczos) ค่าเซิร์ฟเวอร์ตามการ์ด
  (`--jinja --reasoning off -c 40960 --image-max-tokens 16384`) แปลงผลด้วยวิธีเดียวกับ `parse_elements`/`to_markdown` ในการ์ด
- ใช้ OCR ก่อนเสมอ: รูปที่แนบ OCR ครั้งเดียวเก็บใน meta, หน้า PDF ที่ไม่มีข้อความ render ด้วย Windows.Data.Pdf แล้ว OCR
  (ครั้งละ ≤ 3 หน้า) ส่งรูปให้โมเดลเฉพาะรูปที่ OCR ได้ข้อความน้อยกว่า 40 ตัวอักษร หรือผ่าน `view_page`
  ซึ่งมีให้เฉพาะโมเดลที่อ่านรูปได้
- **ตัวรัน: llama-server (llama.cpp) เป็น Tauri sidecar — ไม่ใช้ mistral.rs** ทั้งที่ลองแล้ว:
  - mistral.rs v0.9.5 รองรับสถาปัตยกรรม `Qwen3_5ForConditionalGeneration` (ไฟล์ safetensors) และ build บนเครื่องนี้ผ่าน
    แต่ต้อง pin `smallvec` ย้อนเวอร์ชันเพราะต้องใช้ Rust 1.100 (เครื่องนี้ 1.99) และ release build ใช้ ~150 นาที
    (เครื่องทำงานอื่นอยู่ด้วย) ซึ่งจะเพิ่มให้ทุก build ของ CI แม้คนที่ไม่ใช้ OCR
  - การ์ดโมเดลทดสอบผลไว้กับ llama.cpp + GGUF เท่านั้น เส้นทาง mistral.rs ต้องโหลด safetensors 1.7 GB และไม่มีผลทดสอบความแม่น
  - sidecar แยก process: ถ้า inference ล่มไม่พาแอปและบอทที่ทำงานอยู่ล่มไปด้วย ปิดเพื่อคืน RAM ได้ (ปิดเองหลังว่าง 5 นาที)
  - เงื่อนไขในสเปกคือ "ถ้า mistral.rs ไม่รองรับ" — ตรงนี้รองรับในทางสถาปัตยกรรม จึง**เบี่ยงจากสเปก**ด้วยเหตุผลข้างบน
    (เลือกทางที่ปลอดภัยกว่า) ถ้าต้องการ mistral.rs จริงให้แจ้ง
  - llama.cpp `b12206` (release แรกที่มี commit a691b23 ที่การ์ดใช้ทดสอบ) CPU build ตรึง SHA-256 ใน
    `scripts/fetch-llama.ps1` (เครื่อง dev และ CI รัน) ใส่เฉพาะ DLL ที่ llama-server ใช้ (~45 MB ในตัวติดตั้ง)
    llama-server.exe เป็น sidecar ข้าง exe แอป DLL อยู่ใน resources `llama-dlls/` (เปิดด้วย PATH + cwd ชี้โฟลเดอร์นั้น)
  - ทดสอบจริงบนเครื่องนี้: โหลดโมเดล ~71 วินาที OCR รูปภาษาไทย 3 บรรทัด ~122 วินาทีบน CPU (เครื่องกำลัง build อยู่ด้วย)
    อ่านถูกทุกตัวอักษร

## M11 เครื่องมือถามกลับ (ask_user)
- **เครื่องมือ** `ask_user(question, choices?)` อยู่ในกลุ่ม `core` (ทุกบอทมี) risk `read` · ผ่าน `approval::gate` ในแง่สิทธิ์ deny
  แต่การ์ดคำถามอยู่ที่ `execute` (ไม่ขึ้นการ์ดอนุมัติซ้ำ แม้ตั้งโหมด ask)
- **มีคนดู:** หยุด loop · แทรกการ์ดในแชท (และหน้ารออนุมัติ) · ตอบเป็นข้อความหรือกดตัวเลือก · `Decision::Answer`
- **ไม่มีคนดู** (Routine / หน้าต่างซ่อน / autostart): notification "… มีคำถาม" · รายการค้างใน "รออนุมัติ" · checkpoint `waiting_user`
- **ข้าม** = `Decision::Deny` → บอกบอทว่าผู้ใช้ข้าม ให้ทำต่อด้วยข้อมูลที่มี
- **คำตอบไม่ห่อ marker ข้อมูลภายนอก** เพราะมาจากผู้ใช้ในแชทนี้โดยตรง (ต่างจากผลไฟล์/เว็บ)
- **system prompt:** ถามเฉพาะเมื่อคำตอบจะเปลี่ยนวิธีและหาเองไม่ได้ · Routine อนุญาตให้ `ask_user` (รอในรออนุมัติ) แทนข้อความ "ห้ามถามคำถามกลับ"
- **จำกัด:** คำถาม ≤ 2,000 ตัว · ตัวเลือก ≤ 6 ข้อ · ความยาวต่อข้อ ≤ 120 · ตัดตัวเลือกซ้ำ (ไม่สนตัวพิมพ์)
- **UI:** `AskUserCard` ใช้ design tokens เดิมของการ์ดรออนุมัติ (ขอบ/พื้นเหลือง) ไอคอน `MessageCircleQuestion`

## M12 ความจำและ workspace ประจำบอท
- **โฟลเดอร์บอท:** `%APPDATA%\BotAsk\bots\<id>\` สร้างตอนบันทึกบอท · อยู่ใน `ToolCtx::allowed_roots` อัตโนมัติ · ลบบอทไม่ลบโฟลเดอร์ (กันข้อมูลผู้ใช้หาย) แต่ลบแถวความจำใน SQLite
- **ความจำ:** ตาราง `memories` (id, bot_id, title, body, timestamps) · ค้นด้วย `LIKE` แบบไม่สนตัวพิมพ์ (ขนาดส่วนตัว ไม่ใส่ FTS ในรอบนี้)
  เครื่องมือ `memory_save` (write) / `memory_search`·`memory_list` (read) / `memory_delete` (write) กลุ่ม `core`
  หน้า Bot details มี section ดู/ลบ · ค่าเริ่มต้น write = ถามก่อนตาม risk
- **ประวัติที่ย่อ:** `read_history` อ่านข้อความ `hidden=1` ในแชทปัจจุบัน + สรุปจาก `kv summary:<chat>` · `recall_messages` ค้นทุกแชทของบอท (1:1 และกลุ่มที่เป็นสมาชิก)
  ผลห่อ marker ข้อมูลภายนอกเพราะเป็นเนื้อหาเก่าที่อาจมีข้อความจากไฟล์/เว็บปนอยู่
- **system prompt:** บอกโฟลเดอร์ประจำบอท + เมื่อไรใช้ memory_* / read_history / recall_messages

## M13 คิวงานและ ask_bot
- **คิวต่อบอท** ตาราง `job_queue` · เมื่อ `send_message` ขณะแชทกำลังรัน → เก็บข้อความในแชทแล้ว enqueue (ไม่ error busy)
  หลัง `run_chat` จบ → `drain_bot_queue` ดึงงานถัดไปถ้าแชทนั้นว่าง · UI หน้ารายละเอียดบอท: เรียง ↑↓ / ยกเลิก
- **ask_bot:** กลุ่ม `core` · เปิดแชท 1:1 ของปลายทาง · รัน `run_task` แบบรอผล · ถ้าปลายทางกำลังยุ่ง → error ให้รอ/จัดคิว
  ใช้ร่วมเพดาน `MAX_HANDOFFS` (6) กับ handoff · `queue::would_cycle` กันส่งวนใน `chain`
- **handoff ในกลุ่ม:** ยังคิวต่อหลังจบคำตอบ · เพิ่มเช็ค cycle/depth เหมือน ask_bot
- **TaskOpts** มี `hop_depth` + `chain` ส่งเข้า `ToolCtx`

## M14 สลับโมเดลกลางงาน
- **ฟิลด์** `fallback_model` ต่อบอท (ALTER COLUMN) · ว่าง = ไม่สลับ · ผ่าน gateway เดิมเท่านั้น
- **เมื่อสลับ:** 429 สะสมเกิน 5 นาที (`FAILOVER_429_WAIT` → `model_failover`) หรือ error หลัง pause ของ gateway
  (`unreachable` / `http_5xx` / `timeout` / `stream_broken` / `quota_exhausted`) และยังไม่เคยสลับในงานนี้
- **หลังสลับ:** ใช้ประวัติแชทเดิม · บันทึก notice `modelSwitch` · ปรับ vision ตามโมเดลสำรอง · ซ่อน `screenshot`/`view_page` จาก specs
- **ไม่มีสำรอง:** รอ 429 ตามเดิมสูงสุด 30 นาที แล้วหยุดพร้อม checkpoint

## M15 MCP client (ปลั๊กอิน)
- **หน้า Connect › ปลั๊กอิน** เพิ่ม/เปิด-ปิด/ทดสอบ/ลบเซิร์ฟเวอร์ MCP
- **stdio** รันในเครื่องผ่าน `rmcp` (`TokioChildProcess`) · **HTTP** ใช้ streamable HTTP ของ rmcp เฉพาะเมื่อ host อยู่ใน `settings.mcp_http_allowlist` (ว่าง = ปิด)
- **กลุ่มเครื่องมือ** `mcp` ต่อบอท · ค่าเริ่มต้น risk = Write (ถามก่อน) · ชื่อในโมเดล `mcp_<server>_<tool>`
- **Secret** ของ env เก็บใน Credential Manager (`BotAsk/MCP/<id>/<KEY>`) · ตัดออกจาก error/log
- **แคช** `tool_cache` ใน SQLite หลังกดทดสอบ — ใช้ใน permissions UI และตอนเริ่มงาน (เชื่อมต่อจริงตอนเรียกเครื่องมือ)
- **ผลเครื่องมือ** ห่อ `wrap_data` เพราะมาจากภายนอก

## M16 ปลั๊กอิน RDP (sidecar)
- **crate** `botask_rdp` = โปรโตคอล marker (START/END + `EXIT:n` บน clipboard) · เทสต์ parse/wrap โดยไม่ต้องต่อเครื่องจริง
- **sidecar** `botask-rdp` (`--json` สำหรับแอป, `--mcp` สำหรับ Connect › ปลั๊กอิน) · บันเดิลผ่าน `externalBin`
- **เครื่องมือในแอป** `rdp_connect` / `rdp_run_command` / `rdp_status` / `rdp_disconnect` กลุ่ม `rdp`
  · `rdp_run_command` = risk **external** (ถามทุกครั้ง)
- **รหัสผ่าน** Credential Manager `BotAsk/RDP/<host>/<user>` · หน้า Connect › เครื่อง RDP
- **session หลุด:** สถานะ `last_command_fate = unknown` · ห้ามรันคำสั่งล่าสุดซ้ำอัตโนมัติ
- **IronRDP loop:** `ironrdp` 0.17 client + CLIPRDR (`ClipboardType::Enable` / WinClipboard) + FastPath input
  · เธรด `current_thread` + LocalSet + Win32 message pump · รอ framebuffer แรกแล้วถือว่าพร้อม
  · `run_command`: ตั้งคลิปบอร์ดท้องถิ่นเป็นสคริปต์ marker → Win+R → `powershell` → Ctrl+V → Enter → รอ marker กลับ
  · mock ยังใช้ได้ด้วย `BOTASK_RDP_MOCK=1` (ไม่ต่อเครื่องจริง)
  · จำกัด: ต้องล็อกอินเดสก์ท็อปได้ด้วย autologon / ไม่มีหน้าจอล็อกซ้อน · คลิปบอร์ดเครื่องผู้ใช้ถูกใช้ชั่วคราว

## M17 Provider Cursor / Claude (แบบ OpenBot)
- ฟิลด์ `bots.provider`: `gateway` (ค่าเริ่มต้น) | `cursor` | `claude`
- **gateway**: วงเดิมผ่าน `llm.rs` + เครื่องมือ BotAsk + `approval::gate`
- **cursor**: สปอว์น `cursor-agent acp` (JSON-RPC NDJSON) · `session/new` + `session/prompt` · สตรีมข้อความกลับแชท
- **claude**: สปอว์น `claude -p --output-format stream-json` · สตรีมข้อความกลับแชท
- CLI หาจาก PATH + โฟลเดอร์ติดตั้ง Windows ทั่วไป + แพ็กเกจที่ BotAsk ติดตั้งเอง (`data_dir/providers/cursor`)
- **ติดตั้ง/ล็อกอิน Cursor (แบบ OpenBot):** `cursor_ensure` ดึง ZIP จาก ACP registry → `downloads.cursor.com/lab` · `cursor_login` รัน `cursor-agent login` + เปิดลิงก์ในเบราว์เซอร์ · ปุ่มในหน้ารายละเอียดบอท
- คำสั่ง `providers_status` สำหรับ UI
- **เครื่องมือ:** อยู่ฝั่ง CLI (ไม่ผ่าน registry/`approval::gate` ของ BotAsk) — จดไว้ชัดใน UI หน้ารายละเอียดบอท
- ข้อยกเว้น network: ดาวน์โหลด Cursor CLI + โปรเซสลูก Cursor/Claude ออกเน็ตตามที่ผู้ใช้ล็อกอินไว้ใน CLI นั้น (คล้าย Chrome ของบอท)

## Chrome ของบอท — เบื้องหลัง
- ค่าเริ่มต้น: เปิดด้วย `--start-minimized` + CDP `windowState=minimized` (บอททำงาน CDP ได้โดยไม่โผล่หน้าต่าง)
- ปุ่ม "เปิด Chrome ของบอท" = `set_visible(true)` · "ย่อ Chrome เบื้องหลัง" = `minimized`
- login เว็บจาก Connect บังคับโชว์หน้าต่าง
- กดปิดหน้าต่าง Chrome → keeper เปิดใหม่แบบย่อภายใน ~1 วินาที (ทำงานเบื้องหลังต่อ)
- ออกจาก BotAsk (tray ออก / ปิดจริง) → `chrome_wanted=false` + `shutdown_bot_chrome` ฆ่าโปรเซสของโปรไฟล์บอท
