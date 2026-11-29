import { averageSpeed, elapsedMs, isActive, type Item } from "../api";
import {
  bytes,
  duration,
  eta,
  nameOf,
  ratio,
  speed,
  speedParts,
} from "../format";
import { errorText, t } from "../i18n";
import {
  FolderIcon,
  OpenIcon,
  PauseIcon,
  PlayIcon,
  RetryIcon,
  DropIcon,
} from "./icons";
import { Lanes } from "./Lanes";
import { SpeedChart, type Sample } from "./SpeedChart";
import { Valves } from "./Valves";
import { toneStyle } from "../colors";

type Props = {
  item: Item | null;
  samples: Sample[];
  throttledRecently: boolean;
  anyItems: boolean;
  onAdd: () => void;
  onPause: (id: number) => void;
  onResume: (id: number) => void;
  onReveal: (id: number) => void;
  onOpen: (id: number) => void;
};

function eyebrow(item: Item): string {
  switch (item.status) {
    case "probing":
      return t("probing");
    case "verifying":
      return t("verifying");
    case "downloading":
      return t("flowingNow");
    case "queued":
      return t("queued");
    case "paused":
      return t("paused");
    case "done":
      return t("done");
    case "failed":
      return t("failed");
  }
}

export function Hero({
  item,
  samples,
  throttledRecently,
  anyItems,
  onAdd,
  onPause,
  onResume,
  onReveal,
  onOpen,
}: Props) {
  if (!item) {
    return (
      <button className="drop" onClick={onAdd}>
        <span className="drop-icon">
          <DropIcon />
        </span>
        <span className="drop-text">
          <span className="drop-title">{t("idleTitle")}</span>
          {anyItems && <span className="drop-sub">{t("calmTitle")}</span>}
        </span>
        <span className="kbd-hint">
          <kbd>Ctrl</kbd>
          <kbd>V</kbd>
        </span>
      </button>
    );
  }

  const live = item.live;
  const active = isActive(item.status);
  const avg = averageSpeed(item);
  const ms = elapsedMs(item);
  const shown = speedParts(active ? live.speed : avg);
  const left =
    active && item.total && avg > 1024
      ? eta((item.total - item.downloaded) / avg)
      : "";
  const pct = Math.round(
    (item.status === "done" ? 1 : ratio(item.downloaded, item.total)) * 100,
  );
  const segments: [number, number, number][] =
    live.segments.length > 0
      ? live.segments
      : item.total
        ? [
            [
              0,
              item.total,
              item.status === "done" ? item.total : item.downloaded,
            ],
          ]
        : [];
  const note =
    item.status === "failed"
      ? { tone: "snag", text: errorText(item.error) }
      : throttledRecently
        ? { tone: "caution", text: t("throttled") }
        : active && !live.resumable && item.status === "downloading"
          ? { tone: "silt", text: t("noRange") }
          : live.resumed && active
            ? { tone: "silt", text: t("resumed") }
            : null;

  return (
    <section className="hero" aria-label={nameOf(item)} style={toneStyle(item)}>
      <header className="hero-head">
        <span className="eyebrow">{eyebrow(item)}</span>
        <span className="hero-name" title={item.url}>
          {nameOf(item)}
        </span>
      </header>

      <div className="hero-figure">
        <span className="hero-speed">{shown.value}</span>
        <span className="hero-unit">
          {shown.unit}
          {!active && ` · ${t("average").toLowerCase()}`}
        </span>
        <span className="hero-progress">
          {bytes(item.status === "done" ? item.total : item.downloaded)} /{" "}
          {bytes(item.total)} · {pct}%
        </span>
      </div>

      <dl className="stats">
        <div>
          <dt>{t("elapsed")}</dt>
          <dd>{ms > 0 ? duration(ms) : "—"}</dd>
        </div>
        <div>
          <dt>{t("average")}</dt>
          <dd>{avg > 0 ? speed(avg) : "—"}</dd>
        </div>
        <div>
          <dt>{t("remaining")}</dt>
          <dd>{left || "—"}</dd>
        </div>
      </dl>

      <Lanes segments={segments} total={item.total} />

      {(active || samples.length > 1) && (
        <SpeedChart samples={samples} average={avg} />
      )}

      <footer className="hero-foot">
        {active && (
          <Valves
            open={live.connections}
            limit={live.limit}
            max={live.maxConnections}
          />
        )}
        {note && (
          <span className="hero-note" data-tone={note.tone} aria-live="polite">
            {note.text}
          </span>
        )}
        <span className="hero-actions">
          <button className="btn" onClick={() => onReveal(item.id)}>
            <FolderIcon /> {t("openFolder")}
          </button>
          {active || item.status === "queued" ? (
            <button className="btn" onClick={() => onPause(item.id)}>
              <PauseIcon /> {t("pause")}
            </button>
          ) : item.status === "paused" ? (
            <button
              className="btn btn--primary"
              onClick={() => onResume(item.id)}
            >
              <PlayIcon /> {t("resume")}
            </button>
          ) : item.status === "failed" ? (
            <button
              className="btn btn--primary"
              onClick={() => onResume(item.id)}
            >
              <RetryIcon /> {t("retry")}
            </button>
          ) : (
            <button
              className="btn btn--primary"
              onClick={() => onOpen(item.id)}
            >
              <OpenIcon /> {t("openFile")}
            </button>
          )}
        </span>
      </footer>
    </section>
  );
}
