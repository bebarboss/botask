# BotAsk Progress

อัปเดตล่าสุด: 2026-12-04 — เฟส 3.5 vision + Chat full-width

## สถานะรวม

| เฟส | สถานะ |
|---|---|
| 0–3 | ผ่าน |
| 3.5 | hook ใน langgraph-ts (867dde81d); SettingsVision UI ยังไม่ครบ |
| 4 | skin/scheme ผ่าน; Chat full-width สำหรับ botask แล้ว; design อื่นยังค้าง |
| 5 | brand ผ่าน; build .exe ยังไม่รัน |
| 6 | Settings RDP หลัง flag; ไม่มี rdp-bridge |

## เปิดใช้

- Vision: `BOTASK_VISION_FALLBACK=1` + restart agent-langgraph-ts
- RDP UI: `BOTASK_RDP=1` + `VITE_BOTASK_RDP=1`
