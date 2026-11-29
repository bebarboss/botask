import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, Bot, botApi, Chat, chatApi, errMsg, Settings } from "./api";

export type Route =
  | { page: "chat"; chatId: string }
  | { page: "home" }
  | { page: "bot"; botId: string }
  | { page: "approvals" }
  | { page: "routines" }
  | { page: "connect" }
  | { page: "settings"; section?: string }
  | { page: "logs" };

type Ctx = {
  settings: Settings;
  setSettings: (s: Settings) => void;
  bots: Bot[];
  chats: Chat[];
  pending: number;
  route: Route;
  go: (r: Route) => void;
  refresh: () => Promise<void>;
  toast: (msg: string) => void;
  /** open (or create) the chat of a bot */
  openBot: (botId: string) => Promise<void>;
  newBotOpen: boolean;
  setNewBotOpen: (v: boolean) => void;
  botById: (id?: string | null) => Bot | undefined;
};

const C = createContext<Ctx | null>(null);

export function useApp(): Ctx {
  const c = useContext(C);
  if (!c) throw new Error("no app context");
  return c;
}

export function AppProvider({ initial, children }: { initial: Settings; children: ReactNode }) {
  const [settings, setSettings] = useState(initial);
  const [bots, setBots] = useState<Bot[]>([]);
  const [chats, setChats] = useState<Chat[]>([]);
  const [pending, setPending] = useState(0);
  const [route, setRoute] = useState<Route>({ page: "home" });
  const [toastMsg, setToastMsg] = useState("");
  const [newBotOpen, setNewBotOpen] = useState(false);

  const toast = useCallback((m: string) => {
    setToastMsg(m);
    window.setTimeout(() => setToastMsg((x) => (x === m ? "" : x)), 4200);
  }, []);

  const refresh = useCallback(async () => {
    try {
      const [b, c, a, s] = await Promise.all([botApi.list(), chatApi.list(), chatApi.approvals(true), api.getSettings()]);
      setBots(b);
      setChats(c);
      setPending(a.length);
      setSettings(s);
    } catch (e) {
      toast(errMsg(e));
    }
  }, [toast]);

  const recount = useCallback(() => {
    chatApi
      .approvals(true)
      .then((a) => setPending(a.length))
      .catch(() => {});
  }, []);

  // re-count when moving between pages too (cheap, keeps the badge honest)
  useEffect(() => {
    recount();
  }, [route, recount]);

  useEffect(() => {
    refresh();
    const subs = [
      // always re-count from the list — an event payload can arrive out of order
      listen("approvals-changed", () => recount()),
      listen("approval", () => recount()),
      listen("approval-resolved", () => recount()),
      listen("agent", (e) => {
        const t = (e.payload as { type: string }).type;
        if (t === "started" || t === "chat_idle") chatApi.list().then(setChats);
      }),
      listen<{ route: Route }>("navigate", (e) => setRoute(e.payload.route)),
      listen("bots-changed", () => botApi.list().then(setBots)),
    ];
    return () => {
      subs.forEach((p) => p.then((u) => u()));
    };
  }, [refresh, recount]);

  const openBot = useCallback(
    async (botId: string) => {
      try {
        const chat = await chatApi.openBot(botId);
        setChats((cs) => (cs.some((c) => c.id === chat.id) ? cs : [chat, ...cs]));
        setRoute({ page: "chat", chatId: chat.id });
      } catch (e) {
        toast(errMsg(e));
      }
    },
    [toast],
  );

  // land on the main bot's chat
  useEffect(() => {
    if (route.page === "home" && bots.length) {
      const main = bots.find((b) => b.isMain) ?? bots[0];
      openBot(main.id);
    }
  }, [route.page, bots, openBot]);

  const value = useMemo<Ctx>(
    () => ({
      settings,
      setSettings,
      bots,
      chats,
      pending,
      route,
      go: setRoute,
      refresh,
      toast,
      openBot,
      newBotOpen,
      setNewBotOpen,
      botById: (id) => bots.find((b) => b.id === id),
    }),
    [settings, bots, chats, pending, route, refresh, toast, openBot, newBotOpen],
  );

  return (
    <C.Provider value={value}>
      {children}
      {toastMsg && (
        <div className="toast" role="status">
          {toastMsg}
        </div>
      )}
    </C.Provider>
  );
}
