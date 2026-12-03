import { KeyboardEvent, ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowUp, Ban, Check, ChevronDown, CircleSlash, FolderOpen, Loader2, Paperclip, Square, X } from "lucide-react";
import { AgentEvent, Bot, ChatDetail, chatApi, Checkpoint, errMsg, GatewayStatus, Message, QuotaWait, Task } from "../lib/api";
import { useApp } from "../lib/store";
import { ApprovalCard } from "./ApprovalCard";
import { AskUserCard, isAskUser } from "./AskUserCard";
import { Avatar, AvatarStack } from "./Avatar";
import { FileCard, FileMeta } from "./FileCard";
import { RichText, splitVariants } from "./RichText";

export type Usage = { promptTokens: number; completionTokens: number; contextUsed: number; contextWindow: number };

export type LiveState = {
  text: string;
  taskId: string | null;
  botId: string | null;
  steps: { callId: string; title: string; done?: boolean; ok?: boolean }[];
  usage: Usage | null;
  gateway: GatewayStatus | null;
  /** held back by the per-minute token budget — shown here only, never stored in the chat */
  quota: QuotaWait | null;
};

const EMPTY_LIVE: LiveState = { text: "", taskId: null, botId: null, steps: [], usage: null, gateway: null, quota: null };

type Block = { kind: "user"; m: Message } | { kind: "task"; taskId: string; botId: string; items: Message[] };

function blocks(messages: Message[]): Block[] {
  const out: Block[] = [];
  for (const m of messages) {
    // system notes for the bot (resume after a stop) are not part of the conversation view
    if (m.role === "resume") continue;
    if (m.role === "user" && !m.taskId) {
      out.push({ kind: "user", m });
      continue;
    }
    const last = out[out.length - 1];
    if (last && last.kind === "task" && last.taskId === m.taskId) last.items.push(m);
    else out.push({ kind: "task", taskId: m.taskId ?? `x${m.id}`, botId: m.botId ?? "", items: [m] });
  }
  return out;
}

function secs(t?: Task, live?: boolean) {
  if (!t) return 0;
  const end = t.finishedAt ?? (live ? Date.now() : t.startedAt);
  return Math.max(0, Math.round((end - t.startedAt) / 1000));
}

/** Short status after a bot's name in group chats ("· เปิดเว็บ 7 หน้า"). */
function shortStatus(items: Message[], running: boolean): string {
  const tools = items.filter((m) => m.role === "tool");
  const pages = tools.filter((m) => ["browser_open", "navigate"].includes(m.name ?? "")).length;
  if (running) return "กำลังทำงาน…";
  if (pages) return `เปิดเว็บ ${pages} หน้า`;
  if (tools.length) return `ทำไป ${tools.length} ขั้นตอน`;
  return "";
}

function StepIcon({ m }: { m: Message }) {
  if (m.meta?.denied) return <CircleSlash size={14} color="#F5B83D" aria-label="ไม่ได้รับอนุญาต" />;
  if (m.meta?.ok === false) return <X size={14} color="#FFB4B4" strokeWidth={2.5} aria-label="ไม่สำเร็จ" />;
  return <Check size={14} color="#3DD68C" strokeWidth={2.5} aria-label="สำเร็จ" />;
}

function firstLine(content: string): string {
  const body = content.replace(/^<<<ข้อมูลภายนอก[^\n]*\n/, "").replace(/\n<<<จบข้อมูลภายนอก>>>$/, "");
  return body.split("\n").find((l) => l.trim()) ?? "";
}

