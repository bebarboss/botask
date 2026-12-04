# คำสั่งสำหรับวางใน Cursor (ทีละเฟส)

ก่อนเริ่ม: คัดลอกโฟลเดอร์นี้ทั้งโฟลเดอร์ไปไว้ใน repo ที่ `botask/` และคัดลอก `cursor-rules/botask.mdc` ไปไว้ที่ `.cursor/rules/botask.mdc`

## เฟส 1
> อ่าน `botask/SPEC.md` ทั้งหมด แล้วทำ **เฟส 1** ให้ผมบน Windows เครื่องนี้ บอกผมทุกครั้งที่ต้องล็อกอินหรือใส่ key เอง เมื่อเสร็จแล้วให้รัน `bun test` บันทึกผลเป็น baseline และสรุปว่าผ่านเกณฑ์ข้อไหนบ้าง

## เฟส 2
> ทำ **เฟส 2** ใน `botask/SPEC.md` คือตัดบริการของ CopilotKit ที่ไม่จำเป็นออก ห้ามแตะการตรวจใบอนุญาตของ Intelligence ซ่อน UI ด้วย skin หรือ flag ห้ามลบ route เมื่อเสร็จแล้วให้แสดงผลจาก `rg "copilotkit\.(ai|com)" app/src desktop/src` ให้ผมดู

## เฟส 3
> ทำ **เฟส 3** ตั้งค่าให้ใช้ Ollama ในเครื่องเป็นค่าเริ่มต้น (`qwen3:14b`) และเปิดตัวเลือกล็อกอินด้วยบัญชี Claude Pro/Max ผ่าน `agent-claude-sdk` ทดสอบให้บอทเปิดเว็บได้จริง

## เฟส 3.5
> ทำ **เฟส 3.5** ตัวอ่านภาพสำรอง ก่อนแก้โค้ด ให้เสนอจุดที่จะแก้ใน core ให้ผมอนุมัติก่อน แล้วทำตาม `botask/design/SettingsVision.dc.html`

## เฟส 4 (ทำทีละกลุ่มหน้า)
> ทำ **เฟส 4.1–4.2** สร้าง skin `botask` และ token สีตามตาราง แล้วรัน `bun run tokens:generate` และ `bun test`

> ทำหน้า Home และ HomeNoModel ตาม `botask/design/Main.dc.html` และ `HomeNoModel.dc.html`

> ทำหน้าแชตตาม `Chat.dc.html`, `ChatPopup.dc.html` และ `ChatFiles.dc.html` เอา computer pane ด้านข้างออก ใช้ป๊อปอัพเมื่อมี `help_requested` และให้การปิดป๊อปอัพนับเป็น `control_released`

> ทำหน้าห้องรวมบอทตาม `TeamRoom.dc.html`

> ทำหน้า Bots, Routines, Connections, Skills, Approvals และ Activity ตามไฟล์ดีไซน์ที่ชื่อตรงกัน

> ทำหน้า Settings ทั้งหมดและ Onboarding ตามไฟล์ `Settings*.dc.html` และ `Onboarding*.dc.html` หน้า Model ต้องมีตัวเลือกล็อกอินด้วยบัญชี Claude และ xAI ด้วย

## เฟส 5
> ทำ **เฟส 5** เปลี่ยนแบรนด์แอป Tauri ตั้ง updater ให้ชี้ไปที่ GitHub Releases ของผม แล้ว build ไฟล์ `.exe`

## เฟส 6
> ทำ **เฟส 6** โหมด RDP ในตัว ทำ `rdp-bridge` เป็น MCP server แยก ก่อนเริ่ม ให้เสนอวิธีเก็บรหัสผ่านและจุดที่ต้องแก้ใน skin ให้ผมอนุมัติก่อน แล้วทำตาม `botask/design/RdpAdd.dc.html` และ `RdpSession.dc.html`
