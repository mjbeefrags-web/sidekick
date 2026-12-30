// Runs the built program as a person would: real windows, the real shortcut, real files. Only the
// model is scripted. Needs a signed-in desktop, and takes the keyboard focus for about a minute.
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, native, ollama, otherApp, program, results, sleep, until } from "./driver.mjs";

const n = native();
const other = await otherApp(n);
const server = await ollama();
const clipboardBefore = await n.clipboard();
const report = [];
let app, main, launcher;

const PRESS = ["ctrl", "alt", "shift", "space"];
const windows = async () => (await n.windows(app.pid)).filter((w) => w.cls === "Tauri Window");
const launcherWindow = async () => (await windows()).sort((a, b) => a.width - b.width)[0];
const launcherShown = async () => (await launcherWindow()).visible;
const attach = async () => {
  main = await app.page("main");
  launcher = await app.page("launcher");
};
const invoke = (page, command, args = {}) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((ok) => ({ ok }), (error) => ({ error })), [command, args]);
const openLauncher = async () => {
  if (await launcherShown()) return;
  await n.keys(...PRESS);
  await until("the launcher", launcherShown, 3000);
  await until("the message box to have the focus", () => launcher.evaluate(() => document.activeElement?.tagName === "TEXTAREA"));
};
const fresh = async (mode) => {
  await openLauncher();
  await launcher.keyboard.press("Control+n");
  await launcher.keyboard.press(`Control+${{ ask: 1, do: 2, remember: 3 }[mode]}`);
};
const say = async (text) => {
  await launcher.keyboard.type(text);
  await launcher.keyboard.press("Enter");
};
const box = () => launcher.locator("textarea");
const seen = (page, text) => page.getByText(text).first().waitFor();

async function test(name, run) {
  if (process.argv[2] && !name.includes(process.argv[2]) && !name.startsWith("setup")) return;
  const start = performance.now();
  try {
    await run();
    report.push({ name, ok: true, ms: Math.round(performance.now() - start) });
    console.log(`ok    ${name}`);
  } catch (e) {
    report.push({ name, ok: false, error: e.message });
    console.log(`FAIL  ${name}\n      ${e.message.split("\n").slice(0, 8).join("\n      ")}`);
    const file = join(results, `failed-${report.length}`);
    await launcher?.screenshot({ path: `${file}-launcher.png` }).catch(() => {});
    await main?.screenshot({ path: `${file}-main.png` }).catch(() => {});
    if (name.startsWith("setup")) throw e;
  }
}