export function ChatView({
  chatId,
  right,
  onLive,
  footerExtra,
}: {
  chatId: string;
  right?: (d: ChatDetail, live: LiveState, reload: () => void) => ReactNode;
  onLive?: (live: LiveState) => void;
  footerExtra?: (d: ChatDetail) => ReactNode;
}) {
  const { bots, botById, go, toast, settings } = useApp();
  const [detail, setDetail] = useState<ChatDetail | null>(null);
  const [live, setLive] = useState<LiveState>(EMPTY_LIVE);
  const [checkpoint, setCheckpoint] = useState<Checkpoint | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const reloadTimer = useRef<number>();

  const load = useCallback(async () => {
    try {
      const d = await chatApi.detail(chatId);
      setDetail(d);
      setCheckpoint(d.chat.running ? null : await chatApi.checkpoint(chatId));
      // came back to a chat whose bot is still working → re-attach the live view
      if (d.chat.running) {
        const r = (await chatApi.running()).find((x) => x.chatId === chatId && x.taskId);
        if (r) setLive((l) => (l.taskId ? l : { ...l, taskId: r.taskId, botId: r.botId }));
      }
    } catch (e) {
      toast(errMsg(e));
    }
  }, [chatId, toast]);

  const reloadSoon = useCallback(() => {
    window.clearTimeout(reloadTimer.current);
    reloadTimer.current = window.setTimeout(load, 120);
  }, [load]);

  useEffect(() => {
    setDetail(null);
    setLive(EMPTY_LIVE);
    stick.current = true;
    load();
  }, [chatId, load]);

  useEffect(() => {
    const subs = [
      listen<AgentEvent>("agent", (e) => {
        const ev = e.payload;
        if (ev.chatId !== chatId) return;
        switch (ev.type) {
          case "started":
            setLive((l) => ({ ...l, text: "", taskId: ev.taskId, botId: ev.botId, steps: [] }));
            reloadSoon();
            break;
          case "text_delta":
            setLive((l) => ({ ...l, text: l.text + ev.text, taskId: ev.taskId, botId: ev.botId }));
            break;
          case "text_reset":
            setLive((l) => ({ ...l, text: "" }));
            break;
          case "message":
            setLive((l) => ({ ...l, text: "" }));
            reloadSoon();
            break;
          case "step_started":
            setLive((l) => ({ ...l, steps: [...l.steps, { callId: ev.callId, title: ev.title }] }));
            break;
          case "step_finished":
            setLive((l) => ({ ...l, steps: l.steps.filter((s) => s.callId !== ev.callId) }));
            reloadSoon();
            break;
          case "usage":
            setLive((l) => ({ ...l, usage: { promptTokens: ev.promptTokens, completionTokens: ev.completionTokens, contextUsed: ev.contextUsed, contextWindow: ev.contextWindow } }));
            break;
          case "gateway":
            setLive((l) => ({ ...l, gateway: ev.status.state === "resumed" ? null : ev.status }));
            break;
          case "quota":
            setLive((l) => ({ ...l, quota: ev.wait }));
            break;
          case "todo":
          case "file_changed":
            reloadSoon();
            break;
          case "done":
            setLive((l) => ({ ...l, text: "", steps: [], gateway: null, quota: null }));
            reloadSoon();
            break;
          case "chat_idle":
            setLive((l) => ({ ...l, text: "", steps: [], taskId: null, gateway: null, quota: null }));
            reloadSoon();
            break;
        }
      }),
      listen("approval", () => reloadSoon()),
      listen("approval-resolved", () => reloadSoon()),
    ];
    return () => {
      subs.forEach((p) => p.then((u) => u()));
    };
  }, [chatId, reloadSoon]);

  useEffect(() => onLive?.(live), [live, onLive]);

  useEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [detail, live.text, live.steps.length]);

  const chat = detail?.chat;
  const bot = botById(chat?.botId);
  const members = useMemo(() => (chat?.members ?? []).map((id) => botById(id)).filter(Boolean) as Bot[], [chat, botById]);
  const isGroup = chat?.kind === "group";
  const running = !!chat?.running || !!live.taskId;
  const mentionable = isGroup ? members : bots;
  const model = bot?.model || settings.defaultModel;

  async function pickWorkspace() {
    if (!chat) return;
    const dir = await open({ directory: true });
    if (!dir || Array.isArray(dir)) return;
    try {
      await chatApi.setWorkspace(chat.id, dir);
      load();
    } catch (e) {
      toast(errMsg(e));
    }
  }

  const tasksById = useMemo(() => new Map((detail?.tasks ?? []).map((t) => [t.id, t])), [detail]);
  const bl = useMemo(() => blocks(detail?.messages ?? []), [detail]);
  const liveTaskInHistory = bl.some((b) => b.kind === "task" && b.taskId === live.taskId);

  return (
    <div className="shell" style={{ flex: 1, minWidth: 0 }}>
      <main className="main">
        <header className="chat-head">
          {chat && !isGroup && bot && (
            <>
              <button className="chat-title" onClick={() => go({ page: "bot", botId: bot.id })} aria-label={`รายละเอียดบอท ${bot.name}`}>
                <Avatar bot={bot} size={30} />
                {bot.name}
                <ChevronDown size={14} color="#9BA1A6" aria-hidden="true" />
              </button>
              {model && <span className="chip mono">{model}</span>}
              {chat.workspace ? (
                <button className="chip mono" style={{ background: "none", cursor: "pointer" }} onClick={pickWorkspace} title="เปลี่ยนโฟลเดอร์งาน">
                  {chat.workspace}
                </button>
              ) : (
                <button className="btn sm quiet" style={{ border: "none", minHeight: 32 }} onClick={pickWorkspace}>
                  <FolderOpen size={15} aria-hidden="true" /> เลือกโฟลเดอร์งาน
                </button>
              )}
              {detail?.agentsMd && <span className="small dim">อ่านกฎจาก AGENTS.md แล้ว</span>}
            </>
          )}
          {chat && isGroup && (
            <>
              <span style={{ fontWeight: 600, fontSize: 15 }}>{chat.title}</span>
              <AvatarStack bots={members} />
              <GroupMembersButton chatId={chat.id} title={chat.title} members={chat.members} onChange={load} />
            </>
          )}
          {chat && (
            <div className="row spacer" style={{ gap: 8 }}>
              <label htmlFor="autoreview" style={{ fontSize: 13, color: "var(--text-2)" }}>
                Auto review
              </label>
              <input
                id="autoreview"
                type="checkbox"
                role="switch"
                className="switch"
                checked={chat.autoReview}
                onChange={async (e) => {
                  const on = e.target.checked;
                  await chatApi.setAutoReview(chat.id, on);
                  load();
                  if (!on) toast("ปิด Auto review: งานเขียน/แก้จะทำได้เลย แต่การส่ง/โพสต์/ซื้อ/ลบยังต้องถามเสมอ");
                }}
              />
            </div>
          )}
        </header>

        <div
          className="messages"
          ref={scroller}
          onScroll={(e) => {
            const el = e.currentTarget;
            stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
          }}
        >
          <div className="messages-inner">
            {detail && bl.length === 0 && !live.taskId && (
              <div className="empty">
                {isGroup ? <AvatarStack bots={members} size={36} /> : <Avatar bot={bot} size={44} />}
                <div style={{ color: "var(--text)", fontWeight: 500 }}>{isGroup ? chat?.title : bot?.name}</div>
                <div>{isGroup ? "เรียกบอทด้วย @ชื่อบอท แล้วสั่งงานได้เลย" : bot?.description || "สั่งงานได้เลย บอทจะใช้เครื่องมือบนเครื่องนี้ให้"}</div>
              </div>
            )}
            {bl.map((b, i) =>
              b.kind === "user" ? (
                <UserMessage key={b.m.id} m={b.m} bots={mentionable} />
              ) : (
                <TaskBlock
                  key={b.taskId + i}
                  items={b.items}
                  task={tasksById.get(b.taskId)}
                  bot={botById(b.botId)}
                  showName={isGroup || (!!b.botId && b.botId !== chat?.botId)}
                  live={live.taskId === b.taskId ? live : null}
                  bots={mentionable}
                  approvals={(detail?.approvals ?? []).filter((a) => a.taskId === b.taskId)}
                  hasWorkspace={!!chat?.workspace}
                  onChange={load}
                />
              ),
            )}
            {live.taskId && !liveTaskInHistory && (
              <TaskBlock items={[]} task={undefined} bot={botById(live.botId)} showName={isGroup} live={live} bots={mentionable} approvals={[]} hasWorkspace={!!chat?.workspace} onChange={load} />
            )}
            {live.gateway && live.gateway.state !== "ok" && (
              <div className="notice" role="status">
                {live.gateway.state === "paused"
                  ? `Gateway ต่อไม่ได้ — พักงานไว้ จะทำต่ออัตโนมัติเมื่อเชื่อมต่อได้ (${live.gateway.reason})`
                  : live.gateway.state === "rate_limited"
                    ? `เกินโควตาของ key — รอ ${live.gateway.wait_secs} วินาทีแล้วลองใหม่ (ครั้งที่ ${live.gateway.attempt}/5)`
                    : ""}
              </div>
            )}
            {live.quota && <QuotaNotice wait={live.quota} />}
            {!running && checkpoint && chat && (
              <ResumeCard
                cp={checkpoint}
                onResume={async () => {
                  try {
                    await chatApi.resume(chat.id);
                    setCheckpoint(null);
                    load();
                  } catch (e) {
                    toast(errMsg(e));
                  }
                }}
                onDiscard={async () => {
                  await chatApi.discardCheckpoint(chat.id);
                  setCheckpoint(null);
                }}
              />
            )}
            {running && chat && (() => {
              const next = chat.todo.find((t) => t.status === "in_progress") ?? chat.todo.find((t) => t.status === "pending");
              return next ? (
                <div className="next-line">
                  <span className="dot wait" />
                  ถัดไป: {next.text}
                </div>
              ) : null;
            })()}
            {detail && !running && footerExtra?.(detail)}
          </div>
        </div>

        {chat && <Composer chatId={chat.id} running={running} placeholder={isGroup ? "สั่งงานทีม… พิมพ์ @ เพื่อเรียกบอท" : `สั่งงาน ${bot?.name ?? "บอท"}… พิมพ์ @ เพื่อเรียกบอทตัวอื่น`} bots={mentionable} onSent={load} />}
      </main>
      {detail && right?.(detail, live, load)}
    </div>
  );
}

