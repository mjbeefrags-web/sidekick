// Runs a command with cargo on PATH, and the project's own C compiler if there is one:
// node scripts/with-toolchain.mjs cargo test
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const gcc = join(root, ".toolchain", "winlibs", "mingw64", "bin");
const cargo = join(homedir(), ".cargo", "bin");

const key = Object.keys(process.env).find((k) => k.toLowerCase() === "path") ?? "PATH";
const env = { ...process.env, [key]: [cargo, ...(existsSync(gcc) ? [gcc] : []), process.env[key]].join(delimiter) };
const result = spawnSync(process.argv.slice(2).join(" "), { cwd: root, env, stdio: "inherit", shell: true });
process.exit(result.status ?? 1);
