// Thin typed wrappers around Tauri commands. The frontend never talks to the network itself
// (CSP forbids it) — everything goes through Rust.
import { invoke } from "@tauri-apps/api/core";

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
