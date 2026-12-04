# BotAsk — decisions (pre-approved)

## เฟส 3.5 — Vision fallback (minimal core)

| Decision | Choice |
|---|---|
| Scope | Core hook only where image parts are assembled for the model request; feature-flagged |
| Default vision model | `gemma3:4b` (already local) |
| Alternatives in UI | `qwen2.5vl:3b`, `moondream` |
| Storage | `VISION_FALLBACK_MODEL` at deployment level |
| Privacy | Never send images off-machine in the fallback path; describe locally then substitute `[Image description: …]` |
| Flag | `BOTASK_VISION_FALLBACK=1` (off by default until implemented) |

**Call site (approved / implemented behind flag):**
1. Primary hook: `agent-langgraph-ts/src/run.ts` after `modelMessages(...)`, via `applyVisionFallback` in `vision-fallback.ts` — replaces HumanMessage `image_url` parts before `graph.invoke`.
2. Assembler that builds those parts: `agent-langgraph-ts/src/history.ts` `userContent`.
3. Note: built-in Personal Assistant runs in the closed server image; this hook covers LangGraph TS harness bots in this checkout. Mirror into a rebuilt server image (or `shared/user-content.ts` consumers) when that source is available.

## เฟส 6 — RDP / Windows computer (minimal core)

| Decision | Choice |
|---|---|
| Scope | Settings UI + connect flow to add a Windows RDP target; reuse OpenBot computer isolation where possible |
| Design | `design/` RDP pop-up + “Add a Windows computer” screens |
| No | Full RDP protocol reimplementation in-app if an existing computer path can attach |
| Flag | `BOTASK_RDP=1` (+ `VITE_BOTASK_RDP=1` for the web UI) |
| Password storage | **Vault only** — Settings stores host/user + Vault secret *name*; never the password in localStorage or a new API |
| Session UI | RdpSession pop-up deferred until `rdp-bridge` MCP exists; form is ready behind the flag |

**Shipped:** flag-gated Settings section (`BotaskRdpSection`). **Not shipped yet:** `rdp-bridge` Guacamole/FreeRDP container + MCP tools.

## เฟส 1 / 3 — Local Ollama on ~8 GB RAM

Personal Assistant’s system prompt alone is ~67k+ tokens. This machine cannot hold that context in Ollama without OOM. **Acceptance chat stays blocked until a cloud key or more RAM.** Config for Ollama remains the default for when hardware allows (`botask-qwen` / `qwen3:*` with tools).
