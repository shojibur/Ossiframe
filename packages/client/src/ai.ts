// Typed wrappers for the `ai_*` IPC commands. Mirrors
// modules/ai-assistant/src/{commands,context}.rs. Keep in sync with the Rust definitions.
//
// No type here holds an API key. `setKey` is write-only: the key goes into the OS
// keychain and no response carries it back.
import { call } from "./call";

export type AiProvider = "anthropic" | "openai" | "bedrock";

export interface AiSettings {
  provider: AiProvider | null;
  /** Model id per provider (the stored choice or the default). */
  models: Record<AiProvider, string>;
  /** Whether a key is saved per provider. The key itself is never returned. */
  hasKey: Record<AiProvider, boolean>;
  /** The AWS region Bedrock requests go to. */
  bedrockRegion: string;
  /** Model ids to suggest per provider. The model field stays free text. */
  suggestedModels: Record<AiProvider, string[]>;
}

/** Result of `testConnection`. The message never contains the key. */
export interface AiTestResult {
  ok: boolean;
  message: string;
}

export interface AiConsent {
  accepted: boolean;
  redact: boolean;
  allowLogs: boolean;
  provider: AiProvider | null;
}

/** Mirrors `AuditCheck` in context.rs. Extra fields are ignored by the backend. */
export interface AiAuditCheck {
  ruleId: string;
  title: string;
  category: string;
  outcome: string;
  severity?: string | null;
  resource?: string | null;
  evidence: string[];
  explanation: string;
  recommendation?: string | null;
  observedAt: string;
  limitations: string[];
  inferred: boolean;
}

export interface AiAuditStep {
  step: string;
  observedAt: string;
  checks: AiAuditCheck[];
}

/** What the user attaches. Records are named by id; the backend loads them itself. */
export type AiContextInput =
  | { kind: "server" }
  | { kind: "auditReport"; steps: AiAuditStep[] }
  | { kind: "finding"; check: AiAuditCheck }
  | { kind: "operation"; operationId: string }
  | { kind: "app"; appId: string }
  /** Needs "allow logs" in the consent. At most 500 lines of 1,000 characters and 32 KiB. `source` is `[a-z-]{1,40}`. */
  | { kind: "logs"; source: string; lines: string[] };

export interface AiSections {
  evidence: string;
  causes: string;
  recommendations: string;
}

export interface AiToolUse {
  name: string;
  ok: boolean;
}

export interface AiUsage {
  input: number;
  output: number;
}

export interface AiAnswer {
  text: string;
  sections: AiSections | null;
  toolsUsed: AiToolUse[];
  /** Plain text of what was sent to the provider. */
  dataSent: string[];
  usage: AiUsage;
  /** Why the answer stopped early, if it did. */
  stopped: string | null;
}

export const aiApi = {
  getSettings: () => call<AiSettings>("ai_get_settings"),
  /** `region` is for Bedrock only; leave it out for the other providers. */
  setProvider: (provider: AiProvider, model: string, region?: string) =>
    call<void>("ai_set_provider", { provider, model, region: region ?? null }),
  /** Write-only. The key is stored in the OS keychain and never read back. */
  setKey: (provider: AiProvider, key: string) => call<void>("ai_set_key", { provider, key }),
  deleteKey: (provider: AiProvider) => call<void>("ai_delete_key", { provider }),
  /**
   * Sends one fixed question with the saved provider, model, region and key. No server data is
   * sent and no tool runs. Call only from a user click.
   */
  testConnection: () => call<AiTestResult>("ai_test_connection"),
  getConsent: (serverId: string) => call<AiConsent>("ai_get_consent", { serverId }),
  setConsent: (serverId: string, accepted: boolean, redact: boolean, allowLogs: boolean) =>
    call<void>("ai_set_consent", { serverId, accepted, redact, allowLogs }),
  /** Sends data to the provider. Call only from a user click or submit. */
  start: (serverId: string, context: AiContextInput) => call<AiAnswer>("ai_start", { serverId, context }),
  /** Sends data to the provider. Call only from a user click or submit. */
  ask: (serverId: string, question: string) => call<AiAnswer>("ai_ask", { serverId, question }),
  cancel: (serverId: string) => call<void>("ai_cancel", { serverId }),
  clear: (serverId: string) => call<void>("ai_clear", { serverId }),
};
