// Takes the pictures used in the documents, from the built program with scripted replies.
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { launch, native, ollama, otherApp, root, sleep, until } from "./driver.mjs";

const to = join(root, "docs", "design", "screenshots");
mkdirSync(to, { recursive: true });
const n = native();
const other = await otherApp(n);
const server = await ollama();
const clipboardBefore = await n.clipboard();
await n.takeShortcut();
const app = await launch({ name: "screenshots" });
const main = await app.page("main");
const launcher = await app.page("launcher");
const shot = async (page, name) => {
  await sleep(350);
  await page.screenshot({ path: join(to, `${name}.png`) });
};
const open = async () => {
  await n.activate(other.hwnd);
  await sleep(200);
  await n.keys("ctrl", "alt", "shift", "space");
  await until("the message box", () => launcher.evaluate(() => document.hasFocus() && document.activeElement?.tagName === "TEXTAREA"));
};
const settings = async (name) => {
  await main.keyboard.press("Control+,");
  await main.getByRole("navigation", { name: "Settings" }).getByRole("button", { name, exact: true }).click();
};

try {
  await main.getByText("Ollama is at a different address").click();
  await main.getByLabel("Address").fill(server.url);
  await main.getByRole("button", { name: "Use address" }).click();
  await main.getByRole("radio", { name: /test:8b/ }).click();
  await shot(main, "onboarding");
  await main.getByRole("button", { name: "Continue" }).click();
  await main.getByRole("button", { name: "Use Ctrl Alt Shift Space" }).click();
  await main.getByRole("button", { name: /Shortcut: Ctrl\+Alt\+Shift\+Space/ }).waitFor();
  await main.getByRole("button", { name: "Continue" }).click();
  await main.getByRole("button", { name: "Start using Sidekick" }).click();
  await main.getByText("What are you working on?").waitFor();
  await settings("Appearance");
  await main.getByText("Light", { exact: true }).click();

  await open();
  await shot(launcher, "launcher");
  await launcher.getByLabel("Add context").click();
  await launcher.getByRole("menuitem", { name: "A picture of the window you were using" }).click();
  await launcher.getByRole("button", { name: "Remove Quarterly figures" }).waitFor({ timeout: 15_000 });
  await launcher.locator("textarea").focus();
  server.next({
    text: "The window shows **invoice 48213**. Before you pay it, check two things:\n\n1. The total matches what you ordered.\n2. The bank details are the ones you've used before.\n\nI only see what's on the screen, so I can't tell whether it has already been paid.",
  });
  await launcher.keyboard.type("What should I check before I pay this?");
  await launcher.keyboard.press("Enter");
  await launcher.getByLabel("Copy reply").waitFor();
  await shot(launcher, "launcher-answer");

  await launcher.keyboard.press("Control+n");
  await launcher.keyboard.press("Control+2");
  server.next({ call: ["copy_to_clipboard", { text: "Hello, before we pay invoice 48213, could you confirm the bank details are unchanged? Thank you." }] }, { text: "It's on your clipboard." });
  await launcher.keyboard.type("Write a short message asking them to confirm, and copy it");
  await launcher.keyboard.press("Enter");
  await launcher.getByRole("alertdialog").waitFor();
  await sleep(900);
  await shot(launcher, "approval");
  await launcher.keyboard.press("Control+Enter");
  await launcher.getByText("It's on your clipboard.").waitFor();
  await launcher.keyboard.press("Control+n");
  await launcher.keyboard.press("Control+3");
  await launcher.keyboard.type("I write in British English");
  await launcher.keyboard.press("Enter");
  await launcher.getByText("Saved to memory").first().waitFor();
  await launcher.keyboard.press("Control+o");

  await main.getByRole("button", { name: /check before I pay/i }).first().click();
  await main.getByLabel("Copy reply").waitFor();
  await shot(main, "conversation-light");
  await main.getByRole("button", { name: "Activity" }).click();
  await shot(main, "activity");
  await main.getByRole("button", { name: "Memory and notes" }).click();
  await shot(main, "memory");
  await settings("Models");
  await shot(main, "settings-models");
  await settings("Permissions");
  await shot(main, "settings-permissions");
  await settings("Updates");
  await shot(main, "settings-updates");
  await settings("Appearance");
  await main.getByText("Dark", { exact: true }).click();
  await main.getByRole("button", { name: /check before I pay/i }).first().click();
  await main.getByLabel("Copy reply").waitFor();
  await shot(main, "conversation-dark");
  await open();
  await launcher.keyboard.press("Control+n");
  await shot(launcher, "launcher-dark");
  console.log(`Pictures are in ${to}`);
} finally {
  await n.setClipboard(clipboardBefore).catch(() => undefined);
  await app.stop();
  await server.stop();
  other.stop();
  n.stop();
}
