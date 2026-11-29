import type { CSSProperties } from "react";
import type { Item } from "./api";
import { ratio } from "./format";

const RED = 4;
const GREEN = 130;

// 0 da kırmızı, ortada sarı, sonda yesil. hsl hue dogrusal gidince sarı tam ortaya dusuyo
export function progressTone(r: number): string {
  const clamped = Math.min(1, Math.max(0, r));
  const hue = Math.round(RED + (GREEN - RED) * clamped);
  return `hsl(${hue} var(--tone-s) var(--tone-l))`;
}

export function toneOf(item: Item): string {
  switch (item.status) {
    case "paused":
      return "var(--paused)";
    case "failed":
      return "var(--snag)";
    case "queued":
      return "var(--silt-faint)";
    case "done":
      return "var(--done)";
    default:
      return progressTone(ratio(item.downloaded, item.total));
  }
}

export function toneStyle(item: Item): CSSProperties {
  return { "--tone": toneOf(item) } as CSSProperties;
}