/** "กำลังรอโควตา" with a countdown. A UI status only — nothing is written to the chat. */
function QuotaNotice({ wait }: { wait: QuotaWait }) {
  const [, tick] = useState(0);
  useEffect(() => {
    const t = window.setInterval(() => tick((x) => x + 1), 1000);
    return () => window.clearInterval(t);
  }, []);
  const left = Math.max(0, Math.ceil((wait.until - Date.now()) / 1000));
  return (
    <div className="notice" role="status" aria-live="polite">
      <Loader2 size={14} className="spin" aria-hidden="true" /> กำลังรอโควตา
      {wait.reason === "429" ? " (gateway ขอให้รอ)" : " (ใช้ token ครบเกณฑ์ต่อนาทีแล้ว)"} — ส่งต่อใน {left} วินาที · คำขอนี้ใช้ราว {wait.need.toLocaleString("th-TH")} token
    </div>
  );
}

function ResumeCard({ cp, onResume, onDiscard }: { cp: Checkpoint; onResume: () => void; onDiscard: () => void }) {
  return (
    <div className="card" role="status" style={{ padding: 12, display: "flex", flexDirection: "column", gap: 6 }}>
      <span style={{ fontWeight: 500 }}>งานค้างไว้ — หยุดตอนจะส่งรอบที่ {cp.round} (ทำไปแล้ว {cp.steps} ขั้นตอน)</span>
      {cp.pending.length > 0 && <span className="small dim">ยังค้าง: {cp.pending.join(" · ")}</span>}
      {cp.notesFiles.length > 0 && <span className="small dim mono" style={{ overflowWrap: "anywhere" }}>บันทึก: {cp.notesFiles.join(", ")}</span>}
      <div className="row" style={{ gap: 8 }}>
        <button className="btn sm primary" onClick={onResume}>
          ทำต่อ
        </button>
        <button className="btn sm quiet" onClick={onDiscard}>
          ไม่ทำต่อ
        </button>
      </div>
    </div>
  );
}

