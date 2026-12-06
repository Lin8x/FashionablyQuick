import { t } from "./i18n";
// Settings → Sync & devices: connect to a relay server, see paired devices, add or remove them,
// and settle conflicts.
import { useEffect, useState } from "react";
import { RefreshCw, Smartphone, Trash2 } from "lucide-react";
import { call } from "./core/client";
import { addDevice, defaultServer, disablePush, disconnect, enablePush, onSync, pushSupported, register, removeDevice, syncNow, syncState } from "./sync";

export function SyncSettings({ notify, onChanged }: { notify: (s: string) => void; onChanged: () => Promise<void> }) {
  const [state, setState] = useState(syncState);
  const [server, setServer] = useState(() => syncState().server || defaultServer()),
    [invite, setInvite] = useState(""),
    [code, setCode] = useState(""),
    [deviceName, setDeviceName] = useState(""),
    [busy, setBusy] = useState(false);
  const [identity, setIdentity] = useState<any>(null),
    [devices, setDevices] = useState<any[]>([]),
    [conflicts, setConflicts] = useState<any[]>([]),
    [items, setItems] = useState<any[]>([]);
  const refresh = async () => {
    setIdentity(await call("identity"));
    setDevices(await call("devices"));
    setConflicts(await call("conflicts"));
    setItems(await call("items"));
  };
  useEffect(() => {
    refresh();
    return onSync((s) => (setState(s), refresh()));
  }, []);
  const act = async (f: () => Promise<void>, done?: string) => {
    setBusy(true);
    try {
      await f();
      if (done) notify(done);
      await refresh();
      await onChanged();
    } catch (e) {
      notify((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const nameOf = (kind: string, id: string) => (kind === "item" ? items.find((i) => i.id === id)?.name : null) || `${kind} ${id.slice(0, 8)}`;
  const show = (v: unknown) => (typeof v === "string" ? v : JSON.stringify(v));
  return (
    <div>
      <section className="settings-card">
        <h2>{t("settings-sync-sync")}</h2>
        {state.enabled ? (
          <>
            <p className="muted">
              {t("settings-sync-syncing-through-server", { server: state.server })}</p>
            <p className="hint" aria-live="polite">
              {state.lastError ? t("settings-sync-last-attempt-failed-x", { lastError: state.lastError }) : state.lastSync ? t("settings-sync-last-synced-x", { value: new Date(state.lastSync).toLocaleString() }) : t("settings-sync-not-synced-yet")}
            </p>
            <div className="button-row">
              <button className="button primary" disabled={busy} onClick={() => act(() => syncNow(), t("sync-synced"))}>
                <RefreshCw size={16} /> {" "}{t("settings-sync-sync-now")}</button>
              <button className="text-button" onClick={() => (disconnect(), setState(syncState()))}>
                {t("settings-sync-stop-syncing-on-this-device")}</button>
            </div>
          </>
        ) : (
          <form onSubmit={(e) => (e.preventDefault(), act(() => register(server, invite.trim()), t("sync-registered")))}>
            <p className="muted">{t("settings-sync-sync-keeps-your-devices-up")}</p>
            <label>
              {t("start-server-address")}<input type="url" required placeholder={t("sync-server-placeholder")} value={server} onChange={(e) => setServer(e.target.value)} />
            </label>
            <label>
              {t("settings-sync-invite-code-from-the-server")}<input required autoComplete="off" value={invite} onChange={(e) => setInvite(e.target.value)} />
            </label>
            <button className="button primary" disabled={busy}>
              {t("settings-sync-connect")}</button>
          </form>
        )}
      </section>

      {state.enabled && (
        <section className="settings-card">
          <h2>{t("push-title")}</h2>
          <p className="muted">{t("push-help")}</p>
          {pushSupported() ? (
            <label className="check">
              <input
                type="checkbox"
                checked={!!state.push}
                disabled={busy}
                onChange={(e) => (e.target.checked ? act(() => enablePush(), t("push-on")) : act(() => disablePush(), t("push-off")))}
              />{" "}
              {t("push-toggle")}
            </label>
          ) : (
            <p className="hint">{t("push-unsupported")}</p>
          )}
        </section>
      )}

      <section className="settings-card">
        <h2>{t("settings-sync-devices")}</h2>
        {identity && (
          <p className="hint">
            {t("start-this-device-s-fingerprint")}{" "}<code>{identity.fingerprint}</code>
          </p>
        )}
        <ul className="plain-list">
          {devices.map((d) => (
            <li key={d.id}>
              <span>
                <Smartphone size={15} /> <strong>{d.name || t("settings-sync-device")}</strong> {d.id === identity?.device ? t("settings-sync-this-device") : ""} {d.revoked ? t("settings-sync-removed") : ""}
                <br />
                <code className="muted">{d.fingerprint}</code>
              </span>
              {!d.revoked && d.id !== identity?.device && (
                <button
                  className="icon-button"
                  aria-label={t("backups-remove-x", { name: d.name })}
                  onClick={() =>
                    confirm(t("settings-sync-remove-x-it-won-t", { name: d.name })) &&
                    act(() => removeDevice(d.id), t("sync-device-removed"))
                  }
                >
                  <Trash2 size={15} />
                </button>
              )}
            </li>
          ))}
        </ul>
        {state.enabled && (
          <form onSubmit={(e) => (e.preventDefault(), act(async () => (await addDevice(code, deviceName.trim() || t("sync-new-device")), setCode(""), setDeviceName("")), t("sync-invitation-sent")))}>
            <h3>{t("settings-sync-add-a-device")}</h3>
            <p className="hint">{t("settings-sync-on-the-new-device-open")}</p>
            <label>
              {t("settings-sync-pairing-code")}<textarea required rows={4} value={code} onChange={(e) => setCode(e.target.value)} />
            </label>
            <label>
              {t("settings-sync-name-for-it")}<input maxLength={80} value={deviceName} onChange={(e) => setDeviceName(e.target.value)} />
            </label>
            <button className="button secondary" disabled={busy}>
              {t("settings-sync-invite-device")}</button>
          </form>
        )}
      </section>

      <section className="settings-card">
        <h2>{t("settings-sync-conflicts")}</h2>
        {conflicts.length === 0 ? (
          <p className="muted">{t("settings-sync-nothing-to-settle-when-two")}</p>
        ) : (
          <ul className="plain-list conflicts">
            {conflicts.map((c, n) =>
              c.type === "field" ? (
                <li key={n}>
                  <span>
                    {t("settings-sync-field-conflict", { record: nameOf(c.kind, c.record), field: c.field, current: show(c.current), other: show(c.other) })}
                  </span>
                  <span className="button-row">
                    <button className="text-button" onClick={() => act(() => call("setField", c.kind, c.record, c.field, new TextEncoder().encode(JSON.stringify(c.current))))}>
                      {t("settings-sync-keep-current")}</button>
                    <button className="text-button" onClick={() => act(() => call("setField", c.kind, c.record, c.field, new TextEncoder().encode(JSON.stringify(c.other))))}>
                      {t("settings-sync-use-the-other")}</button>
                  </span>
                </li>
              ) : (
                <li key={n}>
                  <span>
                    {t("settings-sync-edited-after-delete", { record: nameOf(c.kind, c.record) })}</span>
                  <span className="button-row">
                    <button className="text-button" onClick={() => act(() => call("restore", c.kind, c.record))}>
                      {t("settings-sync-restore-it")}</button>
                    <button className="text-button" onClick={() => act(() => call("delete", c.kind, c.record))}>
                      {t("settings-sync-keep-it-deleted")}</button>
                  </span>
                </li>
              ),
            )}
          </ul>
        )}
      </section>
    </div>
  );
}
