import { useState } from "react";
import { averageSpeed, elapsedMs, isActive, type Item } from "../api";
import { bytes, duration, eta, host, nameOf, ratio, speed } from "../format";
import { errorText, t } from "../i18n";
import { CheckIcon, FolderIcon, OpenIcon, PauseIcon, PlayIcon, RemoveIcon, RetryIcon } from "./icons";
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
  active: (i) => isActive(i.status) || i.status === "queued" || i.status === "paused",
  done: (i) => i.status === "done",
  failed: (i) => i.status === "failed",
};

function statusText(item: Item): string {
  if (item.status === "failed") return errorText(item.error);
  if (item.status === "done") return `${t("doneIn")} ${duration(elapsedMs(item))}`;
  return host(item.url);
}

function speedCell(item: Item, avg: number): string {
  if (item.status === "downloading") return speed(item.live.speed);
  if (item.status === "done" && avg > 0) return `${t("chartAvg")} ${speed(avg)}`;
  return "—";
}

function leftCell(item: Item, avg: number): string {
  if (!item.total || avg <= 1024 || item.status === "done" || item.status === "failed") return "—";
  const text = eta((item.total - item.downloaded) / avg);
  if (!text) return "—";
  return isActive(item.status) ? text : `~${text}`;
}

function stateCell(item: Item): string {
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

function RowActions({ item, onPause, onResume, onRemove, onOpen, onReveal }: Actions & { item: Item }) {
  const stop = (fn: (id: number) => void) => (e: React.MouseEvent) => {
    e.stopPropagation();
    fn(item.id);
  };
  return (
    <div className="row-actions">
      {isActive(item.status) || item.status === "queued" ? (
        <button className="icon-btn" onClick={stop(onPause)} aria-label={t("pause")} title={t("pause")}>
          <PauseIcon />
        </button>
      ) : item.status === "paused" ? (
        <button className="icon-btn" onClick={stop(onResume)} aria-label={t("resume")} title={t("resume")}>
          <PlayIcon />
        </button>
      ) : item.status === "failed" ? (
        <button className="icon-btn" onClick={stop(onResume)} aria-label={t("retry")} title={t("retry")}>
          <RetryIcon />
        </button>
      ) : (
        <button className="icon-btn" onClick={stop(onOpen)} aria-label={t("openFile")} title={t("openFile")}>
          <OpenIcon />
        </button>
      )}
      <button className="icon-btn" onClick={stop(onReveal)} aria-label={t("openFolder")} title={t("openFolder")}>
        <FolderIcon />
      </button>
      <button className="icon-btn" onClick={stop(onRemove)} aria-label={t("remove")} title={t("remove")}>
        <RemoveIcon />
      </button>
    </div>
  );
}

export function DownloadTable({ items, selectedId, onSelect, ...actions }: Props) {
  const [filter, setFilter] = useState<Filter>("all");
  const now = Date.now();
  const shown = items.filter(matches[filter]);
  const filters: [Filter, string][] = [
    ["all", t("filterAll")],
    ["active", t("filterActive")],
    ["done", t("filterDone")],
    ["failed", t("filterFailed")],
  ];

  return (
    <section className="list" aria-label={t("queueTitle")}>
      <div className="chips">
        {filters.map(([key, label]) => (
          <button key={key} className="chip" aria-pressed={filter === key} onClick={() => setFilter(key)}>
            {label}
            <span className="chip-count">{items.filter(matches[key]).length}</span>
          </button>
        ))}
      </div>

      <table className="table">
        <thead>
          <tr>
            <th className="col-file">{t("colFile")}</th>
            <th className="num">{t("colSize")}</th>
            <th className="col-progress">{t("colProgress")}</th>
            <th className="num">{t("colSpeed")}</th>
            <th className="num">{t("colTime")}</th>
            <th className="num">{t("colLeft")}</th>
            <th aria-hidden="true" />
          </tr>
        </thead>
        <tbody>
          {shown.length === 0 && (
            <tr className="table-empty">
              <td colSpan={7}>{t("emptyList")}</td>
            </tr>
          )}
          {shown.map((item) => {
            const avg = averageSpeed(item, now);
            const ms = elapsedMs(item, now);
            const progress = item.status === "done" ? 1 : ratio(item.downloaded, item.total);
            return (
              <tr
                key={item.id}
                data-tone={tone[item.status]}
                style={toneStyle(item)}
                aria-selected={item.id === selectedId}
                tabIndex={0}
                onClick={() => onSelect(item.id)}
                onKeyDown={(e) => e.key === "Enter" && onSelect(item.id)}
              >
                <td className="col-file">
                  <span className="cell-name" title={nameOf(item)}>
                    {item.status === "done" && <CheckIcon size={14} />}
                    {nameOf(item)}
                  </span>
                  <span className="cell-meta" title={item.url}>
                    {statusText(item)}
                  </span>
                </td>
                <td className="num">{bytes(item.total)}</td>
                <td className="col-progress">
                  <MiniBar value={progress} tone={tone[item.status]} />
                  <span className="cell-state">{stateCell(item)}</span>
                </td>
                <td className="num">{speedCell(item, avg)}</td>
                <td className="num">{ms > 0 ? duration(ms) : "—"}</td>
                <td className="num">{leftCell(item, avg)}</td>
                <td>
                  <RowActions item={item} {...actions} />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}
