import { useEffect, useState } from "react";
import { api, Settings } from "./lib/api";
import Setup from "./pages/Setup";

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  useEffect(() => {
    api.getSettings().then(setSettings);
  }, []);
  if (!settings) return null;
  if (!settings.setupDone) return <Setup onDone={setSettings} />;
  return (
    <div className="shell">
      <nav className="sidebar" aria-label="บอทและแชท">
        <div className="row" style={{ padding: "4px 6px" }}>
          <div className="logo">B</div>
          <span style={{ fontWeight: 600, fontSize: 15 }}>BotAsk</span>
        </div>
      </nav>
      <main className="main">
        <div className="empty">ยังไม่มีแชท</div>
      </main>
    </div>
  );
}
