# BotAsk — สเปคสำหรับ Cursor

> **อ่านไฟล์นี้ทั้งหมดก่อนเริ่มงาน แล้วทำทีละเฟสตามลำดับ** ห้ามข้ามเฟส
> เฟสหนึ่งจะนับว่าเสร็จก็ต่อเมื่อผ่าน "เกณฑ์ผ่าน" ของเฟสนั้นครบทุกข้อ

## 0. เป้าหมายและหลักการ

**เป้าหมาย:** ทำแอปผู้ช่วย AI สำหรับใช้คนเดียวชื่อ **BotAsk** โดย fork จาก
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

## เฟส 3.5 — ตัวอ่านภาพสำรอง (ฟีเจอร์ใหม่ ไม่มีใน OpenBot)

**ปัญหา:** โมเดลบางตัวที่ต่อผ่าน gateway อ่านภาพไม่ได้ รูปที่ผู้ใช้ส่งหรือ screenshot จะถูกทิ้งไป
**ดีไซน์:** `design/SettingsVision.dc.html`

1. **ตรวจตอนต่อโมเดล:** ทำทุกครั้งที่บันทึกหรือทดสอบการเชื่อมต่อในหน้า Settings → Model
   - **ถ้าเป็น Ollama:** เรียก `POST /api/show` แล้วดูว่า `capabilities` มีค่า `"vision"` หรือไม่
   - **ถ้าเป็น gateway ที่ใช้รูปแบบ OpenAI:**
     - ถ้า `GET /models` ส่ง `architecture.input_modalities` มา (เช่นแบบ OpenRouter) ให้ใช้ค่านั้น
     - ถ้าไม่มี ให้ส่ง chat request ที่แนบรูป PNG ขนาด 1×1 พิกเซลไปทดสอบ 1 ครั้ง ถ้าได้ error หรือโมเดลตอบว่าไม่เห็นรูป ให้ถือว่าอ่านภาพไม่ได้
   - แสดงผลในการ์ดว่า "Reading images: Yes/No"
2. **ถ้าอ่านภาพไม่ได้:** แสดงป๊อปอัพ "This model can’t read images" ให้เลือกโมเดลอ่านภาพตัวเบาของ Ollama
   - `gemma3:4b` ประมาณ 3.3 GB (ค่าเริ่มต้น แนะนำ)
   - `qwen2.5vl:3b` ประมาณ 3.2 GB (เหมาะกับเอกสารและ screenshot)
   - `moondream` ประมาณ 1.7 GB (เบาที่สุด อ่านได้แค่พื้นฐาน)
   - ก่อนดาวน์โหลด ตรวจด้วย `GET /api/tags` ถ้ามีโมเดลนั้นในเครื่องอยู่แล้ว ไม่ต้องดาวน์โหลดใหม่
3. **ดาวน์โหลด:** ใช้ `POST /api/pull` แบบ stream แสดง progress bar ได้ ปิดป๊อปอัพแล้วการดาวน์โหลดต้องทำต่อ และแจ้งเตือนเมื่อเสร็จ ถ้าไม่ได้ติดตั้ง Ollama ให้แสดงลิงก์ไปหน้าติดตั้งแทน
4. **ใช้งาน:** บันทึกค่า `VISION_FALLBACK_MODEL` (โมเดลที่เลือก) ไว้ระดับ deployment
   - ถ้าข้อความหรือผลลัพธ์จากเครื่องมือมีรูป และโมเดลหลักอ่านภาพไม่ได้ ให้ส่งรูปไปให้โมเดลอ่านภาพผ่าน Ollama (`/v1/chat/completions`) ก่อน
   - แทนรูปด้วยข้อความ `[Image description: …]` แล้วส่งต่อให้โมเดลหลัก
   - **อย่าส่งรูปออกนอกเครื่อง** ในขั้นนี้
5. ตรวจซ้ำเมื่อเปลี่ยนโมเดลหลัก ถ้าโมเดลหลักตัวใหม่อ่านภาพได้เอง ก็ไม่ต้องใช้ตัวอ่านภาพสำรอง

