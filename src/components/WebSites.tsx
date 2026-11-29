import { useCallback, useEffect, useState } from "react";
import { Loader2, Trash2, X } from "lucide-react";
import { browserApi, errMsg, SiteStatus } from "../lib/api";
import { useApp } from "../lib/store";

/** Connect › "เว็บที่ Chrome ของบอท login ไว้" + the allowlist switch. */
export function WebSites() {
  const { bots, toast, settings, setSettings } = useApp();
  const [sites, setSites] = useState<SiteStatus[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [domains, setDomains] = useState("");
  const [allowed, setAllowed] = useState<string[]>([]);

  const load = useCallback(() => browserApi.sites().then(setSites), []);
  useEffect(() => {
    load();
    const t = window.setInterval(load, 15000);
    return () => window.clearInterval(t);
  }, [load]);

  const run = async (f: () => Promise<unknown>, msg?: string) => {
    try {
      await f();
      if (msg) toast(msg);
      load();
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const botNames = (ids: string[]) => (ids.length ? ids.map((id) => bots.find((b) => b.id === id)?.name ?? "?").join(", ") : "ทุกบอท");

  return (
    <>
      <section className="section" style={{ gap: 4 }}>
        <div className="row wrap" style={{ justifyContent: "space-between", gap: 12, paddingBottom: 8 }}>
          <div className="col">
            <h2>เว็บที่ Chrome ของบอท login ไว้</h2>
            <span className="small dim">โปรไฟล์แยกจาก Chrome ของคุณ · บอทไม่เห็นบัญชีส่วนตัว · ดูแค่ว่ามี cookie หรือหมดอายุ</span>
          </div>
          <button className="btn primary" onClick={() => setAdding(true)}>
            + เพิ่มเว็บ (เปิดเพื่อ login)
          </button>
        </div>
        {sites === null && (
          <div className="row dim small" style={{ padding: "12px 0" }}>
            <Loader2 size={14} className="spin" /> กำลังตรวจ…
          </div>
        )}
        {sites?.length === 0 && <div className="small dim" style={{ padding: "12px 0", borderTop: "1px solid var(--line-soft)" }}>ยังไม่มีเว็บในรายการ</div>}
        {sites?.map((s) => (
          <div key={s.name} className="row wrap" style={{ gap: 12, padding: "12px 0", borderTop: "1px solid var(--line-soft)" }}>
            <span className={`dot ${s.status === "ok" ? "ok" : s.status === "expired" ? "wait" : "off"}`} role="img" aria-label={s.status === "ok" ? "ใช้ได้" : s.status === "expired" ? "หมดอายุ" : "ยังไม่ login"} />
            <div className="col" style={{ flex: "1 1 240px" }}>
              <span style={{ color: s.status === "none" ? "var(--text-2)" : undefined }}>{s.name}</span>
              <span className="mono dim">{s.domains.join(" · ")}</span>
            </div>
            <span className="small" style={{ color: s.status === "expired" ? "var(--wait-title)" : "var(--dim)" }}>
              {s.status === "ok" ? `ใช้ได้ · ${botNames(s.bots)}` : s.status === "expired" ? "session หมดอายุ" : "ยังไม่ login"}
            </span>
            {s.status === "ok" && (
              <button className="btn sm quiet" style={{ minHeight: 34 }} onClick={() => run(() => browserApi.logout(s.name), `ออกจากระบบ ${s.name} แล้ว`)}>
                ออกจากระบบ
              </button>
            )}
            {s.status === "expired" && (
              <button className="btn sm primary" style={{ minHeight: 34 }} onClick={() => run(() => browserApi.openLogin(s.name))}>
                login ใหม่
              </button>
            )}
            {s.status === "none" && (
              <button className="btn sm" style={{ minHeight: 34 }} onClick={() => run(() => browserApi.openLogin(s.name))}>
                เปิดเพื่อ login
              </button>
            )}
            <button className="icon-btn" aria-label={`ลบ ${s.name} ออกจากรายการ`} onClick={() => run(() => browserApi.removeSite(s.name))}>
              <Trash2 size={15} />
            </button>
          </div>
        ))}
      </section>

      <section className="section" style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 16 }}>
        <div className="col" style={{ flex: "1 1 400px" }}>
          <label htmlFor="allowlist" style={{ fontWeight: 500 }}>
            บอทเข้าได้เฉพาะเว็บในรายการนี้
          </label>
          <span className="small dim">เว็บอื่นต้องขออนุมัติก่อนทุกครั้ง · ตั้งโดเมนรายบอทได้ในหน้ารายละเอียดบอท</span>
        </div>
        <input
          id="allowlist"
          type="checkbox"
          role="switch"
          className="switch"
          checked={settings.webAllowlistOnly}
          onChange={(e) => browserApi.setAllowlistOnly(e.target.checked).then(setSettings).catch((x) => toast(errMsg(x)))}
        />
      </section>

      {adding && (
        <div className="overlay" onKeyDown={(e) => e.key === "Escape" && setAdding(false)}>
          <form
            className="dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="ws-title"
            style={{ maxWidth: 520 }}
            onSubmit={(e) => {
              e.preventDefault();
              run(
                () => browserApi.addSite(name, domains.split(/[\s,]+/).filter(Boolean), allowed),
                "เปิดหน้าเว็บใน Chrome ของบอทแล้ว — login ให้เรียบร้อย แล้วกลับมาที่นี่",
              ).then(() => {
                setAdding(false);
                setName("");
                setDomains("");
                setAllowed([]);
              });
            }}
          >
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="ws-title" style={{ fontSize: 18 }}>
                เพิ่มเว็บ
              </h1>
              <button type="button" className="icon-btn" aria-label="ปิด" onClick={() => setAdding(false)}>
                <X size={18} />
              </button>
            </div>
            <div className="field">
              <label htmlFor="ws-name">ชื่อ</label>
              <input id="ws-name" className="input" placeholder="เช่น Facebook (เพจองค์กร)" value={name} onChange={(e) => setName(e.target.value)} />
            </div>
            <div className="field">
              <label htmlFor="ws-domains">โดเมน (คั่นด้วยเว้นวรรคหรือจุลภาค)</label>
              <input id="ws-domains" className="input mono" placeholder="facebook.com" value={domains} onChange={(e) => setDomains(e.target.value)} required />
            </div>
            <fieldset>
              <legend>บอทที่ใช้ได้ (ไม่เลือก = ทุกบอท)</legend>
              <div className="grid-2">
                {bots.map((b) => (
                  <label key={b.id} className="tool-check">
                    <input type="checkbox" className="check" checked={allowed.includes(b.id)} onChange={(e) => setAllowed((a) => (e.target.checked ? [...a, b.id] : a.filter((x) => x !== b.id)))} />
                    {b.name}
                  </label>
                ))}
              </div>
            </fieldset>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button type="button" className="btn lg" onClick={() => setAdding(false)}>
                ยกเลิก
              </button>
              <button type="submit" className="btn primary lg">
                เพิ่มและเปิดเพื่อ login
              </button>
            </div>
          </form>
        </div>
      )}
    </>
  );
}
