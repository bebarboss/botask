# BotAsk — decisions (pre-approved)

## เฟส 3.5 — Vision fallback (minimal core)

| Decision | Choice |
|---|---|
| Scope | Core hook only where image parts are assembled for the model request; feature-flagged |
| Default vision model | `gemma3:4b` (already local) |
| Alternatives in UI | `qwen2.5vl:3b`, `moondream` |
| Storage | `VISION_FALLBACK_MODEL` at deployment level |
| Privacy | Never send images off-machine in the fallback path; describe locally then substitute `[Image description: …]` |
| Flag | `BOTASK_VISION_FALLBACK=1` (off by default until implemented) |

**Call site (approved / implemented behind flag):**
1. Primary hook: `agent-langgraph-ts/src/run.ts` after `modelMessages(...)`, via `applyVisionFallback` in `vision-fallback.ts` — replaces HumanMessage `image_url` parts before `graph.invoke`.
2. Assembler that builds those parts: `agent-langgraph-ts/src/history.ts` `userContent`.
3. Note: built-in Personal Assistant runs in the closed server image; this hook covers LangGraph TS harness bots in this checkout. Mirror into a rebuilt server image (or `shared/user-content.ts` consumers) when that source is available.

## เฟส 6 — RDP / Windows computer (minimal core)

| Decision | Choice |
|---|---|
| Scope | Settings UI + connect flow to add a Windows RDP target; reuse OpenBot computer isolation where possible |
| Design | `design/` RDP pop-up + “Add a Windows computer” screens |
| No | Full RDP protocol reimplementation in-app if an existing computer path can attach |
| Flag | `BOTASK_RDP=1` (+ `VITE_BOTASK_RDP=1` for the web UI) |
| Password storage | **Vault only** — Settings stores host/user + Vault secret *name*; never the password in localStorage or a new API |
| Session UI | RdpSession dialog shell + Open session; live Guacamole when bridge is ready |

**Shipped:** flag-gated Settings (`BotaskRdpSection`), RdpSession dialog shell, `botask/rdp-bridge` health/MCP catalogue scaffold (compose overlay). **Not shipped yet:** FreeRDP/`guacd` + real tool handlers + guacamole-common-js live view.

## Product stance — โคลนแอป ไม่ใช่ลูกค้าบริการ

| Decision | Choice |
|---|---|
| What BotAsk is | **Fork / clone ของแอป OpenBot รุ่นส่วนตัว** รันสแต็กในเครื่องผู้ใช้ |
| What it is not | ลูกค้าบริการ OpenBot / CopilotKit แบบ cloud (ไม่พึ่ง hosted OpenBot) |
| User-facing name | `BotAsk` (`brand.yaml` + Desktop `PRODUCT_NAME`) — ซ่อน Cloud / Business / Connect-at-work |
| Env / tenant ids | คง `OPENBOT_*` / tenant `openbot` ในระบบภายใน เพื่อ merge upstream ได้ |
| Install token | เป็นกุญแจ **local** ของการติดตั้งนี้ (`OPENBOT_INSTALL_TOKEN` ใน `.env`) ให้ Desktop ถูกยอมรับเป็นแอปของเครื่อง — **ไม่ใช่** ล็อกอิน SaaS |
| Intelligence | ใบอนุญาตส่วนตัวแบบฟรีในเครื่องตาม SPEC เฟส 2 — ห้ามปลอม/ข้ามตรวจ |
| CopilotKit hosted links | ตัดตามเฟส 2; เก็บเฉพาะที่จำเป็นต่อใบอนุญาต + เครดิตสัญญาอนุญาต |
| AI providers | Settings → AI providers มี Connect อยู่แล้ว; รายการว่างก็โชว์แถว Connect |
| Claude / Grok sign-in | ใน BotAsk Desktop โหมด Connect ใช้ Desktop-held plan/oauth (ไม่บังคับ API key); Cursor ไม่มี |

## Product stance — แหล่ง AI (อัปเดต 2026-12-05)

| Decision | Choice |
|---|---|
| Chat / Bot models | **ใช้เฉพาะโมเดลจาก AI ที่ผู้ใช้ Connect แล้ว** (Claude plan, xAI/Grok, API key, endpoint ที่เชื่อมเอง) |
| ไม่ทำ | ติดตั้ง / ดาวน์โหลดโมเดลแชทลงเครื่องผู้ใช้โดยอัตโนมัติ (ไม่ดึง Ollama model เป็นค่าเริ่มต้นของผลิตภัณฑ์) |
| Ollama ในเครื่องนี้ | เคยลองไว้ตอนพัฒนา (RAM ไม่พอ → OOM) — **ไม่ใช่ค่าเริ่มต้นที่ส่งให้ผู้ใช้** |
| Vision เท่านั้น | อนุญาตให้ผู้ใช้ **กดดาวน์โหลดเอง** เฉพาะโมเดล vision ที่เลือกใน Settings (เช่น `gemma3:4b`) — ไม่ดาวน์โหลดเงียบ ๆ |
| Home / chat | ไม่มี AI ที่ Connect → หน้า Connect / HomeNoModel — ห้ามแอบชี้ไปโมเดล local |

