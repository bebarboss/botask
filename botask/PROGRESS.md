# BotAsk Progress

อัปเดตล่าสุด: 2026-12-06 — DocAsk follow-up: CLI answer-clarify, docsearch UI steps, botask-docask unit tests, fixtures

## สถานะรวม

| เฟส | สถานะ |
|---|---|
| 0 | ผ่าน (`fc065bc92`) |
| 1 | Home + baseline; แชทค้าง RAM |
| 2 | ผ่าน (`61597f84f`) |
| 3 | ผ่าน (`14d4dc218`) |
| 3.5 | hook ใน langgraph-ts + SettingsVision UI (localStorage reader) |
| 4 | skin + HomeNoModel + Chat full-width + Files sheet + ChatPopup labels + Skip for now |
| 5 | brand BotAsk; build `.exe` ยังต้องรันบนเครื่องที่มี Rust/NSIS |
| 6 | Settings RDP + RdpSession shell + `botask/rdp-bridge` scaffold (ยังไม่ใช่ FreeRDP จริง) |
| Host desktop | `botask/host-desktop-bridge` (screenshot/click/type บน win32) + Settings เลือก Isolated vs This PC (flag `BOTASK_HOST_DESKTOP`) |

## ที่อยู่โปรเจกต์

| บทบาท | path |
|---|---|
| Workspace หลัก | `e:\botask V2` |
| `.git` (junction) | `C:\Users\blueb\Documents\botask\.git` |
| WSL Docker/API | `/home/botask/botask` |

## งานที่เพิ่งปิด (ไม่ test)

- SettingsVision: `BotaskVisionSection` ใต้ ImagesRow เมื่อ connection พร้อม
- HomeNoModel: การ์ด Connect + ปิด composer เมื่อไม่มี AI พร้อม
- ChatFiles: ปุ่ม Files + sheet จาก `listComputerFiles`
- ChatPopup: ป้าย "Done, hand back to Bot" / "Run in background" (BotAsk)
- Onboarding / Desktop setup: Skip for now
- rdp-bridge: scaffold MCP health + compose overlay; RdpSession dialog เปล่าจนกว่า bridge พร้อม
- host-desktop: DECISIONS + flag + `.env.example`; bridge localhost:8788 (PowerShell Win32); Settings โหมด Isolated vs This PC; HostDesktopSession screenshot dialog; README ผูก MCP ด้วยมือ
- Desktop Welcome: เลือกไดรฟ์เก็บ storage (เช่น D:\\BotAsk) ให้เช็ก 40 GB ตามไดรฟ์นั้น
- BotAsk light: Welcome ปุ่ม Open BotAsk → เว็บ :3010; ไม่ auto early-download; ติดตั้งคอมเสมือนอยู่ใน details
- Product: โคลนแอป OpenBot ส่วนตัวในเครื่อง ไม่ใช่ลูกค้าบริการ OpenBot
- `show_botask_web`: `/api/install/enter` ด้วย `OPENBOT_INSTALL_TOKEN` จาก env/`.env` (แก้ OpenFromApp โดยไม่ bypass API)
- Desktop rebuild: Lockup/Welcome/setup เป็น BotAsk; Settings ไม่แฟลช Organization/Teams; ซ่อน Star upstream; Grok authorize copy
- Open BotAsk panic `http://[::1]:3010/*`: `botask_loopback_app_url` + `allow_app_page` ใช้ IPv4; exe ที่ `botask/dist/BotAsk.exe` เปิดแชทได้
- Connect Claude หลัง sign-in: `brandUserText` + `botask_apply_light_ai` เขียน `CLAUDE_CODE_OAUTH_TOKEN` ลง project `.env` แล้วล้าง `OPENAI_*` (Ollama lock) — ต้อง restart web app
- ACL: เพิ่ม `openbot-desktop:allow-botask-apply-light-ai` ใน `PERMISSIONS` (แก้ "not allowed by ACL")
- จำ AI light: `%APPDATA%\BotAsk\light-ai-choice.txt` + เขียน `.env` ตอน finish Claude / Open BotAsk sync ซ้ำ
- Open BotAsk panic `UnknownPermission allow-botask-apply-light-ai`: ลงทะเบียนคำสั่งใน `build.rs` InlinedPlugin
- Claude “ไม่จำ” ในรายการ AI: Desktop เขียน `E:\…\.env` แต่ Docker อ่าน WSL `.env` — ซิงก์ทั้งสอง + recreate `botask-server`

## ค้าง / นอกขอบเขตตอนนี้

- แชท Ollama บน ~8 GB RAM (OOM) — ต้องคลาวด์คีย์ (เช่น Grok/Claude plan) หรือ RAM เพิ่ม
- Vision fallback ใน built-in PA (closed server image)
- FreeRDP/guacd จริง + guacamole-common-js ในป๊อปอัพ
- auto-register host MCP ใน core (ยังให้ผู้ใช้เพิ่ม URL เอง)
- `bun test` — รอรอบถัดไปตามคำขอผู้ใช้
- ตัดสตริง "OpenBot" ในคอมเมนต์/เทสต์จำนวนมาก — ไม่กระทบผู้ใช้; ค่อย ๆ ตาม UI ที่มองเห็น
