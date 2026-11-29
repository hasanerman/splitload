import { useEffect, useRef, useState } from "react";
import { duration, speed } from "../format";
import { lang, t } from "../i18n";

export type Sample = { t: number; bps: number };

const H = 96;
const PAD = { l: 76, r: 16, t: 14, b: 26 };
const MB = 1024 * 1024;

function tick(bps: number): string {
  if (bps === 0) return "0";
  const mb = bps / MB;
  return `${mb.toLocaleString(lang, { maximumFractionDigits: mb < 10 ? 1 : 0 })} MB/s`;
}
const MIN_LABEL = { tr: "dk", en: "min", ru: "мин" } as const;

function niceCeil(bps: number): number {
  const mb = Math.max(bps / MB, 0.1);
  const exp = 10 ** Math.floor(Math.log10(mb));
  const f = mb / exp;
  const n = f <= 1 ? 1 : f <= 2 ? 2 : f <= 2.5 ? 2.5 : f <= 5 ? 5 : 10;
  return n * exp * MB;
}

function minuteStep(spanMin: number): number {
  if (spanMin <= 10) return 1;
  if (spanMin <= 30) return 5;
  if (spanMin <= 120) return 15;
  return 30;
}

function nearest(samples: Sample[], tt: number): number {
  let lo = 0;
  let hi = samples.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (samples[mid].t < tt) lo = mid + 1;
    else hi = mid;
  }
  if (lo > 0 && tt - samples[lo - 1].t < samples[lo].t - tt) return lo - 1;
  return lo;
}

export function SpeedChart({
  samples,
  average,
}: {
  samples: Sample[];
  average: number;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(640);
  const [hover, setHover] = useState<number | null>(null);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) =>
      setW(Math.max(280, Math.floor(e.contentRect.width))),
    );
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const ready = samples.length >= 2;
  const t0 = ready ? samples[0].t : 0;
  const tLast = ready ? samples[samples.length - 1].t : 0;
  // ilk dakika dolana kadar eksen 1 dk sabit kalsın, cizgi soldan dolsun
  const tEnd = Math.max(tLast, t0 + 60_000);
  const spanMin = (tEnd - t0) / 60_000;
  const step = minuteStep(spanMin);
  const labelEvery = Math.max(1, Math.ceil(spanMin / step / 8));
  const peak = ready ? Math.max(...samples.map((s) => s.bps), average) : 0;
  const yMax = niceCeil(peak * 1.08);
  const plotW = w - PAD.l - PAD.r;
  const plotH = H - PAD.t - PAD.b;
  const x = (tt: number) => PAD.l + ((tt - t0) / (tEnd - t0)) * plotW;
  const y = (b: number) => PAD.t + (1 - Math.min(b, yMax) / yMax) * plotH;

  const line = samples
    .map(
      (s, i) => `${i ? "L" : "M"}${x(s.t).toFixed(1)},${y(s.bps).toFixed(1)}`,
    )
    .join("");
  const area = ready
    ? `${line}L${x(tLast).toFixed(1)},${y(0)}L${x(t0).toFixed(1)},${y(0)}Z`
    : "";
  const minutes: number[] = [];
  for (let m = 0; m <= spanMin + 1e-6; m += step) minutes.push(m);
  const yTicks = [0, yMax / 2, yMax];
  const hovered = hover != null ? samples[hover] : null;

  function onMove(e: React.PointerEvent<SVGSVGElement>) {
    const rect = e.currentTarget.getBoundingClientRect();
    const px = e.clientX - rect.left;
    if (px < PAD.l || px > w - PAD.r) return setHover(null);
    const tt = t0 + ((px - PAD.l) / plotW) * (tEnd - t0);
    setHover(nearest(samples, tt));
  }

  return (
    <figure className="chart" ref={box}>
      <figcaption className="chart-head">
        <span className="eyebrow">{t("chartTitle")}</span>
      </figcaption>
      {!ready ? (
        <p className="chart-empty">{t("chartWaiting")}</p>
      ) : (
        <div className="chart-plot">
          <svg
            width={w}
            height={H}
            role="img"
            aria-label={`${t("chartTitle")}: ${t("chartAvg")} ${speed(average)}, max ${speed(peak)}`}
            onPointerMove={onMove}
            onPointerLeave={() => setHover(null)}
          >
            {yTicks.map((v) => (
              <g key={v}>
                <line
                  className="chart-grid"
                  x1={PAD.l}
                  x2={w - PAD.r}
                  y1={y(v)}
                  y2={y(v)}
                />
                <text
                  className="chart-tick"
                  x={PAD.l - 10}
                  y={y(v)}
                  textAnchor="end"
                  dominantBaseline="middle"
                >
                  {tick(v)}
                </text>
              </g>
            ))}
            {minutes.map((m, i) => (
              <g key={m}>
                {m > 0 && (
                  <line
                    className="chart-grid chart-grid--minute"
                    x1={x(t0 + m * 60_000)}
                    x2={x(t0 + m * 60_000)}
                    y1={PAD.t}
                    y2={H - PAD.b}
                  />
                )}
                {i % labelEvery === 0 && (
                  <text
                    className="chart-tick"
                    x={x(t0 + m * 60_000)}
                    y={H - 8}
                    textAnchor={m === 0 ? "start" : "middle"}
                  >
                    {m === 0 ? "0" : `${m} ${MIN_LABEL[lang]}`}
                  </text>
                )}
              </g>
            ))}
            <path className="chart-area" d={area} />
            <path className="chart-line" d={line} />
            {average > 0 && (
              <g>
                <line
                  className="chart-avg"
                  x1={PAD.l}
                  x2={w - PAD.r}
                  y1={y(average)}
                  y2={y(average)}
                />
                <text
                  className="chart-avg-label"
                  x={w - PAD.r}
                  y={y(average) - 6}
                  textAnchor="end"
                >
                  {t("chartAvg")} {speed(average)}
                </text>
              </g>
            )}
            {hovered && (
              <g>
                <line
                  className="chart-cross"
                  x1={x(hovered.t)}
                  x2={x(hovered.t)}
                  y1={PAD.t}
                  y2={H - PAD.b}
                />
                <circle
                  className="chart-dot"
                  cx={x(hovered.t)}
                  cy={y(hovered.bps)}
                  r={4}
                />
              </g>
            )}
          </svg>
          {hovered && (
            <div
              className="chart-tip"
              style={{
                left: Math.min(
                  Math.max(x(hovered.t), PAD.l + 60),
                  w - PAD.r - 60,
                ),
              }}
              role="status"
            >
              <span className="chart-tip-time">{duration(hovered.t - t0)}</span>
              <span className="chart-tip-value">{speed(hovered.bps)}</span>
            </div>
          )}
        </div>
      )}
    </figure>
  );
}
