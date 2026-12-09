# เชื่อม DocAsk เป็นคลังความรู้ของ BotAsk

DocAsk เก็บเอกสาร + index ในเครื่อง และเปิด MCP บน localhost ให้ Bot ค้น/ถาม/บันทึกความรู้ได้  
BotAsk ยังคุม browser / host-desktop / RDP ของตัวเองตามเดิม

## ขั้นตอน

1. เปิด **DocAsk** → ตั้งค่า › **โปรแกรมอื่น**
   - เปิด “อนุญาตให้โปรแกรมอื่นเข้าถึงความรู้”  
     (DocAsk จะเปิด MCP ที่ `http://127.0.0.1:8790/mcp` ให้อัตโนมัติ — ไม่ต้องรัน `docask-cli serve`)
   - (ถ้าต้องการให้ Bot บันทึก note) เปิด “อนุญาตให้บันทึกความรู้”
2. ใน **BotAsk**: Settings → **Computer** → ส่วน **DocAsk knowledge**
   - BotAsk ค้นหา DocAsk บนเครื่องให้อัตโนมัติ
   - เลือก MCP URL:
     - **This PC (127.0.0.1)** — Bot รันบนเครื่องเดียวกับ DocAsk
     - **Bot in Docker (host gateway)** — `http://host.docker.internal:8790/mcp`
   - เมื่อขึ้นว่าพบ DocAsk → กด **เชื่อมต่อ** (หรือ Copy MCP URL ไปใส่ Connections เอง)
   - ให้สิทธิ์แอป DocAsk กับ Bot ที่ต้องการใต้ Connections
3. Suggested prompt หลังเชื่อม: ถามเรื่องเอกสาร/SOP แล้วให้ Bot เรียก `search_docs` ก่อนตอบ

ทางเลือก: รัน `docask-cli serve` ในโฟลเดอร์ติดตั้ง DocAsk ถ้าต้องการ MCP โดยไม่เปิด GUI

## Tools ที่ Bot ใช้ได้

| Tool | ใช้เมื่อ |
|------|----------|
| `list_services` | ดูว่ามีคลังเอกสารอะไรบ้าง (`shared: true` = ทีม) |
| `search_docs` | ค้นท่อนเอกสาร (แนะนำเป็นหลัก; อ่านได้ทั้ง local และ shared ที่มี index บนเครื่อง) |
| `ask_docs` | ให้ DocAsk ตอบพร้อม citations; ถ้าต้องการ clarify จะได้ `needs_user` + `clarify_question` |
| `answer_clarify` | ส่งคำตอบผู้ใช้ต่อจาก `ask_docs` ที่รอ clarify |
| `save_knowledge` | บันทึก `*.knowledge.md` ลง service **ในเครื่อง** (ต้องเปิดสิทธิ์เขียน; shared ยังเขียนไม่ได้) |
| `draft_knowledge` | ส่งบทสนทนาใน BotAsk ให้ DocAsk ร่าง note ก่อนบันทึก |

Virtual Key อยู่ใน DocAsk เท่านั้น — BotAsk ไม่ส่งและไม่เห็น key

## Smoke checklist

1. DocAsk › โปรแกรมอื่น เปิดสิทธิ์ → `GET http://127.0.0.1:8790/health` ได้ `ready: true`
2. BotAsk › DocAsk knowledge → เชื่อมต่อ → Connections เห็นแอป DocAsk
3. ในแชต Bot: “มี service อะไรบ้าง” → ควรเรียก `list_services`
4. “ค้น SOP เรื่อง …” → ควรเรียก `search_docs` ก่อนสรุป
