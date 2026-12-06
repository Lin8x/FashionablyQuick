// "Keep your closet safe": a short card on Today and Closet that says whether this closet syncs
// with other devices and when it was last backed up, with the next step one tap away. It
// disappears once both are set up (or until the person dismisses it for a while).
import { useEffect, useState } from "react";
import { CloudOff, RefreshCw, ShieldCheck, X } from "lucide-react";
import { t } from "./i18n";
import { onSync, syncState } from "./sync";
import { runScheduledBackup, schedule } from "./backups";

const DISMISSED = "fashionablyquick.safetyDismissed";
const WEEK = 7 * 864e5;

export function SafetyCard({ openSettings }: { openSettings: (tab: string) => void }) {
  const [sync, setSync] = useState(syncState);
  const [last, setLast] = useState(() => schedule().last);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const [hidden, setHidden] = useState(() => Date.now() - Number(localStorage.getItem(DISMISSED) || 0) < WEEK);
  useEffect(() => onSync(setSync), []);
  const backedUp = !!last && Date.now() - Date.parse(last) < 8 * 864e5;
  if (hidden || (sync.enabled && backedUp)) return null;
  return (
    <section className="safety-card" aria-labelledby="safety-title">
      <span className="safety-icon" aria-hidden="true">
        {sync.enabled ? <ShieldCheck size={22} /> : <CloudOff size={22} />}
      </span>
      <div className="safety-text">
        <h2 id="safety-title">{t("safety-title")}</h2>
        <p>
          {sync.enabled ? t("safety-syncing", { server: sync.server.replace(/^https?:\/\//, "") }) : t("safety-only-here")}{" "}
          {last ? t("safety-last-backup", { date: new Date(last).toLocaleDateString() }) : t("safety-no-backup")}
        </p>
        {note && <p role="status">{note}</p>}
        <div className="button-row">
          {!sync.enabled && (
            <button className="button primary" onClick={() => openSettings("sync")}>
              {t("safety-set-up-sync")}
            </button>
          )}
          {!backedUp && (
            <button
              className="button secondary"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  setNote((await runScheduledBackup(true)) || "");
                  setLast(schedule().last);
                } catch (e) {
                  setNote((e as Error).message);
                } finally {
                  setBusy(false);
                }
              }}
            >
              <RefreshCw size={16} /> {busy ? t("safety-backing-up") : t("safety-back-up-now")}
            </button>
          )}
          <button className="text-button" onClick={() => openSettings("backups")}>
            {t("safety-backup-settings")}
          </button>
        </div>
      </div>
      <button
        className="icon-button safety-dismiss"
        aria-label={t("safety-dismiss")}
        onClick={() => {
          localStorage.setItem(DISMISSED, String(Date.now()));
          setHidden(true);
        }}
      >
        <X size={18} />
      </button>
    </section>
  );
}