function UserMessage({ m, bots }: { m: Message; bots: Bot[] }) {
  const files: { name: string; path: string }[] = m.meta?.attachments ?? [];
  return (
    <div className="msg-user">
      <RichText text={m.content} bots={bots} />
      {files.length > 0 && (
        <div className="row wrap" style={{ marginTop: 6, gap: 6 }}>
          {files.map((f) => (
            <span key={f.path} className="attach-chip" title={f.path} style={{ paddingRight: 10 }}>
              <Paperclip size={12} aria-hidden="true" /> {f.name}
            </span>
          ))}
        </div>
      )}
    </div>
  );
}

function TaskBlock({
  items,
  task,
  bot,
  showName,
  live,
  bots,
  approvals,
  hasWorkspace,
  onChange,
}: {
  items: Message[];
  task?: Task;
  bot?: Bot;
  showName: boolean;
  live: LiveState | null;
  bots: Bot[];
  approvals: import("../lib/api").Approval[];
  hasWorkspace: boolean;
  onChange: () => void;
}) {
  const steps = items.filter((m) => m.role === "tool");
  const texts = items.filter((m) => m.role === "assistant" && m.content.trim());
  const notices = items.filter((m) => m.role === "notice");
  const handoff = items.find((m) => m.role === "handoff");
  const files: FileMeta[] = steps.map((s) => s.meta?.data?.file).filter(Boolean);
  const isRunning = !!live;
  const n = steps.length + (live?.steps.length ?? 0);
  const [, tick] = useState(0);
  useEffect(() => {
    if (!isRunning) return;
    const t = window.setInterval(() => tick((x) => x + 1), 1000);
    return () => window.clearInterval(t);
  }, [isRunning]);

  // A reply cut at max_tokens (meta.cut) is continued in the next round: show the chain as one text.
  const liveText = live?.text ?? "";
  let chainStart = liveText ? texts.length : Math.max(0, texts.length - 1);
  while (chainStart > 0 && texts[chainStart - 1].meta?.cut) chainStart--;
  const earlier = texts.slice(0, chainStart);
  const finalText = texts.slice(chainStart).map((t) => t.content).join("") + liveText;
  const variants = finalText ? splitVariants(finalText) : null;

  const body = (
    <div className="msg-bot" style={{ minWidth: 0, flex: 1 }}>
      {showName && bot && (
        <span className="msg-name">
          {bot.name} <span className="dim" style={{ fontWeight: 400 }}>{(() => {
            const s = shortStatus(items, isRunning);
            return s ? `· ${s}` : "";
          })()}</span>
        </span>
      )}
      {handoff && (
        <div className="small dim" style={{ borderLeft: "none" }}>
          รับงานต่อ: {handoff.content}
        </div>
      )}
      {n > 0 && (
        <details className="steps" open={isRunning}>
          <summary>
            {isRunning ? "กำลังทำ" : "ทำไป"} {n} ขั้นตอน · {secs(task, isRunning)} วินาที
          </summary>
          <ol>
            {steps.map((s) => (
              <li key={s.id}>
                <StepIcon m={s} />
                <div className="col" style={{ minWidth: 0 }}>
                  <span style={{ overflowWrap: "anywhere" }}>{s.meta?.title ?? s.name}</span>
                  {s.meta?.ok === false && <span className="step-detail">{firstLine(s.content)}</span>}
                </div>
              </li>
            ))}
            {earlier.length > 0 && (
              <li>
                <span style={{ width: 14 }} />
                <span className="dim" style={{ whiteSpace: "pre-wrap" }}>{earlier.map((t) => t.content).join("\n")}</span>
              </li>
            )}
            {live?.steps.map((s) => (
              <li key={s.callId}>
                <Loader2 size={14} className="spin" color="#9BA1A6" aria-label="กำลังทำ" />
                <span>{s.title}</span>
              </li>
            ))}
          </ol>
        </details>
      )}
      {variants ? (
        <>
          {variants.head && <RichText text={variants.head} bots={bots} />}
          <div className="grid-3">
            {variants.variants.map((v, i) => {
              const writing = isRunning && !!live?.text && i === variants.variants.length - 1;
              return (
                <div key={i} className={`card ${writing ? "dashed" : ""}`} style={{ background: writing ? "transparent" : "var(--panel)", padding: 12, display: "flex", flexDirection: "column", gap: 6 }}>
                  <span className="small dim">{v.title}</span>
                  {writing ? <span className="dim" style={{ fontSize: 13 }}>กำลังเขียน…</span> : <div style={{ fontSize: 13 }}><RichText text={v.body} bots={bots} /></div>}
                </div>
              );
            })}
          </div>
        </>
      ) : (
        finalText && <RichText text={finalText} bots={bots} />
      )}
      {isRunning && !finalText && n === 0 && (
        <div className="row dim small">
          <Loader2 size={14} className="spin" /> กำลังคิด…
        </div>
      )}
      {files.map((f) => (
        <FileCard key={f.path} f={f} />
      ))}
      {approvals.map((a) =>
        isAskUser(a) ? <AskUserCard key={a.id} a={a} onDone={onChange} /> : <ApprovalCard key={a.id} a={a} hasWorkspace={hasWorkspace} onDone={onChange} />,
      )}
      {notices.map((m) => (
        <div key={m.id} className={`notice ${m.meta?.modelSwitch ? "" : "danger"}`} role={m.meta?.modelSwitch ? "status" : "alert"}>
          {m.content}
        </div>
      ))}
      {task?.status === "cancelled" && (
        <div className="small dim row">
          <Ban size={13} aria-hidden="true" /> หยุดแล้ว
        </div>
      )}
    </div>
  );
  if (!showName) return body;
  return (
    <div className="msg-bot-row">
      <Avatar bot={bot} size={30} />
      {body}
    </div>
  );
}

