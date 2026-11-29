import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { bridge, isActive, type Item, type Settings } from "./api";
import { AddDialog } from "./components/AddDialog";
import { BrowserCard } from "./components/BrowserCard";
import { DownloadTable } from "./components/DownloadTable";
import { Hero } from "./components/Hero";
import {
  GitHubIcon,
  HistoryIcon,
  ListIcon,
  Mark,
  MinimizeIcon,
  PlusIcon,
  SlidersIcon,
} from "./components/icons";
import {
  SettingsPage,
  type Row,
  type UpdateState,
} from "./components/SettingsPage";
import type { Sample } from "./components/SpeedChart";
import { nameOf, speed } from "./format";
import { errorText, setLang, t } from "./i18n";

const DEFAULT_SETTINGS: Settings = {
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

const ONBOARD_KEY = "splitload.onboarded";
const URL_RE = /https?:\/\/[^\s"<>]+/g;
const THROTTLE_MEMORY_MS = 6000;
const SAMPLE_EVERY_MS = 1000;
const MAX_SAMPLES = 4 * 3600;

const order: Record<Item["status"], number> = {
  downloading: 0,
  verifying: 0,
  probing: 1,
  queued: 2,
  paused: 3,
  failed: 3,
  done: 4,
};

function linksIn(text: string): string[] {
  return [...new Set(text.match(URL_RE) ?? [])];
}

function typing(target: EventTarget | null) {
  const el = target as HTMLElement | null;
  return (
    !!el &&
    (el.tagName === "INPUT" ||
      el.tagName === "TEXTAREA" ||
      el.isContentEditable)
  );
}

export default function App() {
  const [items, setItems] = useState<Map<number, Item>>(new Map());
  const [dialog, setDialog] = useState<{ open: boolean; links: string[] }>({
    open: false,
    links: [],
  });
  const [defaultDir, setDefaultDir] = useState("");
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [view, setView] = useState<{
    page: "main" | "history" | "settings";
    focus: Row | null;
  }>({ page: "main", focus: null });
  const [version, setVersion] = useState("");
  const [onboarded, setOnboarded] = useState(
    () => !!localStorage.getItem(ONBOARD_KEY),
  );
  const finishOnboarding = () => {
    localStorage.setItem(ONBOARD_KEY, "1");
    setOnboarded(true);
  };
  const throttleSeen = useRef(new Map<number, { count: number; at: number }>());
  const lastStatus = useRef(new Map<number, Item["status"]>());
  const history = useRef(new Map<number, Sample[]>());
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const upsert = useCallback((item: Item) => {
    if (item.status === "downloading") {
      const list = history.current.get(item.id) ?? [];
      const now = Date.now();
      if (!list.length || now - list[list.length - 1].t >= SAMPLE_EVERY_MS) {
        list.push({ t: now, bps: item.live.speed });
        if (list.length > MAX_SAMPLES) list.shift();
        history.current.set(item.id, list);
      }
    }
    const seen = throttleSeen.current.get(item.id);
    if (!seen || item.live.throttles > seen.count) {
      throttleSeen.current.set(item.id, {
        count: item.live.throttles,
        at: seen ? Date.now() : 0,
      });
    }
    const before = lastStatus.current.get(item.id);
    lastStatus.current.set(item.id, item.status);
    if (before && before !== item.status) {
      const s = settingsRef.current;
      if (item.status === "done" && s.notifyDone)
        bridge.notify(t("notifyDoneTitle"), nameOf(item));
      if (item.status === "failed" && s.notifyFailed)
        bridge.notify(
          t("notifyFailedTitle"),
          `${nameOf(item)} · ${errorText(item.error)}`,
        );
    }
    setItems((prev) => new Map(prev).set(item.id, item));
  }, []);

  const saveSettings = useCallback((next: Settings) => {
    setSettings(next);
    bridge
      .setSettings(next)
      .then((saved) => {
        setSettings(saved);
        return bridge.defaultDir();
      })
      .then(setDefaultDir)
      .catch(() => {});
  }, []);

  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      const theme =
        settings.theme === "system"
          ? media.matches
            ? "light"
            : "dark"
          : settings.theme;
      document.documentElement.dataset.theme = theme;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings.theme]);

  const [update, setUpdate] = useState<UpdateState>({
    phase: "idle",
    info: null,
  });
  const checkUpdate = useCallback((quiet: boolean) => {
    setUpdate((u) => ({ ...u, phase: "checking" }));
    bridge
      .checkUpdate()
      .then((info) => setUpdate({ phase: info ? "ready" : "current", info }))
      // acilistaki sessiz kontrolde hata gostermeye gerek yok
      .catch(() => setUpdate({ phase: quiet ? "idle" : "error", info: null }));
  }, []);
  const installUpdate = useCallback(() => {
    setUpdate((u) => ({ ...u, phase: "installing" }));
    bridge
      .installUpdate()
      .catch(() => setUpdate((u) => ({ ...u, phase: "error" })));
  }, []);
  useEffect(() => {
    checkUpdate(true);
    bridge
      .appVersion()
      .then(setVersion)
      .catch(() => {});
  }, [checkUpdate]);

  const [, setUiLang] = useState("");
  useEffect(() => {
    const resolved = setLang(settings.language);
    setUiLang(resolved);
    bridge.setLanguage(resolved).catch(() => {});
  }, [settings.language]);

  useEffect(() => {
    let alive = true;
    const offs: (() => void)[] = [];
    bridge.getSettings().then((s) => alive && setSettings(s));
    bridge.list().then((list) => {
      if (!alive) return;
      list.forEach((i) => lastStatus.current.set(i.id, i.status));
      setItems(new Map(list.map((i) => [i.id, i])));
    });
    bridge.defaultDir().then((d) => alive && setDefaultDir(d));
    bridge.onItem(upsert).then((off) => offs.push(off));
    bridge
      .onRemoved((id) =>
        setItems((prev) => {
          const next = new Map(prev);
          next.delete(id);
          return next;
        }),
      )
      .then((off) => offs.push(off));
    return () => {
      alive = false;
      offs.forEach((off) => off());
    };
  }, [upsert]);

  const openAdd = useCallback(
    (links: string[] = []) => setDialog({ open: true, links }),
    [],
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key === "n" || e.key === "l")) {
        e.preventDefault();
        openAdd();
      }
    };
    const onPaste = (e: ClipboardEvent) => {
      if (typing(e.target) || dialog.open) return;
      const links = linksIn(e.clipboardData?.getData("text") ?? "");
      if (links.length) {
        e.preventDefault();
        openAdd(links);
      }
    };
    const onDragOver = (e: DragEvent) => e.preventDefault();
    const onDrop = (e: DragEvent) => {
      e.preventDefault();
      const dt = e.dataTransfer;
      const links = linksIn(
        `${dt?.getData("text/uri-list") ?? ""}\n${dt?.getData("text/plain") ?? ""}`,
      );
      if (links.length) openAdd(links);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    window.addEventListener("dragover", onDragOver);
    window.addEventListener("drop", onDrop);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("dragover", onDragOver);
      window.removeEventListener("drop", onDrop);
    };
  }, [openAdd, dialog.open]);

  const all = useMemo(() => [...items.values()], [items]);
  const fastest = useMemo(
    () =>
      all
        .filter((i) => isActive(i.status))
        .sort((a, b) => b.live.speed - a.live.speed || a.id - b.id)[0] ?? null,
    [all],
  );
  const hero =
    (selectedId != null ? items.get(selectedId) : undefined) ?? fastest;
  const sorted = useMemo(
    () =>
      [...all].sort(
        (a, b) => order[a.status] - order[b.status] || b.addedAt - a.addedAt,
      ),
    [all],
  );
  const current = useMemo(
    () => sorted.filter((i) => i.status !== "done"),
    [sorted],
  );
  const finished = useMemo(
    () =>
      all
        .filter((i) => i.status === "done")
        .sort((a, b) => (b.finishedAt ?? 0) - (a.finishedAt ?? 0)),
    [all],
  );
  const totalSpeed = all.reduce(
    (a, i) => a + (isActive(i.status) ? i.live.speed : 0),
    0,
  );
  const seen = hero ? throttleSeen.current.get(hero.id) : undefined;
  const throttledRecently =
    !!seen && seen.at > 0 && Date.now() - seen.at < THROTTLE_MEMORY_MS;

  const act = {
    onPause: (id: number) => bridge.pause(id),
    onResume: (id: number) => bridge.resume(id),
    onRemove: (id: number) => bridge.remove(id, false),
    onOpen: (id: number) => bridge.openFile(id),
    onReveal: (id: number) => bridge.reveal(id),
  };

  return (
    <div className="app">
      <nav className="rail" data-tauri-drag-region>
        <span className="rail-mark" data-tauri-drag-region>
          <Mark size={20} />
        </span>
        <button
          className="rail-btn"
          aria-current={view.page === "main" ? "page" : undefined}
          onClick={() => setView({ page: "main", focus: null })}
          aria-label={t("pageDownloads")}
          title={t("pageDownloads")}
        >
          <ListIcon size={18} />
        </button>
        <button
          className="rail-btn"
          aria-current={view.page === "history" ? "page" : undefined}
          onClick={() => setView({ page: "history", focus: null })}
          aria-label={t("pageHistory")}
          title={t("pageHistory")}
        >
          <HistoryIcon size={18} />
        </button>
        <span className="rail-gap" data-tauri-drag-region />
        <button
          className="rail-btn"
          onClick={() => bridge.openRepo()}
          aria-label="GitHub"
          title="GitHub"
        >
          <GitHubIcon size={17} />
        </button>
      </nav>

      <div className="pane">
        <header className="topbar" data-tauri-drag-region>
          <h1 className="page-title" data-tauri-drag-region>
            {view.page === "settings"
              ? t("settings")
              : view.page === "history"
                ? t("pageHistory")
                : t("pageDownloads")}
          </h1>
          <span className="topbar-speed" data-tauri-drag-region>
            {totalSpeed > 0 ? `${speed(totalSpeed)} ${t("total")}` : ""}
          </span>
          {update.phase === "ready" && view.page === "main" && (
            <button
              className="btn btn--quiet update-pill"
              onClick={() => setView({ page: "settings", focus: "updates" })}
            >
              {t("updateTo")} {update.info?.version}
            </button>
          )}
          <button className="btn btn--primary" onClick={() => openAdd()}>
            <PlusIcon /> {t("addLink")}
          </button>
          <button
            className="icon-btn"
            aria-pressed={view.page === "settings"}
            onClick={() =>
              setView((v) => ({
                page: v.page === "settings" ? "main" : "settings",
                focus: null,
              }))
            }
            aria-label={t("settings")}
            title={t("settings")}
          >
            <SlidersIcon />
          </button>
          <button
            className="icon-btn win-btn"
            onClick={() => bridge.hideWindow()}
            aria-label={t("toTray")}
            title={t("toTray")}
          >
            <MinimizeIcon />
          </button>
        </header>

        {view.page === "settings" ? (
          <SettingsPage
            settings={settings}
            defaultDir={defaultDir}
            version={version}
            update={update}
            focus={view.focus}
            onBack={() => setView({ page: "main", focus: null })}
            onChange={saveSettings}
            onCheckUpdate={() => checkUpdate(false)}
            onInstallUpdate={installUpdate}
          />
        ) : view.page === "history" ? (
          <main className="stage">
            {finished.length > 0 ? (
              <DownloadTable
                items={finished}
                selectedId={null}
                showFinished
                chips={false}
                onSelect={() => {}}
                {...act}
              />
            ) : (
              <p className="page-empty">{t("historyEmpty")}</p>
            )}
          </main>
        ) : (
          <main className="stage">
            <Hero
              item={hero}
              samples={hero ? (history.current.get(hero.id) ?? []) : []}
              throttledRecently={throttledRecently}
              anyItems={all.length > 0}
              onAdd={() => openAdd()}
              {...act}
            />

            {onboarded ? (
              <BrowserCard />
            ) : (
              <section className="connect connect--ask">
                <div className="connect-text">
                  <h2 className="connect-title">{t("obTitle")}</h2>
                  <p className="connect-body">{t("obBody")}</p>
                </div>
                <div className="connect-actions">
                  <button
                    className="btn btn--primary"
                    onClick={() => {
                      saveSettings({
                        ...settings,
                        launchAtStartup: true,
                        closeToTray: true,
                      });
                      finishOnboarding();
                    }}
                  >
                    {t("obYes")}
                  </button>
                  <button className="btn btn--quiet" onClick={finishOnboarding}>
                    {t("obNo")}
                  </button>
                </div>
              </section>
            )}

            {current.length > 0 && (
              <DownloadTable
                items={current}
                selectedId={hero?.id ?? null}
                showFinished={false}
                onSelect={(id) =>
                  setSelectedId((cur) => (cur === id ? null : id))
                }
                {...act}
              />
            )}
          </main>
        )}
      </div>

      <AddDialog
        open={dialog.open}
        initial={dialog.links}
        defaultDir={defaultDir}
        onOpenChange={(open) => setDialog((d) => ({ ...d, open }))}
      />
    </div>
  );
}
