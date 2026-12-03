import { ReactNode, useEffect, useState } from "react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Star, Trash2, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { Bot, botApi, errMsg, Memory, Mode, providersApi, ProviderStatus, QueueJob, ToolInfo, toolApi } from "../lib/api";
import { useApp } from "../lib/store";
import { Avatar } from "../components/Avatar";
import { COLORS } from "../components/NewBotDialog";

type Preset = "default" | "ask" | "auto" | "off";

const GROUP_ROWS: { id: string; label: string; hint: string; presets: [Preset, string][] }[] = [
  { id: "browser", label: "เบราว์เซอร์", hint: "Chrome โปรไฟล์บอท · แยกจากของคุณ", presets: [["default", "อ่านเอง · ถามก่อนส่ง/โพสต์"], ["ask", "ถามทุกครั้ง"], ["auto", "ทำได้เลย (ยกเว้นส่ง/โพสต์)"], ["off", "ปิด"]] },
  { id: "files", label: "ไฟล์", hint: "เฉพาะโฟลเดอร์ที่อนุญาตในตั้งค่า", presets: [["default", "อ่านเอง · ถามก่อนเขียน"], ["ask", "ถามทุกครั้ง"], ["auto", "เขียนได้เลย"], ["off", "ปิด"]] },
  { id: "docs", label: "สร้างเอกสาร", hint: "docx, xlsx, csv, pdf และเปิดด้วยแอปในเครื่อง", presets: [["default", "ถามก่อนสร้าง"], ["auto", "สร้างได้เลย"], ["off", "ปิด"]] },
  { id: "code", label: "เครื่องมือโค้ด", hint: "ค้นไฟล์ (glob, grep) · เคารพ .gitignore", presets: [["default", "อ่านเอง"], ["ask", "ถามทุกครั้ง"], ["off", "ปิด"]] },
  { id: "terminal", label: "Terminal (PowerShell)", hint: "รันคำสั่งบนเครื่องนี้ · มี deny list", presets: [["default", "ถามทุกครั้ง"], ["auto", "ทำได้เลย"], ["off", "ปิด"]] },
  { id: "desktop", label: "แอปบนเดสก์ท็อป", hint: "ผ่าน UI Automation · OCR สำรอง", presets: [["off", "ปิด"], ["default", "ถามทุกครั้ง"]] },
  { id: "mcp", label: "ปลั๊กอิน MCP", hint: "เครื่องมือจากเซิร์ฟเวอร์ในหน้า Connect · ถามก่อนทุกครั้งเป็นค่าเริ่มต้น", presets: [["off", "ปิด"], ["default", "ถามทุกครั้ง"], ["auto", "ทำได้เลย"]] },
  { id: "rdp", label: "RDP", hint: "เครื่องปลายทางใน Connect · รันคำสั่งถามทุกครั้ง (external)", presets: [["off", "ปิด"], ["default", "ถามก่อนเชื่อม · รันคำสั่งถามเสมอ"]] },
];

function currentPreset(bot: Bot, group: string, tools: ToolInfo[]): Preset {
  if (!bot.tools.includes(group)) return "off";
  const ts = tools.filter((t) => t.group === group);
  const modes = ts.map((t) => bot.perms[t.name]).filter(Boolean);
  if (!modes.length) return "default";
  if (ts.every((t) => bot.perms[t.name] === "ask")) return "ask";
  if (ts.filter((t) => t.risk !== "external").every((t) => bot.perms[t.name] === "auto")) return "auto";
  return "default";
}

function applyPreset(bot: Bot, group: string, preset: Preset, tools: ToolInfo[]): Bot {
  const perms = { ...bot.perms };
  const ts = tools.filter((t) => t.group === group);
  ts.forEach((t) => delete perms[t.name]);
  let groups = bot.tools.filter((g) => g !== group);
  if (preset !== "off") groups = [...groups, group];
  if (preset === "ask") ts.forEach((t) => (perms[t.name] = "ask"));
  if (preset === "auto") ts.filter((t) => t.risk !== "external").forEach((t) => (perms[t.name] = "auto"));
  return { ...bot, perms, tools: groups };
}

