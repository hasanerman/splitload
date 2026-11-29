import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { mockBridge } from "./mock";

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
  live: Live;
}

export interface AddRequest {
  urls: string[];
  dir: string;
  name?: string;
  connections?: number;
  sha256?: string;
}

export interface Bridge {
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

const tauriBridge: Bridge = {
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
  onItem: (cb) => listen<Item>("akis://item", (e) => cb(e.payload)),
  onRemoved: (cb) => listen<number>("akis://removed", (e) => cb(e.payload)),
};

// tauri disinda (tarayıcıda tasarım bakarken) sahte veri kullan
export const bridge: Bridge = "__TAURI_INTERNALS__" in window ? tauriBridge : mockBridge;
