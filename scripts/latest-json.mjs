import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const conf = JSON.parse(readFileSync(join(root, "apps", "desktop", "src-tauri", "tauri.conf.json"), "utf8"));
const repo = process.env.GITHUB_REPOSITORY ?? "hasanerman/internet-download";
const tag = process.env.GITHUB_REF_NAME ?? `v${conf.version}`;
const nsis = join(root, "target", "release", "bundle", "nsis");
const setup = readdirSync(nsis).find((f) => f.endsWith("-setup.exe"));
if (!setup) throw new Error("no setup exe in " + nsis);

const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
// changelogdaki "## 0.1.0" basligindan sonraki kisim surum notu oluyo
const section = changelog.split(/^## /m).find((part) => part.split(/\r?\n/)[0].trim() === conf.version);
const notes = section ? section.slice(section.indexOf("\n") + 1).trim() : `splitload ${tag}`;
writeFileSync(join(nsis, "notes.md"), notes);

const latest = {
  version: conf.version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(join(nsis, `${setup}.sig`), "utf8").trim(),
      url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(setup)}`,
    },
  },
};
writeFileSync(join(nsis, "latest.json"), JSON.stringify(latest, null, 2));
console.log(`latest.json -> ${setup}`);
