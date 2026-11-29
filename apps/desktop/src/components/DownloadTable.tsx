import { useState } from "react";
import { averageSpeed, elapsedMs, isActive, type Item } from "../api";
import { bytes, duration, eta, host, nameOf, ratio, speed } from "../format";
import { errorText, t } from "../i18n";
import {
  CheckIcon,
  FolderIcon,
  InfoIcon,
  OpenIcon,
  PauseIcon,
  PlayIcon,
  RemoveIcon,
  RetryIcon,
} from "./icons";
import { MiniBar } from "./Lanes";
import { toneStyle } from "../colors";

type Filter = "all" | "active" | "done" | "failed";

type Actions = {
  onPause: (id: number) => void;
  onResume: (id: number) => void;
  onRemove: (id: number) => void;
  onOpen: (id: number) => void;
  onReveal: (id: number) => void;
};

type Props = Actions & {
  items: Item[];
  selectedId: number | null;
  showFinished: boolean;
  chips?: boolean;
  onSelect: (id: number) => void;
};

const tone: Record<Item["status"], string> = {
  downloading: "live",
  probing: "live",
  verifying: "live",
  queued: "faint",
  paused: "silt",
  done: "settled",
  failed: "snag",
};

const matches: Record<Filter, (i: Item) => boolean> = {
  all: () => true,
  active: (i) =>
    isActive(i.status) || i.status === "queued" || i.status === "paused",
  done: (i) => i.status === "done",
  failed: (i) => i.status === "failed",
};

export type Saving = {
  took: number;
  single: number;
  singleMs: number;
  savedMs: number;
};

export function saving(item: Item): Saving | null {
  if (
    item.status !== "done" ||
    !item.total ||
    item.singleBps <= 0 ||
    item.activeMs <= 0
  )
    return null;
  const singleMs = (item.total / item.singleBps) * 1000;
  const savedMs = singleMs - item.activeMs;
  // birkac saniyelik fark gurultu, gostermeye degmez
  if (savedMs < 2000) return null;
  return { took: item.activeMs, single: item.singleBps, singleMs, savedMs };
}

function stateText(item: Item): string {
  switch (item.status) {
    case "queued":
      return t("queued");
    case "probing":
      return t("probing");
    case "verifying":
      return t("verifying");
    case "paused":
      return t("paused");
    case "failed":
      return t("failed");
    case "done":
      return t("done");
    default:
      return `${Math.round(ratio(item.downloaded, item.total) * 100)}%`;
  }
}

function metaText(item: Item, avg: number): string {
  if (item.status === "failed") return errorText(item.error);
  if (item.status === "done")
    return [bytes(item.total), duration(elapsedMs(item))].join(" · ");
  const parts = [`${bytes(item.downloaded)} / ${bytes(item.total)}`];
  if (item.status === "downloading") parts.push(speed(item.live.speed));
  if (item.total && avg > 1024 && isActive(item.status)) {
    const left = eta((item.total - item.downloaded) / avg);
    if (left) parts.push(`${left} ${t("leftShort")}`);
  }
  if (parts.length === 1) parts.push(host(item.url));
  return parts.join(" · ");
}

function SavedNote({ s }: { s: Saving }) {
  return (
    <div className="saved">
      <p className="saved-head">
        {t("savedLead")} <strong>{duration(s.savedMs)}</strong>
      </p>
      <dl className="saved-grid">
        <div>
          <dt>{t("savedSingle")}</dt>
          <dd>
            {speed(s.single)} · {duration(s.singleMs)}
          </dd>
        </div>
        <div>
          <dt>{t("savedSplit")}</dt>
          <dd>{duration(s.took)}</dd>
        </div>
      </dl>
    </div>
  );
}

