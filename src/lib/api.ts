// Thin typed wrappers around Tauri commands. The frontend never talks to the network itself
// (CSP forbids it) — everything goes through Rust.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
/** `VITE_MOCK=1` → answer every command from sample data (UI preview without a gateway).
 *  The check is a build-time constant, so production builds don't contain the mock at all. */
export const IS_MOCK = import.meta.env.VITE_MOCK === "1";

export function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (import.meta.env.VITE_MOCK === "1") {
    return import("./mock").then((m) => m.mockInvoke(cmd, args ?? {}) as Promise<T>);
  }
  return tauriInvoke<T>(cmd, args);
}

export type AppError = { code: string; message: string; status?: number };

export function errMsg(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return "เกิดข้อผิดพลาด";
}

export type ModelInfo = {
  id: string;
  name: string;
  toolCalling: boolean;
  vision: boolean;
  contextWindow: number;
  maxOutputTokens: number;
};

export type WebSite = { name: string; domains: string[]; bots: string[] };

export type Settings = {
  setupDone: boolean;
  gatewayUrl: string;
  defaultModel: string;
  models: ModelInfo[];
  toolCalling: boolean;
  vision: boolean;
  taskTokenCap: number;
  contextBudget: number;
  tpmLimit: number;
  tpmThresholdPct: number;
  maxRounds: number;
  allowedFolders: string[];
  denyList: string[];
  shellTimeoutSecs: number;
  logActions: boolean;
  autostart: boolean;
  closeToTray: boolean;
  openWith: Record<string, string>;
  webSites: WebSite[];
  webAllowlistOnly: boolean;
  alwaysAllowEditWorkspaces: string[];
  /** hosts allowed for remote MCP HTTP (empty = disabled) */
  mcpHttpAllowlist: string[];
  rdpHosts: { host: string; username: string; domain: string; label: string }[];
};

export type KeyStatus = { hasKey: boolean; last4?: string | null };
export type TestRow = { id: string; label: string; ok: boolean; detail: string };
export type TestReport = { rows: TestRow[]; toolCalling: boolean; vision: boolean; connected: boolean };
export type KeyInfo = { spend?: number | null; maxBudget?: number | null; keyAlias?: string | null; budgetResetAt?: string | null };

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  keyStatus: () => invoke<KeyStatus>("key_status"),
  setGatewayUrl: (url: string) => invoke<Settings>("set_gateway_url", { url }),
  setKey: (key: string) => invoke<KeyStatus>("set_key", { key }),
  deleteKey: () => invoke<KeyStatus>("delete_key"),
  listModels: () => invoke<{ ids: string[]; ms: number }>("list_models"),
  importVscodeModels: (path?: string) => invoke<ModelInfo[]>("import_vscode_models", { path: path ?? null }),
  setDefaultModel: (model: string) => invoke<Settings>("set_default_model", { model }),
  testGateway: () => invoke<TestReport>("test_gateway"),
  finishSetup: () => invoke<Settings>("finish_setup"),
  keyBudget: () => invoke<KeyInfo | null>("key_budget"),
};

// ---------------------------------------------------------------- bots & chats (M2)

export type Mode = "auto" | "ask" | "deny";
export type BotColor = "orange" | "green" | "purple" | "blue";

export type Bot = {
  id: string;
  name: string;
  color: BotColor;
  description: string;
  role: string;
  template: string;
  isMain: boolean;
  tools: string[];
  perms: Record<string, Mode>;
  domains: string[];
  model: string;
  fallbackModel: string;
  /** gateway (default) | cursor | claude */
  provider: string;
  createdAt: number;
};

export type Template = { id: string; label: string; name: string; color: BotColor; description: string; tools: string[]; role: string };

export type TodoItem = { text: string; status: "pending" | "in_progress" | "done" };

export type Chat = {
  id: string;
  kind: "bot" | "group" | "routine";
  title: string;
  botId?: string | null;
  members: string[];
  workspace?: string | null;
  autoReview: boolean;
  todo: TodoItem[];
  createdAt: number;
  updatedAt: number;
  running: boolean;
};

export type Message = {
  id: number;
  taskId?: string | null;
  botId?: string | null;
  role: "user" | "assistant" | "tool" | "notice" | "image" | "handoff" | "nudge" | "resume";
  content: string;
  toolCalls?: { id: string; function: { name: string; arguments: string } }[] | null;
  toolCallId?: string | null;
  name?: string | null;
  meta?: any;
  hidden: boolean;
  createdAt: number;
};

export type Task = {
  id: string;
  chatId: string;
  botId: string;
  status: string;
  startedAt: number;
  finishedAt?: number | null;
  promptTokens: number;
  completionTokens: number;
  steps: number;
  error?: string | null;
  routineId?: string | null;
};

