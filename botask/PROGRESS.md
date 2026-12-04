# BotAsk Progress

อัปเดตล่าสุด: 2026-12-04 — เฟส 4 skin BotAsk (scheme + DEFAULT_SKIN)

## สถานะรวม

| เฟส | สถานะ |
|---|---|
| 0 | ผ่าน (commit `fc065bc92`) |
| 1 | Home + baseline ผ่าน; **แชทค้าง** (RAM ~8GB / prompt ~67k+ tokens) |
| 2 | ผ่าน (commit `61597f84f`) |
| 3 | config + brand ผ่าน (commit `14d4dc218`); แชท Ollama ยังติด RAM |
| 3.5 | DECISIONS บันทึกแล้ว — โค้ดรอเสนอจุดแก้ |
| 4 | skin `botask` + scheme jade + DEFAULT_SKIN — รอ commit; หน้าจอ design เต็มชุดยังค้างบางส่วน |
| 5–6 | ยังไม่เริ่ม |

## ที่อยู่โปรเจกต์

| บทบาท | path |
|---|---|
| Workspace หลัก | `e:\botask V2` |
| `.git` / `node_modules` (junction) | `C:\Users\blueb\Documents\botask\…` |
| WSL Docker/API | `/home/botask/botask` |

---

## เฟส 4 — สิ่งที่ทำแล้ว

- `SKIN_IDS` รวม `botask`; `DEFAULT_SKIN = botask`
- `brand.yaml` → `productName: BotAsk` (generate-app-config)
- `tokens/src/scheme.ts` สีตาม SPEC 4.2 (jade `#0F766E`, surfaces, warning/destructive/success)
- `bun run tokens:generate` เขียน theme / desktop / mobile / artifacts
- skin CSS ใส่ฟอนต์ Inter + IBM Plex Sans Thai (Google Fonts ใน `app/index.html`)
- store: เคลียร์ `data-skin` เฉพาะ id `openbot` เพื่อให้เลือก OpenBot กลับได้
- เทสต์: `skins` + `contrast` + `chart` + `generated` = 99 pass

### ค้าง (หน้าจอตาม design/)

- Frame / Chat เต็มจอ / ChatPopup / ChatFiles / HomeNoModel ตาม `.dc.html` ยังใช้เลย์เอาต์ OpenBot เป็นฐาน
- ไม่มี Rooms บน Home: OpenBot sidebar เดิมไม่มีรายการ Rooms แยกอยู่แล้ว
