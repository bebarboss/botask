import { useCallback, useEffect, useState } from "react";
import { Loader2, Monitor, Trash2, X } from "lucide-react";
import { errMsg, rdpApi, RdpHostRow } from "../lib/api";
import { useApp } from "../lib/store";

/** Connect › เครื่อง RDP (รหัสผ่านใน Credential Manager) */
export function RdpHosts() {
  const { toast } = useApp();
  const [rows, setRows] = useState<RdpHostRow[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [form, setForm] = useState({ host: "", username: "", domain: "", label: "", password: "" });

  const load = useCallback(() => rdpApi.list().then(setRows).catch((e) => toast(errMsg(e))), [toast]);
  useEffect(() => {
    load();
  }, [load]);

  const save = async () => {
    try {
      await rdpApi.save(
        { host: form.host.trim(), username: form.username.trim(), domain: form.domain.trim(), label: form.label.trim() },
        form.password || undefined,
      );
      setAdding(false);
      setForm({ host: "", username: "", domain: "", label: "", password: "" });
      toast("บันทึกโฮสต์ RDP แล้ว");
      load();
    } catch (e) {
      toast(errMsg(e));
    }
  };

  return (
    <section className="section" style={{ gap: 4 }}>
      <div className="row wrap" style={{ justifyContent: "space-between", gap: 12, paddingBottom: 8 }}>
        <div className="col">
          <h2>เครื่อง RDP</h2>
          <span className="small dim">เชื่อมแบบไม่แสดงหน้าจอ · รันคำสั่งผ่าน PowerShell + clipboard · รหัสผ่านอยู่ใน Credential Manager</span>
        </div>
        <button className="btn primary" onClick={() => setAdding(true)}>
          + เพิ่มโฮสต์
        </button>
      </div>
      {rows === null && (
        <div className="row dim small" style={{ padding: "12px 0" }}>
          <Loader2 size={14} className="spin" /> กำลังโหลด…
        </div>
      )}
      {rows?.length === 0 && (
        <div className="small dim" style={{ padding: "12px 0", borderTop: "1px solid var(--line-soft)" }}>
          ยังไม่มีโฮสต์ — เปิดกลุ่ม «RDP» ในหน้ารายละเอียดบอทหลังเพิ่มเครื่อง
        </div>
      )}
      {rows?.map((h) => (
        <div key={`${h.host}|${h.username}`} className="row wrap" style={{ gap: 12, padding: "12px 0", borderTop: "1px solid var(--line-soft)" }}>
          <Monitor size={16} aria-hidden style={{ color: "var(--dim)" }} />
          <div className="col" style={{ flex: "1 1 240px" }}>
            <span style={{ fontWeight: 500 }}>{h.label || h.host}</span>
            <span className="mono dim small">
              {h.domain ? `${h.domain}\\` : ""}
              {h.username}@{h.host}
            </span>
            <span className="small dim">{h.hasPassword ? `มีรหัสผ่าน · ••••${h.passwordLast4 ?? ""}` : "ยังไม่มีรหัสผ่าน"}</span>
          </div>
          <button
            className="icon-btn"
            aria-label={`ลบ ${h.host}`}
            onClick={async () => {
              try {
                await rdpApi.remove(h.host, h.username);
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
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="rdp-title" style={{ maxWidth: 480 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="rdp-title" style={{ fontSize: 18 }}>
                เพิ่มโฮสต์ RDP
              </h1>
              <button className="icon-btn" aria-label="ปิด" onClick={() => setAdding(false)}>
                <X size={18} />
              </button>
            </div>
            <label className="col" style={{ gap: 4 }}>
              <span className="small dim">ชื่อที่แสดง</span>
              <input className="input" value={form.label} onChange={(e) => setForm({ ...form, label: e.target.value })} placeholder="เซิร์ฟเวอร์บัญชี" />
            </label>
            <label className="col" style={{ gap: 4 }}>
              <span className="small dim">Host</span>
              <input className="input mono" value={form.host} onChange={(e) => setForm({ ...form, host: e.target.value })} placeholder="192.168.1.10" />
            </label>
            <div className="row" style={{ gap: 8 }}>
              <label className="col grow" style={{ gap: 4 }}>
                <span className="small dim">Username</span>
                <input className="input mono" value={form.username} onChange={(e) => setForm({ ...form, username: e.target.value })} />
              </label>
              <label className="col grow" style={{ gap: 4 }}>
                <span className="small dim">Domain (ถ้ามี)</span>
                <input className="input mono" value={form.domain} onChange={(e) => setForm({ ...form, domain: e.target.value })} />
              </label>
            </div>
            <label className="col" style={{ gap: 4 }}>
              <span className="small dim">รหัสผ่าน</span>
              <input className="input mono" type="password" value={form.password} onChange={(e) => setForm({ ...form, password: e.target.value })} autoComplete="off" />
            </label>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn lg" onClick={() => setAdding(false)}>
                ยกเลิก
              </button>
              <button className="btn primary lg" onClick={save} disabled={!form.host.trim() || !form.username.trim()}>
                บันทึก
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
