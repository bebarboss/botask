import { invoke } from "@tauri-apps/api/core";
import { FileSpreadsheet, FileText, File as FileIcon } from "lucide-react";
import { errMsg } from "../lib/api";
import { useApp } from "../lib/store";

export type FileMeta = { path: string; name: string; app?: string | null };

/** A document the bot made: icon, name, "เปิดใน <แอป>" and "เปิดโฟลเดอร์". */
export function FileCard({ f }: { f: FileMeta }) {
  const { toast } = useApp();
  const ext = f.name.split(".").pop()?.toLowerCase() ?? "";
  const Icon = ext === "xlsx" || ext === "csv" ? FileSpreadsheet : ext === "docx" || ext === "pdf" || ext === "md" || ext === "txt" ? FileText : FileIcon;
  const run = (cmd: string) => invoke(cmd, { path: f.path }).catch((e) => toast(errMsg(e)));
  return (
    <div className="file-card">
      <Icon size={20} color="#7CB4FF" aria-hidden="true" />
      <span className="name" title={f.path}>
        {f.name}
      </span>
      <button className="link-btn" onClick={() => run("open_file")}>
        เปิดใน {f.app || "แอปเริ่มต้น"}
      </button>
      <button className="link-btn" onClick={() => run("reveal_file")}>
        เปิดโฟลเดอร์
      </button>
    </div>
  );
}