> ฟีเจอร์นี้ต้องแก้ core ในจุดที่ประกอบ request ไปหาโมเดล ให้ **หยุดและเสนอจุดที่จะแก้ก่อนลงมือ** ตามกฎในหัวข้อ "วิธีทำงานของ Cursor" และทำเป็นโค้ดแยกที่ปิดได้ด้วย flag เพื่อให้ merge กับ upstream ได้ง่าย

**เกณฑ์ผ่าน**
- [ ] ต่อโมเดลที่อ่านภาพไม่ได้แล้วป๊อปอัพเด้งขึ้นมา ดาวน์โหลดได้ และเห็น progress
- [ ] ส่งรูปเข้าแชตแล้วบอทอธิบายรูปได้ ทั้งที่โมเดลหลักอ่านภาพไม่ได้
- [ ] เปลี่ยนไปใช้โมเดลที่อ่านภาพได้เอง แล้วระบบเลิกใช้ตัวอ่านภาพสำรอง

## เฟส 4 — Skin "BotAsk"

### 4.1 วิธีทำ
- เพิ่ม skin id `botask` ใน `SKIN_IDS` (`shared/user-preferences.ts`) และลงทะเบียนใน `app/src/skins/registry.ts`
  - ดู `opendots`, `openduet` และ `openfuse` เป็นตัวอย่าง: `Frame`, `botLook` และ `screens`
- ตั้ง `botask` เป็น `DEFAULT_SKIN`
- ตั้งแบรนด์ใน `brand.yaml` ของ tenant package: `product_name: BotAsk`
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
| `SettingsVision.dc.html` | `/settings/providers` (Model) | การ์ดผลตรวจความสามารถของโมเดล และป๊อปอัพดาวน์โหลดตัวอ่านภาพ (ดูเฟส 3.5) |
| `RdpAdd.dc.html`, `RdpSession.dc.html` | ใหม่ (ดูเฟส 6) | ฟอร์มเพิ่มเครื่อง Windows ผ่าน RDP และป๊อปอัพ session |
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
- [ ] ติดตั้ง `.exe` ได้ แอปติดตั้ง Podman ให้เองถ้ายังไม่มี และเปิดมาเจอ skin BotAsk

## เฟส 6 — โหมด RDP ในตัว (ฟีเจอร์ใหม่ ไม่มีใน OpenBot)

**เป้าหมาย:** ผู้ใช้กรอกที่อยู่เครื่อง ชื่อผู้ใช้ และรหัสผ่าน แล้วบอทเข้าไปควบคุมเครื่อง Windows ผ่าน Remote Desktop ได้ **โดยไม่ต้องติดตั้งอะไรบนเครื่องปลายทาง**
**ดีไซน์:** `design/RdpAdd.dc.html` (ฟอร์มเพิ่มเครื่อง), `design/RdpSession.dc.html` (ป๊อปอัพ session ซ้อนบนแชต) และหัวข้อ "Windows computers (Remote Desktop)" ใน `design/SettingsComputer.dc.html`

**สถาปัตยกรรมที่แนะนำ** (แก้ core น้อยที่สุด)
1. สร้าง service แยกชื่อ `rdp-bridge` เป็น container ใหม่ใน `docker-compose.yml`
   - ใช้ **Apache Guacamole `guacd`** หรือ **FreeRDP** เป็นตัวต่อ RDP
2. `rdp-bridge` เปิดตัวเองเป็น **MCP server** แล้วผู้ใช้เพิ่มผ่าน "Your own MCP servers" ที่มีอยู่แล้ว
   - ทำแบบนี้จะได้ policy gateway, Approvals และ Activity log ของ OpenBot มาใช้ทันที **โดยไม่ต้องแก้ core**
   - เครื่องมือ (tools):
     - `rdp.connect(computer)` / `rdp.disconnect()`
     - `rdp.screenshot()` ส่งรูปหน้าจอกลับไป
     - `rdp.click(x, y, button)`, `rdp.double_click`, `rdp.drag`, `rdp.scroll`
     - `rdp.type(text)`, `rdp.key(combo)`
   - กำหนดประเภทเครื่องมือ: `rdp.screenshot` เป็น Read-only ส่วนตัวอื่นทั้งหมดเป็น "Changes things"