export type DiffLine = { t: "ctx" | "add" | "del" | "hunk"; old?: number | null; new?: number | null; text: string };
export type Preview =
  | { kind: "none" }
  | { kind: "diff"; path: string; lines: DiffLine[]; added: number; removed: number }
  | { kind: "text"; field: string; label: string; value: string }
  | { kind: "command"; command: string }
  | { kind: "question"; question: string; choices: string[] };

export type Approval = {
  id: string;
  taskId: string;
  chatId: string;
  botId: string;
  tool: string;
  risk: "read" | "write" | "external";
  title: string;
  context: string;
  preview: Preview;
  index: number;
  total: number;
  status: string;
  createdAt: number;
  args: any;
};

export type Decision =
  | { kind: "once"; edited?: string | null }
  | { kind: "task"; edited?: string | null }
  | { kind: "workspace" }
  | { kind: "deny"; reason?: string | null }
  | { kind: "answer"; text: string };

export type ChatDetail = { chat: Chat; messages: Message[]; tasks: Task[]; approvals: Approval[]; agentsMd: boolean };

export type GatewayStatus =
  | { state: "ok" }
  | { state: "rate_limited"; attempt: number; wait_secs: number }
  | { state: "paused"; reason: string }
  | { state: "resumed" };

/** A request held back by the per-minute token budget. */
export type QuotaWait = { until: number; reason: "quota" | "429"; need: number };

/** Where a stopped task stands ("ทำต่อ"). */
export type Checkpoint = {
  taskId: string;
  chatId: string;
  botId: string;
  round: number;
  steps: number;
  done: string[];
  pending: string[];
  next: string;
  notesFiles: string[];
  promptTokens: number;
  completionTokens: number;
  state: string;
  waitingUntil: number | null;
  updatedAt: number;
};

export type OcrStatus = { installed: boolean; runnerFound: boolean; sizeBytes: number; model: string; downloading: boolean };
export type VisionRow = { id: string; ok: boolean; detail: string; checkedAt: number };
export type VisionReport = { models: VisionRow[]; none: boolean; ocrInstalled: boolean; ocrOfferDismissed: boolean };

export const ocrApi = {
  status: () => invoke<OcrStatus>("ocr_status"),
  download: () => invoke<OcrStatus>("ocr_download"),
  cancel: () => invoke<void>("ocr_cancel_download"),
  remove: () => invoke<OcrStatus>("ocr_remove"),
  visionStatus: () => invoke<VisionReport>("vision_status"),
  checkVision: () => invoke<VisionReport>("check_vision"),
  dismissOffer: () => invoke<void>("dismiss_ocr_offer"),
};

export type LlmLogRow = {
  ts: number;
  kind: string;
  model: string;
  estTokens: number;
  promptTokens: number | null;
  completionTokens: number | null;
  waitMs: number;
  n429: number;
  ok: boolean;
  error: string | null;
};

export type AgentEvent = { chatId: string; taskId: string; botId: string } & (
  | { type: "started" }
  | { type: "text_delta"; text: string }
  | { type: "text_reset" }
  | { type: "message" }
  | { type: "step_started"; callId: string; tool: string; title: string }
  | { type: "step_finished"; callId: string; tool: string; ok: boolean; summary: string; ms: number }
  | { type: "todo"; items: TodoItem[] }
  | { type: "file_changed"; path: string; status: string }
  | { type: "usage"; promptTokens: number; completionTokens: number; contextUsed: number; contextWindow: number }
  | { type: "gateway"; status: GatewayStatus }
  | { type: "quota"; wait: QuotaWait | null }
  | { type: "done"; status: string; error?: string | null }
  | { type: "chat_idle" }
);

export type LogRow = { id: number; ts: number; taskId?: string; chatId?: string; botId?: string; tool: string; args: string; result: string; ok: boolean; ms: number };

export type Memory = {
  id: string;
  botId: string;
  title: string;
  body: string;
  createdAt: number;
  updatedAt: number;
};

export const botApi = {
  templates: () => invoke<Template[]>("bot_templates"),
  list: () => invoke<Bot[]>("list_bots"),
  get: (id: string) => invoke<Bot>("get_bot", { id }),
  save: (bot: Bot) => invoke<Bot>("save_bot", { bot }),
  setMain: (id: string) => invoke<void>("set_main_bot", { id }),
  remove: (id: string) => invoke<void>("delete_bot", { id }),
  exportTo: (id: string, path: string) => invoke<void>("export_bot", { id, path }),
  importFrom: (path: string) => invoke<Bot>("import_bot", { path }),
  memories: (botId: string) => invoke<Memory[]>("list_memories", { botId }),
  deleteMemory: (botId: string, id: string) => invoke<void>("delete_memory", { botId, id }),
  queue: (botId: string) => invoke<QueueJob[]>("list_bot_queue", { botId }),
  cancelQueueJob: (botId: string, id: string) => invoke<void>("cancel_queue_job", { botId, id }),
  reorderQueue: (botId: string, ids: string[]) => invoke<void>("reorder_bot_queue", { botId, ids }),
};

