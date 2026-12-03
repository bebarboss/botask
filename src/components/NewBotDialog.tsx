import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { X } from "lucide-react";
import { Bot, BotColor, botApi, errMsg, Template } from "../lib/api";
import { useApp } from "../lib/store";

export const COLORS: { id: BotColor; label: string; bg: string }[] = [
  { id: "orange", label: "ส้ม", bg: "#3A2E22" },
  { id: "green", label: "เขียว", bg: "#23332D" },
  { id: "purple", label: "ม่วง", bg: "#2D2A3A" },
  { id: "blue", label: "ฟ้า", bg: "#2A3340" },
];

export const TOOL_GROUPS: { id: string; label: string }[] = [
  { id: "browser", label: "เบราว์เซอร์" },
  { id: "docs", label: "สร้างเอกสาร (docx, xlsx, csv, pdf)" },
  { id: "files", label: "อ่านและเขียนไฟล์" },
  { id: "terminal", label: "Terminal (PowerShell)" },
  { id: "code", label: "เครื่องมือโค้ด" },
  { id: "desktop", label: "แอปบนเดสก์ท็อป" },
  { id: "mcp", label: "ปลั๊กอิน MCP" },
  { id: "rdp", label: "RDP (เครื่องปลายทาง)" },
];

/** "สร้างบอทใหม่" dialog: template chips, name + colour, role, tool groups. */
export function NewBotDialog() {
  const { setNewBotOpen, refresh, openBot, toast } = useApp();
  const [templates, setTemplates] = useState<Template[]>([]);
  const [tpl, setTpl] = useState("marketing");
  const [name, setName] = useState("");
  const [color, setColor] = useState<BotColor>("orange");
  const [role, setRole] = useState("");
  const [tools, setTools] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const first = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    botApi.templates().then((t) => {
      setTemplates(t);
      apply(t.find((x) => x.id === "marketing") ?? t[0]);
    });
    first.current?.focus();
  }, []);

  function apply(t?: Template) {
    if (!t) return;
    setTpl(t.id);
    setName(t.name);
    setColor(t.color);
    setRole(t.role);
    setTools(t.tools);
  }

  const close = () => setNewBotOpen(false);

  async function create() {
    setBusy(true);
    try {
      const t = templates.find((x) => x.id === tpl);
      const bot: Bot = {
        id: "",
        name: name.trim(),
        color,
        description: t?.description ?? "",
        role,
        template: tpl,
        isMain: false,
        tools,
        perms: {},
        domains: [],
        model: "",
        fallbackModel: "",
        provider: "gateway",
        createdAt: 0,
      };
      const b = await botApi.save(bot);
      await refresh();
      close();
      openBot(b.id);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function importFile() {
    const path = await open({ filters: [{ name: "BotAsk bot", extensions: ["json"] }] });
    if (!path || Array.isArray(path)) return;
    try {
      const b = await botApi.importFrom(path);
      await refresh();
      close();
      openBot(b.id);
      toast(`นำเข้าบอท ${b.name} แล้ว`);
    } catch (e) {
      toast(errMsg(e));
    }
  }

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && close()} onKeyDown={(e) => e.key === "Escape" && close()}>
      <form
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="nb-title"
        onSubmit={(e) => {
          e.preventDefault();
          create();
        }}
      >
        <div className="row" style={{ justifyContent: "space-between" }}>
          <h1 id="nb-title" style={{ fontSize: 20 }}>
            สร้างบอทใหม่
          </h1>
          <button type="button" className="icon-btn" aria-label="ปิด" onClick={close}>
            <X size={18} />
          </button>
        </div>

        <fieldset>
          <legend>เริ่มจากแม่แบบ</legend>
          <div className="row wrap" style={{ gap: 8 }}>
            {templates.map((t, i) => (
              <button
                type="button"
                key={t.id}
                ref={i === 0 ? first : undefined}
                className={`tpl-chip ${t.id === "blank" ? "dashed" : ""}`}
                aria-pressed={tpl === t.id}
                onClick={() => apply(t)}
              >
                {t.label}
              </button>
            ))}
          </div>
        </fieldset>

        <div className="row wrap" style={{ gap: 16, alignItems: "flex-end" }}>
          <div className="field" style={{ flex: "1 1 260px" }}>
            <label htmlFor="nb-name">ชื่อบอท</label>
            <input id="nb-name" className="input" style={{ fontSize: 14 }} value={name} onChange={(e) => setName(e.target.value)} required maxLength={40} />
          </div>
          <fieldset>
            <legend style={{ paddingBottom: 6 }}>สี</legend>
            <div className="row" style={{ gap: 8 }}>
              {COLORS.map((c) => (
                <button type="button" key={c.id} className="color-dot" aria-label={c.label} aria-pressed={color === c.id} style={{ background: c.bg }} onClick={() => setColor(c.id)} />
              ))}
            </div>
          </fieldset>
        </div>

        <div className="field">
          <label htmlFor="nb-role">บทบาทและคำสั่ง</label>
          <textarea id="nb-role" className="textarea" rows={6} value={role} placeholder="หน้าที่ของบอท โทนการตอบ และสิ่งที่ห้ามทำ" onChange={(e) => setRole(e.target.value)} />
        </div>

        <fieldset>
          <legend>เครื่องมือที่ใช้ได้</legend>
          <div className="grid-2">
            {TOOL_GROUPS.map((g) => (
              <label key={g.id} className="tool-check">
                <input type="checkbox" className="check" checked={tools.includes(g.id)} onChange={(e) => setTools((t) => (e.target.checked ? [...t, g.id] : t.filter((x) => x !== g.id)))} />
                {g.label}
              </label>
            ))}
          </div>
          {tools.includes("desktop") && <span className="small dim">แอปบนเดสก์ท็อปจะถามก่อนทุกครั้ง (ตั้งเพิ่มได้ในหน้ารายละเอียดบอท)</span>}
        </fieldset>

        <div className="row" style={{ justifyContent: "space-between", gap: 10, paddingTop: 4 }}>
          <button type="button" className="link-btn" onClick={importFile}>
            นำเข้าไฟล์บอท…
          </button>
          <div className="row" style={{ gap: 10 }}>
            <button type="button" className="btn lg" onClick={close}>
              ยกเลิก
            </button>
            <button type="submit" className="btn primary lg" disabled={busy || !name.trim()}>
              สร้างบอท
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}
