// Starts the built program with its own data folder and drives it through the WebView2 debugger.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, rmSync } from "node:fs";
import { createServer as createHttpServer } from "node:http";
import { createServer } from "node:net";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

export const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
export const results = join(root, "test-results");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function until(what, check, ms = 10_000) {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    try {
      const got = await check();
      if (got) return got;
    } catch (e) {
      last = e;
    }
    await sleep(50);
  }
  throw new Error(`Waited ${ms} ms for ${what}${last ? `: ${last.message}` : ""}`);
}

const script = (name) => join(root, "tests", "app", name);
const powershell = (name, stdio) => spawn("powershell", ["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", script(name)], { stdio, windowsHide: true });

export function native() {
  const p = powershell("native.ps1", ["pipe", "pipe", "inherit"]);
  const waiting = [];
  createInterface({ input: p.stdout }).on("line", (l) => waiting.shift()?.(JSON.parse(l)));
  const run = async (command) => {
    const reply = new Promise((r) => waiting.push(r));
    p.stdin.write(`${JSON.stringify(command)}\n`);
    const r = await reply;
    if (r.error) throw new Error(r.error);
    return r.ok;
  };
  return {
    keys: (...keys) => run({ do: "keys", keys }),
    windows: async (pid) => [await run({ do: "windows", pid })].flat().filter(Boolean),
    /** Holds Alt+Shift+Space, as another app would. False if some app already has it. */
    takeShortcut: () => run({ do: "takeShortcut" }),
    /** Processor time and private memory of the program and everything it started. */
    usage: (pid) => run({ do: "usage", pid }),
    front: () => run({ do: "front" }),
    activate: (hwnd) => run({ do: "activate", hwnd }),
    size: (hwnd, width, height) => run({ do: "size", hwnd, width, height }),
    close: (hwnd) => run({ do: "close", hwnd }),
    shot: (hwnd, path) => run({ do: "shot", hwnd, path }),
    clipboard: () => run({ do: "clipboard" }),
    setClipboard: (text) => run({ do: "setClipboard", text }),
    stop: () => p.stdin.end(),
  };
}

export async function otherApp(n) {
  const p = powershell("other-app.ps1", "ignore");
  const window = await until("the other app", async () => (await n.windows(p.pid)).find((w) => w.title === "Quarterly figures"));
  // It inherits "hidden" from the console it was started without.
  await n.activate(window.hwnd);
  return { pid: p.pid, hwnd: window.hwnd, stop: () => p.kill() };
}

const freePort = () =>
  new Promise((done) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => done(port));
    });
  });

export const program = process.env.SIDEKICK_EXE ?? join(root, "target", "release", "sidekick.exe");

/** `keep` starts on the data an earlier run left behind. `installed` starts it as a person would, on its real data. */
export async function launch({ name = "run", keep = false, args = [], installed = false } = {}) {
  if (!existsSync(program)) throw new Error(`${program} is missing. Run: npm run build`);
  const dataDir = join(results, "data", name);
  if (!keep) rmSync(dataDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  mkdirSync(dataDir, { recursive: true });
  // WebView2 ignores the variable below when run as an administrator, as on GitHub's machines. There
  // the port is set by policy, and named here.
  const port = process.env.SIDEKICK_DEBUG_PORT ?? (await freePort());
  const started = performance.now();
  const p = spawn(program, [...(installed ? [] : ["--data-dir", dataDir]), ...args], {
    stdio: "ignore",
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
  });
  let exitCode = null;
  p.on("exit", (code) => (exitCode = code ?? -1));
  const browser = await until("the debugger", () => chromium.connectOverCDP(`http://127.0.0.1:${port}`, { noDefaults: true }), 20_000);
  const errors = [];
  const watch = (page) => {
    page.setDefaultTimeout(8000);
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => ["error", "warning"].includes(m.type()) && errors.push(m.text()));
  };
  const context = browser.contexts()[0];
  context.pages().forEach(watch);
  context.on("page", watch);
  // Both windows load the same page; only the window label inside tells them apart.
  const page = (label) =>
    until(`the ${label} window`, async () => {
      for (const p of context.pages()) {
        if ((await p.evaluate(() => window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label)) === label) return p;
      }
    });
  return {
    pid: p.pid,
    dataDir,
    port,
    started,
    errors,
    page,
    exited: () => exitCode,
    async stop() {
      await browser.close().catch(() => undefined);
      if (exitCode === null) p.kill();
      await until("the program to end", () => exitCode !== null);
      await sleep(300);
    },
  };
}

/** Answers like Ollama, from a script, and records what it was sent. */
export async function ollama() {
  const requests = [];
  const script = [];
  const model = { name: "test:8b", capabilities: ["completion", "tools"], details: { context_length: 32768, parameter_size: "8B" } };
  const server = createHttpServer(async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    if (req.url === "/api/tags") return void res.end(JSON.stringify({ models: [model] }));
    requests.push({ path: req.url, body: body ? JSON.parse(body) : null });
    const { status = 200, text = "(script ended)", call, gap = 0 } = script.shift() ?? {};
    if (status !== 200) return void res.writeHead(status).end(JSON.stringify({ error: text }));
    const line = (message, done) => res.write(`${JSON.stringify({ message: { role: "assistant", content: "", ...message }, done, ...(done && { done_reason: "stop" }) })}\n`);
    if (call) line({ tool_calls: [{ function: { name: call[0], arguments: call[1] } }] }, false);
    else
      for (const word of text.split(/(?<= )/)) {
        if (res.destroyed) return;
        line({ content: word }, false);
        if (gap) await sleep(gap);
      }
    line({}, true);
    res.end();
  });
  const open = (port = 0) => new Promise((r) => server.listen(port, "127.0.0.1", r));
  await open();
  const { port } = server.address();
  return {
    url: `http://127.0.0.1:${port}`,
    requests,
    next: (...replies) => script.push(...replies),
    stop: () => new Promise((r) => (server.close(r), server.closeAllConnections())),
    restart: () => open(port),
  };
}
