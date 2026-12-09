# YourBot — สเปคสำหรับ Cursor

> **อ่านไฟล์นี้ทั้งหมดก่อนเริ่มงาน แล้วทำทีละเฟสตามลำดับ** ห้ามข้ามเฟส
> เฟสหนึ่งจะนับว่าเสร็จก็ต่อเมื่อผ่าน "เกณฑ์ผ่าน" ของเฟสนั้นครบทุกข้อ

## 0. เป้าหมายและหลักการ

**เป้าหมาย:** ทำแอปผู้ช่วย AI สำหรับใช้คนเดียวชื่อ **YourBot** (ชื่อชั่วคราว) โดย fork จาก
[CopilotKit/OpenBot](https://github.com/CopilotKit/openbot) ซึ่งใช้สัญญาอนุญาต MIT

**หลักการ (เรียงตามความสำคัญ)**
1. **ให้เหมือน OpenBot มากที่สุด** ฟีเจอร์ทั้งหมดของ OpenBot รุ่นส่วนตัว (personal edition) ต้องยังใช้งานได้ ห้ามเขียนระบบหลังบ้านใหม่
2. **ทำระบบก่อน UI** ต้องรันแอปเดิมให้ได้ก่อน แล้วค่อยตัดบริการของ CopilotKit ออก จากนั้นจึงเปลี่ยนหน้าตา
3. **แก้ core ให้น้อยที่สุด** หน้าตาใหม่ให้ทำเป็น **skin** ใน `app/src/skins/` และแบรนด์ให้ตั้งใน `brand.yaml` เพื่อให้ยังดึงอัปเดตจาก upstream มา merge ได้
4. **ทำตามกฎของ repo** อ่าน `AGENTS.md`, `docs/design-system.md`, `docs/app-guidelines.md` และ `CONTRIBUTING.md` ก่อนแก้ไฟล์ในขอบเขตที่เอกสารเหล่านั้นกำหนด
5. **ห้ามข้ามหรือปลอมการตรวจใบอนุญาต** CopilotKit Intelligence ไม่ได้อยู่ใต้ MIT ให้ใช้ใบอนุญาตส่วนตัวแบบฟรีตามปกติ (ดูเฟส 2)

**เครื่องที่ใช้:** Windows 11 x64 มี Ollama ติดตั้งอยู่แล้ว ยังไม่มี Docker

## 1. ขอบเขต

**ทำ**
- รัน OpenBot บน Windows
- ตัดบริการของ CopilotKit ที่ไม่จำเป็นออก
- ให้เลือกแหล่งโมเดลได้ 3 แบบ: Ollama, บัญชี Claude Pro/Max และ API key
- ทำ skin ใหม่ตามดีไซน์ในโฟลเดอร์ `design/`
- เปลี่ยนแบรนด์ของแอป Tauri บนเดสก์ท็อป

**ไม่ทำ (ตัดสินใจแล้ว)**
- ระบบ Projects
- ให้บอทแต่ละตัวเลือกโมเดลแยกกัน: บอททุกตัวใช้โมเดลเดียวกันตามแบบ OpenBot
- ฟีเจอร์ของ Orca: worktree, diff review, split panes
- ฟีเจอร์รุ่นทีม: Teams, People, SSO, Slack/Teams, Sharing
- เขียน Intelligence ขึ้นใหม่เอง (เก็บไว้เป็นเฟสในอนาคต)

**ข้อจำกัดที่ต้องรู้:** รุ่นส่วนตัว**ไม่มี Memory** ข้ามบทสนทนา เพราะใบอนุญาต Intelligence แบบ local ไม่รวม memory ไม่ต้องพยายามเปิดฟีเจอร์นี้

---

## เฟส 1 — รัน OpenBot เดิมให้ได้บน Windows

1. ลบโฟลเดอร์ `Documents\openbot` ที่โคลนค้างไว้และเสียอยู่ (มีแค่ `.git` ที่ไม่สมบูรณ์) แล้ว fork repo เข้า GitHub ของผู้ใช้ จากนั้นโคลน fork ลงมา และตั้ง `upstream` ให้ชี้ไปที่ `https://github.com/CopilotKit/openbot.git`
2. ติดตั้ง WSL2, Podman Desktop (ใช้แทน Docker ได้ หรือจะใช้ Docker Desktop ก็ได้) และ Bun เวอร์ชัน 1.4 ขึ้นไป
   - Bun เวอร์ชัน 1.3 ทำให้เทสต์บางตัวล้ม
3. ทำตามหัวข้อ "Run from source" ใน `README.md`:
   ```bash
   cp .env.example .env
   bun install
   npx --yes copilotkit@latest login      # ผู้ใช้ล็อกอินเอง
   npx --yes copilotkit@latest project select
   bun scripts/setup-learning.ts
   # สร้าง KEY_ENCRYPTION_KEY ด้วย: openssl rand -base64 32
   bash scripts/start.sh                    # รันใน WSL หรือ Git Bash
   ```
4. ใช้ tenant package ของรุ่นส่วนตัวโดยตั้ง `TENANT_PACKAGE_DIR=../examples/personal` ห้ามใช้ `examples/fintech`
5. **ความปลอดภัย:** `OPENBOT_SINGLE_USER=true` ทำให้ใครก็ตามที่เปิดหน้าเว็บได้สิทธิ์แอดมินโดยไม่ต้องล็อกอิน จึงต้อง bind แอปไว้ที่ `localhost` เท่านั้น

**เกณฑ์ผ่าน**
- [ ] เปิด `http://localhost:3010` ได้ และเห็นหน้า Home ของ OpenBot
- [ ] คุยกับบอทได้ 1 ข้อความ (ตอนนี้ใช้ OpenAI key ชั่วคราว หรือข้ามไปทำเฟส 3 ก่อนก็ได้)
- [ ] บอทเปิดเว็บในเบราว์เซอร์ของมันเองได้
- [ ] `bun test` ผ่านเท่ากับตอนที่ยังไม่ได้แก้อะไร (ให้บันทึก baseline ไว้ก่อน)

## เฟส 2 — ตัดบริการของ CopilotKit ที่ไม่จำเป็น

| บริการ | ทำอะไร |
|---|---|
| Telemetry (`telemetry.copilotkit.ai`) | ตั้ง `DO_NOT_TRACK=1` และ `OPENBOT_PRODUCT_TELEMETRY=0` เป็นค่าเริ่มต้นใน `.env.example` และใน compose ของ desktop (มี `desktop/src-tauri/telemetry-disabled.compose.yml` อยู่แล้ว ให้ใช้ไฟล์นี้) |
| Desktop updater (`downloads.copilotkit.ai`) | แก้ `desktop/src-tauri/tauri.updater.conf.json` ให้ชี้ไปที่ GitHub Releases ของ fork ผู้ใช้ หรือ build โดยไม่เปิด feature `shell-updater` |
| Management agent / enroll (`enroll.bot.copilotkit.ai`) | รุ่นส่วนตัวไม่ได้เชื่อมต่ออยู่แล้ว ให้ตรวจยืนยัน และตั้ง `management.enabled=false` ใน Helm chart ถ้ามีการใช้ chart |
| UI ของ CopilotKit | ซ่อนเมนู **OpenBot for Business**, หน้าบัญชี CopilotKit, ลิงก์ไป `dashboard.copilotkit.ai` และหน้า Management ทำผ่าน skin หรือ feature flag ห้ามลบ route เพราะจะทำให้ merge กับ upstream ยาก |
| Composio | เดิมได้ key อัตโนมัติจากการล็อกอิน CopilotKit ให้เปลี่ยนเป็นช่องใส่ `COMPOSIO_API_KEY` เองใน Settings → Vault ถ้ายังไม่ใส่ key ก็ใช้แอปได้ แค่ไม่มี connector ของ Composio |
| **Intelligence** | **เก็บไว้** ใช้ใบอนุญาตส่วนตัวแบบฟรีที่รันในเครื่อง **ห้ามแก้โค้ดเพื่อข้ามการตรวจใบอนุญาต** |
| `@copilotkit/*` npm packages | **เก็บไว้** เป็นไลบรารีโอเพนซอร์สที่รันในเครื่อง ไม่ใช่บริการออนไลน์ |

**เกณฑ์ผ่าน**
- [ ] ค้นด้วย `rg "copilotkit\.(ai|com)" app/src desktop/src` แล้วไม่เหลือลิงก์ที่ผู้ใช้มองเห็นได้ ยกเว้นลิงก์ที่จำเป็นต่อใบอนุญาต Intelligence และข้อความเครดิตสัญญาอนุญาต
- [ ] ใช้งานแอป 5 นาทีโดยไม่มี request ไป `telemetry.copilotkit.ai` (ตรวจใน network log)
- [ ] ฟีเจอร์ในเกณฑ์ผ่านของเฟส 1 ยังทำงานครบ

## เฟส 3 — แหล่งโมเดล 3 แบบ

OpenBot รองรับทั้ง 3 แบบอยู่แล้ว งานในเฟสนี้คือตั้งค่าให้ถูก และเปิดให้เลือกจาก UI ได้
1. **Ollama (ค่าเริ่มต้น):**
   - ตั้ง `OPENAI_BASE_URL=http://localhost:11434/v1`
   - ตั้ง `OPENAI_CONTAINER_BASE_URL=http://host.docker.internal:11434/v1` เพราะ container เรียก `localhost` ของเครื่อง host ไม่ได้
   - ตั้ง `COPILOTKIT_OPENAI_API=chat`
   - ตั้ง `OPENAI_API_KEY=ollama` (ค่าอะไรก็ได้ที่ไม่ว่าง)
   - โมเดลต้องเรียกเครื่องมือได้ (tool calling) เช่น `qwen3:14b` ส่วน `ROUTER_MODEL` ใช้โมเดลเล็ก เช่น `qwen3:4b`
2. **บัญชี Claude Pro/Max:** ใช้ harness `agent-claude-sdk` กับ `CLAUDE_CODE_OAUTH_TOKEN` ที่ได้จากคำสั่ง `claude setup-token`
   - ห้ามตั้ง `ANTHROPIC_API_KEY` คู่กัน เพราะ harness จะ error ตามที่ออกแบบไว้
3. **บัญชี xAI (Grok):** ใช้การล็อกอินแบบ device code ที่มีอยู่แล้ว (ดู `desktop/PROVIDER_OAUTH.md`)
4. **API key:** OpenAI หรือ Anthropic ตามปกติ

**เกณฑ์ผ่าน**
- [ ] ใช้ Ollama: บอทตอบได้ และเรียกเครื่องมือ (เปิดเว็บ) ได้
- [ ] ใช้ Claude subscription: บอทตอบได้
- [ ] ใช้แอปโดยยังไม่ตั้งโมเดลได้ (ดูหน้า `HomeNoModel` ในเฟส 4)

## เฟส 4 — Skin "YourBot"

### 4.1 วิธีทำ
- เพิ่ม skin id `yourbot` ใน `SKIN_IDS` (`shared/user-preferences.ts`) และลงทะเบียนใน `app/src/skins/registry.ts`
  - ดู `opendots`, `openduet` และ `openfuse` เป็นตัวอย่าง: `Frame`, `botLook` และ `screens`
- ตั้ง `yourbot` เป็น `DEFAULT_SKIN`
- ตั้งแบรนด์ใน `brand.yaml` ของ tenant package: `product_name: YourBot`
- เปลี่ยนสีผ่าน token ใน `tokens/src/scheme.ts` แล้วรัน `bun run tokens:generate` **ห้ามแก้ `theme.css` ตรงๆ**
- skin ใช้ endpoint เดิมทั้งหมด **ห้ามเพิ่ม endpoint**
- ทำตามกฎใน `docs/design-system.md` และ `docs/app-guidelines.md` ให้ผ่านเทสต์ `app/tests/ui-look-guard.test.ts` และ `design-tokens.test.ts`

### 4.2 Design tokens
| Token | Light | หมายเหตุ |
|---|---|---|
| sidebar (frame) | `#E9ECE7` | ระดับที่เข้มที่สุด |
| background (panel) | `#F8F9F6` | |
| card / popover | `#FFFFFF` | |
| foreground | `#15181A` | |
| muted-foreground | `#5B6360` | ต้องมี contrast 4.5:1 บน card |
| primary / ring / accent สีหลัก | `#0F766E` (jade) | |
| warning | `#B45309` | ใช้กับ approval และ take the wheel |
| destructive | `#B42318` | |
| success | `#15803D` | |
| border | foreground 10% | ตามกฎเดิม |

- **ฟอนต์:** Inter สำหรับตัวอักษรละติน และ **IBM Plex Sans Thai** สำหรับภาษาไทย (แทน Figtree) ส่วน mono ใช้ JetBrains Mono
- **Radius:** `--radius: 10px` เท่าเดิม
- **Dark mode:** ต้องมีค่าสำหรับโหมดมืดทุก token (ทำทีหลังได้ แต่ห้ามใส่ `dark:` override ในคอมโพเนนต์)

### 4.3 หน้าจอ
ไฟล์ดีไซน์อยู่ในโฟลเดอร์ `design/` เป็นไฟล์ `.dc.html` (HTML ที่มี inline style) เปิดดูโครงสร้างและข้อความในไฟล์ได้เลย
- `{{accent}}` ในไฟล์แทนสีหลัก
- ให้ใช้คอมโพเนนต์ใน `app/src/components/ui` เสมอ **ห้ามคัดลอก inline style ไปใช้**
- ข้อความในวงเล็บเหลี่ยม เช่น `[PRICE]` เป็นข้อมูลตัวอย่าง

| ไฟล์ดีไซน์ | route ใน OpenBot | สิ่งที่เปลี่ยนจาก OpenBot |
|---|---|---|
| `Main.dc.html` | `/_app/index` (Home) | sidebar ใหม่ (Home, Rooms, Bots, Routines, Connections, Skills, Approvals, Activity, Settings), การ์ดบอทพร้อมสถานะ, รายการ "Needs your attention" |
| `HomeNoModel.dc.html` | Home เมื่อยังไม่ตั้งโมเดล | การ์ด "Connect an AI model to start" และปิดช่องพิมพ์ไว้ |
| `Chat.dc.html` | `/_app/channel/$channelId` | **เอา computer pane ด้านข้างออก** แชตกว้างเต็มจอ เพิ่มแคปซูล "Working in the background" ที่มุมขวาล่าง และปุ่ม `Bot computer` กับ `Files` ที่หัวแชต แสดงขั้นตอนที่บอททำพร้อมผล Allowed/Refused และการ์ดไฟล์ |
| `ChatPopup.dc.html` | เกิดเมื่อมี event `computer.help_requested` | **ป๊อปอัพ (dialog) ซ้อนบนแชต** แสดงเบราว์เซอร์ของบอทให้ผู้ใช้ล็อกอินเอง มีปุ่ม "Done, hand back to Bot" และ "Run in background" กดปิดหรือ Run in background = `control_released` ให้บอททำงานต่อเบื้องหลัง **ห้ามปล่อยให้บอทค้างอยู่ในสถานะ control_taken** |
| `ChatFiles.dc.html` | แท็บ Files เดิม | **แผงด้านขวาที่ลอยซ้อนบนแชต** (sheet) มีพรีวิวไฟล์ รายการไฟล์ในบทสนทนา ปุ่มดาวน์โหลดและคัดลอก และ path ใน `/workspace` |
| `TeamRoom.dc.html` | `/_app/group/$channelId` | ป้าย @mention ที่มีสีตามบอท, เส้น "handed off to", การ์ดอนุมัติในแชต และเมนู @mention |
| `Bots.dc.html`, `BotDetail.dc.html` | `/_app/bots.*` | การ์ดบอท และหน้า Setup / Tools / Computer โดย**ไม่มีช่องเลือกโมเดลรายบอท** |
| `Routines.dc.html`, `RoutineNew.dc.html` | `/_app/routines*` | รายการ, ผลการรันล่าสุด และฟอร์มพร้อม guardrails |
| `Connections.dc.html`, `ConnectionAdd.dc.html` | `/_app/connections*` | กลุ่ม Connected, Your own MCP servers และ Available ส่วนฟอร์มเพิ่ม MCP ให้เลือก Read-only หรือ Changes things ได้ทีละเครื่องมือ |
| `Skills.dc.html`, `SkillReview.dc.html` | `/_app/skills*` | แท็บ Your skills / Waiting for your review และหน้า Approve หรือ Reject |
| `Approvals.dc.html` | `/_app/approvals` | บอกว่ากฎข้อไหนทำให้ต้องขออนุมัติ และมีปุ่ม "Always allow…" |
| `Activity.dc.html` | `settings/_personal/activity` | ตารางพร้อมตัวกรอง และปุ่ม Export CSV |
| `Settings*.dc.html` | `/settings/*` | เมนู 3 กลุ่ม: You, Every Bot และ System (ตัดหัวข้อของรุ่นทีมออก) หน้า Model ต้องมีตัวเลือก **Ollama / Claude Pro-Max sign-in / xAI sign-in / API key** (ตัวเลือกล็อกอินด้วยบัญชียังไม่มีในไฟล์ดีไซน์ ให้เพิ่มเป็นการ์ดแบบเดียวกัน) |
| `Onboarding.dc.html`, `OnboardingComputer.dc.html` | desktop setup / `/onboarding` | ขั้นเลือกโมเดล**มีปุ่ม "Skip for now"** ที่พาไปหน้า `HomeNoModel` |

หมายเหตุ: ใน `Main.dc.html` มีส่วนห้องรวมบอทติดมาท้ายไฟล์ด้วย ให้ใช้ `TeamRoom.dc.html` เป็นตัวอ้างอิงของหน้า group ส่วนจะแสดงห้องรวมบอทในหน้า Home ด้วยหรือไม่ ให้ถามผู้ใช้ก่อน

**เกณฑ์ผ่าน**
- [ ] `bun test` ผ่าน รวมถึง `ui-look-guard` และ `design-tokens`
- [ ] ทุกหน้าในตารางใช้งานได้กับข้อมูลจริง
- [ ] เลือก skin OpenBot เดิมกลับใน Settings ได้ (skin ต้องมีทางเข้า Settings เสมอ)
- [ ] หน้าจอที่ความกว้าง 390px ไม่พัง: เมนูซ้อนลงมาด้านล่าง และตารางเลื่อนแนวนอนได้

## เฟส 5 — แอปเดสก์ท็อป (Tauri)

- เปลี่ยน `productName`, `identifier` และไอคอนใน `desktop/src-tauri/tauri.conf.json` และใน `icons/`
- ตั้ง updater ตามเฟส 2 แล้ว build ไฟล์ `.exe` สำหรับ Windows
- ไม่มี code signing ได้ แต่ Windows จะขึ้นคำเตือนตอนติดตั้ง

**เกณฑ์ผ่าน**
- [ ] ติดตั้ง `.exe` ได้ แอปติดตั้ง Podman ให้เองถ้ายังไม่มี และเปิดมาเจอ skin YourBot

---

## วิธีทำงานของ Cursor
- ทำทีละเฟส จบแต่ละเฟสให้ commit และสรุปว่าผ่านเกณฑ์ข้อไหนบ้าง
- ก่อนแก้ API หรือฐานข้อมูล ต้องอ่าน `docs/api-and-migrations.md` (แต่สเปคนี้ไม่ควรต้องแก้ทั้งสองอย่าง)
- ถ้าต้องแก้ไฟล์ core นอก `app/src/skins/`, `tokens/`, `brand.yaml`, `.env.example` หรือ `desktop/src-tauri/*.conf.json` ให้**หยุดและอธิบายเหตุผล**ก่อน
- API key, token และรหัสผ่านทั้งหมด ผู้ใช้ใส่เอง ห้าม commit ไฟล์ `.env`
- ดึงอัปเดตจาก upstream ด้วย `git fetch upstream && git merge upstream/main` เป็นระยะ
