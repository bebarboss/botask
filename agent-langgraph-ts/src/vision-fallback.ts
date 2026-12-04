/**
 * BotAsk phase 3.5 — local vision fallback.
 *
 * When `BOTASK_VISION_FALLBACK=1`, every `image_url` part on a HumanMessage is described
 * through a local Ollama vision model and replaced with `[Image description: …]` so a
 * tool-capable but blind primary model still gets the picture. Images never leave the machine
 * on this path (OPENAI_BASE_URL / localhost Ollama).
 *
 * Call site: `run.ts` after `modelMessages(...)`, before `graph.invoke` (see DECISIONS.md).
 */
import {
  AIMessage,
  type BaseMessage,
  HumanMessage,
  SystemMessage,
  ToolMessage,
} from "@langchain/core/messages";

export type VisionEnv = {
  BOTASK_VISION_FALLBACK?: string;
  VISION_FALLBACK_MODEL?: string;
  OPENAI_BASE_URL?: string;
  OPENAI_API_KEY?: string;
};

type ContentPart = {
  type?: string;
  text?: string;
  image_url?: { url?: string };
};

export function visionFallbackEnabled(env: VisionEnv): boolean {
  return env.BOTASK_VISION_FALLBACK?.trim() === "1";
}

function visionModel(env: VisionEnv): string {
  return env.VISION_FALLBACK_MODEL?.trim() || "gemma3:4b";
}

function chatBase(env: VisionEnv): string {
  const raw = env.OPENAI_BASE_URL?.trim() || "http://127.0.0.1:11434/v1";
  return raw.replace(/\/+$/, "");
}

/** Ask the local vision model to describe one image. Failures become a short named stub. */
export async function describeImageLocally(
  dataUrl: string,
  env: VisionEnv,
  fetchImpl: typeof fetch = fetch,
): Promise<string> {
  const model = visionModel(env);
  const base = chatBase(env);
  try {
    const res = await fetchImpl(`${base}/chat/completions`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        authorization: `Bearer ${env.OPENAI_API_KEY?.trim() || "ollama"}`,
      },
      body: JSON.stringify({
        model,
        messages: [
          {
            role: "user",
            content: [
              {
                type: "text",
                text: "Describe this image briefly for another AI that cannot see it. Stick to what is visible. No preamble.",
              },
              { type: "image_url", image_url: { url: dataUrl } },
            ],
          },
        ],
        max_tokens: 400,
      }),
    });
    if (!res.ok) {
      return `[Image description: (vision model ${model} returned ${res.status})]`;
    }
    const body = (await res.json()) as {
      choices?: Array<{ message?: { content?: unknown } }>;
    };
    const text = String(body.choices?.[0]?.message?.content ?? "").trim();
    if (!text) {
      return `[Image description: (empty reply from ${model})]`;
    }
    return `[Image description: ${text}]`;
  } catch (error) {
    const reason = error instanceof Error ? error.message : "request failed";
    return `[Image description: (could not reach local vision model: ${reason})]`;
  }
}

function asParts(content: unknown): ContentPart[] | null {
  if (!Array.isArray(content)) return null;
  return content as ContentPart[];
}

async function rewriteHumanContent(
  content: unknown,
  env: VisionEnv,
  fetchImpl: typeof fetch,
): Promise<unknown> {
  const parts = asParts(content);
  if (!parts) return content;
  const out: ContentPart[] = [];
  for (const part of parts) {
    if (part?.type === "image_url" && part.image_url?.url) {
      const description = await describeImageLocally(
        part.image_url.url,
        env,
        fetchImpl,
      );
      out.push({ type: "text", text: description });
      continue;
    }
    out.push(part);
  }
  return out;
}

/**
 * Replace every HumanMessage image_url with a local description when the flag is on.
 * Other message types are unchanged. No-op when the flag is off.
 */
export async function applyVisionFallback(
  messages: BaseMessage[],
  env: VisionEnv,
  fetchImpl: typeof fetch = fetch,
): Promise<BaseMessage[]> {
  if (!visionFallbackEnabled(env)) return messages;
  const next: BaseMessage[] = [];
  for (const message of messages) {
    if (message instanceof HumanMessage) {
      const content = await rewriteHumanContent(
        message.content,
        env,
        fetchImpl,
      );
      next.push(
        new HumanMessage({
          content: content as HumanMessage["content"],
          id: message.id,
          name: message.name,
          additional_kwargs: message.additional_kwargs,
        }),
      );
      continue;
    }
    // Preserve identity of other roles without cloning unnecessarily.
    if (
      message instanceof AIMessage ||
      message instanceof SystemMessage ||
      message instanceof ToolMessage
    ) {
      next.push(message);
      continue;
    }
    next.push(message);
  }
  return next;
}