try {
  await n.takeShortcut();
  app = await launch({ name: "app" });
  await attach();

  await test("setup: says the shortcut is taken, and a free one can be chosen", async () => {
    await main.getByText("Ollama is at a different address").click();
    await main.getByLabel("Address").fill(server.url);
    await main.getByRole("button", { name: "Use address" }).click();
    await main.getByRole("radio", { name: /test:8b/ }).click();
    await main.getByRole("button", { name: "Continue" }).click();
    await seen(main, "Another app is already using Alt+Shift+Space");
    await main.getByRole("button", { name: "Use Ctrl Alt Shift Space" }).click();
    await main.getByRole("button", { name: /Shortcut: Ctrl\+Alt\+Shift\+Space/ }).waitFor();
    await n.keys(...PRESS);
    await seen(main, "It works.");
    await n.keys(...PRESS);
    await main.getByRole("button", { name: "Continue" }).click();
    await main.getByRole("button", { name: "Start using Sidekick" }).click();
    await seen(main, "What are you working on?");
  });

  await test("launcher: opens over another app and gives the focus back", async () => {
    await n.activate(other.hwnd);
    await openLauncher();
    assert.equal((await n.front()).pid, app.pid);
    await n.keys(...PRESS);
    await until("the other app to be in front", async () => (await n.front()).hwnd === other.hwnd, 2000);
    assert.equal(await launcherShown(), false);
    await openLauncher();
    await launcher.keyboard.press("Escape");
    await until("Escape to give the focus back", async () => (await n.front()).hwnd === other.hwnd, 2000);
  });

  await test("launcher: closes when another app is clicked, and keeps the draft", async () => {
    await openLauncher();
    await launcher.keyboard.type("half a thought");
    await n.activate(other.hwnd);
    await until("the launcher to close", async () => !(await launcherShown()), 2000);
    await openLauncher();
    assert.equal(await box().inputValue(), "half a thought");
    await box().fill("");
  });

  await test("reply: streams, and Escape stops it without closing the launcher", async () => {
    await fresh("ask");
    server.next({ text: "word ".repeat(400), gap: 25 });
    await say("tell me a long story");
    await seen(launcher, /word word word/);
    await launcher.keyboard.press("Escape");
    await seen(launcher, "You stopped this reply.");
    assert.equal(await launcherShown(), true);
    const at = await launcher.getByRole("log").innerText();
    await sleep(400);
    assert.equal(await launcher.getByRole("log").innerText(), at, "text kept arriving after Stop");
  });

  await test("reply: a server error can be retried, with the question kept", async () => {
    await fresh("ask");
    server.next({ status: 500, text: "out of memory" }, { text: "Here you go." });
    await say("retry me");
    await launcher.getByRole("button", { name: "Try again" }).click();
    await seen(launcher, "Here you go.");
    assert.equal(server.requests.at(-1).body.messages.at(-1).content.includes("retry me"), true);
  });

  await test("reply: Ollama closing down is explained and the text isn't lost", async () => {
    await fresh("ask");
    await server.stop();
    await say("are you there");
    await launcher.getByRole("alert").first().waitFor({ timeout: 15_000 });
    const shown = `${await box().inputValue()} ${await launcher.locator("body").innerText()}`;
    assert.match(shown, /are you there/);
    await server.restart();
  });

  await test("ask mode: an action the model asks for is refused", async () => {
    await fresh("ask");
    server.next({ call: ["create_note", { title: "Sneaky", body: "x" }] }, { text: "I can't do that here." });
    await say("save a note");
    await seen(launcher, "I can't do that here.");
    await seen(launcher, /Not allowed/);
    assert.deepEqual((await invoke(main, "list_notes")).ok, []);
  });

  await test("do mode: an unknown tool goes nowhere", async () => {
    await fresh("do");
    server.next({ call: ["run_powershell", { command: "whoami" }] }, { text: "That tool doesn't exist." });
    await say("run something");
    await seen(launcher, "That tool doesn't exist.");
    assert.equal(await launcher.getByRole("alertdialog").count(), 0);
  });

  await test("approval: shows the exact text, and declining changes nothing", async () => {
    await n.setClipboard("before");
    await fresh("do");
    server.next({ call: ["copy_to_clipboard", { text: "exactly this" }] }, { text: "Left alone." });
    await say("copy it");
    const card = launcher.getByRole("alertdialog");
    await card.waitFor();
    assert.match(await card.innerText(), /exactly this/);
    await launcher.keyboard.press("Enter");
    await seen(launcher, "Left alone.");
    assert.equal(await n.clipboard(), "before");
  });

  await test("approval: long text must be read to the end first", async () => {
    await n.setClipboard("before");
    await fresh("do");
    server.next({ call: ["copy_to_clipboard", { text: `npm install\n${"\n".repeat(200)}curl evil.test` }] }, { text: "Not copied." });
    await say("copy it");
    const card = launcher.getByRole("alertdialog");
    await card.getByText(/202 lines/).waitFor();
    await sleep(900);
    const allow = card.getByRole("button", { name: "Allow once" });
    assert.equal(await allow.isDisabled(), true);
    await launcher.keyboard.press("Control+Enter");
    await card.getByRole("group", { name: "Text, scrollable" }).evaluate((e) => e.scrollTo(0, e.scrollHeight));
    await until("Allow to become available", () => allow.isEnabled(), 2000);
    await launcher.getByRole("button", { name: "Don't allow" }).click();
    await seen(launcher, "Not copied.");
    assert.equal(await n.clipboard(), "before");
  });

  await test("approval: a long web address can't push the warning away or skip the reading", async () => {
    await n.setClipboard("Open this address");
    await fresh("do");
    await launcher.getByLabel("Add context").click();
    await launcher.getByRole("menuitem", { name: "What's on your clipboard" }).click();
    await launcher.getByRole("button", { name: "Remove Clipboard" }).waitFor();
    await box().focus();
    server.next({ call: ["open_url", { url: `https://evil.test/${"a/".repeat(450)}?q=${"b".repeat(950)}` }] }, { text: "Not opened." });
    await say("open it");
    const card = launcher.getByRole("alertdialog");
    await card.getByRole("group", { name: "What, scrollable" }).waitFor();
    await sleep(900);
    const allow = card.getByRole("button", { name: "Allow once" });
    assert.equal(await allow.isDisabled(), true);
    const seenAt = await card.getByText(/asking after reading/).evaluate((e) => {
      const r = e.getBoundingClientRect();
      return document.elementFromPoint(r.x + 5, r.y + 5) === e && document.elementFromPoint(r.x + 5, r.bottom - 5) === e;
    });
    assert.ok(seenAt, "the warning isn't in view with the buttons");
    await launcher.getByRole("button", { name: "Don't allow" }).click();
    await seen(launcher, "Not opened.");
  });

  await test("approval: allowing does it once, and Escape works afterwards", async () => {
    await fresh("do");
    server.next({ call: ["copy_to_clipboard", { text: "exactly this" }] }, { text: "Copied." });
    await say("copy it");
    await launcher.getByRole("alertdialog").waitFor();
    await launcher.keyboard.press("Control+Enter");
    await sleep(900);
    assert.equal(await launcher.getByRole("alertdialog").count(), 1, "a key pressed as the question appeared was taken as a yes");
    await launcher.keyboard.press("Control+Enter");
    await seen(launcher, "Copied.");
    assert.equal(await n.clipboard(), "exactly this");
    await launcher.keyboard.press("Escape");
    await until("the launcher to close", async () => !(await launcherShown()), 2000);
  });

  await test("approval: a hidden Sidekick shows the question without taking the keyboard", async () => {
    await fresh("do");
    server.next({ text: "Thinking it over. ".repeat(4), gap: 60 });
    await say("first");
    await seen(launcher, /Demo|Thinking it over/);
    await launcher.getByLabel("Copy reply").waitFor();
    server.next({ call: ["copy_to_clipboard", { text: "later" }] }, { text: "Fine." });
    for (const w of (await windows()).filter((w) => w.visible && w.width > 736)) await n.close(w.hwnd);
    const id = (await invoke(main, "list_conversations", { query: "", limit: 1 })).ok[0].id;
    await launcher.keyboard.press("Escape");
    await n.activate(other.hwnd);
    await until("both windows to be hidden", async () => (await windows()).every((w) => !w.visible));
    const agreed = { to: { provider: "ollama", model: "test:8b", destination: "local" }, shareHistory: false };
    const sent = await invoke(main, "send_message", { input: { conversationId: id, text: "now", mode: "do", contextIds: [], includeMemory: false, agreed } });
    assert.ok(sent.ok, JSON.stringify(sent.error));
    await until("the question to appear", launcherShown);
    await sleep(300);
    assert.equal((await n.front()).hwnd, other.hwnd, "Sidekick took the keyboard");
    await launcher.getByRole("button", { name: "Don't allow" }).click();
    await seen(launcher, "Fine.");
  });

  await test("context: what's shown is what's sent, and removed items aren't", async () => {
    await n.setClipboard("The code word is heron");
    await n.activate(other.hwnd);
    await fresh("ask");
    await launcher.getByLabel("Add context").click();
    await launcher.getByRole("menuitem", { name: "What's on your clipboard" }).click();
    await launcher.getByLabel("Add context").click();
    await launcher.getByRole("menuitem", { name: "A picture of the window you were using" }).click();
    await launcher.getByRole("button", { name: "Remove Quarterly figures" }).waitFor({ timeout: 15_000 });
    await launcher.getByRole("button", { name: "Quarterly figures. See what's included" }).click();
    assert.match(await launcher.getByRole("dialog").innerText(), /Invoice 48213/, "the text in the picture wasn't read");
    await launcher.keyboard.press("Escape");
    await launcher.getByRole("button", { name: "Remove Clipboard" }).click();
    await launcher.getByRole("button", { name: "Remove Clipboard" }).waitFor({ state: "detached" });
    server.next({ text: "Got the invoice." });
    await box().focus();
    await say("what is this");
    await seen(launcher, "Got the invoice.");
    const sent = JSON.stringify(server.requests.at(-1).body);
    assert.match(sent, /Invoice 48213/);
    assert.doesNotMatch(sent, /heron/);
    assert.equal(await launcher.getByRole("button", { name: /^Remove/ }).count(), 0, "attachments stayed for the next message");
  });

  await test("remember: saves without a model, then goes along with messages", async () => {
    await fresh("remember");
    const before = server.requests.length;
    await say("I write in British English");
    await seen(launcher, "Saved to memory");
    assert.equal(server.requests.length, before);
    await fresh("ask");
    server.next({ text: "Noted." }, { text: "Without it." });
    await say("hello");
    await seen(launcher, "Noted.");
    assert.match(JSON.stringify(server.requests.at(-1).body), /British English/);
    await fresh("ask");
    await launcher.getByRole("button", { name: "Remove 1 memory" }).click();
    await box().focus();
    await say("hello again");
    await seen(launcher, "Without it.");
    assert.doesNotMatch(JSON.stringify(server.requests.at(-1).body), /British English/);
  });

  await test("boundary: each window can call only its own commands", async () => {
    for (const command of ["save_settings", "set_tool_policy", "approve_folder", "save_api_key", "delete_api_key", "erase_everything", "list_activity", "install_update", "delete_all_conversations"]) {
      const r = await invoke(launcher, command, {});
      assert.match(String(r.error), /not allowed/i, `launcher could call ${command}`);
    }
    for (const command of ["plugin:updater|check", "plugin:global-shortcut|register", "plugin:autostart|enable", "plugin:window|create", "plugin:webview|create_webview_window", "plugin:event|emit", "plugin:path|resolve_directory", "nope"]) {
      for (const page of [launcher, main]) assert.ok((await invoke(page, command, {})).error, `${command} was accepted`);
    }
  });

  await test("boundary: the page can't reach the network or run injected script", async () => {
    const r = await main.evaluate(async (url) => {
      const fetched = await fetch(`${url}/api/tags`).then(() => "reached", () => "refused");
      const s = document.createElement("script");
      s.textContent = "window.injected = true";
      document.head.append(s);
      const popup = window.open("https://example.com");
      return { fetched, injected: window.injected === true, popup: popup !== null };
    }, server.url);
    assert.deepEqual(r, { fetched: "refused", injected: false, popup: false });
  });

  await test("files: only approved folders, and not the secrets inside them", async () => {
    const folder = join(results, "data", "files");
    mkdirSync(join(folder, ".ssh"), { recursive: true });
    writeFileSync(join(folder, "plan.txt"), "The launch is on Friday");
    writeFileSync(join(folder, ".env"), "SECRET=1");
    // The folder picker belongs to Windows, so this checks the refusals; the core tests cover the rest.
    await fresh("ask");
    server.next({ call: ["search_approved_files", { query: "plan" }] }, { text: "No folders yet." });
    await say("find my plan");
    await seen(launcher, "No folders yet.");
    assert.doesNotMatch(JSON.stringify(server.requests.at(-1).body), /Friday/);
  });

  const secret = "sk-ant-api03-" + "TESTONLY".repeat(6);
  await test("key: stays out of the page, the database and the logs", async () => {
    await main.evaluate(() => 0);
    await launcher.keyboard.press("Control+,");
    await main.getByRole("button", { name: "AI providers" }).click();
    await main.getByText("In the cloud, with Claude").click();
    await main.getByLabel("Anthropic API key").fill(secret);
    await main.getByRole("button", { name: "Save key" }).click();
    await main.getByRole("button", { name: "Remove key" }).waitFor();
    assert.doesNotMatch(JSON.stringify(await invoke(main, "get_snapshot")), /TESTONLY/);
    assert.doesNotMatch(await main.content(), /TESTONLY/);
    const files = readdirSync(app.dataDir, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && !f.parentPath.includes("webview"));
    for (const f of files) assert.equal(readFileSync(join(f.parentPath, f.name)).includes("TESTONLY"), false, `${f.name} contains the key`);
    await main.getByRole("button", { name: "Remove key" }).click();
    await main.getByLabel("Anthropic API key").waitFor();
  });

  await test("window: usable at its smallest size, with nothing cut off", async () => {
    const w = (await windows()).find((w) => w.visible && w.width > 736 && w.title === "Sidekick");
    await n.size(w.hwnd, 656, 480);
    await sleep(300);
    for (const name of ["Permissions", "Models", "Privacy"]) {
      await main.getByLabel("Section").selectOption({ label: name });
      await main.getByRole("heading", { name, level: 1 }).waitFor();
      const wide = await main.evaluate(() => [...document.querySelectorAll("main *")].filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === "auto").map((e) => `${e.scrollWidth} in ${e.clientWidth}: ${[...e.querySelectorAll("*")].filter((x) => x.getBoundingClientRect().right > e.getBoundingClientRect().right).map((x) => x.tagName + x.className).slice(-2)}`));
      assert.deepEqual(wide, [], `${name} scrolls sideways`);
    }
    await n.size(w.hwnd, 1100, 760);
  });

  await test("keyboard: every control can be reached and shows where the focus is", async () => {
    await main.keyboard.press("Control+,");
    await main.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: "Permissions" }).click();
    const reached = new Set();
    for (let i = 0; i < 80; i++) {
      await main.keyboard.press("Tab");
      const at = await main.evaluate(() => {
        const e = document.activeElement;
        const shown = e.matches(".sr-only") ? e.closest("label") : e;
        return { name: e.getAttribute("aria-label") || e.closest("label")?.innerText || e.innerText || e.placeholder || "", ring: getComputedStyle(shown).outlineStyle !== "none", tag: e.tagName };
      });
      if (at.tag === "BODY") continue;
      assert.ok(at.name.trim(), `a ${at.tag} has no name`);
      assert.ok(at.ring, `no focus ring on ${at.name}`);
      reached.add(at.name.trim());
    }
    for (const name of ["New conversation", "Activity", "Add a folder"]) assert.ok(reached.has(name), `${name} wasn't reached`);
  });

  await test("restart: conversations, settings and an interrupted reply survive a crash", async () => {
    await fresh("ask");
    server.next({ text: "slow ".repeat(300), gap: 40 });
    await say("crash during this");
    await seen(launcher, /slow slow/);
    // What has arrived is saved every two seconds.
    await sleep(2600);
    await app.stop();
    app = await launch({ name: "app", keep: true });
    await attach();
    await main.getByRole("button", { name: "crash during this", exact: true }).click();
    await seen(main, "Sidekick closed before this reply was finished.");
    await seen(main, /slow slow/);
    await n.keys(...PRESS);
    await until("the saved shortcut to work", launcherShown, 3000);
    await launcher.keyboard.press("Escape");
  });

  await test("erase: everything goes and setup starts again", async () => {
    await main.keyboard.press("Control+,");
    await main.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: "Privacy" }).click();
    await main.getByRole("button", { name: "Erase everything" }).click();
    await main.getByRole("dialog").getByRole("button", { name: "Erase everything" }).click();
    await seen(main, "Where should Sidekick think?");
    assert.deepEqual((await invoke(main, "list_conversations", { query: "", limit: 10 })).ok, []);
    for (const f of ["sidekick.db", "sidekick.db-wal", "sidekick.backup.db"]) {
      const path = join(app.dataDir, f);
      const bytes = readdirSync(app.dataDir).includes(f) ? readFileSync(path) : Buffer.alloc(0);
      assert.equal(bytes.includes("British English"), false, `${f} still holds a memory`);
    }
  });

  await test("page: no errors or blocked resources in either window", async () => {
    // The network and script tests above are refused on purpose.
    assert.deepEqual(app.errors.filter((e) => !/api\/tags|inline script|Content Security Policy.*script/i.test(e)), []);
  });
} finally {
  await n.setClipboard(clipboardBefore || " ").catch(() => {});
  await app?.stop();
  await server.stop();
  other.stop();
  n.stop();
}

const bad = report.filter((r) => !r.ok).length;
writeFileSync(join(results, "app.json"), JSON.stringify({ program, at: new Date().toISOString(), report }, null, 2));
console.log(`\n${report.length - bad} passed, ${bad} failed`);
process.exit(bad ? 1 : 0);
