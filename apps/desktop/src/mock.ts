import type { AddRequest, Bridge, Item, Settings } from "./api";

const MB = 1024 * 1024;
const GB = 1024 * MB;
const MAX_ACTIVE = 3;
const DIR = "C:\\Users\\demo\\Downloads";

type Sim = Item & { perConn: number; rampIn: number; doneIn: number };

const items = new Map<number, Sim>();
const itemSubs = new Set<(i: Item) => void>();
const removedSubs = new Set<(id: number) => void>();
let nextId = 1;
let started = false;

function blank(max: number) {
  return {
    speed: 0,
    connections: 0,
    limit: 2,
    maxConnections: max,
    throttles: 0,
    resumable: true,
    resumed: false,
    segments: [] as [number, number, number][],
  };
}

function make(
  name: string,
  total: number,
  status: Item["status"],
  frac: number,
  perConn: number,
): Sim {
  const id = nextId++;
  const it: Sim = {
    id,
    url: `https://mirror.example.org/pub/${encodeURIComponent(name)}`,
    dir: DIR,
    name,
    status,
    path: status === "done" ? `${DIR}\\${name}` : null,
    error: null,
    total: Math.round(total),
    downloaded: Math.round(total * frac),
    addedAt: Math.round(Date.now() / 1000) - id * 600,
    activeMs: 0,
    runStartedMs: null,
    finishedAt: null,
    singleBps: 0,
    live: blank(8),
    perConn,
    rampIn: 2,
    doneIn: 0.6,
  };
  const spent = Math.round(((total * frac) / (perConn * 3.2)) * 1000);
  if (status === "downloading") it.runStartedMs = Date.now() - spent;
  if (status === "paused" || status === "failed") it.activeMs = spent;
  if (status === "done") {
    it.activeMs = spent;
    it.singleBps = perConn * 1.1;
    it.finishedAt = Math.round(Date.now() / 1000) - 900;
  }
  if (status === "downloading" || status === "paused") {
    const size = it.total ?? 0;
    const parts = 4;
    const chunk = Math.ceil(size / parts);
    for (let i = 0; i < parts; i++) {
      const s = i * chunk;
      const e = Math.min(size, (i + 1) * chunk);
      const p = Math.min(
        e,
        s + Math.round((e - s) * frac * (0.55 + Math.random() * 0.9)),
      );
      it.live.segments.push([s, e, p]);
    }
    it.live.limit = 4;
    it.downloaded = it.live.segments.reduce((a, [s, , p]) => a + p - s, 0);
  }
  items.set(id, it);
  return it;
}

make("ubuntu-24.04.1-desktop-amd64.iso", 5.8 * GB, "downloading", 0.36, 9 * MB);
make("blender-4.3.2-windows-x64.zip", 360 * MB, "downloading", 0.7, 3 * MB);
make("dataset-2026-q3.parquet", 1.2 * GB, "queued", 0, 6 * MB);
const failed = make("podcast-ep-212.mp3", 84 * MB, "failed", 0.58, 2 * MB);
failed.error = "http-403";
make("node-v24.14.1-x64.msi", 31 * MB, "paused", 0.4, 4 * MB);
make("figma-export-assets.zip", 42 * MB, "done", 1, 4 * MB);

function plain(it: Sim): Item {
  const { perConn: _p, rampIn: _r, doneIn: _d, ...rest } = it;
  return structuredClone(rest);
}

function settle(it: Sim) {
  if (it.runStartedMs) it.activeMs += Date.now() - it.runStartedMs;
  it.runStartedMs = null;
}

let extensionSeen: number | null = null;

function emit(it: Sim) {
  const copy = plain(it);
  itemSubs.forEach((cb) => cb(copy));
}

function pump() {
  let active = [...items.values()].filter(
    (i) => i.status === "probing" || i.status === "downloading",
  ).length;
  for (const it of items.values()) {
    if (active >= MAX_ACTIVE) break;
    if (it.status !== "queued") continue;
    it.status = "probing";
    it.runStartedMs = Date.now();
    active++;
    emit(it);
  }
}

function step(it: Sim, dt: number) {
  const total = it.total ?? 0;
  if (it.status === "probing") {
    it.status = "downloading";
    if (!it.live.segments.length) {
      const half = Math.floor(total / 2);
      it.live.segments = [
        [0, half, 0],
        [half, total, half],
      ];
    }
    it.live.limit = 2;
    return;
  }
  if (it.status === "verifying") {
    it.doneIn -= dt;
    if (it.doneIn <= 0) {
      it.status = "done";
      settle(it);
      it.singleBps = it.perConn;
      it.finishedAt = Math.round(Date.now() / 1000);
      it.path = `${DIR}\\${it.name}`;
      it.live.speed = 0;
      it.live.connections = 0;
      pump();
    }
    return;
  }
  if (it.status !== "downloading") return;

  const segs = it.live.segments;
  let open = segs.filter(([, e, p]) => p < e);
  while (open.length < it.live.limit) {
    const big = open.reduce<[number, number, number] | null>(
      (a, s) => (!a || s[1] - s[2] > a[1] - a[2] ? s : a),
      null,
    );
    if (!big || big[1] - big[2] < 8 * MB) break;
    const mid = big[2] + Math.floor((big[1] - big[2]) / 2);
    segs.push([mid, big[1], mid]);
    big[1] = mid;
    open = segs.filter(([, e, p]) => p < e);
  }

  const working = open.slice(0, it.live.limit);
  let moved = 0;
  for (const s of working) {
    const add = Math.min(
      s[1] - s[2],
      Math.round(it.perConn * dt * (0.75 + Math.random() * 0.5)),
    );
    s[2] += add;
    moved += add;
  }

  it.rampIn -= dt;
  if (it.rampIn <= 0) {
    it.rampIn = 2;
    if (Math.random() < 0.18 && it.live.limit > 3) {
      it.live.throttles += 1;
      it.live.limit -= 1;
    } else {
      it.live.limit = Math.min(it.live.maxConnections, it.live.limit + 1);
    }
  }

  const inst = moved / dt;
  it.live.speed = it.live.speed ? it.live.speed * 0.7 + inst * 0.3 : inst;
  it.live.connections = working.length;
  it.downloaded = segs.reduce((a, [s, e, p]) => a + Math.min(p, e) - s, 0);
  if (segs.every(([, e, p]) => p >= e)) {
    it.status = "verifying";
    it.doneIn = 0.6;
  }
}

