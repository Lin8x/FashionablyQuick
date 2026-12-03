import { useEffect, useState } from "react";
import { api } from "./api";
export const themes = [
  ["black", "Black"],
  ["dark", "Dark"],
  ["midnight", "Midnight"],
  ["forest", "Forest"],
  ["light", "Light"],
];
export function applyAppearance(value: any) {
  const theme = themes.some(([id]) => id === value?.theme)
    ? value.theme
    : "black";
  document.documentElement.dataset.theme = theme;
  const accent = value?.accents?.[theme];
  for (const k of ["--accent", "--accent-fill", "--on-accent", "--selected"])
    document.documentElement.style.removeProperty(k);
  if (/^#[0-9a-f]{6}$/i.test(accent || "")) {
    document.documentElement.style.setProperty("--accent", accent);
    document.documentElement.style.setProperty("--accent-fill", accent);
    document.documentElement.style.setProperty(
      "--selected",
      `color-mix(in srgb, ${accent} 18%, var(--surface))`,
    );
    const rgb = accent
      .slice(1)
      .match(/../g)
      .map((v: string) => parseInt(v, 16));
    document.documentElement.style.setProperty(
      "--on-accent",
      rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114 > 150 ? "#111" : "#fff",
    );
  }
}
export function ThemePicker({
  allowDefaultControls = false,
}: {
  allowDefaultControls?: boolean;
}) {
  const [value, setValue] = useState<any>({ theme: "black", accents: {} }),
    [defaults, setDefaults] = useState<any>(null),
    [admin, setAdmin] = useState(false),
    [message, setMessage] = useState("");
  useEffect(() => {
    api("/appearance")
      .then((r) => {
        setDefaults(r.data.default);
        setValue(r.data.personal || r.data.default);
        applyAppearance(r.data.personal || r.data.default);
      })
      .catch(() =>
        api("/appearance/default").then((r) => {
          setValue(r.data);
          applyAppearance(r.data);
        }),
      );
    api("/auth/security")
      .then((r) => setAdmin(r.data.role === "admin"))
      .catch(() => {});
  }, []);
  async function save(next: any) {
    setValue(next);
    applyAppearance(next);
    try {
      await api("/appearance", { method: "PUT", body: JSON.stringify(next) });
      setMessage("Appearance saved for your account.");
    } catch (e) {
      setMessage((e as Error).message);
    }
  }
  return (
    <div className="theme-options">
      <label>
        Theme
        <select
          value={value.theme}
          onChange={(e) => save({ ...value, theme: e.target.value })}
        >
          {themes.map(([id, label]) => (
            <option value={id} key={id}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label className="check-label">
        <input
          type="checkbox"
          checked={!!value.accents[value.theme]}
          onChange={(e) => {
            const accents = { ...value.accents };
            if (e.target.checked) accents[value.theme] = "#8dafff";
            else delete accents[value.theme];
            save({ ...value, accents });
          }}
        />
        Custom accent for this theme
      </label>
      {value.accents[value.theme] && (
        <label>
          Accent color
          <input
            type="color"
            value={value.accents[value.theme]}
            onChange={(e) => {
              const next = {
                ...value,
                accents: { ...value.accents, [value.theme]: e.target.value },
              };
              setValue(next);
              applyAppearance(next);
            }}
          />
        </label>
      )}
      {value.accents[value.theme] && (
        <button className="button secondary" onClick={() => save(value)}>
          Save accent color
        </button>
      )}
      {defaults && (
        <button
          className="button secondary"
          onClick={async () => {
            try {
              await api("/appearance", {
                method: "PUT",
                body: '{"inherit":true}',
              });
              setValue(defaults);
              applyAppearance(defaults);
              setMessage("Using the administrator’s default.");
            } catch (e) {
              setMessage((e as Error).message);
            }
          }}
        >
          Use installation default
        </button>
      )}
      {admin && allowDefaultControls && (
        <button
          className="button secondary"
          onClick={async () => {
            try {
              await api("/appearance/default", {
                method: "PUT",
                body: JSON.stringify(value),
              });
              setDefaults(value);
              setMessage("Default and login appearance updated.");
            } catch (e) {
              setMessage((e as Error).message);
            }
          }}
        >
          Set installation & login default
        </button>
      )}
      {message && (
        <p role="status" className="hint">
          {message}
        </p>
      )}
    </div>
  );
}
function saveText(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
export function AccountSettings({ notify }: { notify: (s: string) => void }) {
  const [security, setSecurity] = useState<any>(null),
    [username, setUsername] = useState(""),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [enrollment, setEnrollment] = useState<any>(null),
    [recovery, setRecovery] = useState<string[]>([]),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const load = async () => {
    const r = await api("/auth/security");
    setSecurity(r.data);
    setUsername(r.data.username);
  };
  useEffect(() => {
    load().catch((e) => setError(e.message));
  }, []);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  if (!security)
    return (
      <section className="settings-card">
        <h2>Account</h2>
        <p role="status">{error || "Loading account…"}</p>
      </section>
    );
  return (
    <section className="settings-card account-settings">
      <h2>Account</h2>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          run(async () => {
            await api("/auth/username", {
              method: "PATCH",
              body: JSON.stringify({ username, password, code }),
            });
            setPassword("");
            setCode("");
            setEnrollment(null);
            await load();
            notify("Username updated. Other sessions were signed out.");
          });
        }}
      >
        <label>
          Username
          <input
            autoComplete="username"
            required
            minLength={3}
            maxLength={32}
            pattern="[a-zA-Z0-9][a-zA-Z0-9_.\-]{2,31}"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
          />
        </label>
        <p className="hint">
          3–32 letters, numbers, dots, hyphens or underscores. Login is
          case-insensitive.
        </p>
        <label>
          Current password
          <input
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            maxLength={200}
          />
        </label>
        {security.authenticatorEnabled && (
          <label>
            Authenticator or recovery code
            <input
              autoComplete="one-time-code"
              value={code}
              maxLength={40}
              onChange={(e) => setCode(e.target.value)}
            />
          </label>
        )}
        <button
          className="button secondary"
          disabled={busy || !password || username === security.username}
        >
          Update username
        </button>
      </form>
      <hr />
      <h3>
        Authenticator app{" "}
        <span className="badge">
          {security.authenticatorEnabled ? "Enabled" : "Not enabled"}
        </span>
      </h3>
      <p className="muted">
        Use a TOTP app such as Google Authenticator, Microsoft Authenticator or
        2FAS. No SMS or external account service.
      </p>
      {!security.authenticatorEnabled && !enrollment && (
        <button
          className="button primary"
          disabled={busy || !password}
          onClick={() =>
            run(async () => {
              setEnrollment(
                (
                  await api("/auth/authenticator/setup", {
                    method: "POST",
                    body: JSON.stringify({ password }),
                  })
                ).data,
              );
              setCode("");
              setRecovery([]);
            })
          }
        >
          Set up authenticator
        </button>
      )}
      {!security.authenticatorEnabled && !enrollment && (
        <p className="hint">
          Enter your current password above to start setup.
        </p>
      )}
      {enrollment && (
        <div className="enrollment">
          <p>
            Scan this QR code in your authenticator app, or enter the setup key
            manually. Setup expires in 10 minutes.
          </p>
          <img
            src={enrollment.qr}
            alt="Authenticator enrollment QR code"
            width="240"
            height="240"
          />
          <label>
            Setup key
            <input
              readOnly
              value={enrollment.secret}
              onFocus={(e) => e.target.select()}
            />
          </label>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              run(async () => {
                const r = await api("/auth/authenticator/confirm", {
                  method: "POST",
                  body: JSON.stringify({ code }),
                });
                setRecovery(r.data.recoveryCodes);
                setEnrollment(null);
                setPassword("");
                setCode("");
                await load();
                notify("Authenticator enabled. Save your recovery codes.");
              });
            }}
          >
            <label>
              Six-digit code
              <input
                inputMode="numeric"
                autoComplete="one-time-code"
                pattern="[0-9]{6}"
                maxLength={6}
                required
                value={code}
                onChange={(e) => setCode(e.target.value)}
              />
            </label>
            <div className="button-row">
              <button className="button primary" disabled={busy}>
                Verify and enable
              </button>
              <button
                type="button"
                className="button secondary"
                onClick={() =>
                  run(async () => {
                    await api("/auth/authenticator/setup", {
                      method: "DELETE",
                    });
                    setEnrollment(null);
                    setCode("");
                  })
                }
              >
                Cancel
              </button>
            </div>
          </form>
        </div>
      )}
      {security.authenticatorEnabled && (
        <>
          <p className="hint">
            {security.recoveryCodesRemaining} unused recovery codes. Once used,
            a code cannot be reused. Wait for the next authenticator code after
            enabling.
          </p>
          <button
            className="button danger"
            disabled={busy || !password || !code}
            onClick={() =>
              run(async () => {
                if (
                  !window.confirm(
                    "Disable authenticator login? You will sign in with only your username and password.",
                  )
                )
                  return;
                await api("/auth/authenticator/disable", {
                  method: "POST",
                  body: JSON.stringify({ password, code }),
                });
                setRecovery([]);
                setPassword("");
                setCode("");
                await load();
                notify(
                  "Authenticator disabled. Other sessions were signed out.",
                );
              })
            }
          >
            Disable authenticator
          </button>
        </>
      )}
      {recovery.length > 0 && (
        <div className="recovery">
          <h3>Save your recovery codes</h3>
          <p>
            Shown once. Keep these somewhere private, outside this app. Each
            code replaces one authenticator code and still requires your
            password.
          </p>
          <pre>{recovery.join("\n")}</pre>
          <div className="button-row">
            <button
              className="button secondary"
              onClick={() =>
                saveText(
                  "fashionablyquick-recovery-codes.txt",
                  recovery.join("\n"),
                )
              }
            >
              Download codes
            </button>
            <button
              className="button secondary"
              onClick={() => setRecovery([])}
            >
              I saved these codes
            </button>
          </div>
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
export function InventorySettings({
  items,
  onChanged,
  notify,
}: {
  items: { id: string; name: string; status: string }[];
  onChanged: () => Promise<void>;
  notify: (s: string) => void;
}) {
  const [selected, setSelected] = useState<string[]>([]),
    [preview, setPreview] = useState<any>(null),
    [confirm, setConfirm] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  return (
    <section className="settings-card">
      <h2>Manage inventory</h2>
      <p className="muted">
        Export your collection below, or select items to permanently delete.
        Cosmetics and archived items are included. Up to 1,000 items per
        deletion.
      </p>
      <div className="inventory-selection">
        <label className="check-label">
          <input
            type="checkbox"
            checked={items.length > 0 && selected.length === items.length}
            disabled={!items.length || busy}
            onChange={(e) => {
              setSelected(e.target.checked ? items.map((i) => i.id) : []);
              setPreview(null);
            }}
          />
          Select all ({items.length})
        </label>
        <div className="selection-list">
          {items.map((i) => (
            <label key={i.id} className="check-label">
              <input
                type="checkbox"
                checked={selected.includes(i.id)}
                disabled={busy}
                onChange={(e) => {
                  setSelected(
                    e.target.checked
                      ? [...selected, i.id]
                      : selected.filter((id) => id !== i.id),
                  );
                  setPreview(null);
                }}
              />
              <span>
                {i.name} <small>{i.status === "active" ? "" : i.status}</small>
              </span>
            </label>
          ))}
          {!items.length && <p className="muted">No items stored.</p>}
        </div>
      </div>
      <button
        className="button danger"
        disabled={!selected.length || busy || selected.length > 1000}
        onClick={async () => {
          setBusy(true);
          setError("");
          try {
            setPreview(
              (
                await api("/items/deletion-preview", {
                  method: "POST",
                  body: JSON.stringify({ itemIds: selected }),
                })
              ).data,
            );
            setConfirm("");
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        Review deletion ({selected.length})
      </button>
      {preview && (
        <div className="deletion-review">
          <h3>
            Delete {preview.items.length} items and {preview.photoCount} photos?
          </h3>
          <p>{preview.message}</p>
          {preview.outfits.length > 0 && (
            <p>
              Affected outfits:{" "}
              {preview.outfits.map((o: any) => o.name).join(", ")}.
            </p>
          )}
          <label>
            Type DELETE to confirm
            <input
              value={confirm}
              autoComplete="off"
              onChange={(e) => setConfirm(e.target.value)}
            />
          </label>
          <div className="button-row">
            <button
              className="button danger"
              disabled={busy || confirm !== "DELETE"}
              onClick={async () => {
                setBusy(true);
                setError("");
                try {
                  const r = await api("/items/delete", {
                    method: "POST",
                    body: JSON.stringify({
                      token: preview.token,
                      confirmation: confirm,
                    }),
                  });
                  setSelected([]);
                  setPreview(null);
                  setConfirm("");
                  await onChanged();
                  notify(
                    `${r.data.deleted} items deleted.${r.data.cleanupFailures ? " Some photo files could not be removed; check host storage permissions." : ""}`,
                  );
                } catch (e) {
                  setError((e as Error).message);
                } finally {
                  setBusy(false);
                }
              }}
            >
              Permanently delete
            </button>
            <button
              className="button secondary"
              disabled={busy}
              onClick={() => setPreview(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
