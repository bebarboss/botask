import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, ocrApi, OcrStatus, Settings } from "./lib/api";
import { OcrOffer } from "./components/OcrOffer";
import { AppProvider, useApp } from "./lib/store";
import Setup from "./pages/Setup";
import { Sidebar } from "./components/Sidebar";
import { ChatView } from "./components/ChatView";
import { NewBotDialog } from "./components/NewBotDialog";
import BotDetails from "./pages/BotDetails";
import Approvals from "./pages/Approvals";
import { CodingPane } from "./components/CodingPane";
import Connect from "./pages/Connect";
import SettingsPage from "./pages/SettingsPage";
import { ComputerPane } from "./components/ComputerPane";
import { WebSites } from "./components/WebSites";
import { BotRoutines, RoutinesPage, SaveAsRoutine, useRoutines } from "./components/Routines";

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
  const { list: routines } = useRoutines();
  let page;
  switch (route.page) {
    case "chat":
      page = (
        <ChatView
          chatId={route.chatId}
          right={(d, live, reload) => (d.chat.workspace ? <CodingPane detail={d} live={live} onChange={reload} /> : <ComputerPane detail={d} live={live} />)}
          footerExtra={(d) => {
            const last = d.tasks[d.tasks.length - 1];
            return d.chat.kind !== "routine" && last?.status === "done" && last.steps > 0 ? <SaveAsRoutine chatId={d.chat.id} /> : null;
          }}
        />
      );
      break;
    case "bot":
      page = <BotDetails botId={route.botId} routines={<BotRoutines botId={route.botId} />} />;
      break;
    case "approvals":
      page = <Approvals />;
      break;
    case "routines":
      page = <RoutinesPage />;
      break;
    case "settings":
      page = <SettingsPage section={route.section} />;
      break;
    case "connect":
      page = <Connect webSection={<WebSites />} />;
      break;
    default:
      page = <div className="empty" style={{ flex: 1 }} />;
  }
  return (
    <div className="shell">
      <Sidebar routineCount={routines.length} />
      <div className="main" style={{ flexDirection: "row" }}>
        {page}
      </div>
      {newBotOpen && <NewBotDialog />}
      <OcrOfferWatch />
    </div>
  );
}

/** After a vision check (key test, new key, "ตรวจใหม่"): no model reads images → offer the
 *  on-device OCR model once, unless it is installed or the user chose "ไว้ทีหลัง". */
function OcrOfferWatch() {
  const [offer, setOffer] = useState<OcrStatus | null>(null);
  useEffect(() => {
    const check = async () => {
      const [v, o] = await Promise.all([ocrApi.visionStatus(), ocrApi.status()]);
      if (v.none && !o.installed && !v.ocrOfferDismissed) setOffer(o);
    };
    const u = listen<{ finished: boolean }>("vision-check", (e) => {
      if (e.payload.finished) check().catch(() => {});
    });
    return () => {
      u.then((f) => f());
    };
  }, []);
  if (!offer) return null;
  return (
    <OcrOffer
      status={offer}
      onChange={setOffer}
      onClose={() => {
        if (!offer.installed) ocrApi.dismissOffer().catch(() => {});
        setOffer(null);
      }}
    />
  );
}
