import { invoke } from "@tauri-apps/api/core";
import type {
  ActivityEntry,
  Agreed,
  ContextContents,
  Conversation,
  ConversationSummary,
  Folder,
  Memory,
  ModelInfo,
  Note,
  Policy,
  Problem,
  Proposal,
  ProviderKind,
  Route,
  SendInput,
  Settings,
  ShortcutStatus,
  Snapshot,
  Target,
  ToolInfo,
} from "./types";

/** Every command the interface can use. The Rust side refuses anything else. */
export const api = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  target: () => invoke<Target>("get_target"),

  conversations: (query: string, limit: number) => invoke<ConversationSummary[]>("list_conversations", { query, limit }),
  conversation: (id: string) => invoke<Conversation>("get_conversation", { id }),
  send: (input: SendInput) => invoke<ConversationSummary>("send_message", { input }),
  regenerate: (id: string, agreed: Agreed) => invoke<void>("regenerate", { id, agreed }),
  stop: (id: string) => invoke<void>("stop_reply", { id }),
  deleteConversation: (id: string) => invoke<void>("delete_conversation", { id }),
  deleteAllConversations: () => invoke<void>("delete_all_conversations"),

  readContext: (id: string) => invoke<ContextContents>("read_context", { id }),
  removeContext: (id: string) => invoke<void>("remove_context", { id }),
  attachText: (text: string) => invoke<void>("attach_text", { text }),
  attachClipboard: () => invoke<void>("attach_clipboard"),
  attachActiveWindow: () => invoke<void>("attach_active_window"),
  attachWindowCapture: () => invoke<void>("attach_window_capture"),
  attachPickedCapture: () => invoke<void>("attach_picked_capture"),
  attachSystemStatus: () => invoke<void>("attach_system_status"),
  attachFile: () => invoke<void>("attach_file"),

  respond: (p: Proposal, decision: "approve" | "deny") =>
    invoke<void>("respond_to_approval", { id: p.id, fingerprint: p.fingerprint, decision }),

  copy: (text: string) => invoke<void>("copy_text", { text }),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  remember: (text: string) => invoke<Memory>("remember", { text }),

  openMain: (route: Route | null) => invoke<void>("open_main", { route }),
  takeRoute: () => invoke<Route | null>("take_route"),
  hideLauncher: () => invoke<void>("hide_launcher"),
  resizeLauncher: (height: number) => invoke<void>("resize_launcher", { height }),
  launcherDrawn: () => invoke<void>("launcher_drawn"),

  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  setShortcut: (shortcut: string) => invoke<ShortcutStatus>("set_shortcut", { shortcut }),
  models: (provider: ProviderKind) => invoke<ModelInfo[]>("list_models", { provider }),
  saveKey: (key: string) => invoke<void>("save_api_key", { key }),
  deleteKey: () => invoke<void>("delete_api_key"),
  tools: () => invoke<ToolInfo[]>("list_tools"),
  setPolicy: (tool: string, policy: Policy) => invoke<void>("set_tool_policy", { tool, policy }),
  folders: () => invoke<Folder[]>("list_folders"),
  approveFolder: () => invoke<Folder | null>("approve_folder"),
  removeFolder: (id: string) => invoke<void>("remove_folder", { id }),
  activity: () => invoke<ActivityEntry[]>("list_activity"),
  clearActivity: () => invoke<void>("clear_activity"),
  memories: () => invoke<Memory[]>("list_memories"),
  updateMemory: (id: string, content: string) => invoke<void>("update_memory", { id, content }),
  deleteMemory: (id: string) => invoke<void>("delete_memory", { id }),
  notes: () => invoke<Note[]>("list_notes"),
  deleteNote: (id: string) => invoke<void>("delete_note", { id }),
  eraseEverything: () => invoke<void>("erase_everything"),
  openLogs: () => invoke<void>("open_logs"),
  checkForUpdates: () => invoke<void>("check_for_updates"),
  installUpdate: () => invoke<void>("install_update"),
};

export function asProblem(e: unknown): Problem {
  if (typeof e === "object" && e !== null && "message" in e) {
    return { code: "code" in e ? String(e.code) : "unknown", message: String(e.message) };
  }
  return { code: "unknown", message: typeof e === "string" ? e : "Something went wrong. Try again." };
}
