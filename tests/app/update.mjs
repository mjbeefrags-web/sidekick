// Updates an installed copy by pressing the button: node tests/app/update.mjs <new version>
// Uses Sidekick's real data folder and replaces the installed program, so it belongs on a machine
// made for testing. SIDEKICK_EXE names the installed program.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright-core";
import { launch, program, results, sleep, until } from "./driver.mjs";

const expected = process.argv[2];
const ps = (script) => execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();
const installed = () => ps(`(Get-Item '${program}').VersionInfo.ProductVersion`);
const running = () => ps("(Get-Process sidekick -ErrorAction SilentlyContinue).Id");

mkdirSync(results, { recursive: true });
const before = installed();
assert.notEqual(before, expected, "the new version is already installed");
const app = await launch({ installed: true });
const main = await app.page("main");
await main.getByText("Try a demo without AI").click();
await main.getByRole("button", { name: "Continue" }).click();
await main.getByRole("button", { name: "Start using Sidekick" }).click();
await main.getByText("What are you working on?").waitFor();
await main.keyboard.type("Kept through the update");
await main.keyboard.press("Enter");
await main.getByLabel("Copy reply").waitFor({ timeout: 20_000 });

// Found by itself, without pressing "Check now".
const button = main.getByRole("button", { name: `Update to ${expected}` }).first();
await button.waitFor({ timeout: 60_000 });
await main.screenshot({ path: join(results, "update-offered.png") });
await button.click();
await until("the new version to be installed", async () => installed() === expected, 180_000);
await until("the old copy to end", () => app.exited() !== null, 30_000);
await until("Sidekick to start again", async () => running() !== "", 60_000);
assert.notEqual(running(), String(app.pid));

// The new copy inherits the debugging port, so it can be asked too.
const again = await until("the new copy's window", () => chromium.connectOverCDP(`http://127.0.0.1:${app.port}`, { noDefaults: true }), 60_000);
const page = await until("the conversation from before the update", async () => {
  for (const p of again.contexts()[0].pages()) if ((await p.getByText("Kept through the update").count()) && (await p.getByLabel("Search conversations").count())) return p;
}, 30_000);
await sleep(500);
await page.screenshot({ path: join(results, "update-done.png") });
await again.close();
console.log(`Updated ${before} to ${expected} from inside the app. The conversation is still there.`);