function RowActions({
  item,
  info,
  onInfo,
  onPause,
  onResume,
  onRemove,
  onOpen,
  onReveal,
}: Actions & { item: Item; info: boolean | null; onInfo: () => void }) {
  const stop = (fn: (id: number) => void) => (e: React.MouseEvent) => {
    e.stopPropagation();
    fn(item.id);
  };
  return (
    <div className="dl-actions">
      {info !== null && (
        <button
          className="icon-btn"
          aria-pressed={info}
          onClick={(e) => {
            e.stopPropagation();
            onInfo();
          }}
          aria-label={t("savedInfo")}
          title={t("savedInfo")}
        >
          <InfoIcon />
        </button>
      )}
      {isActive(item.status) || item.status === "queued" ? (
        <button
          className="icon-btn"
          onClick={stop(onPause)}
          aria-label={t("pause")}
          title={t("pause")}
        >
          <PauseIcon />
        </button>
      ) : item.status === "paused" ? (
        <button
          className="icon-btn"
          onClick={stop(onResume)}
          aria-label={t("resume")}
          title={t("resume")}
        >
          <PlayIcon />
        </button>
      ) : item.status === "failed" ? (
        <button
          className="icon-btn"
          onClick={stop(onResume)}
          aria-label={t("retry")}
          title={t("retry")}
        >
          <RetryIcon />
        </button>
      ) : (
        <button
          className="icon-btn"
          onClick={stop(onOpen)}
          aria-label={t("openFile")}
          title={t("openFile")}
        >
          <OpenIcon />
        </button>
      )}
      <button
        className="icon-btn"
        onClick={stop(onReveal)}
        aria-label={t("openFolder")}
        title={t("openFolder")}
      >
        <FolderIcon />
      </button>
      <button
        className="icon-btn"
        onClick={stop(onRemove)}
        aria-label={t("remove")}
        title={t("remove")}
      >
        <RemoveIcon />
      </button>
    </div>
  );
}

export function DownloadTable({
  items,
  selectedId,
  showFinished,
  chips = true,
  onSelect,
  ...actions
}: Props) {
  const [filter, setFilter] = useState<Filter>("all");
  const [infoId, setInfoId] = useState<number | null>(null);
  const now = Date.now();
  const pool = showFinished ? items : items.filter((i) => i.status !== "done");
  const shown = pool.filter(matches[filter]);
  const filters: [Filter, string][] = [
    ["all", t("filterAll")],
    ["active", t("filterActive")],
    ...(showFinished
      ? ([["done", t("filterDone")]] as [Filter, string][])
      : []),
    ["failed", t("filterFailed")],
  ];
  const totalSaved = items.reduce(
    (sum, i) => sum + (saving(i)?.savedMs ?? 0),
    0,
  );

  if (pool.length === 0) return null;

  return (
    <section className="list" aria-label={t("queueTitle")}>
      <div className="list-head">
        {chips && (
          <div className="chips">
            {filters.map(([key, label]) => (
              <button
                key={key}
                className="chip"
                aria-pressed={filter === key}
                onClick={() => setFilter(key)}
              >
                {label}
                <span className="chip-count">
                  {pool.filter(matches[key]).length}
                </span>
              </button>
            ))}
          </div>
        )}
        {totalSaved >= 60_000 && (
          <span className="list-saved" title={t("savedTotalHint")}>
            {t("savedTotal")} {duration(totalSaved)}
          </span>
        )}
      </div>

      <ul className="dl-list">
        {shown.length === 0 && <li className="dl-empty">{t("emptyList")}</li>}
        {shown.map((item) => {
          const avg = averageSpeed(item, now);
          const progress =
            item.status === "done" ? 1 : ratio(item.downloaded, item.total);
          const s = saving(item);
          const infoOpen = infoId === item.id;
          return (
            <li
              key={item.id}
              className="dl"
              data-tone={tone[item.status]}
              style={toneStyle(item)}
              aria-selected={item.id === selectedId}
              tabIndex={0}
              onClick={() => onSelect(item.id)}
              onKeyDown={(e) => e.key === "Enter" && onSelect(item.id)}
            >
              <div className="dl-top">
                <span className="dl-name" title={nameOf(item)}>
                  {item.status === "done" && <CheckIcon size={14} />}
                  {nameOf(item)}
                </span>
                <RowActions
                  item={item}
                  info={s ? infoOpen : null}
                  onInfo={() => setInfoId(infoOpen ? null : item.id)}
                  {...actions}
                />
              </div>
              {item.status !== "done" && (
                <MiniBar value={progress} tone={tone[item.status]} />
              )}
              <div className="dl-meta">
                <span className="dl-sub" title={item.url}>
                  {metaText(item, avg)}
                </span>
                <span className="dl-state">{stateText(item)}</span>
              </div>
              {s && infoOpen && <SavedNote s={s} />}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
