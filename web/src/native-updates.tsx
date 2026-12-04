// Settings → About in the native apps: how this copy updates, and checking a download against
// the official release key.
import { useEffect, useState } from "react";
import { Copy, Download, RefreshCw, ShieldCheck } from "lucide-react";
import { t } from "./i18n";
import { checkNative, installInfo, installNative, openApp, releaseFingerprint, saveUpdatePrefs, updatePrefs, type Available, type Install } from "./native";

export function NativeUpdates({ notify }: { notify: (s: string) => void }) {
  const [install, setInstall] = useState<Install | null>(null),
    [prefs, setPrefs] = useState(updatePrefs),
    [found, setFound] = useState<Available | null | undefined>(undefined),
    [busy, setBusy] = useState(false),
    [fingerprint, setFingerprint] = useState("");
  useEffect(() => {
    installInfo().then(setInstall);
    releaseFingerprint().then(setFingerprint);
  }, []);
  const set = (p: Partial<typeof prefs>) => (saveUpdatePrefs(p), setPrefs(updatePrefs()));
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      notify(String((e as Error).message ?? e));
    } finally {
      setBusy(false);
    }
  };
  if (!install) return null;
  return (
    <>
      <h3>{t("native-updates")}</h3>
      <p className="muted">{t("native-installed-as", { kind: install.kind })}</p>
      {install.command ? (
        <>
          <p>{t("native-update-with-package-manager")}</p>
          <pre className="copy-command" tabIndex={0}>
            {install.command}
          </pre>
          <button className="button secondary" onClick={() => navigator.clipboard.writeText(install.command!).then(() => notify(t("copied")))}>
            <Copy size={16} /> {t("action-copy")}
          </button>
        </>
      ) : null}
      {install.handOff && (
        <>
          <p>{install.kind === "fdroid" ? t("native-updated-by-fdroid") : t("native-updated-by-obtainium")}</p>
          <button className="button secondary" onClick={() => run(() => openApp(install.handOff!) as Promise<void>)}>
            {install.kind === "fdroid" ? t("native-open-fdroid") : t("native-open-obtainium")}
          </button>
        </>
      )}
      <label>
        {t("native-channel")}
        <select value={prefs.channel} onChange={(e) => set({ channel: e.target.value as "stable" | "beta" })}>
          <option value="stable">{t("native-channel-stable")}</option>
          <option value="beta">{t("native-channel-beta")}</option>
        </select>
      </label>
      <label className="check">
        <input type="checkbox" checked={prefs.auto === "notify"} onChange={(e) => set({ auto: e.target.checked ? "notify" : "off" })} /> {t("native-check-daily")}
      </label>
      <div className="button-row">
        <button className="button secondary" disabled={busy} onClick={() => run(async () => setFound(await checkNative()))}>
          <RefreshCw size={16} /> {t("about-check-for-updates")}
        </button>
        {found && install.selfUpdate && (
          <button
            className="button primary"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const r = await installNative(found.version);
                notify(r === "restart" ? t("native-installed-restart") : r === "installing" ? t("native-installer-opened") : t("native-downloaded", { path: r }));
              })
            }
          >
            <Download size={16} /> {t("native-install-version", { version: found.version })}
          </button>
        )}
      </div>
      {found === null && <p className="hint">{t("about-you-have-the-latest-version")}</p>}
      {found && (
        <p className="hint">
          {t("native-available", { version: found.version })}{" "}
          <a href={found.url} target="_blank" rel="noreferrer">
            {t("native-release-notes")}
          </a>
        </p>
      )}
      <p className="hint">{t("native-update-safety")}</p>

      <h3>
        <ShieldCheck size={16} /> {t("native-verify-title")}
      </h3>
      <p className="muted">{t("native-verify-help")}</p>
      {fingerprint ? <code className="fingerprint">{fingerprint}</code> : <p className="inline-notice">{t("native-verify-no-key")}</p>}
      <pre className="copy-command" tabIndex={0}>
        {"gpg --verify SHA256SUMS.asc SHA256SUMS\nsha256sum --check --ignore-missing SHA256SUMS"}
      </pre>
    </>
  );
}
