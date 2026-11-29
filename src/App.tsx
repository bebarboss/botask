import { useEffect, useState } from "react";
import { api, Settings } from "./lib/api";
import { AppProvider, useApp } from "./lib/store";
import Setup from "./pages/Setup";
import { Sidebar } from "./components/Sidebar";
import { ChatView } from "./components/ChatView";
import { NewBotDialog } from "./components/NewBotDialog";
import BotDetails from "./pages/BotDetails";
import Approvals from "./pages/Approvals";
import { CodingPane } from "./components/CodingPane";
import Connect from "./pages/Connect";
import { ComputerPane } from "./components/ComputerPane";
import { WebSites } from "./components/WebSites";

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  useEffect(() => {
    api.getSettings().then(setSettings);
  }, []);
  if (!settings) return null;
  if (!settings.setupDone) return <Setup onDone={setSettings} />;
  return (
    <AppProvider initial={settings}>
      <Shell />
    </AppProvider>
  );
}

function Shell() {
  const { route, newBotOpen } = useApp();
  let page;
  switch (route.page) {
    case "chat":
      page = <ChatView chatId={route.chatId} right={(d, live, reload) => (d.chat.workspace ? <CodingPane detail={d} live={live} onChange={reload} /> : <ComputerPane detail={d} live={live} />)} />;
      break;
    case "bot":
      page = <BotDetails botId={route.botId} />;
      break;
    case "approvals":
      page = <Approvals />;
      break;
    case "connect":
      page = <Connect webSection={<WebSites />} />;
      break;
    default:
      page = <div className="empty" style={{ flex: 1 }} />;
  }
  return (
    <div className="shell">
      <Sidebar routineCount={0} />
      <div className="main" style={{ flexDirection: "row" }}>
        {page}
      </div>
      {newBotOpen && <NewBotDialog />}
    </div>
  );
}