function Composer({ chatId, running, placeholder, bots, onSent }: { chatId: string; running: boolean; placeholder: string; bots: Bot[]; onSent: () => void }) {
  const { toast } = useApp();
  const [text, setText] = useState("");
  const [files, setFiles] = useState<string[]>([]);
  const [menu, setMenu] = useState<{ q: string; start: number } | null>(null);
  const [sel, setSel] = useState(0);
  const ta = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    setText("");
    setFiles([]);
  }, [chatId]);

  const matches = menu ? bots.filter((b) => b.name.toLowerCase().includes(menu.q.toLowerCase())).slice(0, 6) : [];

  function onInput(v: string, caret: number) {
    setText(v);
    const before = v.slice(0, caret);
    const m = before.match(/(?:^|\s)@([^\s@]*)$/);
    if (m) {
      setMenu({ q: m[1], start: caret - m[1].length - 1 });
      setSel(0);
    } else setMenu(null);
  }

  function pick(b: Bot) {
    if (!menu) return;
    const caret = ta.current?.selectionStart ?? text.length;
    const v = text.slice(0, menu.start) + "@" + b.name + " " + text.slice(caret);
    setText(v);
    setMenu(null);
    requestAnimationFrame(() => {
      const pos = menu.start + b.name.length + 2;
      ta.current?.focus();
      ta.current?.setSelectionRange(pos, pos);
    });
  }

  async function send() {
    if (running || (!text.trim() && !files.length)) return;
    try {
      await chatApi.send(chatId, text, files);
      setText("");
      setFiles([]);
      onSent();
    } catch (e) {
      toast(errMsg(e));
    }
  }

  function onKey(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (menu && matches.length) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => (s + 1) % matches.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => (s - 1 + matches.length) % matches.length);
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        pick(matches[sel]);
        return;
      }
      if (e.key === "Escape") {
        setMenu(null);
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      send();
    }
  }

  async function attach() {
    const r = await open({ multiple: true });
    if (!r) return;
    const list = Array.isArray(r) ? r : [r];
    setFiles((f) => Array.from(new Set([...f, ...list])));
  }

  return (
    <form
      className="composer-wrap"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      <div className="composer-inner">
        {menu && matches.length > 0 && (
          <div className="mention-menu" role="listbox" aria-label="เลือกบอท">
            {matches.map((b, i) => (
              <button type="button" role="option" aria-selected={i === sel} key={b.id} onMouseDown={(e) => e.preventDefault()} onClick={() => pick(b)}>
                <Avatar bot={b} size={20} />
                {b.name}
              </button>
            ))}
          </div>
        )}
        <div className="composer">
          <label htmlFor="composer" className="sr-only">
            ข้อความถึงบอท
          </label>
          {files.length > 0 && (
            <div className="row wrap" style={{ gap: 6 }}>
              {files.map((f) => (
                <span className="attach-chip" key={f} title={f}>
                  {f.split(/[\\/]/).pop()}
                  <button type="button" className="icon-btn" style={{ width: 22, height: 22 }} aria-label={`เอาไฟล์ ${f} ออก`} onClick={() => setFiles((x) => x.filter((y) => y !== f))}>
                    <X size={12} />
                  </button>
                </span>
              ))}
            </div>
          )}
          <textarea
            id="composer"
            ref={ta}
            rows={2}
            value={text}
            placeholder={placeholder}
            onChange={(e) => onInput(e.target.value, e.target.selectionStart)}
            onKeyDown={onKey}
            onBlur={() => window.setTimeout(() => setMenu(null), 150)}
          />
          <div className="row" style={{ gap: 6 }}>
            <button type="button" className="icon-btn" aria-label="แนบไฟล์" onClick={attach}>
              <Paperclip size={18} />
            </button>
            <span className="small dim">ข้อมูลส่งไปที่ gateway องค์กรเท่านั้น</span>
            {running ? (
              <button type="button" className="send-btn stop spacer" aria-label="หยุดบอท" onClick={() => chatApi.stop(chatId)}>
                <Square size={14} fill="currentColor" />
              </button>
            ) : (
              <button type="submit" className="send-btn spacer" aria-label="ส่ง" disabled={!text.trim() && !files.length}>
                <ArrowUp size={16} strokeWidth={2.4} />
              </button>
            )}
          </div>
        </div>
      </div>
    </form>
  );
}

