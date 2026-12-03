import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { Check, CircleAlert, Loader2, X } from "lucide-react";
import {
  api,
  chatApi,
  CursorAuthStatus,
  errMsg,
  KeyInfo,
  KeyStatus,
  LlmLogRow,
  LogRow,
  ocrApi,
  OcrStatus,
  providersApi,
  settingsApi,
  TestReport,
  UpdateInfo,
  UsageStats,
  VisionReport,
} from "../lib/api";
import { OcrDownload } from "../components/OcrOffer";
import { useApp } from "../lib/store";

const SECTIONS: [string, string][] = [
  ["gateway", "Gateway และโมเดล"],
  ["providers", "Cursor / Claude"],
  ["usage", "การใช้ token"],
  ["vision", "การอ่านรูปภาพ"],
  ["security", "ความปลอดภัย"],
  ["startup", "การเริ่มต้นและ tray"],
  ["about", "เกี่ยวกับ"],
];

const CAPS = [100_000, 200_000, 500_000, 1_000_000, 2_000_000, 0];
const BUDGETS = [16_000, 32_000, 48_000, 64_000, 100_000, 0];
const PCTS = [50, 70, 80, 90, 100];
const ROUNDS = [20, 40, 60, 80];
const n = (x: number) => x.toLocaleString("th-TH");

