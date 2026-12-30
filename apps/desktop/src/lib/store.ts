import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { api, asProblem } from "./ipc";
import type { Agreed, Conversation, ConversationSummary, Message, Mode, Phase, Problem, Snapshot, Target, UiEvent, UpdateStatus } from "./types";

interface Notice {
  id: number;
  text: string;
  bad: boolean;
}

interface State {
  snapshot: Snapshot | null;
  target: Target | null;
  list: ConversationSummary[];
  open: Record<string, Conversation>;
  phases: Record<string, Phase>;
  /** Earlier messages left out of the current reply because they didn't fit. */
  dropped: Record<string, number>;
  drafts: Record<string, string>;
  mode: Mode;
  includeMemory: boolean;
  notices: Notice[];
  failedToStart: Problem | null;
}

export const useStore = create<State>()(() => ({
  snapshot: null,
  target: null,
  list: [],
  open: {},
  phases: {},
  dropped: {},
  drafts: {},
  mode: "ask",
  includeMemory: true,
  notices: [],
  failedToStart: null,
}));

const { setState: set, getState: get } = useStore;

let noticeId = 0;
export function notify(text: string, bad = false) {
  const id = ++noticeId;
  set((s) => ({ notices: [...s.notices.slice(-2), { id, text, bad }] }));
  setTimeout(() => dismiss(id), bad ? 9000 : 3500);
}
export const dismiss = (id: number) => set((s) => ({ notices: s.notices.filter((n) => n.id !== id) }));

/** Runs something the user asked for and shows a sentence if it fails. */
export async function attempt(work: () => Promise<unknown>, done?: string): Promise<boolean> {
  try {
    await work();
    if (done) notify(done);
    return true;
  } catch (e) {
    notify(asProblem(e).message, true);
    return false;
  }
}

/**
 * Reads state from the core. News that arrives while a reading is on its way may be missing from it,
 * so `outdated` has it read again instead of letting the older answer win. Overlapping calls share
 * one reading.
 */
function reading<T>(read: () => Promise<T>, keep: (value: T) => void) {
  let old = false;
  let running: Promise<void> | null = null;
  const go = async () => {
    try {
      let value: T;
      do {
        old = false;
        value = await read();
      } while (old);
      keep(value);
    } finally {
      running = null;
    }
  };
  return {
    outdated: () => void (old = true),
    now(): Promise<void> {
      old = true;
      return (running ??= go());
    },
  };
}

const snapshots = reading(api.snapshot, (snapshot) => set({ snapshot }));
export const refresh = snapshots.now;

export async function refreshTarget() {
  try {
    set({ target: await api.target() });
  } catch (e) {
    notify(asProblem(e).message, true);
  }
}

export const refreshList = reading(
  () => api.conversations("", 200),
  (list) => set({ list }),
).now;

/** Text only ever grows while a reply is being written, so the longer copy is the newer one. */
function newer(mine: Message | undefined, theirs: Message): Message {
  if (mine && theirs.status === "streaming" && mine.content.length > theirs.content.length) {
    return { ...theirs, content: mine.content };
  }
  return theirs;
}

const conversations = new Map<string, ReturnType<typeof reading<Conversation>>>();

export function load(id: string): Promise<void> {
  let c = conversations.get(id);
  if (!c) {
    c = reading(
      () => api.conversation(id),
      (c) =>
        set((s) => {
          const mine = s.open[id]?.messages;
          const messages = c.messages.map((m) =>
            newer(
              mine?.find((x) => x.id === m.id),
              m,
            ),
          );
          return { open: { ...s.open, [id]: { ...c, messages } } };
        }),
    );
    conversations.set(id, c);
  }
  return c.now();
}

function change(conversationId: string, messageId: string, edit: (m: Message) => Message) {
  set((s) => {
    const c = s.open[conversationId];
    if (!c) return s;
    return { open: { ...s.open, [conversationId]: { ...c, messages: c.messages.map((m) => (m.id === messageId ? edit(m) : m)) } } };
  });
}

function put(message: Message) {
  set((s) => {
    const c = s.open[message.conversationId];
    if (!c) return s;
    const known = c.messages.some((m) => m.id === message.id);
    const messages = known ? c.messages.map((m) => (m.id === message.id ? message : m)) : [...c.messages, message];
    return { open: { ...s.open, [c.id]: { ...c, messages } } };
  });
}

const reload = (id: string) => void load(id).catch(() => undefined);

