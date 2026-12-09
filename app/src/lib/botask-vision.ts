/**
 * BotAsk phase 3.5 — client helpers for Settings → Model vision capability UI.
 * Probe/pull talk to local Ollama only. Preference is stored in localStorage until a
 * deployment setting ships with the closed server.
 */

export const VISION_READER_MODELS = [
  {
    id: "gemma3:4b",
    size: "about 3.3 GB",
    blurb: "Recommended. Reads text in pictures well, light enough for most PCs.",
  },
  {
    id: "qwen2.5vl:3b",
    size: "about 3.2 GB",
    blurb: "Best for documents, tables and screenshots.",
  },
  {
    id: "moondream",
    size: "about 1.7 GB",
    blurb: "Lightest. Basic descriptions only, for older PCs.",
  },
] as const;

export type VisionReaderId = (typeof VISION_READER_MODELS)[number]["id"];

const READER_KEY = "botask-vision-fallback-model";
const CAPABILITY_KEY = "botask-primary-reads-images";

export function getVisionReader(): VisionReaderId | null {
  if (typeof window === "undefined") return null;
  const value = window.localStorage.getItem(READER_KEY);
  return VISION_READER_MODELS.some((m) => m.id === value)
    ? (value as VisionReaderId)
    : null;
}

export function setVisionReader(id: VisionReaderId | null): void {
  if (typeof window === "undefined") return;
  if (id) window.localStorage.setItem(READER_KEY, id);
  else window.localStorage.removeItem(READER_KEY);
}

export function getPrimaryReadsImages(): boolean | null {
  if (typeof window === "undefined") return null;
  const value = window.localStorage.getItem(CAPABILITY_KEY);
  if (value === "1") return true;
  if (value === "0") return false;
  return null;
}

export function setPrimaryReadsImages(reads: boolean): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(CAPABILITY_KEY, reads ? "1" : "0");
}

function ollamaBase(): string {
  // Browser talks to host Ollama; same default as BotAsk .env.example.
  return "http://127.0.0.1:11434";
}

/** Ollama `POST /api/show` — true when capabilities include vision. */
export async function ollamaModelHasVision(
  model: string,
  fetchImpl: typeof fetch = fetch,
): Promise<boolean | null> {
  try {
    const res = await fetchImpl(`${ollamaBase()}/api/show`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name: model }),
    });
    if (!res.ok) return null;
    const body = (await res.json()) as { capabilities?: string[] };
    return Array.isArray(body.capabilities)
      ? body.capabilities.includes("vision")
      : false;
  } catch {
    return null;
  }
}

/** Whether a model tag is already on this machine (`GET /api/tags`). */
export async function ollamaHasModel(
  model: string,
  fetchImpl: typeof fetch = fetch,
): Promise<boolean> {
  try {
    const res = await fetchImpl(`${ollamaBase()}/api/tags`);
    if (!res.ok) return false;
    const body = (await res.json()) as {
      models?: Array<{ name?: string }>;
    };
    const want = model.toLowerCase();
    return (body.models ?? []).some((m) => {
      const name = (m.name ?? "").toLowerCase();
      return name === want || name.startsWith(`${want}:`) || name.startsWith(want);
    });
  } catch {
    return false;
  }
}

export type PullProgress = { completed: number; total: number; status: string };

/**
 * Stream `POST /api/pull`. Invokes `onProgress` as Ollama reports bytes.
 * Resolves when the stream ends.
 */
export async function ollamaPullModel(
  model: string,
  onProgress: (p: PullProgress) => void,
  fetchImpl: typeof fetch = fetch,
): Promise<void> {
  const res = await fetchImpl(`${ollamaBase()}/api/pull`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ name: model, stream: true }),
  });
  if (!res.ok || !res.body) {
    throw new Error(`Ollama pull failed (${res.status})`);
  }
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buffer = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() ?? "";
    for (const line of lines) {
      if (!line.trim()) continue;
      try {
        const row = JSON.parse(line) as {
          status?: string;
          completed?: number;
          total?: number;
        };
        onProgress({
          status: row.status ?? "",
          completed: row.completed ?? 0,
          total: row.total ?? 0,
        });
      } catch {
        // ignore partial JSON lines
      }
    }
  }
}
