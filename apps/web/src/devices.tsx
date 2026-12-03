import { useEffect, useState } from "react";
import { api } from "./api";
import { AccountPicker } from "./accounts";
export function DeviceManagement({
  ownOnly = false,
  mode = "security",
}: {
  ownOnly?: boolean;
  mode?: "security" | "delegation";
}) {
  const [users, setUsers] = useState<any[]>([]),
    [target, setTarget] = useState(""),
    [devices, setDevices] = useState<any[]>([]),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [message, setMessage] = useState(""),
    [actor, setActor] = useState<any>(null),
    [reset, setReset] = useState(""),
    [managerQuery, setManagerQuery] = useState(""),
    [loading, setLoading] = useState(true);
  const load = async () => {
    const r = await api("/managed-users");
    const self = (await api("/auth/security")).data;
    const list = r.data.filter((u: any) =>
      ownOnly ? u.id === self.id : u.id !== self.id,
    );
    setUsers(list);
    return list;
  };
  useEffect(() => {
    load()
      .then((u) => setTarget(u[0]?.id || ""))
      .catch((e) => setMessage(e.message))
      .finally(() => setLoading(false));
    api("/auth/security")
      .then((r) => setActor(r.data))
      .catch((e) => setMessage(e.message));
  }, []);
  useEffect(() => {
    let current = true;
    setDevices([]);
    if (target && mode === "security")
      api("/users/" + target + "/devices")
        .then((r) => {
          if (current) setDevices(r.data);
        })
        .catch((e) => {
          if (current) setMessage(e.message);
        });
    return () => {
      current = false;
    };
  }, [target, mode]);
  const selected = users.find((u) => u.id === target);
  if (!users.length)
    return (
      <section className="settings-card">
        <h2>{ownOnly ? "My devices" : "Managed accounts"}</h2>
        <p className="muted">
          {loading
            ? "Loading accounts…"
            : message || "No accounts are currently assigned to this view."}
        </p>
      </section>
    );
  return (
    <section className="settings-card">
      <h2>
        {ownOnly
          ? "My devices"
          : mode === "delegation"
            ? "Management access"
            : "Users & devices"}
      </h2>
      {!users.length && (
        <p className="hint">No other accounts are assigned to you.</p>
      )}
      {!ownOnly && (
        <AccountPicker
          users={users}
          value={target}
          label={
            mode === "delegation"
              ? "User receiving management help"
              : "Account you manage"
          }
          onChange={(id) => {
            setTarget(id);
            setReset("");
            setPassword("");
            setCode("");
            setMessage("");
          }}
        />
      )}
      <h3>
        {selected?.name} <span className="muted">@{selected?.username}</span>
      </h3>
      {mode === "security" && (
        <>
          <p className="hint">
            Authenticator:{" "}
            {selected?.authenticatorEnabled ? "enabled" : "not enabled"}.
            Registered devices below are signed-in browser sessions, not
            hardware fingerprints.
          </p>
          {devices.map((d) => (
            <div key={d.id} className="button-row device-row">
              <span>
                {d.name}
                {d.current ? " · this device" : ""}
                <small>{new Date(d.createdAt).toLocaleDateString()}</small>
              </span>
              <button
                className="button danger"
                onClick={async () => {
                  if (!confirm("Sign out this device?")) return;
                  try {
                    const r = await api(
                      "/users/" + target + "/devices/" + d.id,
                      {
                        method: "DELETE",
                      },
                    );
                    if (r.data.current) location.reload();
                    else setDevices(devices.filter((v) => v.id !== d.id));
                  } catch (e) {
                    setMessage((e as Error).message);
                  }
                }}
              >
                Remove device
              </button>
            </div>
          ))}
          <label>
            Your current password
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="current-password"
            />
          </label>
          <label>
            Your authenticator / recovery code (if enabled)
            <input
              value={code}
              onChange={(e) => setCode(e.target.value)}
              maxLength={40}
            />
          </label>
          {selected?.authenticatorEnabled && (
            <>
              <button
                className="button danger"
                disabled={!password}
                onClick={async () => {
                  if (
                    !confirm(
                      "Remove this account’s authenticator and sign out all its devices?",
                    )
                  )
                    return;
                  try {
                    const r = await api(
                      "/users/" + target + "/authenticator/remove",
                      {
                        method: "POST",
                        body: JSON.stringify({
                          currentPassword: password,
                          code,
                        }),
                      },
                    );
                    setPassword("");
                    setCode("");
                    if (r.data.signedOut) location.reload();
                    else {
                      await load();
                      setDevices([]);
                      setMessage(
                        "Authenticator removed; all target sessions revoked.",
                      );
                    }
                  } catch (e) {
                    setMessage((e as Error).message);
                  }
                }}
              >
                Remove authenticator
              </button>
            </>
          )}
          {target && target !== actor?.id && (
            <button
              className="button secondary"
              disabled={!password}
              onClick={async () => {
                try {
                  setReset(
                    (
                      await api("/users/" + target + "/password-reset", {
                        method: "POST",
                        body: JSON.stringify({
                          currentPassword: password,
                          code,
                        }),
                      })
                    ).data.token,
                  );
                } catch (e) {
                  setMessage((e as Error).message);
                }
              }}
            >
              Issue password reset
            </button>
          )}
          {reset && (
            <label>
              One-time reset token (15 minutes)
              <input
                readOnly
                value={reset}
                onFocus={(e) => e.target.select()}
              />
            </label>
          )}
        </>
      )}
      {mode === "delegation" &&
        actor?.role === "admin" &&
        selected?.role !== "admin" && (
          <fieldset>
            <legend>Delegated account managers</legend>
            <p className="hint">
              Managers may edit this user’s inventory, issue resets, revoke
              devices and remove MFA after verifying their own credentials. They
              cannot delegate, manage admins, or become administrators.
            </p>
            <label>
              Find managers
              <input
                type="search"
                value={managerQuery}
                onChange={(e) => setManagerQuery(e.target.value)}
                placeholder="Name or username"
              />
            </label>
            <div className="selection-list">
              {users
                .filter(
                  (u) =>
                    u.id !== target &&
                    u.role !== "admin" &&
                    `${u.name} ${u.username}`
                      .toLowerCase()
                      .includes(managerQuery.toLowerCase()),
                )
                .map((u) => (
                  <label className="check-label" key={u.id}>
                    <input
                      type="checkbox"
                      checked={selected?.managers?.includes(u.id) || false}
                      onChange={async (e) => {
                        try {
                          const ids = selected.managers || [];
                          await api("/users/" + target + "/managers", {
                            method: "PUT",
                            body: JSON.stringify({
                              managerIds: e.target.checked
                                ? [...ids, u.id]
                                : ids.filter((id: string) => id !== u.id),
                            }),
                          });
                          await load();
                        } catch (e) {
                          setMessage((e as Error).message);
                        }
                      }}
                    />
                    {u.username}
                  </label>
                ))}
            </div>
          </fieldset>
        )}
      {mode === "delegation" && selected?.role === "admin" && (
        <p className="hint">
          Administrators already manage all accounts. Management cannot be
          delegated over an administrator.
        </p>
      )}
      {message && (
        <p role="status" className="hint">
          {message}
        </p>
      )}
    </section>
  );
}
