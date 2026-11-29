import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// out/ daki *.platform.json lari birlestirip updater in okudugu latest.json u yazar
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const conf = JSON.parse(readFileSync(join(root, "apps", "desktop", "src-tauri", "tauri.conf.json"), "utf8"));
const repo = process.env.GITHUB_REPOSITORY ?? "hasanerman/splitload";
const tag = process.env.GITHUB_REF_NAME ?? `v${conf.version}`;
const out = join(root, "out");

const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
// changelogdaki "## 0.1.0" basligindan sonraki kisim surum notu oluyo
const section = changelog.split(/^## /m).find((part) => part.split(/\r?\n/)[0].trim() === conf.version);
const notes = section ? section.slice(section.indexOf("\n") + 1).trim() : `splitload ${tag}`;
writeFileSync(join(out, "notes.md"), notes);

const platforms = {};
for (const f of readdirSync(out).filter((f) => f.endsWith(".platform.json"))) {
  const p = JSON.parse(readFileSync(join(out, f), "utf8"));
  platforms[p.key] = {
    signature: p.signature,
    url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(p.file)}`,
  };
}
if (!Object.keys(platforms).length) throw new Error("no signed bundles in out/");

writeFileSync(
  join(out, "latest.json"),
  JSON.stringify({ version: conf.version, notes, pub_date: new Date().toISOString(), platforms }, null, 2),
);
console.log(`latest.json -> ${Object.keys(platforms).join(", ")}`);
