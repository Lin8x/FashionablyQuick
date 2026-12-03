import { t } from "./i18n";
import { useEffect, useState } from "react";
import { api } from "./api";
// Theme IDs; labels come from the catalog as theme-<id>.
export const themes = ["black", "system", "dark", "midnight", "forest", "light"].map((id) => [id, t("theme-" + id)]);
let systemListener: (() => void) | null = null;
const dark = () => window.matchMedia("(prefers-color-scheme: dark)");
export function applyAppearance(value: any) {
  const chosen = themes.some(([id]) => id === value?.theme)
    ? value.theme
    : "black";
  // "Match system" follows the device's light or dark setting, live.
  const theme = chosen === "system" ? (dark().matches ? "black" : "light") : chosen;
  if (systemListener) dark().removeEventListener("change", systemListener);
  systemListener = chosen === "system" ? () => applyAppearance(value) : null;
  if (systemListener) dark().addEventListener("change", systemListener);
  document.documentElement.dataset.theme = theme;
  document.querySelector('meta[name="theme-color"]')?.setAttribute("content", theme === "light" ? "#f6f4f1" : "#0b0b0c");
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
      setMessage(t("controls-appearance-saved-for-your-account"));
    } catch (e) {
      setMessage((e as Error).message);
    }
  }
  return (
    <div className="theme-options">
      <label>
        {t("controls-theme")}<select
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
        {t("controls-custom-accent-for-this-theme")}</label>
      {value.accents[value.theme] && (
        <label>
          {t("main-accent-color")}<input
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
          {t("controls-save-accent-color")}</button>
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
              setMessage(t("controls-using-the-administrator-s-default"));
            } catch (e) {
              setMessage((e as Error).message);
            }
          }}
        >
          {t("controls-use-installation-default")}</button>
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
              setMessage(t("controls-default-and-login-appearance-updated"));
            } catch (e) {
              setMessage((e as Error).message);
            }
          }}
        >
          {t("controls-set-installation-login-default")}</button>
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
      <h2>{t("controls-manage-inventory")}</h2>
      <p className="muted">
        {t("controls-export-your-collection-below-or")}</p>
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
          {t("controls-select-all-x", { length: items.length })}</label>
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
          {!items.length && <p className="muted">{t("controls-no-items-stored")}</p>}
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
        {t("controls-review-deletion-x", { length: selected.length })}</button>
      {preview && (
        <div className="deletion-review">
          <h3>
            {t("controls-delete-x-items-and-x", { length: preview.items.length, photoCount: preview.photoCount })}</h3>
          <p>{preview.message}</p>
          {preview.outfits.length > 0 && (
            <p>
              {t("controls-affected-outfits")}{preview.outfits.map((o: any) => o.name).join(", ")}.
            </p>
          )}
          <label>
            {t("controls-type-delete-to-confirm")}<input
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
                    t("controls-items-deleted", { count: r.data.deleted }),
                  );
                } catch (e) {
                  setError((e as Error).message);
                } finally {
                  setBusy(false);
                }
              }}
            >
              {t("controls-permanently-delete")}</button>
            <button
              className="button secondary"
              disabled={busy}
              onClick={() => setPreview(null)}
            >
              {t("main-cancel")}</button>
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
