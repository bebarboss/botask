# DocAsk knowledge (BotAsk skill)

Use when the person asks about company documents, SOP, policies, leave/HR rules, or anything that may live in DocAsk.

## When to use

- Questions about procedures, policies, or facts that should come from indexed docs
- “มีเอกสารว่า…” / “SOP เรื่อง…” / “ตามนโยบาย…”

## How

1. Call DocAsk MCP `list_services` if you do not know which collection to use.
2. Prefer `search_docs` first; read passages; then answer with citations (file/page).
3. Use `ask_docs` when you want DocAsk’s Gateway to draft a cited answer.
4. If `ask_docs` returns `needs_user: true`, ask the person `clarify_question` (offer `clarify_choices` if present), then call `answer_clarify` with their reply. Do not invent the clarification.
5. Only call `save_knowledge` / `draft_knowledge` when the person asks to save a note and write access is enabled (local services only).

## Do not

- Guess SOP content without searching DocAsk
- Put API keys in tool arguments (keys stay in DocAsk)
