# BotAsk Progress

อัปเดตล่าสุด: 2026-12-04

## สถานะรวม

| เฟส | สถานะ | หมายเหตุ |
|---|---|---|
| 0 เตรียมโปรเจกต์ | ทำแล้ว (รอ commit) | fork/clone/copy spec ครบ |
| 1 รัน OpenBot บน Windows | บล็อก | ต้องติดตั้ง WSL Ubuntu + Docker/Podman (แอดมิน) และล็อกอิน CopilotKit |
| 2 ตัดบริการ CopilotKit | ยังไม่เริ่ม | |
| 3 แหล่งโมเดล | ยังไม่เริ่ม | |
| 3.5 ตัวอ่านภาพสำรอง | ยังไม่เริ่ม | |
| 4 Skin BotAsk | ยังไม่เริ่ม | |
| 5 แอปเดสก์ท็อป Tauri | ยังไม่เริ่ม | |
| 6 โหมด RDP | ยังไม่เริ่ม | |

---

## เฟส 0 — เตรียมโปรเจกต์

### ทำแล้ว
- [x] ลบ `Documents\openbot` ที่โคลนค้าง (มีแค่ `.git` เสีย)
- [x] ลบ `Documents\BotAsk` ว่างที่ชนกับ path `botask`
- [x] fork `CopilotKit/openbot` → https://github.com/bebarboss/OpenBot
- [x] โคลนลง `C:\Users\blueb\Documents\botask`
- [x] ตั้ง remote: `origin` = fork, `upstream` = `https://github.com/CopilotKit/openbot.git`
- [x] ก๊อป `BotAsk-spec` → `botask/` (SPEC.md, PROMPTS.md, design/, cursor-rules/)
- [x] ก๊อปกฎ → `.cursor/rules/botask.mdc`
- [x] ก๊อป UI อ้างอิงจาก workspace → `botask/design/ui-ref/`
- [x] ติดตั้ง Bun 1.4.5 (user-level ที่ `~\.bun\bin`)

### เกณฑ์ผ่านเฟส 0
| ข้อ | ผล |
|---|---|
| โฟลเดอร์งานคือ `Documents\botask` | ผ่าน |
| remote upstream ชี้ต้นฉบับ | ผ่าน |
| มี `botask/SPEC.md` และ `.cursor/rules/botask.mdc` | ผ่าน |

### ปัญหาที่เจอ
- GitHub fork ชื่อ `OpenBot` (ตัวพิมพ์ตาม upstream) ไม่ใช่ `openbot`
- มี repo `bebarboss/botask` อยู่แล้ว (โปรเจกต์คนละตัว) จึงใช้ fork ชื่อ `OpenBot`
- Ollama ตามสเปคบอกว่าติดตั้งแล้ว แต่หา `ollama.exe` ไม่เจอ — กำลังติดตั้ง portable ผ่าน winget
- WSL2 มี kernel แต่**ยังไม่มี distro** — `wsl -l -v` ว่าง
- ไม่มี Docker Desktop / Podman Desktop / Git Bash ใน path มาตรฐาน
- OpenBot บน Windows ตาม docs ต้องรันใน **WSL2 Ubuntu + Docker** (`docs/development.md`)

---

## เฟส 1 — รัน OpenBot เดิมให้ได้บน Windows

### บล็อก (ต้องผู้ใช้ช่วย)
1. **แอดมิน / รีสตาร์ต:** ติดตั้ง Ubuntu บน WSL2 (`wsl --install -d Ubuntu` ใน PowerShell แอดมิน) แล้วรีสตาร์ตถ้า Windows ขอ
2. **แอดมิน:** ติดตั้ง Docker Desktop หรือ Podman Desktop (หรือ Docker Engine ใน Ubuntu)
3. **ล็อกอิน:** `npx copilotkit@latest login` + `local setup` / `project select` (ผู้ใช้ใส่เอง)
4. **Ollama:** ยืนยันว่าติดตั้งเสร็จ แล้ว `ollama pull gemma3:4b` (และโมเดล tool-calling ตามเฟส 3)

### เกณฑ์ผ่าน (ยังไม่ตรวจ)
- [ ] เปิด `http://localhost:3010` เห็นหน้า Home
- [ ] คุยกับบอทได้ 1 ข้อความ
- [ ] บอทเปิดเว็บในเบราว์เซอร์ของมันได้
- [ ] `bun test` baseline บันทึกแล้ว

### ทำต่อได้ทันทีเมื่อปลดบล็อก
```powershell
# ใน Ubuntu (WSL)
cd /mnt/c/Users/blueb/Documents/botask   # หรือโคลนใหม่ใน ~/botask ตาม docs
cp .env.example .env
# แก้ TENANT_PACKAGE_DIR=../examples/personal
# ตั้ง OPENBOT_SINGLE_USER=true, bind localhost
bun install
npx --yes copilotkit@latest login        # ผู้ใช้
npx --yes copilotkit@latest local setup  # หรือ project select
bun scripts/setup-learning.ts
bash scripts/start.sh
# เปิด http://127.0.0.1:3010 จาก Windows browser
bun test | tee botask/baseline-bun-test.txt
```

---

## บันทึกเครื่องมือบนเครื่อง (ณ ตอนเขียน)

| เครื่องมือ | สถานะ |
|---|---|
| Git | มี (`D:\Git\cmd\git.exe`) |
| Bun | 1.4.5 ที่ `~\.bun\bin` |
| Node | v24.15.0 (`D:\node.exe`) |
| gh | ล็อกอิน `bebarboss` |
| WSL | มี แต่ไม่มี distro |
| Docker / Podman | ไม่มี |
| Ollama | กำลังติดตั้ง portable (winget) |
| Git Bash | ไม่พบที่ `C:\Program Files\Git\bin\bash.exe` |
