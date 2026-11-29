import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const desktop = join(root, "apps", "desktop");
const windows = process.platform === "win32";
const exe = windows ? ".exe" : "";
const extra = process.argv.slice(2);

function run(cmd, args, cwd = root) {
  console.log(`> ${cmd} ${args.join(" ")}`);
  execFileSync(cmd, args, { cwd, stdio: "inherit", shell: windows });
}

const host = execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.+)$/m)[1].trim();
// ci mac te iki mimari icin --target veriyo, verilmediyse makinenin kendisi
const at = extra.indexOf("--target");
const target = at >= 0 ? extra[at + 1] : null;
const triple = target ?? host;
const out = target ? join(root, "target", target, "release") : join(root, "target", "release");

run("cargo", ["build", "--release", "-p", "splitload-host", ...(target ? ["--target", target] : [])]);
// tauri sidecar adinin sonunda target triple bekliyo
const bin = join(desktop, "src-tauri", "binaries");
mkdirSync(bin, { recursive: true });
copyFileSync(join(out, `splitload-host${exe}`), join(bin, `splitload-host-${triple}${exe}`));

run("node", [join("scripts", "package-extension.mjs")]);
const configs = ["--config", join("src-tauri", "tauri.release.conf.json")];
// imza anahtari yoksa updater dosyalari uretilmez, local build bozulmasin
if (process.env.TAURI_SIGNING_PRIVATE_KEY) configs.push("--config", join("src-tauri", "tauri.updater.conf.json"));
run("npx", ["tauri", "build", ...configs, ...extra], desktop);