export type QueueJob = {
  id: string;
  botId: string;
  chatId: string;
  kind: "user" | "ask_bot";
  payload: { text?: string; attachments?: string[] };
  position: number;
  status: string;
  createdAt: number;
};

export const chatApi = {
  list: () => invoke<Chat[]>("list_chats"),
  openBot: (botId: string) => invoke<Chat>("open_bot_chat", { botId }),
  newChat: (botId: string) => invoke<Chat>("new_chat", { botId }),
  newGroup: (title: string, members: string[]) => invoke<Chat>("new_group_chat", { title, members }),
  updateGroup: (chatId: string, title: string, members: string[]) => invoke<Chat>("update_group", { chatId, title, members }),
  remove: (chatId: string) => invoke<void>("delete_chat", { chatId }),
  setAutoReview: (chatId: string, on: boolean) => invoke<void>("set_auto_review", { chatId, on }),
  setWorkspace: (chatId: string, path: string | null) => invoke<Chat>("set_workspace", { chatId, path }),
  detail: (chatId: string) => invoke<ChatDetail>("chat_detail", { chatId }),
  send: (chatId: string, text: string, attachments: string[]) => invoke<void>("send_message", { chatId, text, attachments }),
  stop: (chatId: string) => invoke<void>("stop_chat", { chatId }),
  stopAll: () => invoke<void>("stop_all_bots"),
  running: () => invoke<{ chatId: string; taskId: string; botId: string }[]>("running_tasks"),
  checkpoint: (chatId: string) => invoke<Checkpoint | null>("get_checkpoint", { chatId }),
  resume: (chatId: string) => invoke<void>("resume_chat", { chatId }),
  discardCheckpoint: (chatId: string) => invoke<void>("discard_checkpoint", { chatId }),
  decide: (id: string, decision: Decision) => invoke<void>("decide_approval", { id, decision }),
  approvals: (pendingOnly: boolean) => invoke<Approval[]>("list_approvals", { pendingOnly }),
  logs: (taskId?: string, limit?: number) => invoke<LogRow[]>("list_logs", { taskId: taskId ?? null, limit: limit ?? null }),
};

export type ToolInfo = { name: string; group: string; risk: "read" | "write" | "external"; description: string };
export const toolApi = { list: () => invoke<ToolInfo[]>("list_tools") };

export type McpCachedTool = { name: string; remoteName: string; description: string; schema?: unknown };
export type McpServer = {
  id: string;
  name: string;
  enabled: boolean;
  transport: "stdio" | "http";
  command: string;
  args: string[];
  cwd: string;
  envKeys: string[];
  url: string;
  toolCache: McpCachedTool[];
  createdAt: number;
  hasSecrets?: boolean;
};
export const mcpApi = {
  list: () => invoke<McpServer[]>("mcp_list"),
  save: (server: Partial<McpServer> & Pick<McpServer, "name" | "transport">, secrets?: Record<string, string>) =>
    invoke<McpServer>("mcp_save", { server, secrets: secrets ?? null }),
  remove: (id: string) => invoke<void>("mcp_delete", { id }),
  setEnabled: (id: string, enabled: boolean) => invoke<void>("mcp_set_enabled", { id, enabled }),
  test: (id: string) => invoke<{ ok: boolean; tools: McpCachedTool[] }>("mcp_test", { id }),
  setHttpAllowlist: (domains: string[]) => invoke<Settings>("mcp_set_http_allowlist", { domains }),
};

export type RdpHostRow = {
  host: string;
  username: string;
  domain: string;
  label: string;
  hasPassword: boolean;
  passwordLast4?: string | null;
};
export const rdpApi = {
  list: () => invoke<RdpHostRow[]>("rdp_list_hosts"),
  save: (host: { host: string; username: string; domain?: string; label?: string }, password?: string) =>
    invoke<Settings>("rdp_save_host", { host, password: password ?? null }),
  remove: (host: string, username: string) => invoke<Settings>("rdp_delete_host", { host, username }),
};

export type TaskSnapshot = { taskId: string; createdAt: number; restored: boolean; files: { path: string; created: boolean; restored: boolean }[] };
export const snapApi = {
  list: (chatId: string) => invoke<TaskSnapshot[]>("list_snapshots", { chatId }),
  undo: (taskId: string) => invoke<number>("undo_task", { taskId }),
};