function start() {
  if (started) return;
  started = true;
  let last = performance.now();
  setInterval(() => {
    const now = performance.now();
    const dt = (now - last) / 1000;
    last = now;
    for (const it of items.values()) {
      const before = it.status;
      step(it, dt);
      if (
        before === "probing" ||
        before === "downloading" ||
        before === "verifying"
      )
        emit(it);
    }
  }, 250);
}

let settings: Settings = {
  downloadDir: null,
  maxActive: 3,
  connections: 8,
  speedLimit: 0,
  notifyDone: true,
  notifyFailed: true,
  theme: "system",
  acceptBrowser: true,
  closeToTray: true,
  sortByType: false,
  language: "system",
  launchAtStartup: false,
  showFinished: true,
  scheduleOn: false,
  scheduleFrom: "02:00",
  scheduleTo: "08:00",
};

export const mockBridge: Bridge = {
  async checkUpdate() {
    await new Promise((r) => setTimeout(r, 600));
    return {
      version: "0.2.0",
      notes: [
        "- settings redesigned as a single page",
        "- signed auto updates from github releases",
        "- download schedule window",
        "- launch at startup",
      ].join("\n"),
      date: null,
    };
  },
  async appVersion() {
    return "0.1.0";
  },
  async hideWindow() {
    console.info("hide");
  },
  async quit() {
    console.info("quit");
  },
  async openReleases() {
    window.open(
      "https://github.com/hasanerman/splitload/releases",
      "_blank",
    );
  },
  async installUpdate() {},
  async openFolder(path) {
    console.info("open", path);
  },
  async openRepo() {
    window.open("https://github.com/hasanerman/splitload", "_blank");
  },
  async setLanguage() {},
  async browsers() {
    return [
      { id: "chrome", name: "Google Chrome", installed: true },
      { id: "edge", name: "Microsoft Edge", installed: true },
      { id: "brave", name: "Brave", installed: false },
    ];
  },
  async openExtensionSetup() {
    setTimeout(() => {
      extensionSeen = Math.round(Date.now() / 1000);
    }, 4000);
    return { folder: "C:\\Users\\demo\\splitload\\extension", page: "chrome://extensions" };
  },
  async getSettings() {
    return { ...settings };
  },
  async setSettings(next) {
    settings = {
      ...next,
      maxActive: Math.min(8, Math.max(1, next.maxActive)),
      connections: Math.min(32, Math.max(1, next.connections)),
    };
    return { ...settings };
  },
  async browserStatus() {
    return {
      listening: true,
      registered: true,
      problem: null,
      extensionId: "midancigphgaoikfgcceibbijajfiahc",
      extensionSeen,
    };
  },
  async notify(title, body) {
    console.info("notify", title, body);
  },
  async list() {
    start();
    return [...items.values()].map(plain);
  },
  async add(req: AddRequest) {
    const ids: number[] = [];
    for (const url of req.urls) {
      const tail = url.split("/").filter(Boolean).pop() ?? "download";
      const name =
        req.urls.length === 1 && req.name ? req.name : decodeURIComponent(tail);
      const it = make(
        name,
        (40 + Math.random() * 900) * MB,
        "queued",
        0,
        (2 + Math.random() * 6) * MB,
      );
      it.url = url;
      it.dir = req.dir;
      it.live.maxConnections = req.connections ?? 8;
      ids.push(it.id);
      emit(it);
    }
    pump();
    return ids;
  },
  async pause(id) {
    const it = items.get(id);
    if (!it) return;
    it.status = "paused";
    settle(it);
    it.live.speed = 0;
    it.live.connections = 0;
    emit(it);
    pump();
  },
  async resume(id) {
    const it = items.get(id);
    if (!it) return;
    it.status = "queued";
    it.error = null;
    emit(it);
    pump();
  },
  async remove(id) {
    items.delete(id);
    removedSubs.forEach((cb) => cb(id));
    pump();
  },
  async openFile() {},
  async reveal() {},
  async defaultDir() {
    return settings.downloadDir ?? DIR;
  },
  async pickDir(current) {
    return current;
  },
  async onItem(cb) {
    itemSubs.add(cb);
    return () => {
      itemSubs.delete(cb);
    };
  },
  async onRemoved(cb) {
    removedSubs.add(cb);
    return () => {
      removedSubs.delete(cb);
    };
  },
};
