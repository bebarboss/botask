# BotAsk Progress

อัปเดตล่าสุด: 2026-12-04 — เฟส 6 RDP UI หลัง flag (ยังไม่มี rdp-bridge)

## สถานะรวม

| เฟส | สถานะ |
|---|---|
| 0 | ผ่าน (c065bc92) |
| 1 | Home + baseline; แชทค้าง RAM |
| 2 | ผ่าน (61597f84f) |
| 3 | ผ่าน (14d4dc218) |
| 3.5 | DECISIONS — โค้ด vision ยังไม่เริ่ม |
| 4 | ผ่าน (32b93eab3) |
| 5 | ผ่าน (427dbbbbb) — brand; build .exe ยังไม่รัน |
| 6 | Settings RDP หลัง BOTASK_RDP=1 — รอ commit; ไม่มี rdp-bridge ยัง |

## เฟส 6

- Flag: BOTASK_RDP + VITE_BOTASK_RDP (default 0)
- UI: Settings → Computer → Windows computers (RDP)
- รหัสผ่าน: ชื่อ Vault secret เท่านั้น
- ค้าง: container dp-bridge + Guacamole session pop-up
