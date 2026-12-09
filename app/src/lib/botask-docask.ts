/**
 * BotAsk ↔ DocAsk knowledge MCP helpers (Settings → Computer → DocAsk).
 * Discovers DocAsk on this PC via localhost health, then Connect adds it as an MCP app.
 * Bots in Docker need the host-gateway URL (same pattern as host-desktop-bridge).
 */

import type { App } from "@/lib/api/generated/model";

export const DOCASK_MCP_PORT = 8790;
export const DOCASK_MCP_DEFAULT_URL = `http://127.0.0.1:${DOCASK_MCP_PORT}/mcp`;
export const DOCASK_MCP_DOCKER_URL = `http://host.docker.internal:${DOCASK_MCP_PORT}/mcp`;
export const DOCASK_HEALTH_URL = `http://127.0.0.1:${DOCASK_MCP_PORT}/health`;
export const DOCASK_APP_TITLE = "DocAsk";

const REACH_KEY = "botask.docaskMcpReach";

/** How the Bot container reaches DocAsk on the host. */
export type DocaskMcpReach = "loopback" | "docker";

export function getDocaskMcpReach(): DocaskMcpReach {
  try {
    return localStorage.getItem(REACH_KEY) === "docker" ? "docker" : "loopback";
  } catch {
    return "loopback";
  }
}

export function setDocaskMcpReach(reach: DocaskMcpReach): void {
  try {
    localStorage.setItem(REACH_KEY, reach);
  } catch {
    // ignore quota / private mode
  }
}

/** MCP URL to add under Connections for the chosen reach. */
export function docaskMcpUrlForReach(reach: DocaskMcpReach): string {
  return reach === "docker" ? DOCASK_MCP_DOCKER_URL : DOCASK_MCP_DEFAULT_URL;
}

/** Normalize an MCP address for equality checks (trim, strip trailing slash). */
export function normalizeMcpAddress(url: string): string {
  return url.trim().replace(/\/+$/, "").toLowerCase();
}

/** True when this address points at DocAsk’s knowledge MCP (any host, port 8790). */
export function isDocaskMcpAddress(address: string): boolean {
  const a = normalizeMcpAddress(address);
  if (!a) return false;
  const expectedLoop = normalizeMcpAddress(DOCASK_MCP_DEFAULT_URL);
  const expectedDocker = normalizeMcpAddress(DOCASK_MCP_DOCKER_URL);
  if (a === expectedLoop || a === expectedDocker) return true;
  // Same port even if host is a custom gateway IP (OPENBOT_HOST_GATEWAY).
  try {
    const u = new URL(a.includes("://") ? a : `http://${a}`);
    const port = u.port || (u.protocol === "https:" ? "443" : "80");
    if (port !== String(DOCASK_MCP_PORT)) return false;
    const path = u.pathname.replace(/\/+$/, "") || "/";
    return path === "/mcp" || path.endsWith("/mcp");
  } catch {
    return (
      a.includes(`:${DOCASK_MCP_PORT}/mcp`) ||
      a.includes(`:${DOCASK_MCP_PORT}`)
    );
  }
}

/** True when this app was added as DocAsk’s knowledge MCP. */
export function isDocaskApp(app: App): boolean {
  if (!app.address) return false;
  return isDocaskMcpAddress(app.address);
}

/** The DocAsk app already in this org’s apps list, if any. */
export function findDocaskApp(apps: App[] | undefined): App | undefined {
  if (!apps?.length) return undefined;
  return apps.find(isDocaskApp);
}

export type DocaskHealth = {
  ok: boolean;
  service?: string;
  mode?: string;
  ready: boolean;
  write?: boolean;
  mcpUrl?: string;
  error?: string;
};

/** Probe DocAsk's localhost MCP. Never throws — ready:false on failure. */
export async function fetchDocaskHealth(
  signal?: AbortSignal,
): Promise<DocaskHealth> {
  try {
    const res = await fetch(DOCASK_HEALTH_URL, {
      method: "GET",
      signal,
      cache: "no-store",
    });
    if (!res.ok) {
      return { ok: false, ready: false, error: `HTTP ${res.status}` };
    }
    const data = (await res.json()) as DocaskHealth;
    return {
      ok: Boolean(data.ok),
      ready: Boolean(data.ready),
      write: Boolean(data.write),
      service: data.service,
      mode: data.mode,
      mcpUrl: data.mcpUrl ?? DOCASK_MCP_DEFAULT_URL,
    };
  } catch (err) {
    return {
      ok: false,
      ready: false,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}

/** Status line for Settings after a health probe. */
export function docaskStatusLabel(health: DocaskHealth | null): string {
  if (!health) return "กำลังค้นหา DocAsk…";
  if (health.ready) {
    return health.write
      ? "พบ DocAsk — พร้อมอ่านและบันทึกความรู้"
      : "พบ DocAsk — พร้อมอ่านความรู้";
  }
  if (health.ok) {
    return "พบ DocAsk แต่ยังไม่เปิดสิทธิ์โปรแกรมอื่นใน Settings";
  }
  return "ยังไม่พบ DocAsk บนเครื่องนี้";
}
