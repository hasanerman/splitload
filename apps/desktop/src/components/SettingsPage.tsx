import { useEffect, useState, type ReactNode } from "react";
import {
  bridge,
  type LinkStatus,
  type Settings,
  type Theme,
  type UpdateInfo,
} from "../api";
import { LANGS, t, type LangChoice } from "../i18n";
import { ChevronIcon, GitHubIcon } from "./icons";

const MB = 1024 * 1024;

export type Row =
  | "folder"
  | "speed"
  | "schedule"
  | "startup"
  | "notify"
  | "language"
  | "theme"
  | "browser"
  | "updates";

export type UpdateState = {
  phase: "idle" | "checking" | "current" | "ready" | "installing" | "error";
  info: UpdateInfo | null;
};

type Props = {
  settings: Settings;
  defaultDir: string;
  version: string;
  update: UpdateState;
  focus: Row | null;
  onBack: () => void;
  onChange: (s: Settings) => void;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
};

function NumberField({
  value,
  min,
  max,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  onCommit: (n: number) => void;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const n = Number(draft.replace(",", "."));
    const clean = Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : value;
    setDraft(String(clean));
    if (clean !== value) onCommit(clean);
  };
  return (
    <input
      className="input input--num"
      inputMode="decimal"
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}

function Switch({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label className="opt">
      <span className="opt-text">
        <span className="opt-label">{label}</span>
        {hint && <span className="opt-hint">{hint}</span>}
      </span>
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  );
}

function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="opt">
      <span className="opt-text">
        <span className="opt-label">{label}</span>
        {hint && <span className="opt-hint">{hint}</span>}
      </span>
      {children}
    </label>
  );
}

function Segmented<T extends string>({
  name,
  value,
  items,
  onChange,
}: {
  name: string;
  value: T;
  items: [T, string][];
  onChange: (v: T) => void;
}) {
  return (
    <div className="segmented" role="radiogroup">
      {items.map(([v, label]) => (
        <label key={v} className="segment">
          <input
            type="radio"
            name={name}
            value={v}
            checked={value === v}
            onChange={() => onChange(v)}
          />
          <span>{label}</span>
        </label>
      ))}
    </div>
  );
}

const onOff = (v: boolean) => (v ? t("on") : t("off"));

