import { lang } from "./i18n";

const UNITS = ["B", "KB", "MB", "GB", "TB"];
const UNITS_BY_LANG = { tr: ["sa", "dk", "sn"], en: ["h", "m", "s"], ru: ["ч", "мин", "с"] } as const;

function scaled(n: number): [number, string] {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) {
    n /= 1024;
    i++;
  }
  return [n, UNITS[i]];
}

function num(n: number, digits: number): string {
  return n.toLocaleString(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export function bytes(n: number | null | undefined): string {
  if (n == null) return "—";
  const [v, u] = scaled(n);
  return `${num(v, u === "B" ? 0 : v < 10 ? 2 : 1)} ${u}`;
}

export function speedParts(bps: number): { value: string; unit: string } {
  const [v, u] = scaled(Math.max(0, bps));
  return { value: num(v, u === "B" ? 0 : 1), unit: `${u}/s` };
}

export function speed(bps: number): string {
  const p = speedParts(bps);
  return `${p.value} ${p.unit}`;
}

export function eta(seconds: number | null): string {
  // hiz yeni olculurken tahmin sacmalıyo, 1 haftadan uzunsa hic gosterme
  if (seconds == null || !isFinite(seconds) || seconds <= 0 || seconds > 7 * 24 * 3600) return "";
  return span(seconds);
}

export function duration(ms: number): string {
  return span(Math.max(0, ms) / 1000);
}

function span(seconds: number): string {
  const s = Math.round(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  const [hh, mm, ss] = UNITS_BY_LANG[lang];
  if (h > 0) return `${h} ${hh} ${m} ${mm}`;
  if (m > 0) return `${m} ${mm} ${r} ${ss}`;
  return `${r} ${ss}`;
}

export function host(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}

export function nameOf(item: { name: string | null; url: string }): string {
  if (item.name) return item.name;
  try {
    const last = new URL(item.url).pathname.split("/").filter(Boolean).pop();
    return last ? decodeURIComponent(last) : host(item.url);
  } catch {
    return item.url;
  }
}

export function ratio(done: number, total: number | null): number {
  if (!total) return 0;
  return Math.min(1, Math.max(0, done / total));
}
