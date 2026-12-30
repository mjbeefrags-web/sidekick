// Writes what installed copies read to find an update: node scripts/release.mjs <version> <notes file>
// Expects release/Sidekick-Setup.exe and its signature. That name never changes, so one download
// link always gives the newest version.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [version, notesFile] = process.argv.slice(2);
const folder = join(dirname(dirname(fileURLToPath(import.meta.url))), "release");
const name = "Sidekick-Setup.exe";
const signature = readFileSync(join(folder, `${name}.sig`), "utf8").trim();

// Installed copies refuse a signature that doesn't name its version, so one would end all updates.
const signed = Buffer.from(signature, "base64").toString("utf8").split("\n").find((l) => l.startsWith("trusted comment:")) ?? "";
if (!signed.split(/[\t ]/).includes(`version:${version}`)) throw new Error(`The signature isn't for ${version}: ${signed}`);

const repository = process.env.GITHUB_REPOSITORY ?? "mjbeefrags-web/sidekick";
writeFileSync(
  join(folder, "latest.json"),
  JSON.stringify(
    {
      version,
      notes: readFileSync(notesFile, "utf8").trim(),
      pub_date: new Date().toISOString(),
      platforms: { "windows-x86_64": { signature, url: `https://github.com/${repository}/releases/download/v${version}/${name}` } },
    },
    null,
    2,
  ),
);
const hash = createHash("sha256").update(readFileSync(join(folder, name))).digest("hex");
writeFileSync(join(folder, "SHA256SUMS.txt"), `${hash}  ${name}\n`);
console.log(`${name} ${version} ${hash}`);
