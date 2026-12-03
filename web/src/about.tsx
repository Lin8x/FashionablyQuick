import { t } from "./i18n";
// Settings → About: versions, updates and diagnostics.
import { useEffect, useState } from "react";
import { Copy, RefreshCw } from "lucide-react";
import { core } from "./core/client";
import { applyUpdate, checkForUpdate, onUpdate } from "./updates";
import { syncState } from "./sync";
import { native } from "./core/client";
import { NativeUpdates } from "./native-updates";

declare const __APP_VERSION__: string;

export function About({ notify }: { notify: (s: string) => void }) {
  const [coreVersion, setCoreVersion] = useState(""),
    [build, setBuild] = useState(""),
    [server, setServer] = useState<string | null>(null),
    [waiting, setWaiting] = useState(false),
    [checking, setChecking] = useState(false),
    [storage, setStorage] = useState<{ usage?: number; quota?: number; persisted?: boolean }>({});
  useEffect(() => {
    core<string>("version").then(setCoreVersion);
    fetch("/version.json", { cache: "no-store" })
      .then((r) => r.json())
      .then((v) => setBuild(v.build))
      .catch(() => {});
    const s = syncState();
    if (s.server)
      fetch(s.server.replace(/\/$/, "") + "/v1/info", { credentials: "omit" })
        .then((r) => r.json())
        .then((i) => setServer(i.version))
        .catch(() => setServer(null));
    navigator.storage?.estimate?.().then(async (e) => setStorage({ usage: e.usage, quota: e.quota, persisted: await navigator.storage.persisted?.() }));
    return onUpdate(setWaiting);
  }, []);
  const diagnostics = () =>
    JSON.stringify(
      {
        app: __APP_VERSION__,
        build,
        core: coreVersion,
        server: server ?? "not connected",
        sync: (({ enabled, lastSync, lastError }) => ({ enabled, lastSync, lastError }))(syncState()),
        storage,
        serviceWorker: !!navigator.serviceWorker?.controller,
        userAgent: navigator.userAgent,
        online: navigator.onLine,
        language: navigator.language,
      },
      null,
      2,
    );
  return (
    <section className="settings-card">
      <h2>{t("about-about-and-updates")}</h2>
      <dl className="facts">
        <dt>{t("about-app")}</dt>
        <dd>
          {__APP_VERSION__} {build && <span className="muted">{t("about-build-x", { build })}</span>}
        </dd>
        <dt>{t("about-core")}</dt>
        <dd>{coreVersion || "…"}</dd>
        <dt>{t("about-sync-server")}</dt>
        <dd>{server ?? t("about-not-connected")}</dd>
        <dt>{t("about-storage-used-here")}</dt>
        <dd>
          {storage.usage !== undefined ? t("about-x-mb", { value: (storage.usage / 1048576).toFixed(1) }) : t("about-unknown")}
          {storage.persisted === false && t("about-the-browser-may-clear-it")}
        </dd>
      </dl>
      {storage.persisted === false && (
        <button className="button secondary" onClick={async () => setStorage({ ...storage, persisted: await navigator.storage.persist() })}>
          {t("about-ask-the-browser-to-keep")}</button>
      )}
      {native && <NativeUpdates notify={notify} />}
      <div className="button-row">
        {native ? null : waiting ? (
          <button className="button primary" onClick={applyUpdate}>
            {t("about-update-ready-reload-now")}</button>
        ) : (
          <button
            className="button secondary"
            disabled={checking}
            onClick={async () => {
              setChecking(true);
              const found = await checkForUpdate().catch(() => false);
              setChecking(false);
              notify(found ? t("about-an-update-is-downloading") : t("about-you-have-the-latest-version"));
            }}
          >
            <RefreshCw size={16} /> {checking ? t("about-checking") : t("about-check-for-updates")}
          </button>
        )}
        <button
          className="button secondary"
          onClick={async () => {
            await navigator.clipboard.writeText(diagnostics());
            notify(t("about-diagnostics-copied-they-contain-versions"));
          }}
        >
          <Copy size={16} /> {" "}{t("about-copy-diagnostics")}</button>
      </div>
      {!native && <p className="hint">{t("about-updates-come-from-the-server")}</p>}
      <p className="hint">{t("about-fashionablyquick-is-open-source-under")}</p>
    </section>
  );
}
