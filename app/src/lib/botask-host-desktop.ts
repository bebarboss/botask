/**
 * BotAsk host-desktop preference + bridge helpers (Settings → Computer).
 * Mode is local-only; the bridge itself runs as a separate process on Windows.
 */

export type BotaskComputerMode = "isolated" | "host";

const MODE_KEY = "botask.computerMode";

export const HOST_DESKTOP_BRIDGE_DEFAULT_URL = "http://127.0.0.1:8788";
export const HOST_DESKTOP_MCP_URL = `${HOST_DESKTOP_BRIDGE_DEFAULT_URL}/mcp`;
export const HOST_DESKTOP_HEALTH_URL = `${HOST_DESKTOP_BRIDGE_DEFAULT_URL}/health`;
export const HOST_DESKTOP_SCREENSHOT_URL = `${HOST_DESKTOP_BRIDGE_DEFAULT_URL}/screenshot`;

export function getBotaskComputerMode(): BotaskComputerMode {
  try {
    const v = localStorage.getItem(MODE_KEY);
    return v === "host" ? "host" : "isolated";
  } catch {
    return "isolated";
  }
}

export function setBotaskComputerMode(mode: BotaskComputerMode): void {
  try {
    localStorage.setItem(MODE_KEY, mode);
  } catch {
    // ignore quota / private mode
  }
}

export type HostDesktopHealth = {
  ok: boolean;
  service?: string;
  mode?: string;
  ready: boolean;
  platform?: string;
  mcpUrl?: string;
  error?: string;
};

/** Probe the localhost bridge. Never throws — returns ready:false on failure. */
export async function fetchHostDesktopHealth(
  signal?: AbortSignal,
): Promise<HostDesktopHealth> {
  try {
    const res = await fetch(HOST_DESKTOP_HEALTH_URL, {
      method: "GET",
      signal,
      cache: "no-store",
    });
    if (!res.ok) {
      return { ok: false, ready: false, error: `HTTP ${res.status}` };
    }
    const data = (await res.json()) as HostDesktopHealth;
    return {
      ok: Boolean(data.ok),
      ready: Boolean(data.ready),
      service: data.service,
      mode: data.mode,
      platform: data.platform,
      mcpUrl: data.mcpUrl,
    };
  } catch (err) {
    return {
      ok: false,
      ready: false,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}
