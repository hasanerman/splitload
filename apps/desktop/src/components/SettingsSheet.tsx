import * as Dialog from "@radix-ui/react-dialog";
import { useEffect, useState } from "react";
import { bridge, type LinkStatus, type Settings, type Theme } from "../api";
import { LANGS, t, type LangChoice } from "../i18n";
import { RemoveIcon } from "./icons";

const MB = 1024 * 1024;

type Tab = "downloads" | "schedule" | "notify" | "look" | "browser";

type Props = {
  open: boolean;
  settings: Settings;
  defaultDir: string;
  onOpenChange: (open: boolean) => void;
  onChange: (s: Settings) => void;
};

function NumberField({
  value,
  min,
  max,
  step = 1,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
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
      min={min}
      max={max}
      step={step}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}

export function SettingsSheet({ open, settings, defaultDir, onOpenChange, onChange }: Props) {
  const [link, setLink] = useState<LinkStatus | null>(null);

  useEffect(() => {
    if (open) bridge.browserStatus().then(setLink).catch(() => setLink(null));
  }, [open]);

  const [tab, setTab] = useState<Tab>("downloads");
  const tabs: [Tab, string][] = [
    ["downloads", t("setDownloads")],
    ["schedule", t("setSchedule")],
    ["notify", t("setNotify")],
    ["look", t("setTheme")],
    ["browser", t("setBrowser")],
  ];

  const patch = (p: Partial<Settings>) => onChange({ ...settings, ...p });

  async function pickDir() {
    const picked = await bridge.pickDir(settings.downloadDir ?? defaultDir);
    if (picked) patch({ downloadDir: picked });
  }

  const themes: [Theme, string][] = [
    ["system", t("themeSystem")],
    ["dark", t("themeDark")],
    ["light", t("themeLight")],
  ];

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="veil" />
        <Dialog.Content className="drawer" aria-describedby={undefined}>
          <header className="drawer-head">
            <Dialog.Title className="sheet-title">{t("settings")}</Dialog.Title>
            <Dialog.Close asChild>
              <button className="icon-btn" aria-label={t("close")}>
                <RemoveIcon />
              </button>
            </Dialog.Close>
          </header>

          <div className="set-layout">
            <nav className="set-tabs" role="tablist" aria-orientation="vertical">
              {tabs.map(([id, label]) => (
                <button
                  key={id}
                  role="tab"
                  aria-selected={tab === id}
                  className="set-tab"
                  onClick={() => setTab(id)}
                >
                  {label}
                </button>
              ))}
            </nav>
            <div className="set-pane" role="tabpanel">
              {tab === "downloads" && (
                <>
                <section className="set-group">
                  <h3 className="eyebrow">{t("setDownloads")}</h3>
                  <div className="field">
                    <span className="field-label">{t("dialogFolder")}</span>
                    <div className="folder">
                      <span className="folder-path" title={settings.downloadDir ?? defaultDir}>
                        {settings.downloadDir ?? defaultDir}
                      </span>
                      <button type="button" className="btn btn--quiet" onClick={pickDir}>
                        {t("dialogChange")}
                      </button>
                    </div>
                  </div>
                  <label className="set-row">
                    <span className="set-text">
                      <span className="field-label">{t("setParallel")}</span>
                      <span className="field-hint">{t("setParallelHint")}</span>
                    </span>
                    <NumberField value={settings.maxActive} min={1} max={8} onCommit={(n) => patch({ maxActive: Math.round(n) })} />
                  </label>
                  <label className="set-row">
                    <span className="set-text">
                      <span className="field-label">{t("setConnections")}</span>
                      <span className="field-hint">{t("setConnectionsHint")}</span>
                    </span>
                    <NumberField value={settings.connections} min={1} max={32} onCommit={(n) => patch({ connections: Math.round(n) })} />
                  </label>
                  <label className="set-row">
                    <span className="set-text">
                      <span className="field-label">{t("setLimit")}</span>
                      <span className="field-hint">{t("setLimitHint")}</span>
                    </span>
                    <NumberField
                      value={Math.round((settings.speedLimit / MB) * 10) / 10}
                      min={0}
                      max={10000}
                      step={0.5}
                      onCommit={(n) => patch({ speedLimit: Math.round(n * MB) })}
                    />
                  </label>
                  <label className="check check--hint">
                    <input type="checkbox" role="switch" checked={settings.sortByType} onChange={(e) => patch({ sortByType: e.target.checked })} />
                    <span className="set-text">
                      <span>{t("setSortByType")}</span>
                      <span className="field-hint">{t("setSortByTypeHint")}</span>
                    </span>
                  </label>
                  <label className="check check--hint">
                    <input type="checkbox" role="switch" checked={settings.closeToTray} onChange={(e) => patch({ closeToTray: e.target.checked })} />
                    <span className="set-text">
                      <span>{t("setCloseToTray")}</span>
                      <span className="field-hint">{t("setCloseToTrayHint")}</span>
                    </span>
                  </label>
                  <label className="check check--hint">
                    <input type="checkbox" role="switch" checked={settings.launchAtStartup} onChange={(e) => patch({ launchAtStartup: e.target.checked })} />
                    <span className="set-text">
                      <span>{t("setStartup")}</span>
                      <span className="field-hint">{t("setStartupHint")}</span>
                    </span>
                  </label>
                </section>
                </>
              )}
              {tab === "schedule" && (
                <>
                <section className="set-group">
                  <h3 className="eyebrow">{t("setSchedule")}</h3>
                  <label className="check check--hint">
                    <input type="checkbox" role="switch" checked={settings.scheduleOn} onChange={(e) => patch({ scheduleOn: e.target.checked })} />
                    <span className="set-text">
                      <span>{t("setScheduleOn")}</span>
                      <span className="field-hint">{t("setScheduleHint")}</span>
                    </span>
                  </label>
                  <div className="schedule" data-off={!settings.scheduleOn}>
                    <label className="field">
                      <span className="field-label">{t("setFrom")}</span>
                      <input
                        type="time"
                        className="input input--time"
                        value={settings.scheduleFrom}
                        disabled={!settings.scheduleOn}
                        onChange={(e) => e.target.value && patch({ scheduleFrom: e.target.value })}
                      />
                    </label>
                    <span className="schedule-dash" aria-hidden="true">–</span>
                    <label className="field">
                      <span className="field-label">{t("setTo")}</span>
                      <input
                        type="time"
                        className="input input--time"
                        value={settings.scheduleTo}
                        disabled={!settings.scheduleOn}
                        onChange={(e) => e.target.value && patch({ scheduleTo: e.target.value })}
                      />
                    </label>
                  </div>
                </section>
                </>
              )}
              {tab === "notify" && (
                <>
                <section className="set-group">
                  <h3 className="eyebrow">{t("setNotify")}</h3>
                  <label className="check">
                    <input type="checkbox" role="switch" checked={settings.notifyDone} onChange={(e) => patch({ notifyDone: e.target.checked })} />
                    {t("setNotifyDone")}
                  </label>
                  <label className="check">
                    <input type="checkbox" role="switch" checked={settings.notifyFailed} onChange={(e) => patch({ notifyFailed: e.target.checked })} />
                    {t("setNotifyFailed")}
                  </label>
                </section>
                </>
              )}
              {tab === "look" && (
                <>
                <section className="set-group">
                  <h3 className="eyebrow">{t("setLanguage")}</h3>
                  <div className="segmented" role="radiogroup" aria-label={t("setLanguage")}>
                    {([["system", t("langSystem")], ...LANGS] as [LangChoice, string][]).map(([value, label]) => (
                      <label key={value} className="segment">
                        <input
                          type="radio"
                          name="language"
                          value={value}
                          checked={settings.language === value}
                          onChange={() => patch({ language: value })}
                        />
                        <span>{label}</span>
                      </label>
                    ))}
                  </div>
                </section>

                <section className="set-group">
                  <h3 className="eyebrow">{t("setTheme")}</h3>
                  <div className="segmented" role="radiogroup" aria-label={t("setTheme")}>
                    {themes.map(([value, label]) => (
                      <label key={value} className="segment">
                        <input type="radio" name="theme" value={value} checked={settings.theme === value} onChange={() => patch({ theme: value })} />
                        <span>{label}</span>
                      </label>
                    ))}
                  </div>
                </section>
                </>
              )}
              {tab === "browser" && (
                <>
                <section className="set-group">
                  <h3 className="eyebrow">{t("setBrowser")}</h3>
                  <label className="check">
                    <input type="checkbox" role="switch" checked={settings.acceptBrowser} onChange={(e) => patch({ acceptBrowser: e.target.checked })} />
                    {t("setAccept")}
                  </label>
                  {link && (
                    <p className="link-status" data-ok={link.registered && link.listening}>
                      <i aria-hidden="true" />
                      {link.registered && link.listening ? t("browserReady") : `${t("browserProblem")} ${link.problem ?? ""}`}
                    </p>
                  )}
                  <p className="field-hint">{t("browserHowTo")}</p>
                  {link && (
                    <div className="field">
                      <span className="field-label">{t("extensionId")}</span>
                      <code className="ext-id">{link.extensionId}</code>
                    </div>
                  )}
                </section>
                </>
              )}
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
