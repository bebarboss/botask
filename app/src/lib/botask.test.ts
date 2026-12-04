import { describe, expect, test } from "bun:test";
import {
  IS_BOTASK,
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
});
