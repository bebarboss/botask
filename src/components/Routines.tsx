import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Loader2, Trash2, X } from "lucide-react";
import { errMsg, Routine, routineApi, RunRow, Schedule } from "../lib/api";
import { useApp } from "../lib/store";
import { Avatar } from "./Avatar";

const DAYS = ["จ.", "อ.", "พ.", "พฤ.", "ศ.", "ส.", "อา."];

export function useRoutines(botId?: string) {
  const [list, setList] = useState<Routine[]>([]);
  const load = useCallback(() => routineApi.list(botId).then(setList), [botId]);
  useEffect(() => {
    load();
    const u = listen("routines-changed", () => load());
    return () => {
      u.then((f) => f());
    };
  }, [load]);
  return { list, load };
}

function fmt(ts?: number | null) {
  return ts ? new Date(ts).toLocaleString("th-TH", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : "";
}

function statusText(r: Routine) {
  if (!r.enabled) return "พักอยู่";
  if (r.lastStatus === "running") return "กำลังรัน…";
  if (r.lastStatus === "done") return "รอบล่าสุดสำเร็จ";
  if (r.lastStatus === "error") return "รอบล่าสุดไม่สำเร็จ";
  if (r.lastStatus === "cancelled") return "รอบล่าสุดถูกหยุด";
  return r.nextRunAt ? `รอบถัดไป ${fmt(r.nextRunAt)}` : "ยังไม่เคยรัน";
}

/** One routine row: status dot + name + schedule/last result + ทดสอบ / พัก. Paused rows are dashed. */
export function RoutineRow({ r, showBot, onEdit }: { r: Routine; showBot?: boolean; onEdit: (r: Routine) => void }) {
  const { toast, botById } = useApp();
  const [hist, setHist] = useState<RunRow[] | null>(null);
  const run = (f: () => Promise<unknown>, msg?: string) =>
    f()
      .then(() => msg && toast(msg))
      .catch((e) => toast(errMsg(e)));
  const dot = !r.enabled ? "off" : r.lastStatus === "error" ? "err" : r.lastStatus === "running" ? "wait" : "ok";
  return (
    <div className="col" style={{ gap: 0 }}>
      <div className="row wrap" style={{ gap: 12, padding: "12px 14px", border: `1px ${r.enabled ? "solid" : "dashed"} ${r.enabled ? "var(--line)" : "var(--line-2)"}`, borderRadius: 12 }}>
        <span className={`dot ${dot}`} role="img" aria-label={r.enabled ? "เปิดอยู่" : "พักอยู่"} />
        {showBot && <Avatar bot={botById(r.botId)} size={22} />}
        <button className="col grow" style={{ flex: "1 1 240px", background: "none", border: "none", textAlign: "left", cursor: "pointer", padding: 0 }} onClick={() => onEdit(r)}>
          <span style={{ color: r.enabled ? "var(--text)" : "var(--text-2)" }}>{r.name}</span>
          <span className="small dim">
            {r.scheduleText} · {statusText(r)}
          </span>
        </button>
        <button className="btn sm soft" onClick={() => run(() => routineApi.test(r.id), "เริ่มทดสอบ Routine แล้ว — ดูผลได้ในประวัติ")}>
          ทดสอบ
        </button>
        <button className="btn sm soft" onClick={() => run(() => routineApi.setEnabled(r.id, !r.enabled))}>
          {r.enabled ? "พัก" : "เปิดใช้"}
        </button>
        <button className="link-btn" onClick={() => (hist ? setHist(null) : routineApi.runs(r.id).then(setHist))} aria-expanded={!!hist}>
          ประวัติ
        </button>
      </div>
      {hist && <RunHistory runs={hist} />}
    </div>
  );
}

function RunHistory({ runs }: { runs: RunRow[] }) {
  const { go } = useApp();
  if (!runs.length) return <div className="small dim" style={{ padding: "8px 14px" }}>ยังไม่เคยรัน</div>;
  return (
    <div className="col" style={{ padding: "6px 14px 4px 34px", gap: 2 }}>
      {runs.map((x) => (
        <div key={x.id} className="row small" style={{ gap: 10, padding: "4px 0" }}>
          <span className={`dot ${x.status === "done" ? "ok" : x.status === "running" ? "wait" : x.status === "error" ? "err" : "off"}`} />
          <span className="dim" style={{ width: 120, flex: "none" }}>
            {fmt(x.startedAt)}
          </span>
          <span className="grow" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={x.summary}>
            {x.summary || (x.status === "running" ? "กำลังรัน…" : "")}
          </span>
          {x.chatId && (
            <button className="link-btn" onClick={() => go({ page: "chat", chatId: x.chatId! })}>
              ดูผลและ log
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

/** Create / edit a routine. */
export function RoutineEditor({ initial, onClose }: { initial: Partial<Routine> & { botId: string }; onClose: () => void }) {
  const { bots, toast } = useApp();
  const [r, setR] = useState<Routine>({
    id: "",
    name: "",
    prompt: "",
    enabled: true,
    createdAt: 0,
    scheduleText: "",
    schedule: { kind: "daily", time: "09:00" },
    ...initial,
  } as Routine);
  const [busy, setBusy] = useState(false);
  const s = r.schedule;
  const setS = (x: Schedule) => setR({ ...r, schedule: x });
  const days = s.kind === "daily" ? [] : s.days;
  const toggleDay = (d: number) => {
    if (s.kind === "daily") return;
    const next = days.includes(d) ? days.filter((x) => x !== d) : [...days, d].sort();
    setS({ ...s, days: next });
  };

  async function save() {
    setBusy(true);
    try {
      await routineApi.save(r);
      onClose();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="overlay" onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <form
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="rt-title"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <div className="row" style={{ justifyContent: "space-between" }}>
          <h1 id="rt-title" style={{ fontSize: 20 }}>
            {r.id ? "แก้ Routine" : "เพิ่ม Routine"}
          </h1>
          <button type="button" className="icon-btn" aria-label="ปิด" onClick={onClose}>
            <X size={18} />
          </button>
        </div>
        <div className="row wrap" style={{ gap: 12 }}>
          <div className="field" style={{ flex: "1 1 260px" }}>
            <label htmlFor="rt-name">ชื่อ</label>
            <input id="rt-name" className="input" value={r.name} onChange={(e) => setR({ ...r, name: e.target.value })} required />
          </div>
          <div className="field" style={{ flex: "0 1 220px" }}>
            <label htmlFor="rt-bot">บอท</label>
            <select id="rt-bot" className="select" value={r.botId} onChange={(e) => setR({ ...r, botId: e.target.value })}>
              {bots.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.name}
                </option>
              ))}
            </select>
          </div>
        </div>
        <div className="field">
          <label htmlFor="rt-prompt">คำสั่ง</label>
          <textarea id="rt-prompt" className="textarea" rows={6} value={r.prompt} onChange={(e) => setR({ ...r, prompt: e.target.value })} required />
        </div>
        <fieldset>
          <legend>ตารางเวลา</legend>
          <div className="row wrap" style={{ gap: 8 }}>
            {(
              [
                ["daily", "ทุกวัน"],
                ["weekly", "วันในสัปดาห์"],
                ["interval", "ทุก N ชั่วโมง"],
              ] as const
            ).map(([k, l]) => (
              <button
                type="button"
                key={k}
                className="tpl-chip"
                aria-pressed={s.kind === k}
                onClick={() =>
                  setS(
                    k === "daily"
                      ? { kind: "daily", time: "time" in s ? s.time : "09:00" }
                      : k === "weekly"
                        ? { kind: "weekly", days: [1, 2, 3, 4, 5], time: "time" in s ? s.time : "09:00" }
                        : { kind: "interval", hours: 1, from: "09:00", to: "18:00", days: [] },
                  )
                }
              >
                {l}
              </button>
            ))}
          </div>
          {s.kind !== "interval" && (
            <div className="row" style={{ gap: 10, paddingTop: 6 }}>
              <label htmlFor="rt-time" className="small dim">
                เวลา
              </label>
              <input id="rt-time" type="time" className="input mono" style={{ width: 130 }} value={s.time} onChange={(e) => setS({ ...s, time: e.target.value })} />
            </div>
          )}
          {s.kind === "interval" && (
            <div className="row wrap" style={{ gap: 10, paddingTop: 6 }}>
              <label htmlFor="rt-hours" className="small dim">
                ทุก
              </label>
              <input id="rt-hours" type="number" min={1} max={24} className="input mono" style={{ width: 80 }} value={s.hours} onChange={(e) => setS({ ...s, hours: Math.max(1, Number(e.target.value) || 1) })} />
              <span className="small dim">ชั่วโมง ระหว่าง</span>
              <label htmlFor="rt-from" className="sr-only">
                เริ่ม
              </label>
              <input id="rt-from" type="time" className="input mono" style={{ width: 120 }} value={s.from} onChange={(e) => setS({ ...s, from: e.target.value })} />
              <span className="small dim">–</span>
              <label htmlFor="rt-to" className="sr-only">
                ถึง
              </label>
              <input id="rt-to" type="time" className="input mono" style={{ width: 120 }} value={s.to} onChange={(e) => setS({ ...s, to: e.target.value })} />
            </div>
          )}
          {s.kind !== "daily" && (
            <div className="row wrap" style={{ gap: 6, paddingTop: 6 }} role="group" aria-label="วัน">
              {DAYS.map((d, i) => (
                <button type="button" key={d} className="tpl-chip" style={{ minWidth: 44, padding: "0 10px" }} aria-pressed={days.includes(i + 1)} onClick={() => toggleDay(i + 1)}>
                  {d}
                </button>
              ))}
              {s.kind === "interval" && <span className="small dim">(ไม่เลือก = ทุกวัน)</span>}
            </div>
          )}
        </fieldset>
        <span className="small dim">Routine ทำงานเฉพาะตอนเปิดเครื่องและเปิดแอปไว้ (ย่อลง tray ได้) · การส่ง/โพสต์จะรออนุมัติในหน้า "รออนุมัติ" เสมอ</span>
        <div className="row" style={{ justifyContent: "space-between" }}>
          {r.id ? (
            <button
              type="button"
              className="btn sm danger"
              onClick={() =>
                routineApi
                  .remove(r.id)
                  .then(onClose)
                  .catch((e) => toast(errMsg(e)))
              }
            >
              <Trash2 size={14} aria-hidden="true" /> ลบ
            </button>
          ) : (
            <span />
          )}
          <div className="row" style={{ gap: 10 }}>
            <button type="button" className="btn lg" onClick={onClose}>
              ยกเลิก
            </button>
            <button type="submit" className="btn primary lg" disabled={busy}>
              {busy && <Loader2 size={16} className="spin" />} บันทึก
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}

/** Section on the bot page. */
export function BotRoutines({ botId }: { botId: string }) {
  const { list } = useRoutines(botId);
  const [edit, setEdit] = useState<(Partial<Routine> & { botId: string }) | null>(null);
  return (
    <section className="section" style={{ gap: 12 }}>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>Routine</h2>
        <button className="btn sm" onClick={() => setEdit({ botId })}>
          + เพิ่ม Routine
        </button>
      </div>
      {list.length === 0 && <span className="small dim">ยังไม่มี Routine</span>}
      {list.map((r) => (
        <RoutineRow key={r.id} r={r} onEdit={setEdit} />
      ))}
      <p className="small dim" style={{ margin: "4px 0 0" }}>
        Routine ทำงานเฉพาะตอนเปิดเครื่องและเปิดแอปไว้ (ย่อลง tray ได้)
      </p>
      {edit && <RoutineEditor initial={edit} onClose={() => setEdit(null)} />}
    </section>
  );
}

/** "Routine" page: all routines of all bots. */
export function RoutinesPage() {
  const { bots } = useApp();
  const { list } = useRoutines();
  const [edit, setEdit] = useState<(Partial<Routine> & { botId: string }) | null>(null);
  const main = bots.find((b) => b.isMain) ?? bots[0];
  return (
    <div className="page">
      <div className="page-inner" style={{ maxWidth: 820 }}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <div className="col" style={{ gap: 4 }}>
            <h1>Routine</h1>
            <span className="dim" style={{ fontSize: 13 }}>
              งานที่บอททำเองตามเวลา ทำงานเบื้องหลังได้ขณะย่อลง tray
            </span>
          </div>
          {main && (
            <button className="btn" onClick={() => setEdit({ botId: main.id })}>
              + เพิ่ม Routine
            </button>
          )}
        </div>
        {list.length === 0 && <div className="empty">ยังไม่มี Routine — สร้างจากปุ่มด้านบน หรือกด "บันทึกเป็น Routine" ท้ายแชทที่ทำสำเร็จ</div>}
        <div className="col" style={{ gap: 10 }}>
          {list.map((r) => (
            <RoutineRow key={r.id} r={r} showBot onEdit={setEdit} />
          ))}
        </div>
        <p className="small dim">Routine ทำงานเฉพาะตอนเปิดเครื่องและเปิดแอปไว้ — รอบที่พลาดตอนปิดเครื่องจะข้ามไป</p>
        {edit && <RoutineEditor initial={edit} onClose={() => setEdit(null)} />}
      </div>
    </div>
  );
}

/** Button at the end of a successful chat. */
export function SaveAsRoutine({ chatId }: { chatId: string }) {
  const { toast } = useApp();
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<(Partial<Routine> & { botId: string }) | null>(null);
  async function make() {
    setBusy(true);
    try {
      const d = await routineApi.draftFromChat(chatId);
      setDraft({ botId: d.botId, name: d.name, prompt: d.prompt });
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <button className="btn sm" style={{ alignSelf: "flex-start" }} onClick={make} disabled={busy}>
        {busy && <Loader2 size={14} className="spin" />} บันทึกเป็น Routine
      </button>
      {draft && <RoutineEditor initial={draft} onClose={() => setDraft(null)} />}
    </>
  );
}