3. **หน้าจอสดสำหรับผู้ใช้:** `rdp-bridge` เปิด WebSocket แบบ Guacamole แล้ว skin ใช้ `guacamole-common-js` แสดงผลในป๊อปอัพ
   - มีปุ่ม Take over (ผู้ใช้ใช้เมาส์และคีย์บอร์ดเอง), Pause Bot และ End session
   - ระหว่างที่ผู้ใช้ควบคุมอยู่ ต้องปฏิเสธคำสั่ง `rdp.*` จากบอท เหมือนกฎ take the wheel เดิม
4. **รหัสผ่าน:** เก็บแบบเข้ารหัส ห้ามส่งให้โมเดล และห้ามเขียนลง log
   - ให้ตรวจก่อนว่า Vault ของ OpenBot ส่งค่าให้ MCP server ได้หรือไม่ (ดูส่วน host token ของ MCP servers)
   - ถ้าไม่ได้ ให้ `rdp-bridge` เก็บรหัสในที่เก็บเข้ารหัสของตัวเองด้วย `KEY_ENCRYPTION_KEY`
   - **เสนอแนวทางให้ผู้ใช้อนุมัติก่อนลงมือ**
5. **ความปลอดภัย** (ตามดีไซน์)
   - ต้องอนุมัติก่อนเริ่มทุก session
   - ปิด session อัตโนมัติเมื่อครบ 30 นาที
   - เก็บ screenshot ทุกขั้นไว้ใน Activity
   - ปิดการโอนไฟล์ไว้เป็นค่าเริ่มต้น
   - เลือกได้ว่าบอทตัวไหนใช้เครื่องไหนได้
   - **ห้ามต่อเครื่องที่ผู้ใช้ไม่ได้เพิ่มเองใน Settings**

**ข้อจำกัดที่ต้องบอกผู้ใช้ใน UI**
- เครื่องปลายทางต้องเป็น Windows Pro, Enterprise หรือ Server และเปิด Remote Desktop ไว้ เพราะ **Windows Home รับการเชื่อมต่อ RDP ไม่ได้**
- ถ้าใช้ Windows ที่ไม่ใช่รุ่น Server แล้วต่อ RDP คนที่นั่งอยู่หน้าเครื่องจะถูก sign out ควรใช้บัญชี Windows แยกสำหรับบอท
- การคุม GUI ด้วยภาพต้องใช้**โมเดลที่อ่านภาพได้และเก่งพอ** (เช่นบัญชี Claude) โมเดลเล็กบน Ollama ทำได้ไม่ดี ให้แสดงคำเตือนเมื่อโมเดลหลักอ่อนเกินไป
- container ของบอทต้องเข้าถึงพอร์ต 3389 ของเครื่องปลายทางได้ (ใน LAN หรือผ่าน VPN)

**เกณฑ์ผ่าน**
- [ ] เพิ่มเครื่องได้ และ Test connection แสดงรุ่นของ Windows
- [ ] บอทเปิดโปรแกรมบนเครื่องปลายทาง พิมพ์ และบันทึกไฟล์ได้ โดยขั้นที่เปลี่ยนแปลงข้อมูลต้องผ่าน Approvals
- [ ] ป๊อปอัพแสดงหน้าจอสด และผู้ใช้ Take over แล้วคืนการควบคุมให้บอทได้
- [ ] ไม่มีรหัสผ่านปรากฏในแชต log หรือ request ที่ส่งไปหาโมเดล
- [ ] ครบ 30 นาทีแล้ว session ปิดเอง

---

## วิธีทำงานของ Cursor
- ทำทีละเฟส จบแต่ละเฟสให้ commit และสรุปว่าผ่านเกณฑ์ข้อไหนบ้าง
- ก่อนแก้ API หรือฐานข้อมูล ต้องอ่าน `docs/api-and-migrations.md` (แต่สเปคนี้ไม่ควรต้องแก้ทั้งสองอย่าง)
- ถ้าต้องแก้ไฟล์ core นอก `app/src/skins/`, `tokens/`, `brand.yaml`, `.env.example` หรือ `desktop/src-tauri/*.conf.json` ให้**หยุดและอธิบายเหตุผล**ก่อน
- API key, token และรหัสผ่านทั้งหมด ผู้ใช้ใส่เอง ห้าม commit ไฟล์ `.env`
- ดึงอัปเดตจาก upstream ด้วย `git fetch upstream && git merge upstream/main` เป็นระยะ
