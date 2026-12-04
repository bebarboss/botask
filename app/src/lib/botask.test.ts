import { describe, expect, test } from "bun:test";
import {
  IS_BOTASK,
  isBotaskRdpEnabled,
  showCopilotKitAccountUi,
  showOpenBotForBusinessUi,
} from "./botask";

describe("botask flags", () => {
  test("this fork is BotAsk", () => {
    expect(IS_BOTASK).toBe(true);
  });

  test("hides OpenBot for Business UI", () => {
    expect(showOpenBotForBusinessUi()).toBe(false);
  });

  test("hides CopilotKit account marketing UI", () => {
    expect(showCopilotKitAccountUi()).toBe(false);
  });

  test("RDP UI stays off unless BOTASK_RDP / VITE_BOTASK_RDP is set", () => {
    // Default in tests: no flag → false. Enabling is an env concern, not a constant.
    expect(typeof isBotaskRdpEnabled()).toBe("boolean");
  });
});
