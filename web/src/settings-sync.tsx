// Settings → Sync & devices: connect to a relay server, see paired devices, add or remove them,
// and settle conflicts.
import { useEffect, useState } from "react";
import { RefreshCw, Smartphone, Trash2 } from "lucide-react";
import { call } from "./core/client";
import { addDevice, disconnect, onSync, register, removeDevice, syncNow, syncState } from "./sync";

export function SyncSettings({ notify, onChanged }: { notify: (s: string) => void; onChanged: () => Promise<void> }) {
  const [state, setState] = useState(syncState);
  const [server, setServer] = useState(() => syncState().server || location.origin),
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
        <h2>Sync</h2>
        {state.enabled ? (
          <>
            <p className="muted">
              Syncing through <code>{state.server}</code>. The server stores only encrypted data; its operator can't see your closet.
            </p>
            <p className="hint" aria-live="polite">
              {state.lastError ? `Last attempt failed: ${state.lastError}` : state.lastSync ? `Last synced ${new Date(state.lastSync).toLocaleString()}.` : "Not synced yet."}
            </p>
            <div className="button-row">
              <button className="button primary" disabled={busy} onClick={() => act(() => syncNow(), "Synced.")}>
                <RefreshCw size={16} /> Sync now
              </button>
              <button className="text-button" onClick={() => (disconnect(), setState(syncState()))}>
                Stop syncing on this device
              </button>
            </div>
          </>
        ) : (
          <form onSubmit={(e) => (e.preventDefault(), act(() => register(server, invite.trim()), "This closet is now on the server."))}>
            <p className="muted">Sync keeps your devices up to date through a FashionablyQuick server (yours, or one you were invited to). Everything is encrypted on this device first.</p>
            <label>
              Server address
              <input type="url" required value={server} onChange={(e) => setServer(e.target.value)} />
            </label>
            <label>
              Invite code from the server's operator
              <input required autoComplete="off" value={invite} onChange={(e) => setInvite(e.target.value)} />
            </label>
            <button className="button primary" disabled={busy}>
              Connect
            </button>
          </form>
        )}
      </section>

      <section className="settings-card">
        <h2>Devices</h2>
        {identity && (
          <p className="hint">
            This device's fingerprint: <code>{identity.fingerprint}</code>
          </p>
        )}
        <ul className="plain-list">
          {devices.map((d) => (
            <li key={d.id}>
              <span>
                <Smartphone size={15} /> <strong>{d.name || "Device"}</strong> {d.id === identity?.device ? "(this device)" : ""} {d.revoked ? "· removed" : ""}
                <br />
                <code className="muted">{d.fingerprint}</code>
              </span>
              {!d.revoked && d.id !== identity?.device && (
                <button
                  className="icon-button"
                  aria-label={"Remove " + d.name}
                  onClick={() =>
                    confirm(`Remove ${d.name}? It won't receive anything new, and the closet's key is replaced.`) &&
                    act(() => removeDevice(d.id), "Device removed and key replaced.")
                  }
                >
                  <Trash2 size={15} />
                </button>
              )}
            </li>
          ))}
        </ul>
        {state.enabled && (
          <form onSubmit={(e) => (e.preventDefault(), act(async () => (await addDevice(code, deviceName.trim() || "New device"), setCode(""), setDeviceName("")), "Invitation sent. Compare fingerprints on the new device."))}>
            <h3>Add a device</h3>
            <p className="hint">On the new device, open FashionablyQuick, choose "Add this device to my closet", and paste its pairing code here.</p>
            <label>
              Pairing code
              <textarea required rows={4} value={code} onChange={(e) => setCode(e.target.value)} />
            </label>
            <label>
              Name for it
              <input maxLength={80} value={deviceName} onChange={(e) => setDeviceName(e.target.value)} />
            </label>
            <button className="button secondary" disabled={busy}>
              Invite device
            </button>
          </form>
        )}
      </section>

      <section className="settings-card">
        <h2>Conflicts</h2>
        {conflicts.length === 0 ? (
          <p className="muted">Nothing to settle. When two devices change the same thing while apart, the newer change is used and the other shows up here.</p>
        ) : (
          <ul className="plain-list conflicts">
            {conflicts.map((c, n) =>
              c.type === "field" ? (
                <li key={n}>
                  <span>
                    <strong>{nameOf(c.kind, c.record)}</strong>: {c.field} is <q>{show(c.current)}</q>; another device set <q>{show(c.other)}</q>.
                  </span>
                  <span className="button-row">
                    <button className="text-button" onClick={() => act(() => call("setField", c.kind, c.record, c.field, new TextEncoder().encode(JSON.stringify(c.current))))}>
                      Keep current
                    </button>
                    <button className="text-button" onClick={() => act(() => call("setField", c.kind, c.record, c.field, new TextEncoder().encode(JSON.stringify(c.other))))}>
                      Use the other
                    </button>
                  </span>
                </li>
              ) : (
                <li key={n}>
                  <span>
                    <strong>{nameOf(c.kind, c.record)}</strong> was changed on another device after it was deleted.
                  </span>
                  <span className="button-row">
                    <button className="text-button" onClick={() => act(() => call("restore", c.kind, c.record))}>
                      Restore it
                    </button>
                    <button className="text-button" onClick={() => act(() => call("delete", c.kind, c.record))}>
                      Keep it deleted
                    </button>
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
