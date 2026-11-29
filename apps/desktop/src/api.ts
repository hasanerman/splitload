import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import { mockBridge } from "./mock";
import type { LangChoice } from "./i18n";

export type Status = "queued" | "probing" | "downloading" | "verifying" | "paused" | "done" | "failed";

export interface Live {
  speed: number;
  connections: number;
  limit: number;
  maxConnections: number;
  throttles: number;
  resumable: boolean;
  resumed: boolean;
  segments: [number, number, number][];
}

export interface Item {
  id: number;
  url: string;
  dir: string;
  name: string | null;
  status: Status;
  path: string | null;
  error: string | null;
  total: number | null;
  downloaded: number;
  addedAt: number;
  activeMs: number;
  runStartedMs: number | null;
  finishedAt: number | null;
  singleBps: number;
  live: Live;
}

export interface BrowserInfo {
  id: string;
  name: string;
  installed: boolean;
}

export function elapsedMs(item: Item, now = Date.now()): number {
  return item.activeMs + (item.runStartedMs ? Math.max(0, now - item.runStartedMs) : 0);
}

export function averageSpeed(item: Item, now = Date.now()): number {
  const ms = elapsedMs(item, now);
  return ms > 1500 ? (item.downloaded * 1000) / ms : 0;
}

export interface AddRequest {
  urls: string[];
  dir: string;
  name?: string;
  connections?: number;
  sha256?: string;
}

export type Theme = "system" | "dark" | "light";

export interface Settings {
  downloadDir: string | null;
  maxActive: number;
  connections: number;
  speedLimit: number;
  notifyDone: boolean;
  notifyFailed: boolean;
  theme: Theme;
  acceptBrowser: boolean;
  closeToTray: boolean;
  sortByType: boolean;
  language: LangChoice;
  launchAtStartup: boolean;
  showFinished: boolean;
  scheduleOn: boolean;
  scheduleFrom: string;
  scheduleTo: string;
}

export interface UpdateInfo {
  version: string;
  notes: string;
  date: string | null;
}

export interface LinkStatus {
  listening: boolean;
  registered: boolean;
  problem: string | null;
  extensionId: string;
  extensionSeen: number | null;
}

export interface Bridge {
  openRepo(): Promise<void>;
  openFolder(path: string): Promise<void>;
  checkUpdate(): Promise<UpdateInfo | null>;
  appVersion(): Promise<string>;
  quit(): Promise<void>;
  hideWindow(): Promise<void>;
  openReleases(): Promise<void>;
  installUpdate(): Promise<void>;
  setLanguage(lang: string): Promise<void>;
  browsers(): Promise<BrowserInfo[]>;
  openExtensionSetup(id: string): Promise<{ folder: string; page: string }>;
  getSettings(): Promise<Settings>;
  setSettings(s: Settings): Promise<Settings>;
  browserStatus(): Promise<LinkStatus>;
  notify(title: string, body: string): Promise<void>;
  list(): Promise<Item[]>;
  add(req: AddRequest): Promise<number[]>;
  pause(id: number): Promise<void>;
  resume(id: number): Promise<void>;
  remove(id: number, deleteFile: boolean): Promise<void>;
  openFile(id: number): Promise<void>;
  reveal(id: number): Promise<void>;
  defaultDir(): Promise<string>;
  pickDir(current: string): Promise<string | null>;
  onItem(cb: (item: Item) => void): Promise<UnlistenFn>;
  onRemoved(cb: (id: number) => void): Promise<UnlistenFn>;
}

export const isActive = (s: Status) => s === "probing" || s === "downloading" || s === "verifying";

let pending: Update | null = null;

const tauriBridge: Bridge = {
  checkUpdate: async () => {
    pending = await check();
    return pending ? { version: pending.version, notes: pending.body ?? "", date: pending.date ?? null } : null;
  },
  installUpdate: async () => {
    if (!pending) return;
    await pending.downloadAndInstall();
    await relaunch();
  },
  openRepo: () => invoke("open_repo"),
  appVersion: () => getVersion(),
  quit: () => invoke("quit"),
  hideWindow: () => getCurrentWindow().hide(),
  openReleases: () => invoke("open_releases"),
  openFolder: (path) => invoke("open_folder", { path }),
  setLanguage: (lang) => invoke("set_language", { lang }),
  browsers: () => invoke("browsers"),
  openExtensionSetup: (id) => invoke("open_extension_setup", { id }),
  getSettings: () => invoke("get_settings"),
  setSettings: (settings) => invoke("set_settings", { settings }),
  browserStatus: () => invoke("browser_status"),
  notify: async (title, body) => {
    let granted = await isPermissionGranted();
    if (!granted) granted = (await requestPermission()) === "granted";
    if (granted) sendNotification({ title, body });
  },
  list: () => invoke("list"),
  add: (req) => invoke("add", { req }),
  pause: (id) => invoke("pause", { id }),
  resume: (id) => invoke("resume", { id }),
  remove: (id, deleteFile) => invoke("remove", { id, deleteFile }),
  openFile: (id) => invoke("open_file", { id }),
  reveal: (id) => invoke("reveal", { id }),
  defaultDir: () => invoke("default_dir"),
  pickDir: async (current) => {
    const picked = await open({ directory: true, defaultPath: current });
    return typeof picked === "string" ? picked : null;
  },
  onItem: (cb) => listen<Item>("splitload://item", (e) => cb(e.payload)),
  onRemoved: (cb) => listen<number>("splitload://removed", (e) => cb(e.payload)),
};

// tauri disinda (tarayıcıda tasarım bakarken) sahte veri kullan
export const bridge: Bridge = "__TAURI_INTERNALS__" in window ? tauriBridge : mockBridge;
