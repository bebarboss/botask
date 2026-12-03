import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Approval, chatApi } from "../lib/api";
import { useApp } from "../lib/store";
import { ApprovalCard } from "../components/ApprovalCard";
import { AskUserCard, isAskUser } from "../components/AskUserCard";
import { Avatar } from "../components/Avatar";

/** "รออนุมัติ": tool approvals and ask_user questions waiting for the user. */
export default function Approvals() {
  const { botById, go } = useApp();
  const [list, setList] = useState<Approval[]>([]);
  const [history, setHistory] = useState<Approval[]>([]);
  const load = useCallback(async () => {
    setList(await chatApi.approvals(true));
    setHistory((await chatApi.approvals(false)).filter((a) => a.status !== "pending").slice(0, 30));
  }, []);
  useEffect(() => {
    load();
    const subs = [listen("approval", load), listen("approval-resolved", load)];
    return () => {
      subs.forEach((p) => p.then((u) => u()));
    };
  }, [load]);

  return (
    <div className="page">
      <div className="page-inner" style={{ maxWidth: 820 }}>
        <div className="col" style={{ gap: 4 }}>
          <h1>รออนุมัติ</h1>
          <span className="dim" style={{ fontSize: 13 }}>
            งานที่บอทขออนุญาตหรือมีคำถามค้างไว้ บอทจะรอจนกว่าคุณจะตอบ — แอปไม่อนุมัติเองเด็ดขาด
          </span>
        </div>
        {list.length === 0 && <div className="empty">ไม่มีรายการรออนุมัติ</div>}
        {list.map((a) => {
          const b = botById(a.botId);
          return (
            <div key={a.id} className="col" style={{ gap: 8 }}>
              <div className="row small dim">
                <Avatar bot={b} size={20} />
                <span>{b?.name ?? "บอท"}</span>
                <span>· {new Date(a.createdAt).toLocaleString("th-TH")}</span>
                <button className="link-btn spacer" onClick={() => go({ page: "chat", chatId: a.chatId })}>
                  ไปที่แชท
                </button>
              </div>
              {isAskUser(a) ? <AskUserCard a={a} onDone={load} /> : <ApprovalCard a={a} onDone={load} />}
            </div>
          );
        })}
        {history.length > 0 && (
          <section className="section" style={{ gap: 4 }}>
            <h2 style={{ marginBottom: 6 }}>ล่าสุด</h2>
            {history.map((a) => (
              <div key={a.id} className="divider-row" style={{ padding: "8px 0" }}>
                <span className={`dot ${a.status === "approved" || a.status === "answered" ? "ok" : a.status === "denied" ? "err" : "off"}`} />
                <span className="grow">{a.title}</span>
                <span className="small dim">{botById(a.botId)?.name}</span>
                <span className="small dim">
                  {a.status === "approved" ? "อนุญาต" : a.status === "answered" ? "ตอบแล้ว" : a.status === "denied" ? "ปฏิเสธ" : "หมดอายุ"}
                </span>
              </div>
            ))}
          </section>
        )}
      </div>
    </div>
  );
}
