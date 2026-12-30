const day = 86_400_000;

export function when(ms: number, now = Date.now()): string {
  const d = new Date(ms);
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const start = new Date(now).setHours(0, 0, 0, 0);
  if (ms >= start) return time;
  if (ms >= start - day) return `Yesterday, ${time}`;
  if (ms >= start - 6 * day) return `${d.toLocaleDateString([], { weekday: "long" })}, ${time}`;
  return d.toLocaleDateString([], { day: "numeric", month: "short", year: "numeric" });
}

export function groupByDay<T extends { updatedAt: number }>(items: T[], now = Date.now()): { name: string; items: T[] }[] {
  const start = new Date(now).setHours(0, 0, 0, 0);
  const name = (ms: number) =>
    ms >= start ? "Today" : ms >= start - day ? "Yesterday" : ms >= start - 6 * day ? "This week" : "Earlier";
  const groups: { name: string; items: T[] }[] = [];
  for (const item of items) {
    const n = name(item.updatedAt);
    const last = groups.at(-1);
    if (last?.name === n) last.items.push(item);
    else groups.push({ name: n, items: [item] });
  }
  return groups;
}

export const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

const keyNames: Record<string, string> = { Super: "Win", CommandOrControl: "Ctrl", Control: "Ctrl" };

/** "Alt+Shift+KeyK" as the keys people see: Alt, Shift, K. */
export function shortcutKeys(shortcut: string): string[] {
  return shortcut.split("+").map((k) => keyNames[k] ?? k.replace(/^(Key|Digit)(?=.$)/, ""));
}

/** Turns a key press into a shortcut, or null while only modifiers are down. */
export function shortcutFrom(e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): string | null {
  if (!e.code || /^(Control|Alt|Shift|Meta|OS)/.test(e.code)) return null;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  return [...mods, e.code].join("+");
}
