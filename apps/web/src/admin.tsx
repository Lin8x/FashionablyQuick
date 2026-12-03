import { useEffect, useState } from "react";
import { api } from "./api";
import { AccountPicker } from "./accounts";
export function AdminPanel({ section }: { section: "create" | "sharing" }) {
  const [users, setUsers] = useState<any[]>([]),
    [items, setItems] = useState<any[]>([]),
    [outfits, setOutfits] = useState<any[]>([]),
    [grants, setGrants] = useState<any[]>([]);
  const [username, setUsername] = useState(""),
    [name, setName] = useState(""),
    [password, setPassword] = useState("");
  const [owner, setOwner] = useState(""),
    [viewer, setViewer] = useState(""),
    [kind, setKind] = useState("item"),
    [all, setAll] = useState(false),
    [ids, setIds] = useState<string[]>([]);
  const [query, setQuery] = useState(""),
    [message, setMessage] = useState(""),
    [busy, setBusy] = useState(false),
    [ready, setReady] = useState(false);
  const load = async () => {
    setReady(false);
    const [u, g, o] = await Promise.all([
      api("/users"),
      api("/sharing"),
      api("/outfits"),
    ]);
    let collection: any[] = [],
      cursor = null;
    do {
      const r = await api(
        "/items?limit=100" + (cursor ? "&cursor=" + cursor : ""),
      );
      collection.push(...r.data);
      cursor = r.meta.nextCursor;
    } while (cursor);
    setUsers(u.data);
    setGrants(g.data);
    setOutfits(o.data);
    setItems(collection);
    setReady(true);
  };
  useEffect(() => {
    if (section === "sharing") load().catch((e) => setMessage(e.message));
  }, [section]);
  useEffect(() => {
    const selected = grants.filter(
      (g) => g.ownerId === owner && g.viewerId === viewer && g.kind === kind,
    );
    setAll(selected.some((g) => g.resourceId === "*"));
    setIds(
      selected.filter((g) => g.resourceId !== "*").map((g) => g.resourceId),
    );
  }, [owner, viewer, kind, grants]);
  return (
    <section className="settings-card">
      {section === "create" ? (
        <>
          <h2>Add user</h2>
          <p className="hint">
            Create a personal closet. The user can enroll their own
            authenticator after signing in.
          </p>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              setBusy(true);
              setMessage("");
              try {
                await api("/users", {
                  method: "POST",
                  body: JSON.stringify({ username, name, password }),
                });
                setUsername("");
                setName("");
                setPassword("");
                setMessage("User created. Find them in Users & devices.");
              } catch (e) {
                setMessage((e as Error).message);
              } finally {
                setBusy(false);
              }
            }}
          >
            <label>
              Display name (optional)
              <input
                value={name}
                onChange={(e) => setName(e.target.value)}
                maxLength={80}
              />
            </label>
            <label>
              Username
              <input
                required
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                minLength={3}
                maxLength={32}
                autoComplete="off"
              />
            </label>
            <label>
              Initial password
              <input
                type="password"
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                minLength={6}
                maxLength={200}
                autoComplete="new-password"
              />
            </label>
            <button className="button primary" disabled={busy}>
              {busy ? "Creating…" : "Create user"}
            </button>
          </form>
        </>
      ) : (
        <>
          <h2>Sharing</h2>
          <p className="muted">
            Read-only closet access. Management access is configured separately.
            Shared outfits also expose their referenced items and photos.
          </p>
          {!ready && <p role="status">Loading accounts and sharing…</p>}
          <div className="two-col">
            <AccountPicker
              users={users}
              value={owner}
              onChange={(id) => {
                setOwner(id);
                if (id === viewer) setViewer("");
              }}
              label="Owner"
              optional
            />
            <AccountPicker
              users={users.filter((u) => u.id !== owner)}
              value={viewer}
              onChange={setViewer}
              label="Viewer"
              optional
            />
          </div>
          <label>
            Records
            <select
              value={kind}
              onChange={(e) => {
                setKind(e.target.value);
                setQuery("");
              }}
            >
              <option value="item">Clothing & cosmetics</option>
              <option value="outfit">Outfits</option>
            </select>
          </label>
          {owner && viewer ? (
            <>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={all}
                  onChange={(e) => setAll(e.target.checked)}
                />
                All records, including future additions
              </label>
              {!all && (
                <>
                  <label>
                    Find records
                    <input
                      type="search"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder="Search names"
                    />
                  </label>
                  <p className="hint">
                    {ids.length} selected. Filtering preserves selections. Save
                    an empty selection to revoke access.
                  </p>
                  <div className="selection-list">
                    {(kind === "item" ? items : outfits)
                      .filter(
                        (r) =>
                          r.ownerId === owner &&
                          r.name.toLowerCase().includes(query.toLowerCase()),
                      )
                      .map((r) => (
                        <label className="check-label" key={r.id}>
                          <input
                            type="checkbox"
                            checked={ids.includes(r.id)}
                            onChange={(e) =>
                              setIds(
                                e.target.checked
                                  ? [...ids, r.id]
                                  : ids.filter((id) => id !== r.id),
                              )
                            }
                          />
                          {r.name}
                        </label>
                      ))}
                  </div>
                </>
              )}
              <button
                className="button primary"
                disabled={!ready || busy}
                onClick={async () => {
                  setBusy(true);
                  try {
                    await api("/sharing", {
                      method: "PUT",
                      body: JSON.stringify({
                        ownerId: owner,
                        viewerId: viewer,
                        kind,
                        resourceIds: all ? ["*"] : ids,
                      }),
                    });
                    await load();
                    setMessage("Sharing updated.");
                  } catch (e) {
                    setMessage((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                Save sharing
              </button>
            </>
          ) : (
            <p className="hint">Choose an owner and viewer to edit sharing.</p>
          )}
        </>
      )}
      {message && (
        <p role="status" className="hint">
          {message}
        </p>
      )}
    </section>
  );
}
export function PasswordChange() {
  const [current, setCurrent] = useState(""),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [message, setMessage] = useState("");
  return (
    <section className="settings-card">
      <h2>Change my password</h2>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          try {
            await api("/auth/password", {
              method: "POST",
              body: JSON.stringify({
                currentPassword: current,
                password,
                code,
              }),
            });
            location.reload();
          } catch (e) {
            setMessage((e as Error).message);
          }
        }}
      >
        <label>
          Current password
          <input
            required
            type="password"
            value={current}
            onChange={(e) => setCurrent(e.target.value)}
            autoComplete="current-password"
          />
        </label>
        <label>
          New password
          <input
            required
            type="password"
            minLength={6}
            maxLength={200}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="new-password"
          />
        </label>
        <label>
          Authenticator or recovery code (if enabled)
          <input
            value={code}
            onChange={(e) => setCode(e.target.value)}
            maxLength={40}
          />
        </label>
        <button className="button primary">Change password and sign out</button>
      </form>
      {message && (
        <p role="alert" className="error">
          {message}
        </p>
      )}
    </section>
  );
}
