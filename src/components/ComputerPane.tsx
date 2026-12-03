import { ReactNode, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Globe } from "lucide-react";
import { BrowserView, browserApi, ChatDetail, chatApi, errMsg } from "../lib/api";
import { useApp } from "../lib/store";
import { LiveState } from "./ChatView";
import { TodoList } from "./CodingPane";

type Tab = "browser" | "app" | "terminal";

function stripData(s: string) {
  return s.replace(/^<<<ข้อมูลภายนอก[^\n]*\n/, "").replace(/\n<<<จบข้อมูลภายนอก>>>$/, "");
}

/** Highlight the line of the ref the bot is about to use. */
function Tree({ text, highlight }: { text: string; highlight?: number | null }) {
  if (!text) return <pre className="tree">(ยังไม่มีหน้าเว็บ)</pre>;
  const lines = text.split("\n");
  return (
    <pre className="tree" aria-label="สิ่งที่บอทเห็น">
      {lines.map((l, i) => (
        <span key={i}>
          {highlight != null && l.includes(`[ref=${highlight}]`) ? <mark>{l}</mark> : l}
          {"\n"}
        </span>
      ))}
    </pre>
  );
}

/** Right panel "คอมของบอท": what the bot sees in its browser / apps / terminal. */
export function ComputerPane({ detail, live, appTab }: { detail: ChatDetail; live: LiveState; appTab?: ReactNode }) {
  const { toast } = useApp();
  const [tab, setTab] = useState<Tab>("browser");
  const [view, setView] = useState<BrowserView | null>(null);
  const [desk, setDesk] = useState<{ window: string; tree: string; highlight?: number | null } | null>(null);
  useEffect(() => {
    browserApi.view().then(setView);
    const subs = [
      listen<BrowserView>("browser-view", (e) => {
        setView(e.payload);
        setTab("browser");
      }),
      listen<{ window: string; tree: string; highlight?: number | null }>("desktop-view", (e) => {
        setDesk(e.payload);
        setTab("app");
      }),
    ];
    return () => {
      subs.forEach((p) => p.then((f) => f()));
    };
  }, []);

  const running = detail.chat.running || !!live.taskId;
  const pending = detail.approvals[0];
  const next = pending
    ? `${pending.title} · ${pending.tool === "ask_user" || pending.preview.kind === "question" ? "รอคำตอบ" : "รออนุมัติ"}`
    : view?.next || (live.steps[0]?.title ?? "");
  const term = detail.messages.filter((m) => m.role === "tool" && m.name === "powershell").slice(-4);

  async function openChrome() {
    try {
      await browserApi.openChrome();
    } catch (e) {
      toast(errMsg(e));
    }
  }

  async function hideChrome() {
    try {
      await browserApi.hideChrome();
    } catch (e) {
      toast(errMsg(e));
    }
  }

  return (
    <aside className="rightpane" aria-label="คอมของบอท">
      <div className="pane-head">
        <span style={{ fontWeight: 600 }}>คอมของบอท</span>
        {running ? (
          <span className="row small" style={{ color: "var(--ok)", gap: 6 }}>
            <span className="dot ok" />
            กำลังทำงาน
          </span>
        ) : (
          <span className="row small dim" style={{ gap: 6 }}>
            <span className="dot off" />
            ว่าง
          </span>
        )}
      </div>
      <div className="tabs" role="tablist" aria-label="มุมมอง">
        {(
          [
            ["browser", "เบราว์เซอร์"],
            ["app", "แอป"],
            ["terminal", "Terminal"],
          ] as [Tab, string][]
        ).map(([id, label]) => (
          <button key={id} role="tab" className="tab" aria-selected={tab === id} onClick={() => setTab(id)}>
            {label}
          </button>
        ))}
      </div>
      <div className="pane-body" role="tabpanel">
        {tab === "browser" && (
          <>
            <div className="urlbar" title={view?.url}>
              <Globe size={14} color="#9BA1A6" aria-hidden="true" style={{ flex: "none" }} />
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{view?.url || "ยังไม่ได้เปิดเว็บ"}</span>
            </div>
            <div className="small dim">สิ่งที่บอทเห็น (ข้อความ ไม่ใช่ภาพ)</div>
            <Tree text={view?.tree ?? ""} highlight={view?.highlight} />
          </>
        )}
        {tab === "app" &&
          (appTab ??
            (desk ? (
              <>
                <div className="urlbar">{desk.window}</div>
                <div className="small dim">สิ่งที่บอทเห็น (UI Automation / OCR)</div>
                <Tree text={desk.tree} highlight={desk.highlight} />
              </>
            ) : (
              <div className="small dim">ยังไม่ได้ใช้แอปบนเดสก์ท็อป — เปิดสิทธิ์ "แอปบนเดสก์ท็อป" ในหน้ารายละเอียดบอทก่อน</div>
            )))}
        {tab === "terminal" && (
          <>
            {term.length === 0 && <div className="small dim">ยังไม่ได้รันคำสั่งในแชทนี้</div>}
            {term.map((m) => (
              <div key={m.id} className="col" style={{ gap: 4 }}>
                <span className="mono" style={{ color: "var(--text-2)" }}>
                  PS&gt; {m.meta?.data?.terminal?.command ?? m.meta?.title}
                </span>
                <pre className="tree" style={{ minHeight: 0, maxHeight: 220 }}>
                  {stripData(m.content)}
                </pre>
              </div>
            ))}
          </>
        )}
        {detail.chat.todo.length > 0 && (
          <section className="col" style={{ gap: 8 }}>
            <span className="small dim">แผนงาน</span>
            <TodoList items={detail.chat.todo} />
          </section>
        )}
        <div className="next-box">
          <span className="small dim">ขั้นต่อไป</span>
          <span>{running ? next || "กำลังคิด…" : "—"}</span>
        </div>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn danger grow" disabled={!running} onClick={() => chatApi.stop(detail.chat.id)}>
            หยุดบอท
          </button>
          <button className="btn grow" onClick={openChrome}>
            เปิด Chrome ของบอท
          </button>
        </div>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn grow quiet" onClick={hideChrome}>
            ย่อ Chrome เบื้องหลัง
          </button>
        </div>
        <span className="small dim">ค่าเริ่มต้นย่อไว้ · ปิดหน้าต่างแล้วบอทเปิดใหม่เบื้องหลังเมื่อต้องใช้ · ปิดเมื่อออกจาก BotAsk</span>
      </div>
    </aside>
  );
}
