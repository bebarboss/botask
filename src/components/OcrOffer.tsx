import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Loader2 } from "lucide-react";
import { errMsg, ocrApi, OcrStatus } from "../lib/api";

const mb = (b: number) => `${Math.round(b / 1_000_000).toLocaleString("th-TH")} MB`;

type Progress = { downloaded: number; total: number; file: string; done: boolean; error: string | null };

/** Download progress + start/cancel. Used by the popup and by Settings. */
export function OcrDownload({ status, onChange }: { status: OcrStatus; onChange: (s: OcrStatus) => void }) {
  const [p, setP] = useState<Progress | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    const u = listen<Progress>("ocr-download", (e) => {
      setP(e.payload.done ? null : e.payload);
      if (e.payload.done) {
        if (e.payload.error) setError(e.payload.error);
        ocrApi.status().then(onChange);
      }
    });
    return () => {
      u.then((f) => f());
    };
  }, [onChange]);

  if (status.installed) return <span className="small">ติดตั้งแล้ว · {status.model}</span>;
  if (p || status.downloading) {
    const pct = p && p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
    return (
      <div className="col" style={{ gap: 6 }}>
        <div className="row small" style={{ justifyContent: "space-between" }}>
          <span>
            <Loader2 size={13} className="spin" aria-hidden="true" /> กำลังดาวน์โหลด {p?.file}
          </span>
          <span className="mono">
            {p ? `${mb(p.downloaded)} / ${mb(p.total)}` : ""} ({pct}%)
          </span>
        </div>
        <div className="bar" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label="ความคืบหน้าการดาวน์โหลด">
          <div style={{ width: `${pct}%` }} />
        </div>
        <button className="btn sm quiet" style={{ alignSelf: "flex-start" }} onClick={() => ocrApi.cancel()}>
          ยกเลิก
        </button>
      </div>
    );
  }
  return (
    <div className="col" style={{ gap: 6 }}>
      <button
        className="btn sm primary"
        style={{ alignSelf: "flex-start" }}
        onClick={() => {
          setError("");
          ocrApi.download().then(onChange).catch((e) => setError(errMsg(e)));
        }}
      >
        ดาวน์โหลด ({mb(status.sizeBytes)})
      </button>
      {error && <span className="small" style={{ color: "#FFB4B4" }}>{error}</span>}
    </div>
  );
}

/** Popup: no model on the gateway reads images → offer the on-device OCR model. */
export function OcrOffer({ status, onClose, onChange }: { status: OcrStatus; onClose: () => void; onChange: (s: OcrStatus) => void }) {
  return (
    <div className="overlay" onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="ocr-title" style={{ maxWidth: 480 }}>
        <h2 id="ocr-title" style={{ marginTop: 0 }}>
          ให้บอทอ่านรูปและเอกสารสแกนได้
        </h2>
        <p className="small" style={{ lineHeight: 1.7 }}>
          ไม่มีโมเดลบน gateway ที่อ่านรูปได้ ดาวน์โหลด <b>Typhoon OCR</b> (typhoon-ai) มาไว้ในเครื่องเพื่ออ่านข้อความจากรูปและ PDF ที่เป็นภาพสแกนได้
        </p>
        <ul className="small" style={{ lineHeight: 1.7, paddingLeft: 18 }}>
          <li>ขนาด {mb(status.sizeBytes)} ดาวน์โหลดครั้งเดียว</li>
          <li>ทำงานบนเครื่องนี้ เอกสารไม่ออกนอกเครื่อง</li>
          <li>ดาวน์โหลดทีหลังได้ที่ ตั้งค่า › การอ่านรูปภาพ</li>
        </ul>
        <OcrDownload status={status} onChange={onChange} />
        <div className="row" style={{ justifyContent: "flex-end", marginTop: 12 }}>
          <button className="btn sm quiet" onClick={onClose}>
            {status.installed ? "ปิด" : "ไว้ทีหลัง"}
          </button>
        </div>
      </div>
    </div>
  );
}