export function handle(e: UiEvent) {
  // New text is left out: it comes too often, and `newer` puts it in order.
  if (e.type === "runStarted" || e.type === "runFinished" || e.type === "step") conversations.get(e.conversationId)?.outdated();
  if (e.type === "runStarted" || e.type === "runFinished" || e.type === "approvalRequested" || e.type === "approvalResolved") snapshots.outdated();
  switch (e.type) {
    case "runStarted":
      set((s) => ({
        dropped: { ...s.dropped, [e.conversationId]: e.dropped },
        snapshot: s.snapshot && {
          ...s.snapshot,
          running: [...s.snapshot.running.filter((id) => id !== e.conversationId), e.conversationId],
        },
      }));
      // The other window may have added the question or removed an earlier reply.
      if (get().open[e.conversationId]) reload(e.conversationId);
      break;
    case "phase":
      set((s) => ({ phases: { ...s.phases, [e.conversationId]: e.phase } }));
      break;
    case "delta": {
      const m = get().open[e.conversationId]?.messages.find((m) => m.id === e.messageId);
      if (!m) break;
      const have = m.content.length;
      if (e.offset > have) {
        reload(e.conversationId);
      } else if (e.offset + e.text.length > have) {
        const fresh = e.text.slice(have - e.offset);
        change(e.conversationId, e.messageId, (m) => ({ ...m, content: m.content + fresh }));
      }
      break;
    }
    case "step":
      change(e.conversationId, e.messageId, (m) => {
        const known = m.steps.some((s) => s.id === e.step.id);
        return { ...m, steps: known ? m.steps.map((s) => (s.id === e.step.id ? e.step : s)) : [...m.steps, e.step] };
      });
      break;
    case "runFinished":
      put(e.message);
      set((s) => {
        const { [e.conversationId]: _, ...phases } = s.phases;
        return {
          phases,
          snapshot: s.snapshot && { ...s.snapshot, running: s.snapshot.running.filter((id) => id !== e.conversationId) },
        };
      });
      break;
    case "approvalRequested":
      set((s) => ({
        snapshot: s.snapshot && {
          ...s.snapshot,
          approvals: [...s.snapshot.approvals.filter((p) => p.id !== e.proposal.id), e.proposal],
        },
      }));
      break;
    case "approvalResolved":
      set((s) => ({
        snapshot: s.snapshot && { ...s.snapshot, approvals: s.snapshot.approvals.filter((p) => p.id !== e.id) },
      }));
      break;
    case "conversationsChanged":
      void refreshList().catch(() => undefined);
      break;
    case "settingsChanged":
      void refresh().catch(() => undefined);
      void refreshTarget();
      break;
    case "contextChanged":
    case "dataChanged":
      void refresh().catch(() => undefined);
      break;
  }
}

/** Listens first and reads the state second, so nothing falls between the two. */
export async function start() {
  try {
    await listen<UiEvent>("engine", (e) => handle(e.payload));
    await listen<UpdateStatus>("update", (e) => {
      snapshots.outdated();
      set((s) => ({ snapshot: s.snapshot && { ...s.snapshot, update: e.payload } }));
    });
    await listen<string>("notice", (e) => notify(e.payload, true));
    await Promise.all([refresh(), refreshList()]);
    void refreshTarget();
  } catch (e) {
    set({ failedToStart: asProblem(e) });
  }
}

export const setMode = (mode: Mode) => set({ mode });
export const setDraft = (key: string, text: string) => set((s) => ({ drafts: { ...s.drafts, [key]: text } }));

/** Tied to what's on screen now, so call it when the person presses the button. */
export function agreedNow(): Agreed {
  const t = get().target;
  return { to: t?.model ? { provider: t.provider, model: t.model.id, destination: t.model.destination } : null, shareHistory: false };
}

let sending = false;

/**
 * Sends the text, or saves it in Remember mode. Returns the conversation id, or null if it was
 * saved. Throws a Problem and changes nothing if it fails, so the text stays in the box.
 */
export async function submit(text: string, conversationId: string | null, agreed: Agreed): Promise<string | null> {
  if (sending) throw { code: "busy", message: "Still sending the last message." } satisfies Problem;
  sending = true;
  try {
    const { mode, includeMemory, snapshot } = get();
    if (mode === "remember") {
      await api.remember(text);
      notify("Saved to memory");
      return null;
    }
    const contextIds = snapshot?.context.map((c) => c.id) ?? [];
    const c = await api.send({ conversationId, text, mode, contextIds, includeMemory, agreed });
    set({ includeMemory: true });
    await load(c.id);
    return c.id;
  } finally {
    sending = false;
  }
}
