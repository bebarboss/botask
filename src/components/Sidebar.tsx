import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CircleCheckBig, Clock, Plug, Plus, Settings as Gear, Star } from "lucide-react";
import { chatApi, errMsg, GatewayStatus } from "../lib/api";
import { useApp } from "../lib/store";
import { Avatar } from "./Avatar";

export function Sidebar({ routineCount }: { routineCount: number }) {
  const { bots, chats, pending, route, go, openBot, setNewBotOpen, toast } = useApp();
  const [menu, setMenu] = useState(false);
  const [gw, setGw] = useState<GatewayStatus>({ state: "ok" });
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const u = listen<GatewayStatus>("gateway-status", (e) => setGw(e.payload));
    return () => {
      u.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!menu) return;
    const close = (e: MouseEvent) => {
      if (!menuRef.current?.contains(e.target as Node)) setMenu(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMenu(false);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);

  const currentChat = route.page === "chat" ? chats.find((c) => c.id === route.chatId) : undefined;
  const runningBots = new Set(chats.filter((c) => c.running).flatMap((c) => (c.kind === "group" ? c.members : c.botId ? [c.botId] : [])));
  const groups = chats.filter((c) => c.kind === "group");

  async function newChat() {
    setMenu(false);
    const botId = currentChat?.botId ?? bots.find((b) => b.isMain)?.id ?? bots[0]?.id;
    if (!botId) return;
    try {
      const c = await chatApi.newChat(botId);
      go({ page: "chat", chatId: c.id });
    } catch (e) {
      toast(errMsg(e));
    }
  }

  async function newGroup() {
    setMenu(false);
    if (bots.length < 2) {
      toast("ต้องมีบอทอย่างน้อย 2 ตัวก่อนสร้างแชทกลุ่ม");
      return;
    }
    try {
      const c = await chatApi.newGroup("แชทกลุ่มใหม่", bots.slice(0, Math.min(3, bots.length)).map((b) => b.id));
      go({ page: "chat", chatId: c.id });
    } catch (e) {
      toast(errMsg(e));
    }
  }

  const gwLabel =
    gw.state === "paused" ? "Gateway องค์กร · รอเชื่อมต่อใหม่…" : gw.state === "rate_limited" ? `Gateway องค์กร · เกินโควตา รอ ${gw.wait_secs} วินาที` : "Gateway องค์กร · เชื่อมต่อแล้ว";
  const gwDot = gw.state === "paused" || gw.state === "rate_limited" ? "wait" : "ok";

  return (
    <nav className="sidebar" aria-label="บอทและแชท">
      <div className="row" style={{ justifyContent: "space-between", padding: "4px 6px", position: "relative" }} ref={menuRef}>
        <div className="row" style={{ gap: 10 }}>
          <div className="logo">B</div>
          <span style={{ fontWeight: 600, fontSize: 15 }}>BotAsk</span>
        </div>
        <button className="icon-btn boxed" aria-label="แชทใหม่หรือสร้างบอท" aria-expanded={menu} aria-haspopup="menu" onClick={() => setMenu((m) => !m)}>
          <Plus size={16} />
        </button>
        {menu && (
          <div className="mention-menu" role="menu" style={{ top: "100%", bottom: "auto", right: 0, left: "auto", marginTop: 6 }}>
            <button role="menuitem" onClick={newChat}>
              แชทใหม่
            </button>
            <button
              role="menuitem"
              onClick={() => {
                setMenu(false);
                setNewBotOpen(true);
              }}
            >
              สร้างบอท
            </button>
            <button role="menuitem" onClick={newGroup}>
              แชทกลุ่มใหม่
            </button>
          </div>
        )}
      </div>

      <div className="nav-group">
        <span className="nav-title">บอท</span>
        {bots.map((b) => {
          const active = currentChat?.kind === "bot" && currentChat.botId === b.id;
          return (
            <button key={b.id} className={`nav-item ${active ? "active" : ""}`} aria-current={active ? "page" : undefined} onClick={() => openBot(b.id)}>
              <Avatar bot={b} />
              <span className="grow" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {b.name}
              </span>
              {b.isMain && <Star size={14} fill="#F5B83D" color="#F5B83D" role="img" aria-label="บอทหลัก" />}
              {runningBots.has(b.id) && <span className="dot ok" role="img" aria-label="กำลังทำงาน" />}
            </button>
          );
        })}
      </div>

      {groups.length > 0 && (
        <div className="nav-group">
          <span className="nav-title">แชทกลุ่ม</span>
          {groups.map((g) => {
            const active = currentChat?.id === g.id;
            return (
              <button key={g.id} className={`nav-item ${active ? "active" : ""}`} aria-current={active ? "page" : undefined} onClick={() => go({ page: "chat", chatId: g.id })}>
                <span className="group-icon">{g.members.length}</span>
                <span className="grow" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {g.title}
                </span>
                {g.running && <span className="dot ok" role="img" aria-label="กำลังทำงาน" />}
              </button>
            );
          })}
        </div>
      )}

      <div className="nav-group">
        <span className="nav-title">อื่นๆ</span>
        <button className={`nav-item ${route.page === "routines" ? "active" : ""}`} onClick={() => go({ page: "routines" })}>
          <Clock size={18} color="#9BA1A6" aria-hidden="true" />
          <span className="grow">Routine</span>
          <span className="count">{routineCount}</span>
        </button>
        <button className={`nav-item ${route.page === "approvals" ? "active" : ""}`} onClick={() => go({ page: "approvals" })}>
          <CircleCheckBig size={18} color="#9BA1A6" aria-hidden="true" />
          <span className="grow">รออนุมัติ</span>
          {pending > 0 && <span className="badge">{pending}</span>}
        </button>
        <button className={`nav-item ${route.page === "connect" ? "active" : ""}`} onClick={() => go({ page: "connect" })}>
          <Plug size={18} color="#9BA1A6" aria-hidden="true" />
          <span className="grow">Connect</span>
        </button>
      </div>

      <div className="side-foot">
        <div className="row small dim">
          <span className={`dot ${gwDot}`} />
          <span>{gwLabel}</span>
        </div>
        <button className="nav-item" style={{ minHeight: 36, padding: "4px 0", fontSize: 13 }} onClick={() => go({ page: "settings" })}>
          <Gear size={16} color="#9BA1A6" aria-hidden="true" />
          <span>ตั้งค่า</span>
        </button>
      </div>
    </nav>
  );
}
