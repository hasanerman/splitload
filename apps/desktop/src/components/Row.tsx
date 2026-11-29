import { isActive, type Item } from "../api";
import { bytes, host, nameOf, ratio, speed } from "../format";
import { errorText, t } from "../i18n";
import { CheckIcon, FolderIcon, OpenIcon, PauseIcon, PlayIcon, RemoveIcon, RetryIcon } from "./icons";
import { MiniBar } from "./Lanes";

type Props = {
  item: Item;
  onPause: (id: number) => void;
  onResume: (id: number) => void;
  onRemove: (id: number) => void;
  onOpen: (id: number) => void;
  onReveal: (id: number) => void;
};

function stateText(item: Item): string {
  switch (item.status) {
    case "downloading":
      return speed(item.live.speed);
    case "probing":
      return t("probing");
    case "verifying":
      return t("verifying");
    case "queued":
      return t("queued");
    case "paused":
      return `${t("paused")} · ${Math.round(ratio(item.downloaded, item.total) * 100)}%`;
    case "done":
      return t("done");
    case "failed":
      return t("failed");
  }
}

const tone: Record<Item["status"], string> = {
  downloading: "current",
  probing: "current",
  verifying: "current",
  queued: "faint",
  paused: "silt",
  done: "settled",
  failed: "snag",
};

export function Row({ item, onPause, onResume, onRemove, onOpen, onReveal }: Props) {
  const name = nameOf(item);
  const meta = item.status === "failed" ? errorText(item.error) : `${host(item.url)} · ${bytes(item.total)}`;
  const progress = item.status === "done" ? 1 : ratio(item.downloaded, item.total);

  return (
    <li className="row" data-tone={tone[item.status]}>
      <div className="row-main">
        <span className="row-name" title={name}>
          {name}
        </span>
        <span className="row-meta" title={item.url}>
          {meta}
        </span>
      </div>
      <span className="row-state">
        {item.status === "done" && <CheckIcon size={14} />}
        {stateText(item)}
      </span>
      <MiniBar value={progress} tone={tone[item.status]} />
      <div className="row-actions">
        {isActive(item.status) || item.status === "queued" ? (
          <button className="icon-btn" onClick={() => onPause(item.id)} aria-label={t("pause")} title={t("pause")}>
            <PauseIcon />
          </button>
        ) : item.status === "paused" ? (
          <button className="icon-btn" onClick={() => onResume(item.id)} aria-label={t("resume")} title={t("resume")}>
            <PlayIcon />
          </button>
        ) : item.status === "failed" ? (
          <button className="icon-btn" onClick={() => onResume(item.id)} aria-label={t("retry")} title={t("retry")}>
            <RetryIcon />
          </button>
        ) : (
          <button className="icon-btn" onClick={() => onOpen(item.id)} aria-label={t("openFile")} title={t("openFile")}>
            <OpenIcon />
          </button>
        )}
        <button className="icon-btn" onClick={() => onReveal(item.id)} aria-label={t("openFolder")} title={t("openFolder")}>
          <FolderIcon />
        </button>
        <button className="icon-btn" onClick={() => onRemove(item.id)} aria-label={t("remove")} title={t("remove")}>
          <RemoveIcon />
        </button>
      </div>
    </li>
  );
}
