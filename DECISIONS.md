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