export type AppEntry = { name: string; exe?: string | null; found: boolean; extra: { desc?: string; cli?: string }; scannedAt: number };
export const appsApi = {
  list: () => invoke<AppEntry[]>("list_apps"),
  scan: () => invoke<AppEntry[]>("scan_apps"),
  setOpenWith: (map: Record<string, string>) => invoke<Settings>("set_open_with", { map }),
  openFile: (path: string) => invoke<string>("open_file", { path }),
  reveal: (path: string) => invoke<void>("reveal_file", { path }),
};

export type BrowserView = { running: boolean; url: string; title: string; tree: string; highlight?: number | null; next: string; tabs: number };
export type SiteStatus = { name: string; domains: string[]; bots: string[]; status: "ok" | "expired" | "none" };
export const browserApi = {
  view: () => invoke<BrowserView>("browser_view"),
  openChrome: () => invoke<void>("open_bot_chrome"),
  hideChrome: () => invoke<void>("hide_bot_chrome"),
  sites: () => invoke<SiteStatus[]>("web_sites"),
  addSite: (name: string, domains: string[], bots: string[]) => invoke<void>("add_web_site", { name, domains, bots }),
  updateSite: (name: string, domains: string[], bots: string[]) => invoke<void>("update_web_site", { name, domains, bots }),
  removeSite: (name: string) => invoke<void>("remove_web_site", { name }),
  openLogin: (name: string) => invoke<void>("open_site_login", { name }),
  logout: (name: string) => invoke<number>("logout_site", { name }),
  setAllowlistOnly: (on: boolean) => invoke<Settings>("set_web_allowlist_only", { on }),
};

export type ProviderStatus = { id: string; label: string; found: boolean; path?: string | null; detail: string };
export type ProvidersStatus = { cursor: ProviderStatus; claude: ProviderStatus };
export type CursorSetupResult = {
  status: ProviderStatus;
  detail: string;
  verificationUrl?: string | null;
  loggedIn?: boolean;
};
export type CursorAuthStatus = {
  installed: boolean;
  loggedIn: boolean;
  path?: string | null;
  detail: string;
};

export const providersApi = {
  status: () => invoke<ProvidersStatus>("providers_status"),
  ensureCursor: () => invoke<CursorSetupResult>("cursor_ensure"),
  loginCursor: () => invoke<CursorSetupResult>("cursor_login"),
  cursorAuth: () => invoke<CursorAuthStatus>("cursor_auth_status"),
};

export type Schedule =
  | { kind: "daily"; time: string }
  | { kind: "weekly"; days: number[]; time: string }
  | { kind: "interval"; hours: number; from: string; to: string; days: number[] };

export type Routine = {
  id: string;
  botId: string;
  name: string;
  prompt: string;
  schedule: Schedule;
  enabled: boolean;
  lastRunAt?: number | null;
  createdAt: number;
  nextRunAt?: number | null;
  scheduleText: string;
  lastStatus?: string | null;
  lastSummary?: string | null;
};

export type RunRow = { id: string; chatId?: string | null; taskId?: string | null; startedAt: number; finishedAt?: number | null; status: string; summary: string };

export const routineApi = {
  list: (botId?: string) => invoke<Routine[]>("list_routines", { botId: botId ?? null }),
  save: (routine: Routine) => invoke<Routine>("save_routine", { routine }),
  remove: (id: string) => invoke<void>("delete_routine", { id }),
  setEnabled: (id: string, enabled: boolean) => invoke<Routine>("set_routine_enabled", { id, enabled }),
  test: (id: string) => invoke<string>("test_routine", { id }),
  runs: (id: string) => invoke<RunRow[]>("routine_runs", { id }),
  draftFromChat: (chatId: string) => invoke<{ name: string; prompt: string; botId: string }>("draft_routine_from_chat", { chatId }),
};

export type UsageStats = { today: number; month: number; topBot?: string | null; topBotTokens: number };
export type UpdateInfo = { available: boolean; currentVersion: string; version?: string | null; notes?: string | null };
export const settingsApi = {
  usage: () => invoke<UsageStats>("usage_stats"),
  setTokenCap: (cap: number) => invoke<Settings>("set_token_cap", { cap }),
  setContextBudget: (budget: number) => invoke<Settings>("set_context_budget", { budget }),
  setTpm: (limit: number, thresholdPct: number) => invoke<Settings>("set_tpm", { limit, thresholdPct }),
  setMaxRounds: (rounds: number) => invoke<Settings>("set_max_rounds", { rounds }),
  llmLog: (limit = 100) => invoke<{ rows: LlmLogRow[]; lastMinute: number }>("llm_log", { limit }),
  saveSecurity: (allowedFolders: string[], denyList: string[], logActions: boolean) => invoke<Settings>("save_security", { allowedFolders, denyList, logActions }),
  setStartup: (autostart: boolean, closeToTray: boolean) => invoke<Settings>("set_startup", { autostart, closeToTray }),
  version: () => invoke<string>("app_version"),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
};
