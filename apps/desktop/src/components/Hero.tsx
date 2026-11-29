import { isActive, type Item } from "../api";
import { bytes, eta, nameOf, speedParts } from "../format";
import { t } from "../i18n";
import { FolderIcon, PauseIcon, PlusIcon } from "./icons";
import { Lanes } from "./Lanes";
import { Valves } from "./Valves";

type Props = {
  item: Item | null;
  throttledRecently: boolean;
  anyItems: boolean;
  onAdd: () => void;
  onPause: (id: number) => void;
  onReveal: (id: number) => void;
};

export function Hero({ item, throttledRecently, anyItems, onAdd, onPause, onReveal }: Props) {
  if (!item || !isActive(item.status)) {
    return (
      <section className="hero hero--idle">
        <h1 className="idle-title">{anyItems ? t("calmTitle") : t("idleTitle")}</h1>
        <p className="idle-body">{anyItems ? t("calmBody") : t("idleBody")}</p>
        <div className="idle-actions">
          <button className="btn btn--primary" onClick={onAdd}>
            <PlusIcon /> {t("addLink")}
          </button>
          <span className="kbd-hint">
            <kbd>Ctrl</kbd> <kbd>V</kbd>
          </span>
        </div>
      </section>
    );
  }

  const live = item.live;
  const sp = speedParts(live.speed);
  const left = item.total && live.speed > 1024 ? (item.total - item.downloaded) / live.speed : null;
  const note = throttledRecently
    ? { tone: "eddy", text: t("throttled") }
    : !live.resumable && item.status === "downloading"
      ? { tone: "silt", text: t("noRange") }
      : live.resumed
        ? { tone: "silt", text: t("resumed") }
        : null;
  const phase = item.status === "probing" ? t("probing") : item.status === "verifying" ? t("verifying") : null;

  return (
    <section className="hero" aria-label={t("flowingNow")}>
      <header className="hero-head">
        <span className="eyebrow">{phase ?? t("flowingNow")}</span>
        <span className="hero-name" title={item.url}>
          {nameOf(item)}
        </span>
      </header>

      <div className="hero-figure">
        <span className="hero-speed">{sp.value}</span>
        <span className="hero-unit">{sp.unit}</span>
        <span className="hero-progress">
          {bytes(item.downloaded)} / {bytes(item.total)}
          {left ? <span className="hero-eta"> · {eta(left)}</span> : null}
        </span>
      </div>

      <Lanes segments={live.segments} total={item.total} />

      <footer className="hero-foot">
        <Valves open={live.connections} limit={live.limit} max={live.maxConnections} />
        {note && (
          <span className="hero-note" data-tone={note.tone} aria-live="polite">
            {note.text}
          </span>
        )}
        <span className="hero-actions">
          <button className="btn" onClick={() => onReveal(item.id)}>
            <FolderIcon /> {t("openFolder")}
          </button>
          <button className="btn" onClick={() => onPause(item.id)}>
            <PauseIcon /> {t("pause")}
          </button>
        </span>
      </footer>
    </section>
  );
}