function GroupMembersButton({ chatId, title, members, onChange }: { chatId: string; title: string; members: string[]; onChange: () => void }) {
  const { bots, toast } = useApp();
  const [openList, setOpen] = useState(false);
  const [sel, setSel] = useState<string[]>(members);
  const [name, setName] = useState(title);
  useEffect(() => {
    setSel(members);
    setName(title);
  }, [members, title]);
  async function save() {
    try {
      await chatApi.updateGroup(chatId, name, sel);
      setOpen(false);
      onChange();
    } catch (e) {
      toast(errMsg(e));
    }
  }
  return (
    <>
      <button className="btn sm spacer" onClick={() => setOpen(true)}>
        + เพิ่มบอท
      </button>
      {openList && (
        <div className="overlay" role="dialog" aria-modal="true" aria-labelledby="gm-title" onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
          <div className="dialog" style={{ maxWidth: 480 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="gm-title" style={{ fontSize: 18 }}>
                สมาชิกแชทกลุ่ม
              </h1>
              <button className="icon-btn" aria-label="ปิด" onClick={() => setOpen(false)}>
                <X size={18} />
              </button>
            </div>
            <div className="field">
              <label htmlFor="gm-name">ชื่อกลุ่ม</label>
              <input id="gm-name" className="input" value={name} onChange={(e) => setName(e.target.value)} />
            </div>
            <fieldset>
              <legend>บอทในกลุ่ม (2–6 ตัว)</legend>
              <div className="grid-2">
                {bots.map((b) => (
                  <label key={b.id} className="tool-check">
                    <input
                      type="checkbox"
                      className="check"
                      checked={sel.includes(b.id)}
                      onChange={(e) => setSel((s) => (e.target.checked ? [...s, b.id] : s.filter((x) => x !== b.id)))}
                    />
                    <Avatar bot={b} size={22} /> {b.name}
                  </label>
                ))}
              </div>
            </fieldset>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn lg" onClick={() => setOpen(false)}>
                ยกเลิก
              </button>
              <button className="btn primary lg" disabled={sel.length < 2 || sel.length > 6} onClick={save}>
                บันทึก
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
