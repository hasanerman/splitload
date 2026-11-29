import { useEffect, useState } from "react";
import { bridge, type BrowserInfo } from "../api";
import { t } from "../i18n";

const DISMISS_KEY = "splitload.browser-card.dismissed";

type Phase = "hidden" | "offer" | "waiting" | "done";

export function BrowserCard() {
  const [phase, setPhase] = useState<Phase>("hidden");
  const [browsers, setBrowsers] = useState<BrowserInfo[]>([]);
  const [setup, setSetup] = useState({ folder: "", page: "" });
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (localStorage.getItem(DISMISS_KEY)) return;
    Promise.all([bridge.browserStatus(), bridge.browsers()])
      .then(([status, list]) => {
        setBrowsers(list.filter((b) => b.installed));
        if (!status.extensionSeen) setPhase("offer");
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (phase !== "waiting") return;
    const timer = setInterval(async () => {
      const status = await bridge.browserStatus().catch(() => null);
      if (status?.extensionSeen) {
        setPhase("done");
        setTimeout(() => setPhase("hidden"), 5000);
      }
    }, 2000);
    return () => clearInterval(timer);
  }, [phase]);

  async function connect(id: string) {
    setError(null);
    try {
      setSetup(await bridge.openExtensionSetup(id));
      setPhase("waiting");
    } catch (e) {
      setError(String(e));
    }
  }

  function later() {
    localStorage.setItem(DISMISS_KEY, "1");
    setPhase("hidden");
  }

  if (phase === "hidden") return null;

  return (
    <section className="connect" aria-live="polite">
      {phase === "done" ? (
        <p className="connect-done">{t("bcDone")}</p>
      ) : (
        <>
          <div className="connect-text">
            <h2 className="connect-title">{t("bcTitle")}</h2>
            <p className="connect-body">{t("bcBody")}</p>
          </div>
          {phase === "offer" && (
            <div className="connect-actions">
              {browsers.length === 0 && (
                <span className="field-hint">{t("bcNone")}</span>
              )}
              {browsers.map((b) => (
                <button
                  key={b.id}
                  className="btn"
                  onClick={() => connect(b.id)}
                >
                  {b.name} · {t("bcConnect")}
                </button>
              ))}
              <button className="btn btn--quiet" onClick={later}>
                {t("bcLater")}
              </button>
            </div>
          )}
          {phase === "waiting" && (
            <div className="connect-steps">
              <ol>
                <li>
                  {t("bcStep0")}{" "}
                  <code className="connect-page">{setup.page}</code>
                </li>
                <li>{t("bcStep1")}</li>
                <li>{t("bcStep2")}</li>
                <li>{t("bcStep3")}</li>
              </ol>
              <div className="connect-path">
                <code>{setup.folder}</code>
                <button
                  className="btn btn--quiet"
                  onClick={() =>
                    navigator.clipboard.writeText(setup.folder).then(() => {
                      setCopied(true);
                      setTimeout(() => setCopied(false), 1600);
                    })
                  }
                >
                  {copied ? t("bcCopied") : t("bcCopy")}
                </button>
                <button
                  className="btn btn--quiet"
                  onClick={() => bridge.openFolder(setup.folder)}
                >
                  {t("bcOpenFolder")}
                </button>
              </div>
              <div className="connect-foot">
                <p className="connect-wait">{t("bcWaiting")}</p>
                <button
                  className="btn btn--quiet"
                  onClick={() => setPhase("offer")}
                >
                  {t("bcOther")}
                </button>
              </div>
            </div>
          )}
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
        </>
      )}
    </section>
  );
}
