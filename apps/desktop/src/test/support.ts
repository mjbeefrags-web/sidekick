import { mockIPC } from "@tauri-apps/api/mocks";
import { useStore } from "../lib/store";
import type { Message, Proposal, Snapshot, Target } from "../lib/types";

// jsdom has the element but not its methods.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.open = false;
};
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

export const message = (over: Partial<Message> = {}): Message => ({
  id: "m1",
  conversationId: "c1",
  role: "assistant",
  content: "",
  mode: "ask",
  status: "streaming",
  errorCode: null,
  error: null,
  model: "qwen3:8b",
  destination: "local",
  createdAt: 0,
  context: [],
  steps: [],
  ...over,
});

export const proposal = (over: Partial<Proposal> = {}): Proposal => ({
  id: "p1",
  conversationId: "c1",
  messageId: "m1",
  tool: "open_url",
  risk: "reversible",
  title: "Open a web page",
  resource: "https://example.com/?q=1",
  details: [],
  reversible: true,
  undoNote: "",
  sharedWith: null,
  afterReading: [],
  fingerprint: "f1",
  expiresAt: 0,
  ...over,
});

export const target: Target = {
  provider: "ollama",
  providerName: "Ollama",
  ready: true,
  problemCode: null,
  problem: null,
  model: { id: "qwen3:8b", label: "qwen3:8b", vision: false, tools: true, thinking: true, destination: "local", context: null },
};

export const snapshot = (over: Partial<Snapshot> = {}): Snapshot => ({
  app: { name: "Sidekick", version: "0.1.0", dataDir: "D:\\x", separate: false, lastOpenMs: null, recovered: false },
  settings: {
    onboarded: true,
    provider: "ollama",
    ollamaUrl: "http://127.0.0.1:11434",
    ollamaModel: "qwen3:8b",
    ollamaContext: 8192,
    ollamaThinking: false,
    anthropicModel: "claude-opus-5-6",
    shortcut: "Alt+Shift+Space",
    theme: "system",
    reduceMotion: false,
    launchAtLogin: false,
    useMemory: true,
    checkForUpdates: true,
    ollamaConsent: [],
    policies: {},
  },
  shortcut: { shortcut: "Alt+Shift+Space", active: true, problem: null },
  hasKey: false,
  running: [],
  approvals: [],
  context: [],
  memories: 0,
  update: { state: "unknown" },
  ...over,
});

const initial = useStore.getState();

type Answers = Record<string, unknown>;

/** Stands in for the Rust side. Records every call; a function answer gets the arguments. */
export function backend(answers: Answers = {}, state: Partial<ReturnType<typeof useStore.getState>> = {}) {
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  const all: Answers = { get_snapshot: snapshot(), get_target: target, list_conversations: [], ...answers };
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      const a = all[command];
      return typeof a === "function" ? a(args) : a;
    },
    { shouldMockEvents: true },
  );
  useStore.setState({ ...initial, snapshot: snapshot(), target, ...state }, true);
  return { calls, named: (command: string) => calls.filter((c) => c.command === command) };
}