export default function SettingsPage({ section }: { section?: string }) {
  const { settings, setSettings, toast, go, openBot, bots } = useApp();
  const [active, setActive] = useState(section ?? "gateway");
  const refs = useRef<Record<string, HTMLElement | null>>({});

  // gateway
  const [url, setUrl] = useState(settings.gatewayUrl);
  const [key, setKey] = useState("");
  const [keyStatus, setKeyStatus] = useState<KeyStatus>({ hasKey: false });
  const [model, setModel] = useState(settings.defaultModel);
  const [models, setModels] = useState<string[]>(settings.models.map((m) => m.id));
  const [report, setReport] = useState<TestReport | null>(null);
  const [testing, setTesting] = useState(false);
  const [cursorAuth, setCursorAuth] = useState<CursorAuthStatus | null>(null);
  const [cursorBusy, setCursorBusy] = useState(false);
  const [cursorLoginUrl, setCursorLoginUrl] = useState<string | null>(null);
  // usage
  const [usage, setUsage] = useState<UsageStats | null>(null);
  const [budget, setBudget] = useState<KeyInfo | null>(null);
  const [tpm, setTpm] = useState(String(settings.tpmLimit ?? 50_000));
  const [llmLog, setLlmLog] = useState<{ rows: LlmLogRow[]; lastMinute: number } | null>(null);
  // security
  const [folders, setFolders] = useState(settings.allowedFolders);
  const [deny, setDeny] = useState(settings.denyList.join(", "));
  const [logs, setLogs] = useState<LogRow[] | null>(null);
  // about
  const [version, setVersion] = useState("");
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [updating, setUpdating] = useState<string>("");

  useEffect(() => {
    api.keyStatus().then(setKeyStatus);
    settingsApi.usage().then(setUsage);
    api
      .keyBudget()
      .then(setBudget)
      .catch(() => setBudget(null));
    settingsApi.version().then(setVersion);
    providersApi.cursorAuth().then(setCursorAuth).catch(() => setCursorAuth(null));
    api
      .listModels()
      .then((l) => setModels((m) => Array.from(new Set([...m, ...l.ids]))))
      .catch(() => {});
    const u = listen<{ downloaded: number; total?: number; done: boolean }>("update-progress", (e) =>
      setUpdating(e.payload.done ? "กำลังติดตั้ง…" : e.payload.total ? `ดาวน์โหลด ${Math.round((e.payload.downloaded / e.payload.total) * 100)}%` : "กำลังดาวน์โหลด…"),
    );
    const loginUrl = listen<string>("cursor-login-url", (e) => {
      if (e.payload) setCursorLoginUrl(e.payload);
    });
    return () => {
      u.then((f) => f());
      loginUrl.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (section) jump(section);
  }, [section]);

  function jump(id: string) {
    setActive(id);
    refs.current[id]?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  const run = async <T,>(f: () => Promise<T>, msg?: string) => {
    try {
      const r = await f();
      if (msg) toast(msg);
      return r;
    } catch (e) {
      toast(errMsg(e));
      return undefined;
    }
  };

  async function saveGateway() {
    const s1 = await run(() => api.setGatewayUrl(url));
    if (!s1) return;
    if (key.trim()) {
      const k = await run(() => api.setKey(key));
      if (!k) return;
      setKeyStatus(k);
      setKey("");
    }
    const s2 = await run(() => api.setDefaultModel(model), "บันทึกแล้ว");
    if (s2) setSettings(s2);
  }

  async function test() {
    setTesting(true);
    setReport(null);
    await saveGateway();
    const r = await run(() => api.testGateway());
    if (r) {
      setReport(r);
      setSettings(await api.getSettings());
    }
    setTesting(false);
  }

  async function refreshCursorAuth() {
    const s = await run(() => providersApi.cursorAuth());
    if (s) setCursorAuth(s);
    return s;
  }

  async function installCursor() {
    setCursorBusy(true);
    try {
      const r = await providersApi.ensureCursor();
      toast(r.detail);
      await refreshCursorAuth();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setCursorBusy(false);
    }
  }

  async function loginCursor() {
    setCursorBusy(true);
    setCursorLoginUrl(null);
    try {
      const r = await providersApi.loginCursor();
      if (r.verificationUrl) {
        setCursorLoginUrl(r.verificationUrl);
        // Fallback open from UI (Rust also opens; URLs with & need a proper opener).
        try {
          const { openUrl } = await import("@tauri-apps/plugin-opener");
          await openUrl(r.verificationUrl);
        } catch {
          window.open(r.verificationUrl, "_blank", "noopener,noreferrer");
        }
      }
      toast(r.detail);
      await refreshCursorAuth();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setCursorBusy(false);
    }
  }

  async function testCursor() {
    setCursorBusy(true);
    try {
      const s = await providersApi.cursorAuth();
      setCursorAuth(s);
      toast(s.loggedIn ? `เชื่อม Cursor ได้ — ${s.detail}` : s.detail);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setCursorBusy(false);
    }
  }

  const main = bots.find((b) => b.isMain);
  const sec = (id: string) => (el: HTMLElement | null) => {
    refs.current[id] = el;
  };
  const pct = budget?.maxBudget && budget.spend != null ? Math.min(100, (budget.spend / budget.maxBudget) * 100) : null;

  return (
    <div className="shell" style={{ flex: 1 }}>
      <nav className="settings-nav" aria-label="หมวดตั้งค่า">
        {main && (
          <button className="back-link" style={{ padding: "0 8px 20px", minHeight: 0 }} onClick={() => openBot(main.id)}>
            ← กลับไปที่แชท
          </button>
        )}
        {SECTIONS.map(([id, label]) => (
          <button key={id} className={active === id ? "active" : ""} aria-current={active === id ? "true" : undefined} onClick={() => jump(id)}>
            {label}
          </button>
        ))}
      </nav>
      <main className="main" style={{ overflowY: "auto" }}>
        <div className="page" style={{ height: "auto", padding: "32px 24px 56px" }}>
          <div className="page-inner" style={{ maxWidth: 720 }}>
            <h1>ตั้งค่า</h1>

            <section className="section" ref={sec("gateway")}>
              <h2>Gateway และโมเดล</h2>
              <div className="field">
                <label htmlFor="s-gw">Gateway URL</label>
                <input id="s-gw" className="input mono" value={url} onChange={(e) => setUrl(e.target.value)} />
              </div>
              <div className="row wrap" style={{ gap: 12 }}>
                <div className="field" style={{ flex: "1 1 240px" }}>
                  <label htmlFor="s-key">Virtual key</label>
                  <input
                    id="s-key"
                    type="password"
                    autoComplete="off"
                    className="input"
                    value={key}
                    placeholder={keyStatus.hasKey ? `••••${keyStatus.last4 ?? ""} (ใส่ใหม่เพื่อเปลี่ยน)` : "sk-…"}
                    onChange={(e) => setKey(e.target.value)}
                  />
                </div>
                <div className="field" style={{ flex: "1 1 240px" }}>
                  <label htmlFor="s-model">โมเดลเริ่มต้น</label>
                  <input id="s-model" className="input mono" list="s-models" value={model} onChange={(e) => setModel(e.target.value)} />
                  <datalist id="s-models">
                    {models.map((m) => (
                      <option key={m} value={m} />
                    ))}
                  </datalist>
                </div>
              </div>
              <span className="small dim">key เก็บใน Windows Credential Manager เท่านั้น แสดงแค่ 4 ตัวท้าย</span>
              <div className="row wrap" style={{ gap: 12 }}>
                <button className="btn" onClick={test} disabled={testing}>
                  {testing && <Loader2 size={14} className="spin" />} ทดสอบการเชื่อมต่อ
                </button>
                <button className="btn quiet" onClick={saveGateway}>
                  บันทึก
                </button>
                <button
                  className="btn quiet"
                  onClick={() =>
                    run(async () => {
                      const l = await api.importVscodeModels();
                      setModels((m) => Array.from(new Set([...m, ...l.map((x) => x.id)])));
                      setSettings(await api.getSettings());
                    }, "นำเข้าจาก VS Code แล้ว")
                  }
                >
                  นำเข้าจาก VS Code
                </button>
                <span className="small dim">
                  Tool calling: {settings.toolCalling ? "รองรับ" : "ไม่รองรับ"} · Vision: {settings.vision ? "รองรับ" : "ไม่รองรับ"}
                </span>
              </div>
              {report && (
                <div className="col">
                  {report.rows.map((r) => (
                    <div key={r.id} className="test-row">
                      {r.ok ? <Check size={16} color="#3DD68C" aria-label="ผ่าน" /> : <CircleAlert size={16} color="#F5B83D" aria-label="ไม่ผ่าน" />}
                      <span className="grow">{r.label}</span>
                      <span className="small dim">{r.detail}</span>
                    </div>
                  ))}
                </div>
              )}
            </section>

            <section className="section" ref={sec("providers")}>
              <h2>Cursor / Claude</h2>
              <p className="small dim" style={{ margin: 0 }}>
                สำหรับบอทที่เลือก Provider เป็น Cursor Agent — ติดตั้ง CLI แล้วเข้าสู่ระบบในเบราว์เซอร์ (แบบ OpenBot) ไม่ใช้ Virtual key ของ gateway
              </p>
              <div className="card col" style={{ gap: 10, padding: 16 }}>
                <div className="row wrap" style={{ gap: 8, alignItems: "center" }}>
                  {cursorAuth?.loggedIn ? (
                    <Check size={16} color="#3DD68C" aria-label="เข้าสู่ระบบแล้ว" />
                  ) : (
                    <CircleAlert size={16} color="#F5B83D" aria-label="ยังไม่เข้าสู่ระบบ" />
                  )}
                  <span className="grow">
                    {cursorAuth
                      ? cursorAuth.installed
                        ? cursorAuth.loggedIn
                          ? "Cursor: เข้าสู่ระบบแล้ว"
                          : "Cursor: มี CLI แล้ว แต่ยังไม่ได้เข้าสู่ระบบ"
                        : "Cursor: ยังไม่ได้ติดตั้ง CLI"
                      : "Cursor: กำลังตรวจ…"}
                  </span>
                </div>
                <span className="small dim">{cursorAuth?.detail ?? "—"}</span>
                {cursorAuth?.path && <span className="small dim mono">{cursorAuth.path}</span>}
                {cursorLoginUrl && (
                  <div className="col" style={{ gap: 6, padding: 12, background: "var(--panel2, #1a1a1a)", borderRadius: 8 }}>
                    <span className="small">ถ้าเบราว์เซอร์ไม่เปิดเอง — กดลิงก์นี้:</span>
                    <a className="mono small" href={cursorLoginUrl} target="_blank" rel="noreferrer" style={{ wordBreak: "break-all" }}>
                      {cursorLoginUrl}
                    </a>
                    <button
                      className="btn sm primary"
                      style={{ alignSelf: "flex-start" }}
                      onClick={async () => {
                        try {
                          const { openUrl } = await import("@tauri-apps/plugin-opener");
                          await openUrl(cursorLoginUrl);
                        } catch {
                          window.open(cursorLoginUrl, "_blank", "noopener,noreferrer");
                        }
                      }}
                    >
                      เปิดหน้า login Cursor
                    </button>
                  </div>
                )}
                <div className="row wrap" style={{ gap: 8 }}>
                  <button className="btn" disabled={cursorBusy} onClick={installCursor}>
                    {cursorBusy && <Loader2 size={14} className="spin" />} ติดตั้ง CLI
                  </button>
                  <button className="btn primary" disabled={cursorBusy} onClick={loginCursor}>
                    {cursorBusy && <Loader2 size={14} className="spin" />} เข้าสู่ระบบ Cursor
                  </button>
                  <button className="btn quiet" disabled={cursorBusy} onClick={testCursor}>
                    ทดสอบการเชื่อมต่อ
                  </button>
                </div>
              </div>
              <span className="small dim">Claude Code: ติดตั้ง `claude` ในเครื่องแยก · ยังไม่มีตัวช่วยล็อกอินในหน้านี้</span>
            </section>

            <section className="section" ref={sec("usage")}>
              <h2>การใช้ token</h2>
              <div className="grid-3">
                <div className="card col" style={{ gap: 2 }}>
                  <span className="small dim">วันนี้</span>
                  <span className="stat">{usage ? n(usage.today) : "–"}</span>
                </div>
                <div className="card col" style={{ gap: 2 }}>
                  <span className="small dim">เดือนนี้</span>
                  <span className="stat">{usage ? n(usage.month) : "–"}</span>
                </div>
                <div className="card col" style={{ gap: 2 }}>
                  <span className="small dim">บอทที่ใช้มากสุด</span>
                  <span style={{ fontSize: 15, fontWeight: 500 }}>{usage?.topBot ?? "–"}</span>
                  {usage?.topBot && <span className="small dim mono">{n(usage.topBotTokens)}</span>}
                </div>
              </div>
              {budget && pct !== null && (
                <div className="col" style={{ gap: 6 }}>
                  <div className="row small dim" style={{ justifyContent: "space-between" }}>
                    <span>งบของ key (จาก LiteLLM)</span>
                    <span className="mono">
                      ${budget.spend?.toFixed(2)} / ${budget.maxBudget?.toFixed(2)}
                    </span>
                  </div>
                  <div className="bar" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100} aria-label="งบที่ใช้ไป">
                    <div style={{ width: `${pct}%`, background: pct > 90 ? "#FFB4B4" : undefined }} />
                  </div>
                </div>
              )}
              <div className="row wrap" style={{ gap: 12 }}>
                <label htmlFor="s-cap" style={{ flex: "1 1 300px", fontSize: 13 }}>
                  หยุดงานเมื่อใช้ token เกินต่องาน
                </label>
                <select id="s-cap" className="select" style={{ width: "auto", minHeight: 38 }} value={settings.taskTokenCap} onChange={(e) => run(() => settingsApi.setTokenCap(Number(e.target.value))).then((s) => s && setSettings(s))}>
                  {CAPS.map((c) => (
                    <option key={c} value={c}>
                      {c ? `${n(c)} token` : "ไม่จำกัด"}
                    </option>
                  ))}
                </select>
              </div>
              <div className="row wrap" style={{ gap: 12 }}>
                <label htmlFor="s-budget" className="col" style={{ flex: "1 1 300px", fontSize: 13, gap: 2 }}>
                  ความจำระหว่างทำงานต่อรอบ
                  <span className="small dim">ประวัติที่เกินจะถูกย่อเป็นสรุป ยิ่งน้อยงานยาวยิ่งใช้ token น้อย แต่บอทจำรายละเอียดเก่าได้น้อยลง</span>
                </label>
                <select id="s-budget" className="select" style={{ width: "auto", minHeight: 38 }} value={settings.contextBudget ?? 32_000} onChange={(e) => run(() => settingsApi.setContextBudget(Number(e.target.value))).then((s) => s && setSettings(s))}>
                  {BUDGETS.map((b) => (
                    <option key={b} value={b}>
                      {b ? `${n(b)} token` : "เต็มขนาดของโมเดล"}
                    </option>
                  ))}
                </select>
              </div>
              <div className="row wrap" style={{ gap: 12 }}>
                <label htmlFor="s-tpm" className="col" style={{ flex: "1 1 300px", fontSize: 13, gap: 2 }}>
                  ลิมิต token ต่อนาทีของ key
                  <span className="small dim">ตามที่ gateway กำหนดให้ key นี้ (0 = ไม่จำกัด) — แอปจะรอก่อนส่งแทนการโดนปฏิเสธ</span>
                </label>
                <input
                  id="s-tpm"
                  className="input mono"
                  inputMode="numeric"
                  style={{ width: 130 }}
                  value={tpm}
                  onChange={(e) => setTpm(e.target.value.replace(/[^0-9]/g, ""))}
                  onBlur={() => {
                    const v = Number(tpm || 0);
                    if (v !== settings.tpmLimit) run(() => settingsApi.setTpm(v, settings.tpmThresholdPct ?? 90), "บันทึกแล้ว").then((s) => s && setSettings(s));
                  }}
                />
              </div>
              <div className="row wrap" style={{ gap: 12 }}>
                <label htmlFor="s-pct" className="col" style={{ flex: "1 1 300px", fontSize: 13, gap: 2 }}>
                  เริ่มรอเมื่อใช้ถึง
                  <span className="small dim">ของลิมิตต่อนาที (เผื่อที่ให้แอปอื่นที่ใช้ key เดียวกัน)</span>
                </label>
                <select id="s-pct" className="select" style={{ width: "auto", minHeight: 38 }} value={settings.tpmThresholdPct ?? 90} onChange={(e) => run(() => settingsApi.setTpm(settings.tpmLimit ?? 50_000, Number(e.target.value))).then((s) => s && setSettings(s))}>
                  {PCTS.map((p) => (
                    <option key={p} value={p}>
                      {p}%
                    </option>
                  ))}
                </select>
              </div>
              <div className="row wrap" style={{ gap: 12 }}>
                <label htmlFor="s-rounds" className="col" style={{ flex: "1 1 300px", fontSize: 13, gap: 2 }}>
                  จำนวนรอบสูงสุดต่องาน
                  <span className="small dim">ครบแล้วบอทหยุดและกด "ทำต่อ" ได้ (หยุดเองด้วยถ้าเจอ error เดิมซ้ำ 2 ครั้ง)</span>
                </label>
                <select id="s-rounds" className="select" style={{ width: "auto", minHeight: 38 }} value={settings.maxRounds ?? 40} onChange={(e) => run(() => settingsApi.setMaxRounds(Number(e.target.value))).then((s) => s && setSettings(s))}>
                  {ROUNDS.map((r) => (
                    <option key={r} value={r}>
                      {r} รอบ
                    </option>
                  ))}
                </select>
              </div>
              <details
                onToggle={(e) => {
                  if ((e.currentTarget as HTMLDetailsElement).open) settingsApi.llmLog(100).then(setLlmLog).catch(() => {});
                }}
              >
                <summary className="small" style={{ cursor: "pointer" }}>
                  บันทึกคำขอไปยังโมเดล (100 รายการล่าสุด)
                </summary>
                {llmLog && (
                  <div className="col" style={{ gap: 6, marginTop: 8 }}>
                    <span className="small dim">ใช้ไปใน 1 นาทีล่าสุด: {n(llmLog.lastMinute)} token</span>
                    <div style={{ overflowX: "auto" }}>
                      <table className="md-table">
                        <thead>
                          <tr>
                            <th>เวลา</th>
                            <th>ประเภท</th>
                            <th>ประมาณ</th>
                            <th>ใช้จริง (เข้า/ออก)</th>
                            <th>รอ</th>
                            <th>429</th>
                            <th>ผล</th>
                          </tr>
                        </thead>
                        <tbody>
                          {llmLog.rows.map((r, i) => (
                            <tr key={i}>
                              <td className="mono">{new Date(r.ts).toLocaleTimeString("th-TH")}</td>
                              <td>{r.kind}</td>
                              <td className="mono">{n(r.estTokens)}</td>
                              <td className="mono">{r.promptTokens != null ? `${n(r.promptTokens)} / ${n(r.completionTokens ?? 0)}` : "—"}</td>
                              <td className="mono">{r.waitMs ? `${(r.waitMs / 1000).toFixed(1)} วิ` : "—"}</td>
                              <td className="mono">{r.n429 || "—"}</td>
                              <td title={r.error ?? ""}>{r.ok ? "สำเร็จ" : "ไม่สำเร็จ"}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}
              </details>
            </section>

            <section className="section" ref={sec("vision")}>
              <h2>การอ่านรูปภาพ</h2>
              <VisionSection />
            </section>

            <section className="section" ref={sec("security")}>
              <h2>ความปลอดภัย</h2>
              <div className="col" style={{ gap: 8 }}>
                <span className="label">โฟลเดอร์ที่บอทเข้าถึงได้</span>
                {folders.map((f) => (
                  <div key={f} className="file-row" style={{ padding: "4px 4px 4px 12px" }}>
                    <span className="grow" style={{ overflowWrap: "anywhere" }}>
                      {f}
                    </span>
                    <button className="icon-btn" aria-label={`ลบโฟลเดอร์ ${f}`} onClick={() => setFolders((x) => x.filter((y) => y !== f))}>
                      <X size={15} />
                    </button>
                  </div>
                ))}
                <button
                  className="btn sm"
                  style={{ alignSelf: "flex-start" }}
                  onClick={async () => {
                    const d = await open({ directory: true });
                    if (d && !Array.isArray(d)) setFolders((x) => Array.from(new Set([...x, d])));
                  }}
                >
                  + เพิ่มโฟลเดอร์
                </button>
              </div>
              <div className="field">
                <label htmlFor="s-deny">คำสั่งที่ห้ามเสมอ (คั่นด้วยจุลภาค · ไม่ขึ้นให้อนุมัติ)</label>
                <input id="s-deny" className="input mono" style={{ fontSize: 12 }} value={deny} onChange={(e) => setDeny(e.target.value)} />
              </div>
              <div className="row wrap" style={{ gap: 12, paddingTop: 4 }}>
                <div className="col" style={{ flex: "1 1 300px" }}>
                  <label htmlFor="s-log" style={{ fontSize: 13 }}>
                    บันทึกทุกการกระทำของบอท
                  </label>
                  <span className="small dim">เก็บในเครื่อง · ดูย้อนหลังได้ 30 วัน</span>
                </div>
                <button className="btn sm" onClick={() => chatApi.logs(undefined, 300).then(setLogs)}>
                  ดู log
                </button>
                <input
                  id="s-log"
                  type="checkbox"
                  role="switch"
                  className="switch"
                  checked={settings.logActions}
                  onChange={(e) => run(() => settingsApi.saveSecurity(folders, deny.split(","), e.target.checked)).then((s) => s && setSettings(s))}
                />
              </div>
              <button
                className="btn sm primary"
                style={{ alignSelf: "flex-end" }}
                onClick={() =>
                  run(() => settingsApi.saveSecurity(folders, deny.split(","), settings.logActions), "บันทึกการตั้งค่าความปลอดภัยแล้ว").then((s) => {
                    if (s) {
                      setSettings(s);
                      setFolders(s.allowedFolders);
                    }
                  })
                }
              >
                บันทึก
              </button>
            </section>

            <section className="section" ref={sec("startup")} style={{ gap: 12 }}>
              <h2>การเริ่มต้นและ tray</h2>
              <div className="row" style={{ gap: 12 }}>
                <label htmlFor="s-boot" className="grow">
                  เปิดพร้อม Windows (เริ่มใน tray)
                </label>
                <input id="s-boot" type="checkbox" role="switch" className="switch" checked={settings.autostart} onChange={(e) => run(() => settingsApi.setStartup(e.target.checked, settings.closeToTray)).then((s) => s && setSettings(s))} />
              </div>
              <div className="row" style={{ gap: 12 }}>
                <label htmlFor="s-tray" className="grow">
                  ปิดหน้าต่างแล้วย่อลง tray (Routine ยังทำงาน)
                </label>
                <input id="s-tray" type="checkbox" role="switch" className="switch" checked={settings.closeToTray} onChange={(e) => run(() => settingsApi.setStartup(settings.autostart, e.target.checked)).then((s) => s && setSettings(s))} />
              </div>
            </section>

            <section ref={sec("about")} className="row wrap small dim" style={{ justifyContent: "space-between", gap: 12, padding: "0 4px" }}>
              <span>BotAsk v{version}</span>
              <span className="row" style={{ gap: 12 }}>
                {updating && <span>{updating}</span>}
                {update?.available ? (
                  <button className="link-btn" onClick={() => run(() => settingsApi.installUpdate())}>
                    ติดตั้งเวอร์ชัน {update.version}
                  </button>
                ) : (
                  <button
                    className="link-btn"
                    onClick={() =>
                      run(() => settingsApi.checkUpdate()).then((u) => {
                        if (!u) return;
                        setUpdate(u);
                        if (!u.available) toast("ใช้เวอร์ชันล่าสุดอยู่แล้ว");
                      })
                    }
                  >
                    ตรวจหาอัปเดต
                  </button>
                )}
                <button className="link-btn" onClick={() => go({ page: "approvals" })}>
                  รายการอนุมัติ
                </button>
              </span>
            </section>
          </div>
        </div>
      </main>

      {logs && (
        <div className="overlay" onKeyDown={(e) => e.key === "Escape" && setLogs(null)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="log-title" style={{ maxWidth: 960 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="log-title" style={{ fontSize: 18 }}>
                Log การกระทำของบอท (30 วัน)
              </h1>
              <button className="icon-btn" aria-label="ปิด" onClick={() => setLogs(null)}>
                <X size={18} />
              </button>
            </div>
            {logs.length === 0 && <span className="dim">ยังไม่มี log</span>}
            <div className="col" style={{ gap: 6, maxHeight: "65vh", overflowY: "auto" }}>
              {logs.map((l) => (
                <details key={l.id} className="steps">
                  <summary className="row" style={{ gap: 10, display: "flex" }}>
                    <span className={`dot ${l.ok ? "ok" : "err"}`} />
                    <span className="mono" style={{ width: 130 }}>
                      {new Date(l.ts).toLocaleString("th-TH")}
                    </span>
                    <span className="mono" style={{ color: "var(--text)" }}>
                      {l.tool}
                    </span>
                    <span className="small dim">{bots.find((b) => b.id === l.botId)?.name}</span>
                    <span className="small dim spacer">{l.ms} ms</span>
                  </summary>
                  <pre className="tree" style={{ minHeight: 0, margin: "0 14px 12px" }}>
                    {`args: ${l.args}\n\nresult: ${l.result}`}
                  </pre>
                </details>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

/** Which gateway models read images (8×8 test image, cached) + the on-device OCR model. */
function VisionSection() {
  const { toast } = useApp();
  const [report, setReport] = useState<VisionReport | null>(null);
  const [ocr, setOcr] = useState<OcrStatus | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number; model: string } | null>(null);
  useEffect(() => {
    ocrApi.visionStatus().then(setReport).catch(() => {});
    ocrApi.status().then(setOcr).catch(() => {});
    const u = listen<{ done: number; total: number; model: string; finished: boolean }>("vision-check", (e) => {
      if (e.payload.finished) {
        setProgress(null);
        ocrApi.visionStatus().then(setReport).catch(() => {});
      } else setProgress(e.payload);
    });
    return () => {
      u.then((f) => f());
    };
  }, []);
  const recheck = () =>
    ocrApi
      .checkVision()
      .then(setReport)
      .catch((e) => {
        setProgress(null);
        toast(errMsg(e));
      });
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row wrap" style={{ gap: 12, justifyContent: "space-between" }}>
        <span className="small dim" style={{ flex: "1 1 300px" }}>
          ทดสอบแต่ละโมเดลด้วยรูปเล็ก 8×8 จุด (ใช้ 1 token) ผลเก็บไว้ ตรวจใหม่อัตโนมัติเมื่อเปลี่ยน key
        </span>
        <button className="btn sm" onClick={recheck} disabled={!!progress}>
          {progress ? `กำลังตรวจ ${progress.done + 1}/${progress.total}…` : "ตรวจใหม่"}
        </button>
      </div>
      {report && report.models.length > 0 ? (
        <div style={{ overflowX: "auto" }}>
          <table className="md-table">
            <thead>
              <tr>
                <th>โมเดล</th>
                <th>อ่านรูป</th>
                <th>หมายเหตุ</th>
              </tr>
            </thead>
            <tbody>
              {report.models.map((m) => (
                <tr key={m.id}>
                  <td className="mono">{m.id}</td>
                  <td>{m.ok ? <Check size={15} color="#3DD68C" aria-label="อ่านรูปได้" /> : <X size={15} color="#FFB4B4" aria-label="อ่านรูปไม่ได้" />}</td>
                  <td className="small dim" style={{ overflowWrap: "anywhere" }}>
                    {m.detail || (m.ok ? "รองรับ" : "")}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <span className="small dim">ยังไม่ได้ตรวจ — กด "ตรวจใหม่" หรือ "ทดสอบการเชื่อมต่อ" ในหมวด Gateway</span>
      )}
      <div className="card" style={{ padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
        <span style={{ fontWeight: 500 }}>Typhoon OCR บนเครื่อง</span>
        <span className="small dim" style={{ lineHeight: 1.6 }}>
          อ่านข้อความจากรูปและ PDF ที่เป็นภาพสแกน ทำงานบนเครื่องนี้ เอกสารไม่ออกนอกเครื่อง บอทใช้ OCR ก่อนเสมอ และส่งรูปให้โมเดลเฉพาะหน้าที่จำเป็นเมื่อโมเดลอ่านรูปได้
        </span>
        {ocr && !ocr.runnerFound && <span className="small" style={{ color: "#FFB4B4" }}>ไม่พบตัวรัน OCR ที่มากับแอป — ติดตั้งแอปใหม่</span>}
        {ocr && <OcrDownload status={ocr} onChange={setOcr} />}
        {ocr?.installed && (
          <button
            className="btn sm quiet"
            style={{ alignSelf: "flex-start" }}
            onClick={() =>
              ocrApi
                .remove()
                .then(setOcr)
                .catch((e) => toast(errMsg(e)))
            }
          >
            ลบโมเดลออกจากเครื่อง
          </button>
        )}
      </div>
    </div>
  );
}
