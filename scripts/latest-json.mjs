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

const latest = {
  version: conf.version,
  notes: `splitload ${tag}`,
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
