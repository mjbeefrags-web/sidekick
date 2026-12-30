// Mirrors the serialised types in crates/sidekick-core.

export type Mode = "ask" | "do" | "remember";
export type Destination = "local" | "network" | "cloud";
export type ProviderKind = "none" | "ollama" | "anthropic" | "demo";
export type Policy = "off" | "ask" | "allow";
export type Theme = "system" | "light" | "dark";
export type Risk = "none" | "read_only" | "reversible" | "sensitive";
export type ContextKind = "text" | "clipboard" | "capture" | "window" | "file" | "system";
export type Phase = "connecting" | "thinking" | "writing" | "usingTool" | "waitingForApproval";
export type Status = "streaming" | "complete" | "stopped" | "failed" | "interrupted";

export interface Settings {
  onboarded: boolean;
  provider: ProviderKind;
  ollamaUrl: string;
  ollamaModel: string;
  ollamaContext: number;
  ollamaThinking: boolean;
  anthropicModel: string;
  shortcut: string;
  theme: Theme;
  reduceMotion: boolean;
  launchAtLogin: boolean;
  useMemory: boolean;
  checkForUpdates: boolean;
  ollamaConsent: Consent[];
  policies: Record<string, Policy>;
}

/** One model, at one address, that may receive messages although it doesn't run on this PC. */
export interface Consent {
  url: string;
  model: string;
  destination: Destination;
}

export interface ModelInfo {
  id: string;
  label: string;
  vision: boolean;
  tools: boolean;
  thinking: boolean;
  destination: Destination;
  context: number | null;
}

export interface Target {
  provider: ProviderKind;
  providerName: string;
  ready: boolean;
  problemCode: string | null;
  problem: string | null;
  model: ModelInfo | null;
}

export interface ShortcutStatus {
  shortcut: string;
  active: boolean;
  problem: string | null;
}

export interface AppInfo {
  name: string;
  version: string;
  dataDir: string;
  separate: boolean;
  lastOpenMs: number | null;
  /** The stored data was damaged, and the last backup took its place. */
  recovered: boolean;
}

export interface ContextPreview {
  id: string;
  kind: ContextKind;
  label: string;
  detail: string;
  chars: number;
  hasImage: boolean;
  truncated: boolean;
}

export interface ContextContents extends ContextPreview {
  text: string;
  image: string | null;
}

export interface SentContext {
  id: string;
  kind: ContextKind;
  label: string;
  detail: string;
  text: string;
  hadImage: boolean;
}

export interface ActivityEntry {
  id: string;
  conversationId: string | null;
  messageId: string | null;
  tool: string;
  risk: Risk;
  title: string;
  resource: string;
  decision: string;
  outcome: string;
  detail: string;
  startedAt: number;
  finishedAt: number | null;
}

export interface Message {
  id: string;
  conversationId: string;
  role: "user" | "assistant";
  content: string;
  mode: Mode;
  status: Status;
  errorCode: string | null;
  error: string | null;
  model: string | null;
  destination: Destination | null;
  createdAt: number;
  context: SentContext[];
  steps: ActivityEntry[];
}

export interface ConversationSummary {
  id: string;
  title: string;
  mode: Mode;
  updatedAt: number;
}

export interface Conversation extends ConversationSummary {
  messages: Message[];
}

export interface Proposal {
  id: string;
  conversationId: string;
  messageId: string;
  tool: string;
  risk: Risk;
  title: string;
  resource: string;
  details: { label: string; value: string }[];
  reversible: boolean;
  undoNote: string;
  sharedWith: string | null;
  afterReading: string[];
  fingerprint: string;
  expiresAt: number;
}

export interface Snapshot {
  app: AppInfo;
  settings: Settings;
  shortcut: ShortcutStatus;
  hasKey: boolean;
  running: string[];
  approvals: Proposal[];
  context: ContextPreview[];
  memories: number;
  update: UpdateStatus;
}

export type UpdateStatus =
  | { state: "unknown" | "checking" | "current" | "installing" }
  | { state: "available"; version: string; notes: string }
  | { state: "downloading"; percent: number | null };

export interface ToolInfo {
  name: string;
  label: string;
  explanation: string;
  risk: Risk;
  canAlwaysAllow: boolean;
  policy: Policy;
}

export interface Folder {
  id: string;
  path: string;
  label: string;
  addedAt: number;
}

export interface Memory {
  id: string;
  content: string;
  createdAt: number;
  updatedAt: number;
}

export interface Note {
  id: string;
  title: string;
  body: string;
  createdAt: number;
}

export type View = "conversation" | "settings" | "activity" | "memory";

export interface Route {
  view: View;
  id: string | null;
}

export interface SendInput {
  conversationId: string | null;
  text: string;
  mode: Mode;
  contextIds: string[];
  includeMemory: boolean;
  agreed: Agreed;
}

/** What was on screen when the person pressed Send. The core refuses if it would do something else. */
export interface Agreed {
  to: { provider: ProviderKind; model: string; destination: Destination } | null;
  shareHistory: boolean;
}

export type UiEvent =
  | { type: "runStarted"; conversationId: string; message: Message; dropped: number }
  | { type: "phase"; conversationId: string; messageId: string; phase: Phase }
  | { type: "delta"; conversationId: string; messageId: string; offset: number; text: string }
  | { type: "step"; conversationId: string; messageId: string; step: ActivityEntry }
  | { type: "approvalRequested"; proposal: Proposal }
  | { type: "approvalResolved"; id: string }
  | { type: "runFinished"; conversationId: string; message: Message }
  | { type: "conversationsChanged" }
  | { type: "contextChanged" }
  | { type: "settingsChanged" }
  | { type: "dataChanged" };

/** What the core returns when something fails. `message` is written for the person reading it. */
export interface Problem {
  code: string;
  message: string;
}
