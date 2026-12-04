/**
 * BotAsk product flags for this fork of OpenBot.
 *
 * Prefer these over deleting CopilotKit routes: hide user-facing Business /
 * CopilotKit marketing UI while keeping upstream paths mergeable (SPEC phase 2).
 */

/** This checkout ships as BotAsk, not upstream OpenBot branding. */
export const IS_BOTASK = true;

/** Hide OpenBot for Business nav, home offer, and related marketing entry points. */
export function showOpenBotForBusinessUi(): boolean {
  return !IS_BOTASK;
}

/** Hide CopilotKit account / dashboard marketing links that are not Intelligence license. */
export function showCopilotKitAccountUi(): boolean {
  return !IS_BOTASK;
}

/**
 * Phase 6 RDP / Windows-over-Remote-Desktop UI. Off until `BOTASK_RDP=1` (or
 * `VITE_BOTASK_RDP=1` for the web app). Credentials stay in Vault; this flag only
 * shows the Settings form and session shell — the `rdp-bridge` MCP is separate.
 */
export function isBotaskRdpEnabled(): boolean {
  if (!IS_BOTASK) return false;
  if (typeof process !== "undefined" && process.env?.BOTASK_RDP === "1") {
    return true;
  }
  try {
    // Vite inlines import.meta.env.VITE_* at build time.
    return import.meta.env?.VITE_BOTASK_RDP === "1";
  } catch {
    return false;
  }
}
