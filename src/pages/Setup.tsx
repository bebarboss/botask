import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CircleAlert, Check, Loader2 } from "lucide-react";
import { api, errMsg, KeyStatus, Settings, TestReport } from "../lib/api";

const STEPS = ["Gateway", "Virtual key", "โมเดล", "ทดสอบ"];

/** Setup wizard — 4 steps: Gateway URL → Virtual key → model → test. */
export default function Setup({ onDone }: { onDone: (s: Settings) => void }) {
  const [step, setStep] = useState(0);
  const [url, setUrl] = useState("");
  const [key, setKey] = useState("");
  const [keyStatus, setKeyStatus] = useState<KeyStatus>({ hasKey: false });
  const [models, setModels] = useState<string[]>([]);
  const [model, setModel] = useState("");
  const [report, setReport] = useState<TestReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [info, setInfo] = useState("");

  useEffect(() => {
    api.getSettings().then((s) => {
      setUrl(s.gatewayUrl);
      setModel(s.defaultModel);
      setModels(s.models.map((m) => m.id));
    });
    api.keyStatus().then(setKeyStatus);
  }, []);

  async function run<T>(fn: () => Promise<T>): Promise<T | undefined> {
    setBusy(true);
    setError("");
    try {
      return await fn();
    } catch (e) {
      setError(errMsg(e));
      return undefined;
    } finally {
      setBusy(false);
    }
  }

  async function next() {
    setInfo("");
    if (step === 0) {
      const ok = await run(() => api.setGatewayUrl(url.trim()));
      if (ok) setStep(1);
    } else if (step === 1) {
      const ok = await run(async () => {
        if (key.trim()) setKeyStatus(await api.setKey(key));
        // Key optional when skipping gateway; still optional if they only want Cursor/Claude.
        setKey("");
        if (!url.trim() && !keyStatus.hasKey && !key.trim()) {
          setInfo("ข้าม Virtual key ได้ — ตั้งทีหลังที่ตั้งค่า หรือใช้ Cursor / Claude");
          return true;
        }
        try {
          const list = await api.listModels();
          setModels((m) => Array.from(new Set([...list.ids, ...m])));
          setInfo(`ดึงรายชื่อโมเดลจาก gateway ได้ ${list.ids.length} ตัว`);
        } catch (e) {
          setInfo(`ดึงรายชื่อโมเดลไม่ได้: ${errMsg(e)} — นำเข้าจาก VS Code หรือพิมพ์ชื่อเองได้`);
        }
        return true;
      });
      if (ok) setStep(2);
    } else if (step === 2) {
      const ok = await run(async () => {
        if (model.trim()) await api.setDefaultModel(model.trim());
        return true;
      });
      if (ok) {
        setStep(3);
        setReport(null);
        if (url.trim()) {
          run(async () => setReport(await api.testGateway()));
        } else {
          setReport({
            connected: false,
            toolCalling: false,
            vision: false,
            rows: [{ id: "skip", label: "Gateway", ok: true, detail: "ข้าม — ตั้งทีหลังได้" }],
          });
        }
      }
    } else {
      const s = await run(() => api.finishSetup());
      if (s) onDone(s);
    }
  }

  async function importVscode() {
    await run(async () => {
      let list;
      try {
        list = await api.importVscodeModels();
      } catch {
        const path = await open({ filters: [{ name: "chatLanguageModels.json", extensions: ["json"] }] });
        if (!path || Array.isArray(path)) return;
        list = await api.importVscodeModels(path);
      }
      setModels((m) => Array.from(new Set([...list.map((x) => x.id), ...m])));
      if (!model && list[0]) setModel(list[0].id);
      setInfo(`นำเข้าจาก VS Code ${list.length} โมเดล`);
    });
  }

  return (
    <div className="page" style={{ paddingTop: 64 }}>
      <div className="page-inner" style={{ maxWidth: 640, gap: 28 }}>
        <div className="row" style={{ gap: 12 }}>
          <div className="logo lg">B</div>
          <div className="col">
            <h1>ตั้งค่า BotAsk</h1>
            <span className="dim" style={{ fontSize: 13 }}>เชื่อมกับ LiteLLM gateway ขององค์กร ข้อมูลจะไม่ถูกส่งไปที่อื่น</span>
          </div>
        </div>

        <ol className="steps-bar" aria-label="ขั้นตอน">
          {STEPS.map((s, i) => (
            <li key={s} className={i < step ? "done" : i === step ? "current" : ""} aria-current={i === step ? "step" : undefined}>
              <span />
              {i + 1} · {s}
            </li>
          ))}
        </ol>

        <section className="section" style={{ padding: 24, gap: 18 }}>
          <div className="field">
            <label htmlFor="gw">Gateway URL</label>
            <input id="gw" className="input mono" value={url} disabled={step !== 0} placeholder="https://gateway.example.co.th" onChange={(e) => setUrl(e.target.value)} />
            {step === 0 && (
              <span className="small dim">ใส่ได้ทั้งแบบมีและไม่มี /v1 · เว้นว่างได้ ตั้งทีหลังที่ตั้งค่า หรือใช้ Cursor / Claude</span>
            )}
          </div>
          {step >= 1 && (
            <div className="field">
              <label htmlFor="key">Virtual key</label>
              <input
                id="key"
                type="password"
                className="input"
                autoComplete="off"
                value={key}
                disabled={step !== 1}
                placeholder={keyStatus.hasKey ? `บันทึกไว้แล้ว ••••${keyStatus.last4 ?? ""} (ใส่ใหม่เพื่อเปลี่ยน)` : "sk-…"}
                onChange={(e) => setKey(e.target.value)}
              />
              <span className="small dim">เก็บใน Windows Credential Manager ไม่บันทึกเป็นไฟล์</span>
            </div>
          )}
          {step >= 2 && (
            <div className="row wrap" style={{ gap: 12, alignItems: "flex-end" }}>
              <div className="field" style={{ flex: "1 1 260px" }}>
                <label htmlFor="model">โมเดล</label>
                <input id="model" className="input mono" list="model-list" value={model} disabled={step !== 2} onChange={(e) => setModel(e.target.value)} placeholder="เลือกหรือพิมพ์ชื่อโมเดล" />
                <datalist id="model-list">
                  {models.map((m) => (
                    <option key={m} value={m} />
                  ))}
                </datalist>
              </div>
              <button className="btn" style={{ minHeight: 42 }} disabled={step !== 2 || busy} onClick={importVscode}>
                นำเข้าจาก VS Code
              </button>
            </div>
          )}
          {info && <span className="small dim">{info}</span>}
          {error && <span className="error-text" role="alert">{error}</span>}
        </section>

        {step === 3 && (
          <section className="section" aria-label="ผลทดสอบ" style={{ gap: 4 }}>
            <h2 style={{ marginBottom: 8 }}>ผลทดสอบการเชื่อมต่อ</h2>
            {!report && (
              <div className="row dim">
                <Loader2 size={16} className="spin" /> กำลังทดสอบ…
              </div>
            )}
            {report?.rows.map((r) => (
              <div className="test-row" key={r.id}>
                {r.ok ? (
                  <Check size={18} color="#3DD68C" strokeWidth={2.5} role="img" aria-label="ผ่าน" />
                ) : (
                  <CircleAlert size={18} color="#F5B83D" role="img" aria-label="ไม่ผ่าน" />
                )}
                <span className="grow">{r.label}</span>
                <span className="small" style={{ color: r.ok ? "var(--dim)" : "var(--wait-title)", fontFamily: r.id === "connect" ? "var(--mono)" : undefined }}>
                  {r.detail}
                </span>
              </div>
            ))}
            {report && !report.vision && report.connected && (
              <span className="small dim" style={{ paddingTop: 8 }}>
                เครื่องมือที่ต้องใช้ภาพ (screenshot) จะถูกปิดไว้
              </span>
            )}
            {report && (
              <button className="btn sm" style={{ alignSelf: "flex-start", marginTop: 8 }} disabled={busy} onClick={() => run(async () => setReport(await api.testGateway()))}>
                ทดสอบอีกครั้ง
              </button>
            )}
          </section>
        )}

        <div className="row" style={{ justifyContent: "space-between", gap: 12 }}>
          <button className="btn lg" disabled={step === 0 || busy} onClick={() => setStep((s) => Math.max(0, s - 1))}>
            ย้อนกลับ
          </button>
          <button
            className="btn primary lg"
            disabled={busy || (step === 3 && !!url.trim() && !report?.connected)}
            onClick={next}
          >
            {busy && <Loader2 size={16} className="spin" />}
            {step === 3 ? "เริ่มใช้งาน" : url.trim() || step > 0 ? "ถัดไป" : "ข้าม / ถัดไป"}
          </button>
        </div>
      </div>
    </div>
  );
}