export function SettingsPage(p: Props) {
  const { settings } = p;
  const [open, setOpen] = useState<Row | null>(p.focus);
  const [link, setLink] = useState<LinkStatus | null>(null);

  useEffect(() => setOpen(p.focus), [p.focus]);
  useEffect(() => {
    bridge
      .browserStatus()
      .then(setLink)
      .catch(() => setLink(null));
  }, []);

  const patch = (x: Partial<Settings>) => p.onChange({ ...settings, ...x });
  const dir = settings.downloadDir ?? p.defaultDir;
  const linked = !!link && link.registered && link.listening;
  const langName =
    settings.language === "system"
      ? t("langSystem")
      : (LANGS.find(([l]) => l === settings.language)?.[1] ?? "");
  const themes: [Theme, string][] = [
    ["system", t("themeSystem")],
    ["dark", t("themeDark")],
    ["light", t("themeLight")],
  ];
  const notifyCount =
    Number(settings.notifyDone) + Number(settings.notifyFailed);
  const u = p.update;
  const hasUpdate = u.phase === "ready" || u.phase === "installing";
  const updateSummary = hasUpdate
    ? `${u.info?.version} ${t("available")}`
    : u.phase === "checking"
      ? t("checking")
      : u.phase === "error"
        ? t("updateFailed")
        : t("upToDate");

  const rows: {
    id: Row;
    title: string;
    summary: string;
    tone?: "good" | "warn";
    body: ReactNode;
  }[] = [
    {
      id: "folder",
      title: t("dialogFolder"),
      summary: dir.split(/[\\/]/).filter(Boolean).pop() ?? "",
      body: (
        <>
          <div className="folder">
            <span className="folder-path" title={dir}>
              {dir}
            </span>
            <button
              type="button"
              className="btn btn--quiet"
              onClick={async () => {
                const picked = await bridge.pickDir(dir);
                if (picked) patch({ downloadDir: picked });
              }}
            >
              {t("dialogChange")}
            </button>
          </div>
          <Switch
            label={t("setSortByType")}
            hint={t("setSortByTypeHint")}
            checked={settings.sortByType}
            onChange={(v) => patch({ sortByType: v })}
          />
        </>
      ),
    },
    {
      id: "speed",
      title: t("rowSpeed"),
      summary: `${settings.maxActive} × ${settings.connections} · ${
        settings.speedLimit
          ? `${Math.round((settings.speedLimit / MB) * 10) / 10} MB/s`
          : t("unlimited")
      }`,
      body: (
        <>
          <Field label={t("setParallel")} hint={t("setParallelHint")}>
            <NumberField
              value={settings.maxActive}
              min={1}
              max={8}
              onCommit={(n) => patch({ maxActive: Math.round(n) })}
            />
          </Field>
          <Field label={t("setConnections")} hint={t("setConnectionsHint")}>
            <NumberField
              value={settings.connections}
              min={1}
              max={32}
              onCommit={(n) => patch({ connections: Math.round(n) })}
            />
          </Field>
          <Field label={t("setLimit")} hint={t("setLimitHint")}>
            <NumberField
              value={Math.round((settings.speedLimit / MB) * 10) / 10}
              min={0}
              max={10000}
              onCommit={(n) => patch({ speedLimit: Math.round(n * MB) })}
            />
          </Field>
        </>
      ),
    },
    {
      id: "schedule",
      title: t("setSchedule"),
      summary: settings.scheduleOn
        ? `${settings.scheduleFrom}–${settings.scheduleTo}`
        : t("off"),
      body: (
        <>
          <Switch
            label={t("setScheduleOn")}
            hint={t("setScheduleHint")}
            checked={settings.scheduleOn}
            onChange={(v) => patch({ scheduleOn: v })}
          />
          <div className="schedule" data-off={!settings.scheduleOn}>
            <input
              type="time"
              aria-label={t("setFrom")}
              className="input input--time"
              value={settings.scheduleFrom}
              disabled={!settings.scheduleOn}
              onChange={(e) =>
                e.target.value && patch({ scheduleFrom: e.target.value })
              }
            />
            <span className="schedule-dash" aria-hidden="true">
              –
            </span>
            <input
              type="time"
              aria-label={t("setTo")}
              className="input input--time"
              value={settings.scheduleTo}
              disabled={!settings.scheduleOn}
              onChange={(e) =>
                e.target.value && patch({ scheduleTo: e.target.value })
              }
            />
          </div>
        </>
      ),
    },
    {
      id: "startup",
      title: t("rowStartup"),
      summary: onOff(settings.launchAtStartup),
      body: (
        <>
          <Switch
            label={t("setStartup")}
            hint={t("setStartupHint")}
            checked={settings.launchAtStartup}
            onChange={(v) => patch({ launchAtStartup: v })}
          />
          <Switch
            label={t("setCloseToTray")}
            hint={t("setCloseToTrayHint")}
            checked={settings.closeToTray}
            onChange={(v) => patch({ closeToTray: v })}
          />
        </>
      ),
    },
    {
      id: "notify",
      title: t("setNotify"),
      summary:
        notifyCount === 2
          ? t("on")
          : notifyCount === 0
            ? t("off")
            : t("partly"),
      body: (
        <>
          <Switch
            label={t("setNotifyDone")}
            checked={settings.notifyDone}
            onChange={(v) => patch({ notifyDone: v })}
          />
          <Switch
            label={t("setNotifyFailed")}
            checked={settings.notifyFailed}
            onChange={(v) => patch({ notifyFailed: v })}
          />
        </>
      ),
    },
    {
      id: "language",
      title: t("setLanguage"),
      summary: langName,
      body: (
        <Segmented<LangChoice>
          name="language"
          value={settings.language}
          items={[["system", t("langSystem")], ...LANGS]}
          onChange={(v) => patch({ language: v })}
        />
      ),
    },
    {
      id: "theme",
      title: t("setTheme"),
      summary: themes.find(([v]) => v === settings.theme)?.[1] ?? "",
      body: (
        <Segmented<Theme>
          name="theme"
          value={settings.theme}
          items={themes}
          onChange={(v) => patch({ theme: v })}
        />
      ),
    },
    {
      id: "browser",
      title: t("setBrowser"),
      summary: link ? (linked ? t("connected") : t("notConnected")) : "",
      tone: link ? (linked ? "good" : "warn") : undefined,
      body: (
        <>
          <Switch
            label={t("setAccept")}
            checked={settings.acceptBrowser}
            onChange={(v) => patch({ acceptBrowser: v })}
          />
          {link && !linked && (
            <p className="opt-hint">{`${t("browserProblem")} ${link.problem ?? ""}`}</p>
          )}
          <p className="opt-hint">{t("browserHowTo")}</p>
          {link && (
            <div className="opt opt--static">
              <span className="opt-label">{t("extensionId")}</span>
              <code className="ext-id">{link.extensionId}</code>
            </div>
          )}
        </>
      ),
    },
    {
      id: "updates",
      title: t("rowUpdates"),
      summary: updateSummary,
      tone: u.phase === "ready" ? "good" : undefined,
      body: (
        <div className="update">
          <div className="opt opt--static">
            <span className="opt-text">
              <span className="opt-label">
                {hasUpdate
                  ? `${t("newVersion")} ${u.info?.version}`
                  : t("upToDate")}
              </span>
              <span className="opt-hint">
                {t("currentVersion")} {p.version}
              </span>
            </span>
            {hasUpdate ? (
              <button
                className="btn btn--primary"
                disabled={u.phase === "installing"}
                onClick={p.onInstallUpdate}
              >
                {u.phase === "installing" ? t("updating") : t("installNow")}
              </button>
            ) : (
              <button
                className="btn btn--quiet"
                disabled={u.phase === "checking"}
                onClick={p.onCheckUpdate}
              >
                {u.phase === "checking" ? t("checking") : t("checkNow")}
              </button>
            )}
          </div>
          {u.info?.notes && (
            <div className="notes">
              <span className="eyebrow">{t("whatsNew")}</span>
              <div className="notes-body">{u.info.notes}</div>
            </div>
          )}
          <button className="link-btn" onClick={() => bridge.openReleases()}>
            {t("allNotes")}
          </button>
        </div>
      ),
    },
  ];

  return (
    <section className="settings">
      <div className="rows">
        {rows.map((r) => {
          const isOpen = open === r.id;
          return (
            <div key={r.id} className="row" data-open={isOpen}>
              <button
                className="row-head"
                aria-expanded={isOpen}
                aria-controls={`row-${r.id}`}
                onClick={() => setOpen(isOpen ? null : r.id)}
              >
                <span className="row-title">{r.title}</span>
                <span className="row-summary" data-tone={r.tone}>
                  {r.summary}
                </span>
                <ChevronIcon />
              </button>
              {isOpen && (
                <div className="row-body" id={`row-${r.id}`}>
                  {r.body}
                </div>
              )}
            </div>
          );
        })}
      </div>

      <footer className="settings-foot">
        <button className="foot-link" onClick={() => bridge.openRepo()}>
          <GitHubIcon size={16} /> Splitload {p.version}
        </button>
        <button className="foot-link" onClick={() => bridge.quit()}>
          {t("quit")}
        </button>
      </footer>
    </section>
  );
}
