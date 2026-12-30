import { describe, expect, it } from "vitest";
import { backend, message, proposal, snapshot } from "../test/support";
import { groupByDay, shortcutFrom, shortcutKeys, when } from "./format";
import { agreedNow, handle, load, refresh, submit, useStore } from "./store";
import type { Problem } from "./types";

const key = (code: string, mods: Partial<KeyboardEvent> = {}) => shortcutFrom({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });

describe("format", () => {
  it("reads a shortcut from a key press only once a real key is down", () => {
    expect(key("ShiftLeft", { shiftKey: true })).toBeNull();
    expect(key("KeyK", { ctrlKey: true, shiftKey: true })).toBe("Ctrl+Shift+KeyK");
    expect(shortcutKeys("Ctrl+Shift+KeyK")).toEqual(["Ctrl", "Shift", "K"]);
    expect(shortcutKeys("Super+Digit1")).toEqual(["Win", "1"]);
  });

  it("groups by calendar day, not by hours passed", () => {
    const now = new Date(2026, 5, 10, 0, 30).getTime();
    const at = (h: number) => ({ updatedAt: now - h * 3_600_000 });
    expect(groupByDay([at(0), at(1), at(48), at(24 * 30)], now).map((g) => g.name)).toEqual(["Today", "Yesterday", "This week", "Earlier"]);
    expect(when(now - 3_600_000, now)).toMatch(/^Yesterday/);
  });
});

describe("a streamed reply", () => {
  const text = () => useStore.getState().open.c1!.messages[0]!.content;
  const opened = (content = "") => ({ open: { c1: { id: "c1", title: "", mode: "ask" as const, updatedAt: 0, messages: [message({ content })] } } });
  const delta = (offset: number, t: string) => handle({ type: "delta", conversationId: "c1", messageId: "m1", offset, text: t });

  it("ignores repeats and overlaps", () => {
    backend({}, opened());
    delta(0, "Hello");
    delta(0, "Hello");
    delta(3, "lo there");
    expect(text()).toBe("Hello there");
  });

  it("reloads when a piece is missing, and keeps text that arrived meanwhile", async () => {
    const b = backend({ get_conversation: { id: "c1", title: "", mode: "ask", updatedAt: 0, messages: [message({ content: "Hello th" })] } }, opened("Hello"));
    delta(8, "ere");
    expect(text()).toBe("Hello");
    await expect.poll(text).toBe("Hello th");
    expect(b.named("get_conversation")).toHaveLength(1);
    delta(8, "ere");
    expect(text()).toBe("Hello there");
  });
});

describe("sending", () => {
  it("refuses a second send while the first is on its way", async () => {
    let finish = (_: unknown) => {};
    const b = backend({ send_message: () => new Promise((r) => (finish = r)), get_conversation: { id: "c1", messages: [] } });
    const first = submit("one", null, agreedNow());
    await expect(submit("one", null, agreedNow())).rejects.toMatchObject({ code: "busy" } satisfies Partial<Problem>);
    finish({ id: "c1" });
    await expect(first).resolves.toBe("c1");
    expect(b.named("send_message")).toHaveLength(1);
  });

  it("keeps Remember mode away from every model", async () => {
    const b = backend({ remember: {} }, { mode: "remember" });
    await expect(submit("I like tea", null, agreedNow())).resolves.toBeNull();
    expect(b.named("remember")[0]!.args).toEqual({ text: "I like tea" });
    expect(b.named("send_message")).toHaveLength(0);
  });
});

/** Answers each call when told to, so events can arrive while one is on its way. */
function slowly() {
  const waiting: ((value: unknown) => void)[] = [];
  return {
    answer: () => new Promise((r) => waiting.push(r)),
    async reply(value: unknown) {
      await expect.poll(() => waiting.length).toBeGreaterThan(0);
      waiting.shift()!(value);
    },
  };
}

describe("news that arrives while the state is being read", () => {
  it("keeps a question that the reading was too early for", async () => {
    const read = slowly();
    backend({ get_snapshot: read.answer });
    const done = refresh();
    handle({ type: "approvalRequested", proposal: proposal() });
    await read.reply(snapshot());
    await read.reply(snapshot({ approvals: [proposal()] }));
    await done;
    expect(useStore.getState().snapshot!.approvals).toHaveLength(1);
  });

  it("doesn't bring back a question that was just answered", async () => {
    const read = slowly();
    backend({ get_snapshot: read.answer }, { snapshot: snapshot({ approvals: [proposal()] }) });
    const done = refresh();
    handle({ type: "approvalResolved", id: "p1" });
    await read.reply(snapshot({ approvals: [proposal()] }));
    await read.reply(snapshot());
    await done;
    expect(useStore.getState().snapshot!.approvals).toHaveLength(0);
  });

  it("doesn't turn a finished reply back into an unfinished one", async () => {
    const read = slowly();
    const conversation = (m: ReturnType<typeof message>) => ({ id: "c1", title: "", mode: "ask", updatedAt: 0, messages: [m] });
    const finished = message({ content: "Hello there", status: "complete" });
    backend({ get_conversation: read.answer });
    const done = load("c1");
    handle({ type: "runFinished", conversationId: "c1", message: finished });
    await read.reply(conversation(message({ content: "Hello" })));
    await read.reply(conversation(finished));
    await done;
    expect(useStore.getState().open.c1!.messages[0]).toMatchObject({ status: "complete", content: "Hello there" });
  });
});
