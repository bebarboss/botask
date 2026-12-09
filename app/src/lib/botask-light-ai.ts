/**
 * BotAsk light path: remember which AI the person connected when the server list stays empty
 * (env-locked / Claude plan without a ready harness yet). Desktop also keeps
 * `%APPDATA%/BotAsk/light-ai-choice.txt`; this is the web app's half so Settings can show it
 * without waiting for getAiConnection.
 */
import { queryOptions } from "@tanstack/react-query";
import { IS_BOTASK } from "@/lib/botask";
import { invokeDesktop } from "@/lib/desktop/queries";
import { desktopShell } from "@/lib/desktop/shell";

const KEY = "botask.light-ai";

export type BotaskLightAi = {
  provider: string;
  login: string;
};

export function readBotaskLightAi(): BotaskLightAi | null {
  if (!IS_BOTASK) return null;
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<BotaskLightAi>;
    if (
      typeof parsed.provider !== "string" ||
      typeof parsed.login !== "string" ||
      !parsed.provider ||
      !parsed.login
    )
      return null;
    return { provider: parsed.provider, login: parsed.login };
  } catch {
    return null;
  }
}

export function rememberBotaskLightAi(choice: BotaskLightAi): void {
  if (!IS_BOTASK) return;
  try {
    localStorage.setItem(KEY, JSON.stringify(choice));
  } catch {
    // Private mode / quota: Desktop file still holds the choice.
  }
}

/**
 * Light-path memory for Settings. Prefer Desktop WebView; also allow when a choice was saved
 * in this origin (same machine's BotAsk session).
 */
export function botaskLightAiFallback(): BotaskLightAi | null {
  if (!IS_BOTASK) return null;
  if (desktopShell() === null && !readBotaskLightAi()) return null;
  return readBotaskLightAi();
}

/** Desktop's `%APPDATA%/BotAsk/light-ai-choice.txt`, synced into localStorage when present. */
export function botaskLightAiQueryOptions() {
  return queryOptions({
    queryKey: ["botask-light-ai"] as const,
    queryFn: async (): Promise<BotaskLightAi | null> => {
      if (!IS_BOTASK || desktopShell() === null) return readBotaskLightAi();
      try {
        const choice = await invokeDesktop<BotaskLightAi | null>(
          "botask_light_ai_choice",
        );
        if (choice?.provider && choice.login) {
          rememberBotaskLightAi(choice);
          return choice;
        }
      } catch {
        // Older Desktop binary: fall back to whatever this origin already stored.
      }
      return readBotaskLightAi();
    },
    staleTime: 30_000,
  });
}
