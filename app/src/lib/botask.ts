/**
 * BotAsk product flags for this fork of OpenBot.
 *
 * Prefer these over deleting CopilotKit routes: hide user-facing Business /
 * CopilotKit marketing UI while keeping upstream paths mergeable (SPEC phase 2).
 */

import { appConfig } from "@/lib/generated/application-config";

/** This checkout ships as BotAsk, not upstream OpenBot branding. */
export const IS_BOTASK = true;

/**
 * Rewrite upstream product names in a sentence the person sees (API problems, Desktop
 * fallbacks). Leaves code identifiers alone — only whole words as they appear in copy.
 */
export function brandUserText(text: string): string {
  if (!IS_BOTASK || !text) return text;
  const name = appConfig.brand.productName;
  return text
    .replaceAll("OpenBot Desktop", name)
    .replaceAll("OpenBot Mobile", name)
    .replaceAll("OpenBot Cloud", name)
    .replaceAll("OpenBot", name);
}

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

/**
 * Opt-in UI for controlling this Windows PC via `host-desktop-bridge` (localhost MCP).
 * Off until `BOTASK_HOST_DESKTOP=1` (or `VITE_BOTASK_HOST_DESKTOP=1`). Does not start the
 * bridge by itself — see `botask/host-desktop-bridge/README.md`.
 */
export function isBotaskHostDesktopEnabled(): boolean {
  if (!IS_BOTASK) return false;
  if (typeof process !== "undefined" && process.env?.BOTASK_HOST_DESKTOP === "1") {
    return true;
  }
  try {
    return import.meta.env?.VITE_BOTASK_HOST_DESKTOP === "1";
  } catch {
    return false;
  }
}

/**
 * Settings UI to wire DocAsk as a localhost knowledge MCP. Always on for the
 * BotAsk fork — DocAsk still must be installed and `docask-cli serve` running.
 */
export function isBotaskDocaskEnabled(): boolean {
  return IS_BOTASK;
}
