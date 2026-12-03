import { useCallback, useEffect, useState } from "react";
import { Loader2, Plug, Trash2, X } from "lucide-react";
import { errMsg, mcpApi, McpServer } from "../lib/api";
import { useApp } from "../lib/store";

/** Connect › ปลั๊กอิน MCP (stdio ในเครื่อง · HTTP เมื่อโดเมนอยู่ใน allowlist) */
export function McpPlugins() {
  const { toast, settings, setSettings } = useApp();
  const [rows, setRows] = useState<McpServer[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [testing, setTesting] = useState<string | null>(null);
  const [allowDraft, setAllowDraft] = useState(settings.mcpHttpAllowlist?.join(", ") ?? "");
  const [form, setForm] = useState({
    name: "",
    transport: "stdio" as "stdio" | "http",
    command: "",
    args: "",
    cwd: "",
    url: "",
    envKey: "",
    envVal: "",
  });

  const load = useCallback(() => mcpApi.list().then(setRows).catch((e) => toast(errMsg(e))), [toast]);
  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    setAllowDraft(settings.mcpHttpAllowlist?.join(", ") ?? "");
  }, [settings.mcpHttpAllowlist]);

  const saveAllow = async () => {
    try {
      const domains = allowDraft
        .split(/[,\s]+/)
        .map((d) => d.trim().toLowerCase())
        .filter(Boolean);
      const s = await mcpApi.setHttpAllowlist(domains);
      setSettings(s);
      toast(domains.length ? "บันทึก allowlist MCP HTTP แล้ว" : "ปิด MCP HTTP แล้ว (allowlist ว่าง)");
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const create = async () => {
    try {
      const args = form.args
        .split(/\s+/)
        .map((a) => a.trim())
        .filter(Boolean);
      const secrets: Record<string, string> = {};
      const envKeys: string[] = [];
      if (form.envKey.trim() && form.envVal) {
        envKeys.push(form.envKey.trim());
        secrets[form.envKey.trim()] = form.envVal;
      }
      await mcpApi.save(
        {
          id: "",
          name: form.name.trim(),
          enabled: true,
          transport: form.transport,
          command: form.command.trim(),
          args,
          cwd: form.cwd.trim(),
          envKeys,
          url: form.url.trim(),
          toolCache: [],
          createdAt: 0,
        },
        Object.keys(secrets).length ? secrets : undefined,
      );
      setAdding(false);
      setForm({ name: "", transport: "stdio", command: "", args: "", cwd: "", url: "", envKey: "", envVal: "" });
      toast("เพิ่มปลั๊กอินแล้ว — กดทดสอบเพื่อดึงรายการเครื่องมือ");
      load();
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const test = async (id: string) => {
    setTesting(id);
    try {
      const r = await mcpApi.test(id);
      toast(`เชื่อมต่อได้ · พบเครื่องมือ ${r.tools.length} ตัว`);
      load();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setTesting(null);
    }
  };

  return (
    <section className="section" style={{ gap: 4 }}>
      <div className="row wrap" style={{ justifyContent: "space-between", gap: 12, paddingBottom: 8 }}>
        <div className="col">
          <h2>ปลั๊กอิน (MCP)</h2>
          <span className="small dim">stdio รันในเครื่อง · HTTP ระยะไกลปิดเป็นค่าเริ่มต้น (นอก gateway) — เปิดเมื่อใส่โดเมนด้านล่าง</span>
        </div>
        <button className="btn primary" onClick={() => setAdding(true)}>
          + เพิ่มปลั๊กอิน
        </button>
      </div>

      <div className="col" style={{ gap: 8, padding: "8px 0 12px", borderTop: "1px solid var(--line-soft)" }}>
        <span style={{ fontWeight: 500 }}>Allowlist MCP HTTP</span>
        <span className="small dim">โดเมนที่อนุญาตให้บอทต่อ MCP แบบ HTTP (คั่นด้วยจุลภาค) · ว่าง = ห้ามทุกโฮสต์</span>
        <div className="row wrap" style={{ gap: 8 }}>
          <input className="input mono grow" value={allowDraft} onChange={(e) => setAllowDraft(e.target.value)} placeholder="mcp.example.com" aria-label="allowlist MCP HTTP" />
          <button className="btn sm" onClick={saveAllow}>
            บันทึก
          </button>
        </div>
      </div>

      {rows === null && (
        <div className="row dim small" style={{ padding: "12px 0" }}>
          <Loader2 size={14} className="spin" /> กำลังโหลด…
        </div>
      )}
      {rows?.length === 0 && (
        <div className="small dim" style={{ padding: "12px 0", borderTop: "1px solid var(--line-soft)" }}>
          ยังไม่มีปลั๊กอิน — เพิ่มเซิร์ฟเวอร์ MCP แบบ stdio (เช่น npx / uvx) แล้วเปิดกลุ่ม «ปลั๊กอิน MCP» ในหน้ารายละเอียดบอท
        </div>
      )}
      {rows?.map((s) => (
        <div key={s.id} className="row wrap" style={{ gap: 12, padding: "12px 0", borderTop: "1px solid var(--line-soft)", alignItems: "flex-start" }}>
          <Plug size={16} style={{ marginTop: 4, color: s.enabled ? "var(--ok)" : "var(--dim)" }} aria-hidden />
          <div className="col" style={{ flex: "1 1 240px" }}>
            <span style={{ fontWeight: 500 }}>{s.name}</span>
            <span className="mono dim small">
              {s.transport === "stdio" ? `${s.command} ${s.args.join(" ")}`.trim() : s.url}
            </span>
            <span className="small dim">
              {s.toolCache?.length ? `เครื่องมือที่รู้จัก ${s.toolCache.length} ตัว` : "ยังไม่ได้ทดสอบ"}
              {s.envKeys?.length ? ` · secret ${s.envKeys.length} ตัวใน Credential Manager` : ""}
            </span>
          </div>
          <label className="row small" style={{ gap: 6 }}>
            <input
              type="checkbox"
              checked={s.enabled}
              onChange={async (e) => {
                try {
                  await mcpApi.setEnabled(s.id, e.target.checked);
                  load();
                } catch (err) {
                  toast(errMsg(err));
                }
              }}
            />
            เปิดใช้
          </label>
          <button className="btn sm" disabled={testing === s.id} onClick={() => test(s.id)}>
            {testing === s.id ? <Loader2 size={14} className="spin" /> : null} ทดสอบ
          </button>
          <button
            className="icon-btn"
            aria-label={`ลบ ${s.name}`}
            onClick={async () => {
              try {
                await mcpApi.remove(s.id);
                load();
              } catch (e) {
                toast(errMsg(e));
              }
            }}
          >
            <Trash2 size={15} />
          </button>
        </div>
      ))}

      {adding && (
        <div className="overlay" onKeyDown={(e) => e.key === "Escape" && setAdding(false)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="mcp-title" style={{ maxWidth: 520 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="mcp-title" style={{ fontSize: 18 }}>
                เพิ่มปลั๊กอิน MCP
              </h1>
              <button className="icon-btn" aria-label="ปิด" onClick={() => setAdding(false)}>
                <X size={18} />
              </button>
            </div>
            <label className="col" style={{ gap: 4 }}>
              <span className="small dim">ชื่อ</span>
              <input className="input" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} placeholder="Filesystem" />
            </label>
            <label className="col" style={{ gap: 4 }}>
              <span className="small dim">ขนส่ง</span>
              <select className="select" value={form.transport} onChange={(e) => setForm({ ...form, transport: e.target.value as "stdio" | "http" })}>
                <option value="stdio">stdio (ในเครื่อง — แนะนำ)</option>
                <option value="http">HTTP (ต้องอยู่ใน allowlist)</option>
              </select>
            </label>
            {form.transport === "stdio" ? (
              <>
                <label className="col" style={{ gap: 4 }}>
                  <span className="small dim">คำสั่ง</span>
                  <input className="input mono" value={form.command} onChange={(e) => setForm({ ...form, command: e.target.value })} placeholder="npx" />
                </label>
                <label className="col" style={{ gap: 4 }}>
                  <span className="small dim">อาร์กิวเมนต์ (คั่นด้วยช่องว่าง)</span>
                  <input className="input mono" value={form.args} onChange={(e) => setForm({ ...form, args: e.target.value })} placeholder="-y @modelcontextprotocol/server-filesystem C:\\data" />
                </label>
                <label className="col" style={{ gap: 4 }}>
                  <span className="small dim">cwd (ถ้ามี)</span>
                  <input className="input mono" value={form.cwd} onChange={(e) => setForm({ ...form, cwd: e.target.value })} />
                </label>
              </>
            ) : (
              <label className="col" style={{ gap: 4 }}>
                <span className="small dim">URL</span>
                <input className="input mono" value={form.url} onChange={(e) => setForm({ ...form, url: e.target.value })} placeholder="https://mcp.example.com/mcp" />
                <span className="small dim" style={{ color: "var(--wait-title)" }}>
                  คำเตือน: HTTP MCP ออกเน็ตนอก LiteLLM gateway — ใส่โดเมนใน allowlist ก่อน
                </span>
              </label>
            )}
            <div className="col" style={{ gap: 4 }}>
              <span className="small dim">Secret (env) — เก็บใน Credential Manager</span>
              <div className="row" style={{ gap: 8 }}>
                <input className="input mono" style={{ width: 140 }} value={form.envKey} onChange={(e) => setForm({ ...form, envKey: e.target.value })} placeholder="API_KEY" />
                <input className="input mono grow" type="password" value={form.envVal} onChange={(e) => setForm({ ...form, envVal: e.target.value })} placeholder="ค่า (ไม่แสดงใน log)" autoComplete="off" />
              </div>
            </div>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn lg" onClick={() => setAdding(false)}>
                ยกเลิก
              </button>
              <button className="btn primary lg" onClick={create} disabled={!form.name.trim()}>
                บันทึก
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