export default function BotDetails({ botId, routines }: { botId: string; routines?: ReactNode }) {
  const { refresh, toast, openBot, settings } = useApp();
  const [bot, setBot] = useState<Bot | null>(null);
  const [tools, setTools] = useState<ToolInfo[]>([]);
  const [role, setRole] = useState("");
  const [domain, setDomain] = useState("");
  const [editing, setEditing] = useState(false);
  const [cursorStatus, setCursorStatus] = useState<ProviderStatus | null>(null);
  const [cursorBusy, setCursorBusy] = useState(false);
  const [confirmDel, setConfirmDel] = useState(false);
  const [memories, setMemories] = useState<Memory[]>([]);
  const [queue, setQueue] = useState<QueueJob[]>([]);

  async function loadMemories(id: string) {
    try {
      setMemories(await botApi.memories(id));
    } catch {
      setMemories([]);
    }
  }

  async function loadQueue(id: string) {
    try {
      setQueue(await botApi.queue(id));
    } catch {
      setQueue([]);
    }
  }

  useEffect(() => {
    botApi.get(botId).then((b) => {
      setBot(b);
      setRole(b.role);
    });
    toolApi.list().then(setTools);
    loadMemories(botId);
    loadQueue(botId);
    providersApi.status().then((s) => setCursorStatus(s.cursor)).catch(() => setCursorStatus(null));
    const sub = listen<string>("queue-changed", (e) => {
      if (e.payload === botId) loadQueue(botId);
    });
    return () => {
      sub.then((u) => u());
    };
  }, [botId]);

  async function setupCursor() {
    setCursorBusy(true);
    try {
      const r = await providersApi.loginCursor();
      setCursorStatus(r.status);
      toast(r.detail);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setCursorBusy(false);
    }
  }

  async function persist(next: Bot) {
    try {
      const saved = await botApi.save(next);
      setBot(saved);
      refresh();
    } catch (e) {
      toast(errMsg(e));
    }
  }

  if (!bot) return null;

  async function share() {
    if (!bot) return;
    const path = await saveDialog({ defaultPath: `${bot.name}.botask.json`, filters: [{ name: "BotAsk bot", extensions: ["json"] }] });
    if (!path) return;
    try {
      await botApi.exportTo(bot.id, path);
      toast("บันทึกไฟล์บอทแล้ว — ส่งไฟล์นี้ให้ทีม แล้วให้เขา \"นำเข้าไฟล์บอท\" ในหน้าสร้างบอท");
    } catch (e) {
      toast(errMsg(e));
    }
  }

  return (
    <div className="page">
      <div className="page-inner" style={{ maxWidth: 760 }}>
        <button className="back-link" onClick={() => openBot(bot.id)}>
          ← กลับไปที่แชท
        </button>

        <div className="row wrap" style={{ gap: 16 }}>
          <Avatar bot={bot} size={56} />
          {editing ? (
            <div className="col grow" style={{ gap: 8 }}>
              <label className="sr-only" htmlFor="bd-name">
                ชื่อบอท
              </label>
              <input id="bd-name" className="input" value={bot.name} onChange={(e) => setBot({ ...bot, name: e.target.value })} />
              <label className="sr-only" htmlFor="bd-desc">
                คำอธิบาย
              </label>
              <input id="bd-desc" className="input" placeholder="คำอธิบายสั้นๆ" value={bot.description} onChange={(e) => setBot({ ...bot, description: e.target.value })} />
              <div className="row" style={{ gap: 8 }}>
                {COLORS.map((c) => (
                  <button key={c.id} className="color-dot" aria-label={c.label} aria-pressed={bot.color === c.id} style={{ background: c.bg }} onClick={() => setBot({ ...bot, color: c.id })} />
                ))}
                <button
                  className="btn sm primary spacer"
                  onClick={() => {
                    setEditing(false);
                    persist(bot);
                  }}
                >
                  บันทึก
                </button>
              </div>
            </div>
          ) : (
            <div className="col grow">
              <h1 className="row" style={{ gap: 8 }}>
                {bot.name}
                {bot.isMain && <Star size={16} fill="#F5B83D" color="#F5B83D" role="img" aria-label="บอทหลัก" />}
              </h1>
              <span className="dim" style={{ fontSize: 13 }}>
                {bot.description || "ยังไม่มีคำอธิบาย"}{" "}
                <button className="link-btn" onClick={() => setEditing(true)}>
                  แก้ไข
                </button>
              </span>
            </div>
          )}
          <button className="btn" onClick={share}>
            แชร์ให้ทีม
          </button>
        </div>

        <section className="section" style={{ gap: 8 }}>
          <label htmlFor="role" style={{ fontSize: 15, fontWeight: 600 }}>
            บทบาทและคำสั่ง
          </label>
          <textarea id="role" className="textarea" rows={6} value={role} placeholder="อธิบายหน้าที่ของบอท โทนการตอบลูกค้า และสิ่งที่ห้ามทำ" onChange={(e) => setRole(e.target.value)} />
          {role !== bot.role && (
            <button className="btn sm primary" style={{ alignSelf: "flex-end" }} onClick={() => persist({ ...bot, role })}>
              บันทึกคำสั่ง
            </button>
          )}
          <div className="row wrap" style={{ gap: 12, paddingTop: 6, alignItems: "center" }}>
            <label htmlFor="bd-provider" className="small dim">
              Provider
            </label>
            <select
              id="bd-provider"
              className="select"
              style={{ width: "auto", minHeight: 38 }}
              value={bot.provider || "gateway"}
              onChange={(e) => persist({ ...bot, provider: e.target.value })}
            >
              <option value="gateway">Gateway องค์กร (LiteLLM)</option>
              <option value="cursor">Cursor Agent (ACP)</option>
              <option value="claude">Claude Code (CLI)</option>
            </select>
            <label htmlFor="bd-model" className="small dim">
              โมเดลหลัก
            </label>
            {(bot.provider || "gateway") === "gateway" ? (
              <select id="bd-model" className="select" style={{ width: "auto", minHeight: 38 }} value={bot.model} onChange={(e) => persist({ ...bot, model: e.target.value })}>
                <option value="">ค่าเริ่มต้น ({settings.defaultModel})</option>
                {settings.models
                  .filter((m) => m.id !== settings.defaultModel)
                  .map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name || m.id}
                    </option>
                  ))}
              </select>
            ) : (
              <input
                id="bd-model"
                className="input"
                style={{ width: 220, minHeight: 38 }}
                placeholder={bot.provider === "cursor" ? "เช่นว่าง = default ของ Cursor" : "เช่นว่าง = default ของ Claude"}
                value={bot.model}
                onChange={(e) => persist({ ...bot, model: e.target.value })}
              />
            )}
            {(bot.provider || "gateway") === "gateway" && (
              <>
                <label htmlFor="bd-fallback" className="small dim">
                  โมเดลสำรอง
                </label>
                <select
                  id="bd-fallback"
                  className="select"
                  style={{ width: "auto", minHeight: 38 }}
                  value={bot.fallbackModel || ""}
                  onChange={(e) => persist({ ...bot, fallbackModel: e.target.value })}
                >
                  <option value="">ไม่สลับอัตโนมัติ</option>
                  {settings.models
                    .filter((m) => m.id !== (bot.model || settings.defaultModel))
                    .map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.name || m.id}
                      </option>
                    ))}
                </select>
                <span className="small dim">เมื่อหลักล่มหรือโดน 429 นาน จะสลับอัตโนมัติ (gateway เดิม)</span>
              </>
            )}
            {(bot.provider || "gateway") !== "gateway" && (
              <span className="small dim">ใช้ CLI ของผู้ให้บริการ · เครื่องมืออยู่ฝั่ง CLI (ไม่ผ่าน approval ของ BotAsk)</span>
            )}
          </div>
          {(bot.provider || "gateway") === "cursor" && (
            <div className="col" style={{ gap: 8, paddingTop: 8 }}>
              <span className="small dim">
                {cursorStatus?.found
                  ? `Cursor CLI: ${cursorStatus.path || "พบแล้ว"}`
                  : "ยังไม่มี Cursor CLI ในเครื่อง — ติดตั้งและล็อกอินแบบ OpenBot ก่อนใช้งาน"}
              </span>
              <button className="btn sm primary" style={{ alignSelf: "flex-start" }} disabled={cursorBusy} onClick={setupCursor}>
                {cursorBusy ? "กำลังติดตั้ง / เข้าสู่ระบบ…" : cursorStatus?.found ? "เข้าสู่ระบบ Cursor" : "ติดตั้งและเข้าสู่ระบบ Cursor"}
              </button>
            </div>
          )}
        </section>

        <section className="section" style={{ gap: 4 }}>
          <h2 style={{ marginBottom: 8 }}>สิทธิ์การใช้เครื่องมือ</h2>
          {GROUP_ROWS.map((g) => (
            <div key={g.id} className="divider-row">
              <div className="col" style={{ flex: "1 1 260px" }}>
                <span>{g.label}</span>
                <span className="small dim">{g.hint}</span>
              </div>
              <label htmlFor={`p-${g.id}`} className="sr-only">
                สิทธิ์{g.label}
              </label>
              <select
                id={`p-${g.id}`}
                className="select"
                style={{ width: "auto", minHeight: 38 }}
                value={currentPreset(bot, g.id, tools)}
                onChange={(e) => persist(applyPreset(bot, g.id, e.target.value as Preset, tools))}
              >
                {g.presets.map(([v, l]) => (
                  <option key={v} value={v}>
                    {l}
                  </option>
                ))}
              </select>
            </div>
          ))}
          <div className="divider-row" style={{ alignItems: "flex-start" }}>
            <div className="col" style={{ flex: "1 1 260px", gap: 8 }}>
              <span>โดเมนที่อนุญาต</span>
              <span className="small dim">เว็บนอกรายการนี้ (และนอกหน้า Connect) ต้องขออนุมัติก่อนเปิด</span>
              <div className="row wrap" style={{ gap: 6 }}>
                {bot.domains.map((d) => (
                  <span key={d} className="attach-chip">
                    {d}
                    <button className="icon-btn" style={{ width: 22, height: 22 }} aria-label={`ลบโดเมน ${d}`} onClick={() => persist({ ...bot, domains: bot.domains.filter((x) => x !== d) })}>
                      <X size={12} />
                    </button>
                  </span>
                ))}
              </div>
              <form
                className="row"
                onSubmit={(e) => {
                  e.preventDefault();
                  const d = domain.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/\/.*$/, "");
                  if (!d) return;
                  persist({ ...bot, domains: Array.from(new Set([...bot.domains, d])) });
                  setDomain("");
                }}
              >
                <label htmlFor="bd-domain" className="sr-only">
                  เพิ่มโดเมน
                </label>
                <input id="bd-domain" className="input mono" style={{ maxWidth: 280, minHeight: 38 }} placeholder="example.com" value={domain} onChange={(e) => setDomain(e.target.value)} />
                <button className="btn sm" type="submit">
                  + เพิ่ม
                </button>
              </form>
            </div>
          </div>
          <details style={{ paddingTop: 8 }}>
            <summary className="small dim" style={{ cursor: "pointer", minHeight: 32 }}>
              ตั้งรายเครื่องมือ (ขั้นสูง)
            </summary>
            <div className="col" style={{ gap: 2, paddingTop: 8 }}>
              {tools
                .filter((t) => t.group !== "core" && bot.tools.includes(t.group))
                .map((t) => {
                  const def: Mode = t.group === "desktop" ? "ask" : t.risk === "read" ? "auto" : "ask";
                  const v = bot.perms[t.name] ?? def;
                  return (
                    <div key={t.name} className="row" style={{ gap: 10, padding: "4px 0" }}>
                      <span className="mono grow">{t.name}</span>
                      <span className="small dim">{t.risk === "read" ? "อ่าน" : t.risk === "write" ? "เขียน" : "ส่งออก (ถามเสมอ)"}</span>
                      <label className="sr-only" htmlFor={`t-${t.name}`}>
                        สิทธิ์ {t.name}
                      </label>
                      <select
                        id={`t-${t.name}`}
                        className="select"
                        style={{ width: 120, minHeight: 36 }}
                        value={v}
                        onChange={(e) => persist({ ...bot, perms: { ...bot.perms, [t.name]: e.target.value as Mode } })}
                      >
                        <option value="auto">auto</option>
                        <option value="ask">ask</option>
                        <option value="deny">deny</option>
                      </select>
                    </div>
                  );
                })}
            </div>
          </details>
        </section>

        <section className="section" style={{ gap: 8 }}>
          <h2 style={{ marginBottom: 4 }}>คิวงาน</h2>
          <span className="small dim">งานที่เข้าคิวตอนบอทกำลังทำงาน · จัดลำดับหรือยกเลิกได้</span>
          {queue.length === 0 ? (
            <div className="empty" style={{ padding: "12px 0" }}>
              ไม่มีงานในคิว
            </div>
          ) : (
            queue.map((j, i) => (
              <div key={j.id} className="divider-row" style={{ gap: 10 }}>
                <span className="mono small dim">{i + 1}</span>
                <div className="col grow" style={{ gap: 2, minWidth: 0 }}>
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{j.payload?.text || "(ไม่มีข้อความ)"}</span>
                  <span className="small dim">{j.kind === "ask_bot" ? "จากบอทอื่น" : "จากคุณ"} · {new Date(j.createdAt).toLocaleString("th-TH")}</span>
                </div>
                <button
                  className="btn sm quiet"
                  disabled={i === 0}
                  aria-label="เลื่อนขึ้น"
                  onClick={async () => {
                    const ids = queue.map((x) => x.id);
                    [ids[i - 1], ids[i]] = [ids[i], ids[i - 1]];
                    try {
                      await botApi.reorderQueue(bot.id, ids);
                      await loadQueue(bot.id);
                    } catch (e) {
                      toast(errMsg(e));
                    }
                  }}
                >
                  ↑
                </button>
                <button
                  className="btn sm quiet"
                  disabled={i >= queue.length - 1}
                  aria-label="เลื่อนลง"
                  onClick={async () => {
                    const ids = queue.map((x) => x.id);
                    [ids[i], ids[i + 1]] = [ids[i + 1], ids[i]];
                    try {
                      await botApi.reorderQueue(bot.id, ids);
                      await loadQueue(bot.id);
                    } catch (e) {
                      toast(errMsg(e));
                    }
                  }}
                >
                  ↓
                </button>
                <button
                  className="icon-btn"
                  aria-label="ยกเลิกงานในคิว"
                  onClick={async () => {
                    try {
                      await botApi.cancelQueueJob(bot.id, j.id);
                      await loadQueue(bot.id);
                    } catch (e) {
                      toast(errMsg(e));
                    }
                  }}
                >
                  <X size={14} />
                </button>
              </div>
            ))
          )}
        </section>

        <section className="section" style={{ gap: 8 }}>
          <h2 style={{ marginBottom: 4 }}>ความจำของบอท</h2>
          <span className="small dim">ใช้ร่วมกันทุกแชทของบอทนี้ · บอทบันทึกด้วย memory_save · คุณลบได้ที่นี่</span>
          {memories.length === 0 ? (
            <div className="empty" style={{ padding: "16px 0" }}>
              ยังไม่มีความจำ
            </div>
          ) : (
            memories.map((m) => (
              <div key={m.id} className="divider-row" style={{ alignItems: "flex-start", gap: 12 }}>
                <div className="col grow" style={{ gap: 4, minWidth: 0 }}>
                  <span style={{ fontWeight: 500 }}>{m.title || "ไม่มีหัวข้อ"}</span>
                  <span className="small dim" style={{ whiteSpace: "pre-wrap" }}>
                    {m.body.length > 280 ? `${m.body.slice(0, 280)}…` : m.body}
                  </span>
                  <span className="small dim mono">{new Date(m.updatedAt).toLocaleString("th-TH")}</span>
                </div>
                <button
                  className="icon-btn"
                  aria-label={`ลบความจำ ${m.title || m.id}`}
                  onClick={async () => {
                    try {
                      await botApi.deleteMemory(bot.id, m.id);
                      await loadMemories(bot.id);
                    } catch (e) {
                      toast(errMsg(e));
                    }
                  }}
                >
                  <Trash2 size={14} />
                </button>
              </div>
            ))
          )}
        </section>

        {routines}

        <div className="row wrap" style={{ gap: 10 }}>
          {!bot.isMain && (
            <button
              className="btn sm"
              onClick={async () => {
                await botApi.setMain(bot.id);
                setBot({ ...bot, isMain: true });
                refresh();
              }}
            >
              <Star size={14} aria-hidden="true" /> ตั้งเป็นบอทหลัก
            </button>
          )}
          {!bot.isMain && (
            <button
              className="btn sm danger"
              onClick={async () => {
                if (!confirmDel) {
                  setConfirmDel(true);
                  return;
                }
                try {
                  await botApi.remove(bot.id);
                  await refresh();
                  const main = (await botApi.list()).find((b) => b.isMain);
                  if (main) openBot(main.id);
                } catch (e) {
                  toast(errMsg(e));
                }
              }}
            >
              <Trash2 size={14} aria-hidden="true" /> {confirmDel ? "กดอีกครั้งเพื่อยืนยันการลบ (แชทของบอทนี้ยังอยู่)" : "ลบบอทนี้"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
