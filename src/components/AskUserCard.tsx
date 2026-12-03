import { useState } from "react";
import { MessageCircleQuestion } from "lucide-react";
import { Approval, chatApi, errMsg } from "../lib/api";
import { useApp } from "../lib/store";

/** Question card for `ask_user`: pick a choice or type a free-text answer. */
export function AskUserCard({ a, onDone }: { a: Approval; onDone?: () => void }) {
  const { toast } = useApp();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const question = a.preview.kind === "question" ? a.preview.question : a.context || a.title;
  const choices = a.preview.kind === "question" ? a.preview.choices : [];

  async function answer(value: string) {
    const v = value.trim();
    if (!v) {
      toast("พิมพ์คำตอบก่อน หรือเลือกตัวเลือก");
      return;
    }
    setBusy(true);
    try {
      await chatApi.decide(a.id, { kind: "answer", text: v });
      onDone?.();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function skip() {
    setBusy(true);
    try {
      await chatApi.decide(a.id, { kind: "deny" });
      onDone?.();
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="approval" role="group" aria-label={`คำถามจากบอท: ${question}`}>
      <div className="approval-head">
        <MessageCircleQuestion size={16} aria-hidden="true" />
        บอทถาม
      </div>
      <div style={{ fontSize: 14, whiteSpace: "pre-wrap" }}>{question}</div>
      {choices.length > 0 && (
        <div className="row wrap" style={{ gap: 8 }} role="group" aria-label="ตัวเลือก">
          {choices.map((c) => (
            <button key={c} type="button" className="btn" disabled={busy} onClick={() => answer(c)}>
              {c}
            </button>
          ))}
        </div>
      )}
      <label htmlFor={`ask-${a.id}`} className="small dim">
        {choices.length > 0 ? "หรือพิมพ์คำตอบเอง" : "คำตอบ"}
      </label>
      <textarea
        id={`ask-${a.id}`}
        className="textarea"
        rows={2}
        style={{ minHeight: 64 }}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            void answer(text);
          }
        }}
        placeholder="พิมพ์คำตอบ…"
      />
      <div className="approval-actions">
        <button className="btn primary" disabled={busy} onClick={() => answer(text)}>
          ส่งคำตอบ
        </button>
        <button className="btn quiet" disabled={busy} onClick={skip}>
          ข้าม
        </button>
      </div>
    </div>
  );
}

export function isAskUser(a: Approval): boolean {
  return a.tool === "ask_user" || a.preview.kind === "question";
}