## Desktop — ไม่ดึงคอมเสมือน (ค่าเริ่มต้น BotAsk)

| Decision | Choice |
|---|---|
| Default | Welcome **Open BotAsk** → `show_botask_web` นำ **WebView ในหน้าต่าง Desktop** ไปพอร์ต 3010 — **ไม่ออกเบราว์เซอร์**, **ไม่** early-download Podman / คอม Linux |
| Full path | ซ่อนใน `<details>`: “Install with Bot computer (~40 GB)” ยังเป็น Self-Contained เดิม + เลือกไดรฟ์ได้ |
| Flag | `botaskSkipsVirtualComputer()` ใน `desktop/src/botask.ts` (`IS_BOTASK`) |
| PC control | host-desktop-bridge (localhost MCP) — ไม่ใช้คอมเสมือน |
| Still needed for chat | เว็บสแต็กโปรเจกต์ต้องตอบที่ :3010 — Desktop ไม่แทน API/DB |
| Install token | `show_botask_web` เข้าผ่าน `/api/install/enter` ด้วย token จาก `.env` ของโปรเจกต์นี้ (admission ของแอปโคลนในเครื่อง ไม่ใช่บริการ OpenBot) |

## Desktop — เลือกไดรฟ์เก็บ Bot computer

| Decision | Choice |
|---|---|
| Why | เกณฑ์ 40 GB วัดไดรฟ์ที่เก็บ Podman/WSL disk — ปกติอยู่ C: (โปรไฟล์) ไม่ใช่แค่โฟลเดอร์ติดตั้ง NSIS |
| UI | Welcome → Self-Contained: ปุ่มไดรฟ์คงที่ (NTFS) + free space; โฟลเดอร์แนะนำ `D:\BotAsk` (หรือ default root บนไดรฟ์โปรไฟล์) |
| Commands | `list_storage_drives`, `set_install_root` → `remember_selected_root` / `use_machine_home` |
| Effect | เช็กพื้นที่ early downloads ตาม machine home ใหม่โดยไม่ต้องรีสตาร์ทแอป |
| No | ลดเกณฑ์ 40 GB; ข้ามเช็กพื้นที่ |

## Host desktop — คุม Windows จริงบนเครื่องนี้ (opt-in)

| Decision | Choice |
|---|---|
| Scope | MCP เสริมบน localhost ให้บอท screenshot / click / type บน session ที่ล็อกอินอยู่ — **ไม่** ย้าย agent ออกจาก Linux computer |
| Why not RDP loopback | Windows 11 คอนโซล session มักรับ RDP กลับ `127.0.0.1` ไม่ได้หรือเตะผู้ใช้ออก |
| Why not share-folder-only | ผู้ใช้ต้องการเปิดโปรแกรม / คุม UI ทั้งเครื่อง ไม่ใช่แค่ไฟล์ |
| Runtime | `botask/host-desktop-bridge` รันบนโฮสต์ Windows (ไม่ใส่ Docker — ต้องเห็น desktop จริง); bind `127.0.0.1` เท่านั้น |
| Tools | `host.screenshot`, `host.click`, `host.double_click`, `host.drag`, `host.scroll`, `host.type`, `host.key` |
| Flag | `BOTASK_HOST_DESKTOP=1` (+ `VITE_BOTASK_HOST_DESKTOP=1` สำหรับ web UI) — ปิดเป็นค่าเริ่มต้น |
| Isolation | คอมเสมือน + Podman ยังเป็น default; โหมดโฮสต์เป็นทางเลือกแยกใน Settings |
| Wire-up | ผู้ใช้เพิ่ม MCP URL ใต้ Connections → Your own MCP servers — ยังไม่ auto-register ใน core |
| No | Unrestricted host shell สำหรับ agent; rewrite `api/` computer supervisor; bypass Intelligence |

## เฟส 1 / 3 — Local Ollama on ~8 GB RAM

Personal Assistant’s system prompt alone is ~67k+ tokens. This machine cannot hold that context in Ollama without OOM. **Acceptance chat stays blocked until a cloud key or more RAM.** Config for Ollama remains the default for when hardware allows (`botask-qwen` / `qwen3:*` with tools).
