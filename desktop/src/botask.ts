/**
 * BotAsk product switches for this Desktop fork of the personal OpenBot app.
 * User-facing copy uses PRODUCT_NAME — never "OpenBot Cloud" / Business marketing.
 */

/** This checkout ships as BotAsk Desktop. */
export const IS_BOTASK = true;

/** Name shown in Desktop lockup, Welcome, and setup headings. */
export const PRODUCT_NAME = "BotAsk";

/**
 * Default BotAsk path: do not download Podman / the Linux Bot computer (~40 GB).
 * Open the web app instead; optional full Self-Contained install stays behind a secondary action.
 */
export function botaskSkipsVirtualComputer(): boolean {
  return IS_BOTASK;
}

/** Web app the light path opens (local Vite / compose front door). */
export const BOTASK_WEB_URL = "http://127.0.0.1:3010";
