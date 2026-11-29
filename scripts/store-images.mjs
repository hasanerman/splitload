import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const store = join(root, "docs", "store");
const app = process.env.SPLITLOAD_UI_URL ?? "http://localhost:1420/";

const candidates = [
  process.env.CHROME_PATH,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].filter(Boolean);
const chrome = candidates.find((p) => existsSync(p));
if (!chrome) throw new Error("chrome not found, set CHROME_PATH");

function shoot(url, file, [w, h], extra = []) {
  execFileSync(chrome, [
    "--headless=new",
    "--disable-gpu",
    "--hide-scrollbars",
    "--no-first-run",
    `--window-size=${w},${h}`,
    "--virtual-time-budget=9000",
    `--screenshot=${join(store, file)}`,
    ...extra,
    url,
  ]);
  console.log(`docs/store/${file}  ${w}x${h}`);
}

const promo = pathToFileURL(join(store, "promo.html")).href;
shoot(app, "screenshot-1.png", [1280, 800], ["--force-dark-mode"]);
shoot(app, "screenshot-2.png", [1280, 800], ["--lang=en-US"]);
shoot(`${promo}?size=small`, "promo-small.png", [440, 280]);
shoot(`${promo}?size=marquee`, "promo-marquee.png", [1400, 560]);
