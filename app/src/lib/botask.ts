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
