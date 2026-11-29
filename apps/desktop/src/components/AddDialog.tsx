import * as Dialog from "@radix-ui/react-dialog";
import { useEffect, useRef, useState } from "react";
import { bridge } from "../api";
import { t } from "../i18n";

type Props = {
  open: boolean;
  initial: string[];
  defaultDir: string;
  onOpenChange: (open: boolean) => void;
};

const SHA = /^[0-9a-fA-F]{64}$/;

function parseLinks(text: string) {
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  const bad = lines.find((l) => {
    try {
      const u = new URL(l);
      return u.protocol !== "http:" && u.protocol !== "https:";
    } catch {
      return true;
    }
  });
  return { lines, bad };
}

export function AddDialog({ open, initial, defaultDir, onOpenChange }: Props) {
  const [links, setLinks] = useState("");
  const [dir, setDir] = useState(defaultDir);
  const [connections, setConnections] = useState(8);
  const [name, setName] = useState("");
  const [sha, setSha] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (!open) return;
    setLinks(initial.join("\n"));
    setDir((d) => d || defaultDir);
    setName("");
    setSha("");
    setError(null);
  }, [open, initial, defaultDir]);

  const { lines } = parseLinks(links);
  const single = lines.length <= 1;

  async function submit(e?: React.FormEvent) {
    e?.preventDefault();
    const { lines, bad } = parseLinks(links);
    if (lines.length === 0) return setError(t("errEmpty"));
    if (bad) return setError(`${t("errInvalid")} ${bad}`);
    if (single && sha.trim() && !SHA.test(sha.trim()))
      return setError(t("errSha"));
    setBusy(true);
    try {
      await bridge.add({
        urls: lines,
        dir,
        connections,
        name: single ? name.trim() || undefined : undefined,
        sha256: single ? sha.trim() || undefined : undefined,
      });
      onOpenChange(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function pick() {
    const picked = await bridge.pickDir(dir);
    if (picked) setDir(picked);
  }

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="veil" />
        <Dialog.Content
          className="sheet"
          onOpenAutoFocus={(e) => {
            e.preventDefault();
            area.current?.focus();
          }}
        >
          <Dialog.Title className="sheet-title">
            {t("dialogTitle")}
          </Dialog.Title>
          <form onSubmit={submit} className="sheet-form">
            <label className="field">
              <span className="field-label">{t("dialogLinks")}</span>
              <textarea
                ref={area}
                className="input input--links"
                value={links}
                spellCheck={false}
                placeholder="https://releases.ubuntu.com/24.04/ubuntu-24.04.1-desktop-amd64.iso"
                onChange={(e) => {
                  setLinks(e.target.value);
                  setError(null);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) submit();
                }}
              />
              <Dialog.Description className="field-hint">
                {t("dialogLinksHint")}
              </Dialog.Description>
            </label>

            <div className="field">
              <span className="field-label">{t("dialogFolder")}</span>
              <div className="folder">
                <span className="folder-path" title={dir}>
                  {dir}
                </span>
                <button type="button" className="btn btn--quiet" onClick={pick}>
                  {t("dialogChange")}
                </button>
              </div>
            </div>

            <details className="advanced">
              <summary>{t("dialogAdvanced")}</summary>
              <div className="advanced-grid">
                <label className="field">
                  <span className="field-label">{t("dialogConnections")}</span>
                  <input
                    className="input input--num"
                    type="number"
                    min={1}
                    max={32}
                    value={connections}
                    onChange={(e) =>
                      setConnections(
                        Math.min(32, Math.max(1, Number(e.target.value) || 1)),
                      )
                    }
                  />
                </label>
                {single && (
                  <label className="field">
                    <span className="field-label">{t("dialogName")}</span>
                    <input
                      className="input"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                    />
                    <span className="field-hint">{t("dialogNameHint")}</span>
                  </label>
                )}
                {single && (
                  <label className="field field--wide">
                    <span className="field-label">{t("dialogSha")}</span>
                    <input
                      className="input input--mono"
                      value={sha}
                      spellCheck={false}
                      onChange={(e) => {
                        setSha(e.target.value);
                        setError(null);
                      }}
                    />
                    <span className="field-hint">{t("dialogShaHint")}</span>
                  </label>
                )}
              </div>
            </details>

            {error && (
              <p className="form-error" role="alert">
                {error}
              </p>
            )}

            <div className="sheet-actions">
              <Dialog.Close asChild>
                <button type="button" className="btn btn--quiet">
                  {t("dialogCancel")}
                </button>
              </Dialog.Close>
              <button
                type="submit"
                className="btn btn--primary"
                disabled={busy}
              >
                {t("dialogSubmit")}
                {lines.length > 1 ? ` (${lines.length})` : ""}
              </button>
            </div>
          </form>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
