type Seg = [number, number, number];

const MAX_LANES = 8;

function pct(n: number, total: number) {
  return `${(n / total) * 100}%`;
}

function fill(s: Seg) {
  const span = s[1] - s[0];
  return span > 0 ? Math.min(1, (s[2] - s[0]) / span) : 1;
}

export function Lanes({
  segments,
  total,
}: {
  segments: Seg[];
  total: number | null;
}) {
  if (!total || segments.length === 0) {
    return (
      <div className="lanes">
        <div className="map map--unknown" />
      </div>
    );
  }

  const active = segments
    .filter(([, e, p]) => p < e)
    .sort((a, b) => a[0] - b[0])
    .slice(0, MAX_LANES);

  return (
    <div className="lanes" aria-hidden="true">
      <div className="map">
        {segments.map((s) => (
          <div
            key={s[0]}
            className={s[0] > 0 ? "map-seg map-seg--seam" : "map-seg"}
            style={{ left: pct(s[0], total), width: pct(s[1] - s[0], total) }}
          >
            <div
              className="map-fill"
              style={{ transform: `scaleX(${fill(s)})` }}
            />
          </div>
        ))}
      </div>
      {active.length > 1 && (
        <div className="lane-stack">
          {active.map((s) => (
            <div key={s[0]} className="lane">
              <div
                className="lane-run"
                style={{
                  left: pct(s[0], total),
                  width: pct(s[1] - s[0], total),
                }}
              >
                <div
                  className="lane-fill"
                  style={{ transform: `scaleX(${fill(s)})` }}
                />
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function MiniBar({ value, tone }: { value: number; tone: string }) {
  return (
    <div className="mini" data-tone={tone} aria-hidden="true">
      <div className="mini-fill" style={{ transform: `scaleX(${value})` }} />
    </div>
  );
}
