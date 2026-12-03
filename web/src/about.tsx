// Settings → About: versions, updates and diagnostics.
import { useEffect, useState } from "react";
import { Copy, RefreshCw } from "lucide-react";
import { core } from "./core/client";
import { applyUpdate, checkForUpdate, onUpdate } from "./updates";
import { syncState } from "./sync";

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
      <h2>About and updates</h2>
      <dl className="facts">
        <dt>App</dt>
        <dd>
          {__APP_VERSION__} {build && <span className="muted">(build {build})</span>}
        </dd>
        <dt>Core</dt>
        <dd>{coreVersion || "…"}</dd>
        <dt>Sync server</dt>
        <dd>{server ?? "Not connected"}</dd>
        <dt>Storage used here</dt>
        <dd>
          {storage.usage !== undefined ? `${(storage.usage / 1048576).toFixed(1)} MB` : "Unknown"}
          {storage.persisted === false && " · the browser may clear it under storage pressure"}
        </dd>
      </dl>
      {storage.persisted === false && (
        <button className="button secondary" onClick={async () => setStorage({ ...storage, persisted: await navigator.storage.persist() })}>
          Ask the browser to keep this closet's storage
        </button>
      )}
      <div className="button-row">
        {waiting ? (
          <button className="button primary" onClick={applyUpdate}>
            Update ready: reload now
          </button>
        ) : (
          <button
            className="button secondary"
            disabled={checking}
            onClick={async () => {
              setChecking(true);
              const found = await checkForUpdate().catch(() => false);
              setChecking(false);
              notify(found ? "An update is downloading." : "You have the latest version.");
            }}
          >
            <RefreshCw size={16} /> {checking ? "Checking…" : "Check for updates"}
          </button>
        )}
        <button
          className="button secondary"
          onClick={async () => {
            await navigator.clipboard.writeText(diagnostics());
            notify("Diagnostics copied. They contain versions and settings, never your closet.");
          }}
        >
          <Copy size={16} /> Copy diagnostics
        </button>
      </div>
      <p className="hint">Updates come from the server this app was opened from. No usage data is collected.</p>
      <p className="hint">FashionablyQuick is open source under the Apache-2.0 license.</p>
    </section>
  );
}
