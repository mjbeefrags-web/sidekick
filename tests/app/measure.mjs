// Speed and idle cost of the built program. The model is scripted, so its speed isn't included.
import { cpus } from "node:os";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, native, ollama, otherApp, results, sleep, until } from "./driver.mjs";

const n = native();
const other = await otherApp(n);
const server = await ollama();
const middle = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const spread = (xs) => ({ median: middle(xs), worst: Math.max(...xs), runs: xs.length });
const shown = async (pid) => (await n.windows(pid)).some((w) => w.cls === "Tauri Window" && w.visible);
const out = { at: new Date().toISOString(), cpu: cpus()[0].model };

let app = await launch({ name: "measure" });
let main = await app.page("main");
const set = async (change) =>
  main.evaluate(async (c) => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const { settings } = await invoke("get_snapshot");
    await invoke("save_settings", { settings: { ...settings, ...c } });
  }, change);
await set({ onboarded: true, provider: "ollama", ollamaUrl: server.url, ollamaModel: "test:8b" });
await main.evaluate(() => window.__TAURI_INTERNALS__.invoke("set_shortcut", { shortcut: "Ctrl+Alt+Shift+Space" }));
await app.stop();

const starts = [];
for (let i = 0; i < 5; i++) {
  app = await launch({ name: "measure", keep: true });
  main = await app.page("main");
  // Time from starting the program to its first drawn content, by the page's own clock.
  const painted = await until("first paint", () => main.evaluate(() => {
    const p = performance.getEntriesByName("first-contentful-paint")[0];
    return p && performance.timeOrigin + p.startTime;
  }));
  starts.push(Math.round(painted - (performance.timeOrigin + app.started)));
  if (i < 4) await app.stop();
}
out.startToFirstContentMs = spread(starts);

const launcher = await app.page("launcher");
const opens = [];
for (let i = 0; i < 20; i++) {
  await n.activate(other.hwnd);
  await sleep(250);
  await n.keys("ctrl", "alt", "shift", "space");
  await sleep(350);
  opens.push((await main.evaluate(() => window.__TAURI_INTERNALS__.invoke("get_snapshot"))).app.lastOpenMs);
  await launcher.keyboard.press("Escape");
}
out.shortcutToLauncherDrawnMs = spread(opens);

const overheads = [];
for (let i = 0; i < 10; i++) {
  server.next({ text: `answer${i}` });
  const ms = await main.evaluate(
    async (i) => {
      const { invoke, transformCallback } = window.__TAURI_INTERNALS__;
      const start = performance.now();
      const done = new Promise((r) => {
        const handler = transformCallback((e) => e.payload.type === "delta" && e.payload.text.includes(`answer${i}`) && r(performance.now() - start));
        void invoke("plugin:event|listen", { event: "engine", target: { kind: "Any" }, handler });
      });
      await invoke("send_message", { input: { conversationId: null, text: "hi", mode: "ask", contextIds: [], includeMemory: false, agreed: { to: { provider: "ollama", model: "test:8b", destination: "local" }, shareHistory: false } } });
      return done;
    },
    i,
  );
  overheads.push(Math.round(ms));
}
out.sendToFirstWordMs = spread(overheads);

for (const w of (await n.windows(app.pid)).filter((w) => w.visible && w.cls === "Tauri Window")) await n.close(w.hwnd);
await until("the windows to close", async () => !(await shown(app.pid)));
// Sampled several times: one sample can catch a passing chore of the browser engine.
await sleep(20_000);
const samples = [];
for (let i = 0; i < 5; i++) {
  const a = await n.usage(app.pid);
  const from = performance.now();
  await sleep(20_000);
  const b = await n.usage(app.pid);
  samples.push({ cpu: +(((b.cpuMs - a.cpuMs) / (performance.now() - from)) * 100).toFixed(2), mb: b.privateMb, processes: b.processes });
}
out.idleInTray = {
  cpuPercentOfOneCore: { median: middle(samples.map((s) => s.cpu)), all: samples.map((s) => s.cpu) },
  privateMemoryMb: middle(samples.map((s) => s.mb)),
  processes: samples.at(-1).processes,
};

await app.stop();
await server.stop();
other.stop();
n.stop();
writeFileSync(join(results, "measure.json"), JSON.stringify(out, null, 2));
console.log(JSON.stringify(out, null, 2));
