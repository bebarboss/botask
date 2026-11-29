import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import { Approval, chatApi, Decision, errMsg } from "../lib/api";
import { useApp } from "../lib/store";

/** The approval card: allow once / always for this task / deny with a reason. File edits show
 *  a diff; a message to be sent can be edited before allowing. */
export function ApprovalCard({ a, hasWorkspace, onDone }: { a: Approval; hasWorkspace?: boolean; onDone?: () => void }) {
  const { toast } = useApp();
  const [text, setText] = useState(a.preview.kind === "text" ? a.preview.value : "");
  const [reasonOpen, setReasonOpen] = useState(false);
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);

  async function decide(d: Decision) {
    setBusy(true);
    try {
      await chatApi.decide(a.id, d);
      onDone?.();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }
  const edited = a.preview.kind === "text" ? text : null;
  const counter = a.total > 1 ? ` (${a.index} จาก ${a.total})` : "";
  const reasonBox = reasonOpen && (
    <div className="col" style={{ gap: 8, padding: a.preview.kind === "diff" ? "0 16px 12px" : 0 }}>
      <label htmlFor={`reason-${a.id}`} className="small dim">
        เหตุผล (ส่งกลับให้บอทปรับวิธี)
      </label>
      <textarea id={`reason-${a.id}`} className="textarea" rows={2} style={{ minHeight: 60 }} value={reason} onChange={(e) => setReason(e.target.value)} autoFocus />
      <div className="row">
        <button className="btn sm" disabled={busy} onClick={() => decide({ kind: "deny", reason })}>
          ส่งเหตุผลและปฏิเสธ
        </button>
        <button className="btn sm quiet" style={{ border: "none" }} onClick={() => setReasonOpen(false)}>
          ยกเลิก
        </button>
      </div>
    </div>
  );

  if (a.preview.kind === "diff") {
    const p = a.preview;
    return (
      <div className="approval flush" role="group" aria-label={`ขออนุมัติ ${a.title}`}>
        <div className="row wrap" style={{ gap: 10, padding: "12px 16px", borderBottom: "1px solid #3A3220" }}>
          <span style={{ fontSize: 13, color: "var(--wait-title)", fontWeight: 500 }}>
            ขออนุมัติ: {a.title}
            {counter}
          </span>
          <span className="mono" style={{ fontSize: 13, overflowWrap: "anywhere" }}>
            {p.path}
          </span>
          <span className="mono spacer">
            <span style={{ color: "var(--ok)" }}>+{p.added}</span> <span style={{ color: "#FF8A8A" }}>−{p.removed}</span>
          </span>
        </div>
        <pre className="diff" aria-label="การเปลี่ยนแปลง">
          {p.lines.map((l, i) => (
            <span key={i} className={l.t}>
              {l.t === "hunk" ? l.text : `${l.t === "add" ? "+" : l.t === "del" ? "−" : " "} ${String((l.t === "del" ? l.old : l.new) ?? "").padStart(4)}  ${l.text}`}
            </span>
          ))}
        </pre>
        {a.context && <div className="small dim" style={{ padding: "8px 16px 0" }}>{a.context}</div>}
        <div className="approval-actions" style={{ padding: "12px 16px" }}>
          <button className="btn primary" disabled={busy} onClick={() => decide({ kind: "once" })}>
            อนุญาต
          </button>
          {hasWorkspace ? (
            <button className="btn" disabled={busy} onClick={() => decide({ kind: "workspace" })}>
              อนุญาตแก้ไฟล์ในโปรเจกต์นี้เสมอ
            </button>
          ) : (
            <button className="btn" disabled={busy} onClick={() => decide({ kind: "task" })}>
              อนุญาตเสมอสำหรับงานนี้
            </button>
          )}
          <button className="btn quiet" disabled={busy} onClick={() => setReasonOpen(true)}>
            ปฏิเสธ แล้วบอกเหตุผล
          </button>
        </div>
        {reasonBox}
      </div>
    );
  }

  return (
    <div className="approval" role="group" aria-label={`ขออนุมัติ ${a.title}`}>
      <div className="approval-head">
        <TriangleAlert size={16} aria-hidden="true" />
        ขออนุมัติ: {a.title}
        {counter}
        {a.risk === "external" && <span className="chip" style={{ color: "var(--wait-title)", borderColor: "var(--wait-line)" }}>ส่งออกนอกเครื่อง</span>}
      </div>
      {a.context && <div style={{ fontSize: 13, color: "var(--dim)", whiteSpace: "pre-wrap" }}>{a.context}</div>}
      {a.preview.kind === "text" && (
        <>
          <label htmlFor={`edit-${a.id}`} className="small dim">
            {a.preview.label || "ข้อความ"} (แก้ได้ก่อนอนุญาต)
          </label>
          <textarea id={`edit-${a.id}`} className="textarea" rows={3} value={text} onChange={(e) => setText(e.target.value)} />
        </>
      )}
      {a.preview.kind === "command" && (
        <pre className="tree" style={{ minHeight: 0, color: "var(--text-2)" }}>
          {a.preview.command}
        </pre>
      )}
      {a.preview.kind === "none" && (
        <details>
          <summary className="small dim" style={{ cursor: "pointer" }}>
            รายละเอียด ({a.tool})
          </summary>
          <pre className="tree" style={{ minHeight: 0, marginTop: 6 }}>
            {JSON.stringify(a.args, null, 2)}
          </pre>
        </details>
      )}
      <div className="approval-actions">
        <button className="btn primary" disabled={busy} onClick={() => decide({ kind: "once", edited })}>
          อนุญาตครั้งเดียว
        </button>
        <button className="btn" disabled={busy} onClick={() => decide({ kind: "task", edited })}>
          อนุญาตเสมอสำหรับงานนี้
        </button>
        <button className="btn quiet" disabled={busy} onClick={() => decide({ kind: "deny" })}>
          ข้าม
        </button>
        {!reasonOpen && (
          <button className="link-btn" disabled={busy} onClick={() => setReasonOpen(true)}>
            ปฏิเสธพร้อมเหตุผล
          </button>
        )}
      </div>
      {reasonBox}
    </div>
  );
}
