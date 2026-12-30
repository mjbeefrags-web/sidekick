// Everything that can be checked without a desktop: npm run check
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const rust = "node scripts/with-toolchain.mjs ";
const steps = [
  "npm run typecheck -w sidekick",
  "npm test -w sidekick",
  "npm run build:web -w sidekick",
  `${rust}cargo fmt --all --check`,
  `${rust}cargo clippy --workspace --all-targets -- -D warnings`,
  `${rust}cargo test --workspace`,
  "npm audit --audit-level=moderate",
];
for (const step of steps) {
  console.log(`\n> ${step}`);
  const { status } = spawnSync(step, { cwd: root, stdio: "inherit", shell: true });
  if (status !== 0) process.exit(status ?? 1);
}
console.log("\nAll checks passed.");
