import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { asProblem, InlineFailure, type Problem } from "./Problem";

/** One fixed drive from `list_storage_drives`. */
export type StorageDrive = {
  letter: string;
  free: number;
  canHold: boolean;
  reason?: string | null;
  suggestedRoot: string;
};

const GB = 1024 ** 3;

function gigabytes(bytes: number): string {
  return `${Math.max(0, Math.round((bytes / GB) * 10) / 10)}\u00a0GB free`;
}

function driveOf(path: string): string | null {
  const m = path.trim().match(/^([A-Za-z]):/);
  return m ? `${m[1].toUpperCase()}:` : null;
}

/**
 * Welcome → Self-Contained: pick which drive holds the install folder and Podman disk.
 * Setting the root updates machine home so the 40 GB space check follows that drive.
 */
export function StorageDrivePicker({
  root,
  onRootChange,
}: {
  root: string;
  onRootChange: (root: string) => void;
}) {
  const [drives, setDrives] = useState<StorageDrive[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<Problem | null>(null);
  const selected = driveOf(root);

  useEffect(() => {
    let active = true;
    invoke<StorageDrive[]>("list_storage_drives")
      .then((list) => {
        if (active) setDrives(list);
      })
      .catch(() => {
        if (active) setDrives([]);
      });
    return () => {
      active = false;
    };
  }, []);

  if (drives == null) return null;
  if (drives.length === 0) return null;

  const pick = (drive: StorageDrive) => {
    if (!drive.canHold || busy) return;
    const previous = root;
    setProblem(null);
    setBusy(true);
    // Update the label immediately so the click is obvious; revert if native rejects it.
    onRootChange(drive.suggestedRoot);
    invoke<string>("set_install_root", { root: drive.suggestedRoot })
      .then((next) => {
        onRootChange(next);
      })
      .catch((thrown: unknown) => {
        onRootChange(previous);
        setProblem(asProblem(thrown));
      })
      .finally(() => setBusy(false));
  };

  return (
    <section className="storage-drive" aria-labelledby="storage-drive-heading">
      <h3 id="storage-drive-heading">Where to store BotAsk</h3>
      <p className="lede">
        Pick a drive with enough free space (about 40&nbsp;GB). The Bot computer
        disk goes here — not only the app shortcut.
      </p>
      {problem && <InlineFailure problem={problem} />}
      <div className="row storage-drive-row">
        {drives.map((drive) => {
          const chosen = selected === drive.letter;
          return (
            <button
              key={drive.letter}
              type="button"
              className={chosen ? "chosen" : undefined}
              disabled={!drive.canHold || busy}
              title={drive.reason ?? drive.suggestedRoot}
              onClick={() => pick(drive)}
            >
              {drive.letter} · {gigabytes(drive.free)}
              {!drive.canHold && drive.reason ? ` (${drive.reason})` : ""}
            </button>
          );
        })}
      </div>
      {root.trim() ? (
        <p className="caution">
          Folder: <code>{root.trim()}</code>
          {busy ? " · Updating…" : ""}
        </p>
      ) : null}
    </section>
  );
}
