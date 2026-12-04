/**
 * BotAsk RDP targets (phase 6): metadata only in the browser.
 *
 * Passwords are never stored here. The Settings form names a Vault secret; the
 * future `rdp-bridge` MCP reads that secret server-side (DECISIONS.md).
 */

export type BotaskRdpTarget = {
  id: string;
  name: string;
  /** Host or host:port (default port 3389). */
  address: string;
  username: string;
  /** Display name of the Vault secret that holds the password. */
  vaultSecretName: string;
  /** Preferred session size, e.g. "1280x800". */
  screenSize: "1280x800" | "1440x900" | "1920x1080";
  askBeforeSession: boolean;
  endAfterMinutes: number | null;
};

const STORAGE_KEY = "botask-rdp-targets";

export function listBotaskRdpTargets(): BotaskRdpTarget[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(isTarget);
  } catch {
    return [];
  }
}

export function saveBotaskRdpTargets(targets: BotaskRdpTarget[]): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify(targets));
}

function isTarget(value: unknown): value is BotaskRdpTarget {
  if (!value || typeof value !== "object") return false;
  const t = value as BotaskRdpTarget;
  return (
    typeof t.id === "string" &&
    typeof t.name === "string" &&
    typeof t.address === "string" &&
    typeof t.username === "string" &&
    typeof t.vaultSecretName === "string"
  );
}
