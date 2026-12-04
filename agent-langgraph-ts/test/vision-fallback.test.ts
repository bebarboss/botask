import assert from "node:assert/strict";
import { test } from "node:test";
import { HumanMessage, SystemMessage } from "@langchain/core/messages";
import {
  applyVisionFallback,
  describeImageLocally,
  visionFallbackEnabled,
} from "../src/vision-fallback.ts";

test("vision fallback stays off unless BOTASK_VISION_FALLBACK=1", () => {
  assert.equal(visionFallbackEnabled({}), false);
  assert.equal(visionFallbackEnabled({ BOTASK_VISION_FALLBACK: "0" }), false);
  assert.equal(visionFallbackEnabled({ BOTASK_VISION_FALLBACK: "1" }), true);
});

test("describeImageLocally wraps the model reply", async () => {
  const fetchImpl: typeof fetch = async () =>
    new Response(
      JSON.stringify({
        choices: [{ message: { content: "A teal square with a B." } }],
      }),
      { status: 200 },
    );
  const text = await describeImageLocally(
    "data:image/png;base64,aaa",
    { VISION_FALLBACK_MODEL: "gemma3:4b" },
    fetchImpl,
  );
  assert.equal(text, "[Image description: A teal square with a B.]");
});

test("applyVisionFallback replaces image_url parts on HumanMessage", async () => {
  const fetchImpl: typeof fetch = async () =>
    new Response(
      JSON.stringify({
        choices: [{ message: { content: "office desk" } }],
      }),
      { status: 200 },
    );
  const before = [
    new SystemMessage("You are a bot."),
    new HumanMessage({
      content: [
        { type: "text", text: "What is this?" },
        {
          type: "image_url",
          image_url: { url: "data:image/png;base64,abc" },
        },
      ],
    }),
  ];
  const off = await applyVisionFallback(before, {}, fetchImpl);
  assert.equal(off, before);

  const on = await applyVisionFallback(
    before,
    { BOTASK_VISION_FALLBACK: "1" },
    fetchImpl,
  );
  assert.ok(on[1] instanceof HumanMessage);
  const content = on[1].content as Array<{ type: string; text?: string }>;
  assert.equal(content.length, 2);
  assert.equal(content[0]?.text, "What is this?");
  assert.equal(content[1]?.type, "text");
  assert.equal(content[1]?.text, "[Image description: office desk]");
});
