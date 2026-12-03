import { ReactNode, useEffect, useState } from "react";
import { Loader2, X } from "lucide-react";
import { AppEntry, appsApi, errMsg } from "../lib/api";
import { useApp } from "../lib/store";
import { McpPlugins } from "../components/McpPlugins";
import { RdpHosts } from "../components/RdpHosts";

const EXTS = [".docx", ".xlsx", ".pdf", ".csv", ".pptx"];

/** Connect: local apps the bots open files with, and (M6) the sites the bot's Chrome is logged in to. */
export default function Connect({ webSection }: { webSection?: ReactNode }) {
  const { settings, setSettings, toast, openBot, bots } = useApp();
  const [apps, setApps] = useState<AppEntry[]>([]);
  const [scanning, setScanning] = useState(false);
  const [editOpen, setEditOpen] = useState(false);
  const [map, setMap] = useState<Record<string, string>>(settings.openWith);

  useEffect(() => {
    appsApi.list().then((a) => (a.length ? setApps(a) : rescan()));
  }, []);

  async function rescan() {
    setScanning(true);
    try {
      setApps(await appsApi.scan());
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setScanning(false);
    }
  }

  async function saveMap() {
    try {
      setSettings(await appsApi.setOpenWith(map));
      setEditOpen(false);
    } catch (e) {
      toast(errMsg(e));
    }
  }

  const docApps = apps.filter((a) => a.name !== "CaseAsk");
  const main = bots.find((b) => b.isMain);
  const withList = Object.entries(settings.openWith).filter(([k]) => EXTS.includes(k));

  return (
    <div className="page">
      <div className="page-inner" style={{ maxWidth: 960 }}>
        {main && (
          <button className="back-link" onClick={() => openBot(main.id)}>
            ← กลับไปที่แชท
          </button>
        )}
        <div className="col" style={{ gap: 4 }}>
          <h1>Connect</h1>
          <span className="dim" style={{ fontSize: 13 }}>
            แอปในเครื่อง · ปลั๊กอิน MCP · เครื่อง RDP · เว็บที่ Chrome ของบอท login ไว้
          </span>
        </div>

        <section className="section" style={{ gap: 12 }}>
          <div className="row" style={{ justifyContent: "space-between", gap: 12 }}>
            <h2>แอปในเครื่อง</h2>
            <button className="btn sm" onClick={rescan} disabled={scanning}>
              {scanning && <Loader2 size={14} className="spin" />} สแกนใหม่
            </button>
          </div>
          <div className="grid-3">
            {docApps.map((a) => (
              <div key={a.name} className={`card ${a.found ? "" : "dashed"}`} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div className="row" style={{ justifyContent: "space-between" }}>
                  <span style={{ fontWeight: 500, color: a.found ? "var(--text)" : "var(--text-2)" }}>{a.name}</span>
                  <span className="small" style={{ color: a.found ? "var(--ok)" : "var(--dim)" }}>
                    {a.found ? "ตรวจพบ" : "ไม่พบ"}
                  </span>
                </div>
                <span className="small dim">
                  {a.found ? a.extra?.desc : a.name.endsWith("Craft") ? "ลงผ่าน ArtCraft Launcher" : a.extra?.desc}
                  {a.name === "DocAsk" && a.found && (a.extra?.cli ? " · เปิดเครื่องมือค้นเอกสารให้บอทแล้ว" : " · ไม่พบ docask-cli.exe (ซ่อนเครื่องมือ)")}
                </span>
              </div>
            ))}
          </div>
          <div className="row wrap" style={{ gap: 12, fontSize: 13, paddingTop: 4 }}>
            <span className="dim">เปิดไฟล์ด้วย:</span>
            {withList.map(([ext, app], i) => (
              <span key={ext} className="row" style={{ gap: 12 }}>
                <span>
                  {ext} → {app}
                </span>
                {i < withList.length - 1 && <span style={{ color: "#4A4E55" }}>·</span>}
              </span>
            ))}
            <button
              className="link-btn spacer"
              onClick={() => {
                setMap(settings.openWith);
                setEditOpen(true);
              }}
            >
              เปลี่ยน
            </button>
          </div>
          <span className="small dim">CaseAsk: ยังไม่เชื่อมต่อ — BotAsk ไม่อ่าน session หรือ cookie ของแอปอื่น</span>
        </section>

        <McpPlugins />
        <RdpHosts />

        {webSection}
      </div>

      {editOpen && (
        <div className="overlay" onKeyDown={(e) => e.key === "Escape" && setEditOpen(false)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="ow-title" style={{ maxWidth: 480 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h1 id="ow-title" style={{ fontSize: 18 }}>
                เปิดไฟล์ด้วย
              </h1>
              <button className="icon-btn" aria-label="ปิด" onClick={() => setEditOpen(false)}>
                <X size={18} />
              </button>
            </div>
            {EXTS.map((ext) => (
              <div key={ext} className="row" style={{ gap: 12 }}>
                <label htmlFor={`ow-${ext}`} className="mono" style={{ width: 60 }}>
                  {ext}
                </label>
                <select id={`ow-${ext}`} className="select" value={map[ext] ?? ""} onChange={(e) => setMap({ ...map, [ext]: e.target.value })}>
                  <option value="">แอปเริ่มต้นของ Windows</option>
                  {docApps.map((a) => (
                    <option key={a.name} value={a.name}>
                      {a.name}
                      {a.found ? "" : " (ไม่พบ)"}
                    </option>
                  ))}
                </select>
              </div>
            ))}
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn lg" onClick={() => setEditOpen(false)}>
                ยกเลิก
              </button>
              <button className="btn primary lg" onClick={saveMap}>
                บันทึก
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
