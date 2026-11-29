import { useEffect, useState } from "react";
import { Check } from "lucide-react";
import { ChatDetail, errMsg, snapApi, TaskSnapshot } from "../lib/api";
import { useApp } from "../lib/store";
import { LiveState } from "./ChatView";

export function TodoList({ items }: { items: ChatDetail["chat"]["todo"] }) {
  if (!items.length) return <span className="small dim">บอทยังไม่ได้วางแผน</span>;
  return (
    <ul className="todo">
      {items.map((t, i) => (
        <li key={i} className={t.status === "done" ? "done" : ""} style={t.status === "pending" ? { color: "var(--text-2)" } : undefined}>
          {t.status === "done" ? (
            <Check size={16} color="#3DD68C" strokeWidth={2.5} aria-label="เสร็จ" />
          ) : (
            <span className={`ring ${t.status === "in_progress" ? "doing" : ""}`} role="img" aria-label={t.status === "in_progress" ? "กำลังทำ" : "ยังไม่ทำ"} />
          )}
          <span>{t.text}</span>
        </li>
      ))}
    </ul>
  );
}

function fmtTokens(n: number) {
  return n.toLocaleString("th-TH");
}

/** Right panel for code tasks: todo, changed files, undo points, token counter. */
export function CodingPane({ detail, live, onChange }: { detail: ChatDetail; live: LiveState; onChange: () => void }) {
  const { toast } = useApp();
  const [snaps, setSnaps] = useState<TaskSnapshot[]>([]);
  const chat = detail.chat;
  useEffect(() => {
    snapApi.list(chat.id).then(setSnaps).catch(() => {});
  }, [chat.id, detail]);

  const lastTask = detail.tasks[detail.tasks.length - 1];
  const taskId = live.taskId ?? lastTask?.id;
  const pendingFiles = detail.approvals.filter((a) => a.preview.kind === "diff").map((a) => (a.preview.kind === "diff" ? a.preview.path : ""));
  const changed = snaps.find((s) => s.taskId === taskId)?.files ?? [];
  const files = [
    ...pendingFiles.map((p) => ({ path: p, status: "รออนุมัติ", color: "var(--wait-title)" })),
    ...changed.filter((f) => !pendingFiles.includes(f.path)).map((f) => ({ path: f.path, status: f.restored ? "ย้อนแล้ว" : f.created ? "สร้างใหม่" : "แก้แล้ว", color: f.restored ? "var(--dim)" : "var(--ok)" })),
  ];
  const rel = (p: string) => (chat.workspace && p.toLowerCase().startsWith(chat.workspace.toLowerCase()) ? p.slice(chat.workspace.length + 1) : p);
  const task = detail.tasks.find((t) => t.id === taskId);
  const used = live.usage ? live.usage.promptTokens + live.usage.completionTokens : (task?.promptTokens ?? 0) + (task?.completionTokens ?? 0);
  const ctxPct = live.usage && live.usage.contextWindow ? Math.round((live.usage.contextUsed / live.usage.contextWindow) * 100) : null;

  async function undo(id: string) {
    try {
      const n = await snapApi.undo(id);
      toast(`ย้อนกลับ ${n} ไฟล์แล้ว`);
      onChange();
      setSnaps(await snapApi.list(chat.id));
    } catch (e) {
      toast(errMsg(e));
    }
  }

  return (
    <aside className="rightpane" aria-label="แผนงานและการเปลี่ยนแปลง" style={{ padding: 16, gap: 20, overflowY: "auto" }}>
      <section className="col" style={{ gap: 10 }}>
        <h2 style={{ fontSize: 14 }}>แผนงาน (todo)</h2>
        <TodoList items={chat.todo} />
      </section>

      <section className="col" style={{ gap: 10 }}>
        <h2 style={{ fontSize: 14 }}>ไฟล์ที่เปลี่ยนในงานนี้</h2>
        {files.length === 0 && <span className="small dim">ยังไม่มี</span>}
        {files.map((f) => (
          <div key={f.path + f.status} className="file-row">
            <span className="grow" style={{ overflowWrap: "anywhere" }} title={f.path}>
              {rel(f.path)}
            </span>
            <span style={{ color: f.color, fontFamily: "var(--font)" }}>{f.status}</span>
          </div>
        ))}
      </section>

      <section className="col" style={{ gap: 10 }}>
        <h2 style={{ fontSize: 14 }}>จุดย้อนกลับ</h2>
        <p className="small dim" style={{ margin: 0 }}>
          แอปสำรองไฟล์ไว้ก่อนบอทแก้ทุกครั้ง ย้อนกลับได้ทั้งงาน (ไม่ใช้ git)
        </p>
        {snaps.length === 0 && <span className="small dim">ยังไม่มีจุดย้อนกลับ</span>}
        {snaps
          .slice()
          .reverse()
          .map((s) => (
            <div key={s.taskId} className="row" style={{ gap: 10, padding: "10px 12px", border: "1px solid var(--line)", borderRadius: 8, fontSize: 13 }}>
              <span className="grow">
                ก่อนเริ่มงาน · {new Date(s.createdAt).toLocaleTimeString("th-TH", { hour: "2-digit", minute: "2-digit" })}
                <span className="small dim"> · {s.files.length} ไฟล์</span>
              </span>
              <button className="btn sm" style={{ minHeight: 34 }} disabled={s.restored || !!live.taskId} onClick={() => undo(s.taskId)}>
                {s.restored ? "ย้อนแล้ว" : "ย้อนกลับ"}
              </button>
            </div>
          ))}
      </section>

      <section className="col small dim" style={{ marginTop: "auto", gap: 6, borderTop: "1px solid var(--line)", paddingTop: 12 }}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span>Token งานนี้</span>
          <span className="mono" style={{ color: "var(--text-2)" }}>
            {fmtTokens(used)}
          </span>
        </div>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span>Context ที่ใช้</span>
          <span className="mono" style={{ color: "var(--text-2)" }}>
            {ctxPct === null ? "–" : `${ctxPct}%`}
          </span>
        </div>
      </section>
    </aside>
  );
}
