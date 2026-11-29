import { t } from "../i18n";

export function Valves({
  open,
  limit,
  max,
}: {
  open: number;
  limit: number;
  max: number;
}) {
  const cells = Math.max(max, limit, open, 1);
  return (
    <div
      className="valves"
      role="img"
      aria-label={`${open} / ${cells} ${t("connections")}`}
    >
      <span className="valve-row">
        {Array.from({ length: cells }, (_, i) => (
          <i
            key={i}
            className={
              i < open
                ? "valve is-open"
                : i < limit
                  ? "valve is-ready"
                  : "valve"
            }
          />
        ))}
      </span>
      <span className="valve-label">
        {open} / {cells} {t("connections")}
      </span>
    </div>
  );
}
