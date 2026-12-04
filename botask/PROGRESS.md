# BotAsk Progress

อัปเดตล่าสุด: 2026-12-04 — เฟส 2 ตัดบริการ CopilotKit (รอยืนยันเกณฑ์ผ่าน)

## สถานะรวม

| เฟส | สถานะ |
|---|---|
| 0 | ผ่าน (commit `fc065bc92`) |
| 1 | Home + baseline ผ่าน; **แชทค้าง** (RAM ~8GB / prompt ~67k+ tokens) — กลับมาเฟส 3 |
| 2 | ทำแล้วในโค้ด — รอ commit + ตรวจ network |
| 3–6 | ยังไม่เริ่ม |

## ที่อยู่โปรเจกต์

| บทบาท | path |
|---|---|
| Workspace หลัก | `e:\botask V2` |
| `.git` / `node_modules` (junction) | `C:\Users\blueb\Documents\botask\…` |
| WSL Docker/API | `/home/botask/botask` |

---

## เฟส 1 — เกณฑ์ผ่าน

| ข้อ | ผล |
|---|---|
| localhost:3010 Home | ผ่าน (install-enter URL) |
| คุย 1 ข้อความ | ค้าง — Ollama local รับ prompt ของ Personal Assistant ไม่ไหว |
| บอทเปิดเว็บ | รอแชท |
| bun test baseline | 9626 pass / 285 fail / 156 errors |

## เฟส 2 — สิ่งที่ทำแล้ว

- `DO_NOT_TRACK=1` + `OPENBOT_PRODUCT_TELEMETRY=0` เป็นค่าเริ่มต้นใน `.env.example` (และมีใน `.env` อยู่แล้ว)
- Desktop updater endpoints → `github.com/bebarboss/OpenBot/releases/...` (ไม่ใช้ downloads.copilotkit.ai)
- `app/src/lib/botask.ts` ซ่อน OpenBot for Business / CopilotKit marketing UI (ไม่ลบ route)
- Management: รุ่นส่วนตัวไม่ apply อยู่แล้ว; ซ่อนลิงก์ contact-us เมื่อเป็น BotAsk
- Composio: คง `COMPOSIO_API_KEY=` ใน `.env` ให้ใส่เอง (ไม่มี auto จาก CopilotKit login)

### เกณฑ์ผ่านที่เหลือ
- [ ] ใช้งาน 5 นาทีโดยไม่มี request ไป `telemetry.copilotkit.ai`
- [ ] commit เฟส 2
