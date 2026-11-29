import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// ci de her isletim sistemi kendi ciktilarini out/ a toplar, son is hepsini tek release e koyar
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const conf = JSON.parse(readFileSync(join(root, "apps", "desktop", "src-tauri", "tauri.conf.json"), "utf8"));
const version = conf.version;
const at = process.argv.indexOf("--target");
const target = at >= 0 ? process.argv[at + 1] : null;
const bundle = join(root, "target", ...(target ? [target] : []), "release", "bundle");
const out = join(root, "out");
mkdirSync(out, { recursive: true });

const files = (dir, test) => (existsSync(join(bundle, dir)) ? readdirSync(join(bundle, dir)).filter(test) : []);

function take(dir, name, as = name) {
  copyFileSync(join(bundle, dir, name), join(out, as));
  console.log(`out/${as}`);
  return as;
}

function updater(key, dir, name, as = name) {
  const sig = join(bundle, dir, `${name}.sig`);
  if (!existsSync(sig)) {
    console.log(`no signature for ${name}, updater skipped`);
    take(dir, name, as);
    return;
  }
  const file = take(dir, name, as);
  writeFileSync(
    join(out, `${key}.platform.json`),
    JSON.stringify({ key, file, signature: readFileSync(sig, "utf8").trim() }),
  );
}

if (process.platform === "win32") {
  const setup = files("nsis", (f) => f.endsWith("-setup.exe"))[0];
  if (!setup) throw new Error("no nsis setup");
  updater("windows-x86_64", "nsis", setup);
  const store = join(root, "dist", "store");
  for (const zip of existsSync(store) ? readdirSync(store).filter((f) => f.endsWith(".zip")) : []) {
    copyFileSync(join(store, zip), join(out, zip));
    console.log(`out/${zip}`);
  }
} else if (process.platform === "darwin") {
  const arch = (target ?? (process.arch === "arm64" ? "aarch64" : "x86_64")).startsWith("aarch64") ? "aarch64" : "x86_64";
  for (const dmg of files("dmg", (f) => f.endsWith(".dmg"))) take("dmg", dmg);
  const app = files("macos", (f) => f.endsWith(".app.tar.gz"))[0];
  if (app) updater(`darwin-${arch}`, "macos", app, `Splitload_${version}_${arch}.app.tar.gz`);
} else {
  for (const deb of files("deb", (f) => f.endsWith(".deb"))) take("deb", deb);
  const image = files("appimage", (f) => f.endsWith(".AppImage"))[0];
  if (image) updater("linux-x86_64", "appimage", image);
}
