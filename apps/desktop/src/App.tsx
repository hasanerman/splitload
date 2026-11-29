import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { bridge, isActive, type Item } from "./api";
import { AddDialog } from "./components/AddDialog";
import { Hero } from "./components/Hero";
import { Mark, PlusIcon } from "./components/icons";
import { Row } from "./components/Row";
import { speed } from "./format";
import { t } from "./i18n";

const URL_RE = /https?:\/\/[^\s"<>]+/g;
const THROTTLE_MEMORY_MS = 6000;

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
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
}

export default function App() {
  const [items, setItems] = useState<Map<number, Item>>(new Map());
  const [dialog, setDialog] = useState<{ open: boolean; links: string[] }>({ open: false, links: [] });
  const [defaultDir, setDefaultDir] = useState("");
  const throttleSeen = useRef(new Map<number, { count: number; at: number }>());

  const upsert = useCallback((item: Item) => {
    const seen = throttleSeen.current.get(item.id);
    if (!seen || item.live.throttles > seen.count) {
      throttleSeen.current.set(item.id, { count: item.live.throttles, at: seen ? Date.now() : 0 });
    }
    setItems((prev) => new Map(prev).set(item.id, item));
  }, []);

  useEffect(() => {
    let alive = true;
    const offs: (() => void)[] = [];
    bridge.list().then((list) => alive && setItems(new Map(list.map((i) => [i.id, i]))));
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

  const openAdd = useCallback((links: string[] = []) => setDialog({ open: true, links }), []);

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
      const links = linksIn(`${dt?.getData("text/uri-list") ?? ""}\n${dt?.getData("text/plain") ?? ""}`);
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
  const hero = useMemo(
    () => all.filter((i) => isActive(i.status)).sort((a, b) => b.live.speed - a.live.speed || a.id - b.id)[0] ?? null,
    [all],
  );
  const rest = useMemo(
    () => all.filter((i) => i.id !== hero?.id).sort((a, b) => order[a.status] - order[b.status] || b.addedAt - a.addedAt),
    [all, hero],
  );
  const totalSpeed = all.reduce((a, i) => a + (isActive(i.status) ? i.live.speed : 0), 0);
  const seen = hero ? throttleSeen.current.get(hero.id) : undefined;
  const throttledRecently = !!seen && seen.at > 0 && Date.now() - seen.at < THROTTLE_MEMORY_MS;

  const act = {
    onPause: (id: number) => bridge.pause(id),
    onResume: (id: number) => bridge.resume(id),
    onRemove: (id: number) => bridge.remove(id, false),
    onOpen: (id: number) => bridge.openFile(id),
    onReveal: (id: number) => bridge.reveal(id),
  };

  return (
    <div className="app">
      <header className="topbar">
        <span className="brand">
          <Mark /> akış
        </span>
        <span className="topbar-speed">{totalSpeed > 0 ? `${speed(totalSpeed)} ${t("total")}` : ""}</span>
        <button className="btn btn--primary" onClick={() => openAdd()}>
          <PlusIcon /> {t("addLink")}
        </button>
      </header>

      <main className="stage">
        <Hero
          item={hero}
          throttledRecently={throttledRecently}
          anyItems={all.length > 0}
          onAdd={() => openAdd()}
          onPause={act.onPause}
          onReveal={act.onReveal}
        />

        {rest.length > 0 && (
          <section className="list" aria-label={t("queueTitle")}>
            <h2 className="eyebrow list-title">
              {t("queueTitle")} <span className="list-count">{rest.length}</span>
            </h2>
            <ul>
              {rest.map((item) => (
                <Row key={item.id} item={item} {...act} />
              ))}
            </ul>
          </section>
        )}
      </main>

      <AddDialog
        open={dialog.open}
        initial={dialog.links}
        defaultDir={defaultDir}
        onOpenChange={(open) => setDialog((d) => ({ ...d, open }))}
      />
    </div>
  );
}
