import { BackupSettings, readCollectionFile } from "./backups";
import { SectionTabs } from "./tabs";
import { LayerControls, defaultPlan } from "./layers";
import { DeviceManagement } from "./devices";
import { PasswordChange } from "./admin";
import { Management } from "./management";
import { Inspiration } from "./ideas";
import React, { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import {
  Shirt,
  LayoutGrid,
  Sparkles,
  Bookmark,
  Settings,
  Plus,
  Search,
  ArrowUpRight,
  ArrowRight,
  X,
  Heart,
  SlidersHorizontal,
  Upload,
  Check,
  ChevronDown,
  LogOut,
  Download,
  LockKeyhole,
  Camera,
  RotateCw,
  Lock,
  Unlock,
  CheckCircle2,
  Leaf,
  Menu,
  Trash2,
} from "lucide-react";
import { categories, styles } from "../../../packages/contracts/domain.js";
import "./style.css";
type Item = {
  id: string;
  revision: number;
  name: string;
  categoryId: string | null;
  brand: string;
  size: string;
  fabric: string;
  color: string;
  secondaryColor: string;
  tags: string[];
  styles: string[];
  status: string;
  notes: string;
  favorite: boolean;
  shade: string;
  finish: string;
  openedOn: string;
  expiresOn: string;
  avoid: boolean;
  garmentMeasurements: string;
  removeBackground?: boolean;
  photoVersion?: string;
  occasion: string;
  photos: { id: string }[];
  ownerName?: string;
  ownerId?: string;
  readOnly?: boolean;
};
type Outfit = {
  id: string;
  revision: number;
  name: string;
  itemIds: string[];
  occasion: string;
  notes: string;
  ownerName?: string;
  ownerId?: string;
  readOnly?: boolean;
  missingItems?: { id: string; name: string }[];
};
import { api, setCSRF } from "./api";
import {
  applyAppearance,
  ThemePicker,
  AccountSettings,
  InventorySettings,
} from "./controls";
const fresh = () =>
  ({
    name: "",
    categoryId: null,
    brand: "",
    size: "",
    fabric: "",
    color: "#b8a596",
    secondaryColor: "",
    tags: [],
    styles: [],
    status: "active",
    notes: "",
    favorite: false,
    shade: "",
    finish: "",
    openedOn: "",
    expiresOn: "",
    avoid: false,
    garmentMeasurements: "",
    removeBackground: true,
    occasion: "",
    photos: [],
  }) as Omit<Item, "id" | "revision">;
const category = (id: string | null) => categories.find((c) => c.id === id);
function Garment({
  item,
  large = false,
}: {
  item: Partial<Item>;
  large?: boolean;
}) {
  const c = item.color || "#b8a596",
    slot = category(item.categoryId || null)?.slot;
  return (
    <svg
      viewBox="0 0 200 200"
      className={"garment " + (large ? "large" : "")}
      role="img"
      aria-label={item.name || "Item illustration"}
    >
      <defs>
        <filter id="shadow">
          <feDropShadow dx="0" dy="5" stdDeviation="4" floodOpacity=".10" />
        </filter>
      </defs>
      <g
        fill={c}
        stroke="currentColor"
        strokeOpacity=".12"
        strokeWidth="1.5"
        strokeLinejoin="round"
        filter="url(#shadow)"
      >
        {slot === "bottom" ? (
          <>
            <path d="M64 32h72l6 52 12 92-40 2-15-91-13 91-40-2 12-92z" />
            <path d="M64 46h72M99 48v38M76 49l-8 20m55-20 9 20" fill="none" />
          </>
        ) : slot === "onepiece" ? (
          <>
            <path d="m78 28 12-4q10 12 20 0l12 4 15 32-20 10 2 28 37 78H44l37-78 2-28-20-10z" />
            <path d="M83 95h36M89 30l11 20 11-20" fill="none" />
          </>
        ) : slot === "footwear" ? (
          <>
            <path d="m40 103 14-35 35 7 5 38 37 18 25 3q14 2 10 20H35q-11-7 5-51z" />
            <path
              d="M36 145h129M86 111l-20 3m18-13-18 2m16-13-16 2"
              fill="none"
            />
          </>
        ) : slot === "cosmetic" ? (
          <>
            <rect x="77" y="75" width="47" height="100" rx="5" />
            <path d="M85 75V41q0-5 8-11l18-10q5 0 5 6v49z" />
            <path d="M78 116h45" stroke="#d9c2a0" strokeWidth="9" />
          </>
        ) : slot === "accessory" ? (
          <>
            <path d="M51 80h98l12 92H39z" />
            <path
              d="M74 82V62q0-40 26-40t26 40v20"
              fill="none"
              stroke={c}
              strokeWidth="10"
            />
          </>
        ) : (
          <>
            <path d="m70 35 16-8q14 13 28 0l16 8 37 34-21 29-20-15 6 92H68l6-92-20 15-21-29z" />
            <path d="M87 29q13 26 26 0M76 80l-2-27m50 27 2-27" fill="none" />
          </>
        )}
      </g>
    </svg>
  );
}
function ItemPicture({ item }: { item: Item }) {
  return item.photos[0] ? (
    <img
      src={
        "/api/v1/media/" +
        item.photos[0].id +
        "?itemId=" +
        item.id +
        "&v=" +
        encodeURIComponent(item.photoVersion || String(item.revision))
      }
      alt={item.name}
      loading="lazy"
    />
  ) : (
    <Garment item={item} />
  );
}
function Modal({
  title,
  children,
  onClose,
  busy = false,
}: {
  title: string;
  busy?: boolean;
  children: React.ReactNode;
  onClose: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = React.useId();
  useEffect(() => {
    const active = document.activeElement as HTMLElement;
    ref.current?.showModal();
    return () => active?.focus();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onClose();
      }}
      onClick={(e) => {
        if (!busy && e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal-heading">
        <div>
          <span className="eyebrow">YOUR PERSONAL COLLECTION</span>
          <h2 id={titleId}>{title}</h2>
        </div>
        <button
          className="icon-button"
          onClick={onClose}
          aria-label="Close dialog"
          disabled={busy}
        >
          <X size={21} />
        </button>
      </div>
      {children}
    </dialog>
  );
}
function PasswordReset() {
  const [open, setOpen] = useState(false),
    [token, setToken] = useState(""),
    [password, setPassword] = useState(""),
    [message, setMessage] = useState("");
  return (
    <div>
      <button
        type="button"
        className="text-button"
        onClick={() => setOpen(!open)}
      >
        Reset password
      </button>
      {open && (
        <div>
          <p className="hint">
            Ask an administrator for a one-time reset token.
          </p>
          <label>
            Reset token
            <input
              value={token}
              onChange={(e) => setToken(e.target.value)}
              autoComplete="off"
            />
          </label>
          <label>
            New password
            <input
              type="password"
              value={password}
              minLength={6}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
          <button
            type="button"
            className="button secondary"
            onClick={async () => {
              try {
                await api("/auth/password-reset", {
                  method: "POST",
                  body: JSON.stringify({ token, password }),
                });
                setToken("");
                setPassword("");
                setMessage(
                  "Password reset. Sign in with your new password and existing authenticator.",
                );
              } catch (e) {
                setMessage((e as Error).message);
              }
            }}
          >
            Reset password
          </button>
          <p role="status">{message}</p>
        </div>
      )}
    </div>
  );
}
function Auth({ onReady }: { onReady: () => void }) {
  const [setup, setSetup] = useState<boolean | null>(null),
    [bootstrap, setBootstrap] = useState(false),
    [username, setUsername] = useState(""),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [secret, setSecret] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  useEffect(() => {
    api("/appearance/default").then((r) => applyAppearance(r.data));
    api("/setup/status")
      .then((r) => {
        setSetup(r.data.needsSetup);
        setBootstrap(r.data.bootstrapRequired);
      })
      .catch((e) => setError(e.message));
  }, []);
  return (
    <main className="auth">
      <form
        className="auth-form"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          setError("");
          try {
            const r = await api(setup ? "/setup/owner" : "/auth/login", {
              method: "POST",
              body: JSON.stringify({
                username,
                password,
                code,
                bootstrapSecret: secret,
              }),
            });
            setCSRF(r.data.csrf);
            onReady();
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="login-heading">
          <Shirt size={25} />
          <strong>FashionablyQuick</strong>
        </div>
        <h1>{setup ? "Create owner account" : "Sign in"}</h1>
        <label>
          Username
          <input
            autoFocus
            autoComplete="username"
            required
            minLength={3}
            maxLength={32}
            value={username}
            onChange={(e) => setUsername(e.target.value)}
          />
        </label>
        <label>
          Password
          <input
            type="password"
            autoComplete={setup ? "new-password" : "current-password"}
            minLength={setup ? 12 : 1}
            maxLength={200}
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        {setup ? (
          <p className="hint">
            At least 12 characters. Set up an authenticator in Settings →
            Account after signing in.
          </p>
        ) : (
          <label>
            Authenticator or recovery code{" "}
            <span className="optional">if enabled</span>
            <input
              autoComplete="one-time-code"
              maxLength={40}
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
          </label>
        )}
        {setup && bootstrap && (
          <label>
            Server setup secret
            <input
              type="password"
              required
              value={secret}
              onChange={(e) => setSecret(e.target.value)}
            />
          </label>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <button className="button primary" disabled={busy || setup === null}>
          {busy ? "Please wait…" : setup ? "Create account" : "Sign in"}
        </button>
        <PasswordReset />
      </form>
    </main>
  );
}
function ItemForm({
  item,
  onClose,
  onSaved,
}: {
  item: Item | null;
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const readOnly = !!item?.readOnly;
  const [confirmClose, setConfirmClose] = useState(false);
  const [form, setForm] = useState({ ...fresh(), ...item }),
    [files, setFiles] = useState<File[]>([]),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [saved, setSaved] = useState<Item | null>(item);
  const [pickingColors, setPickingColors] = useState(false);
  const activePicker = useRef(true),
    colorEdits = useRef(0);
  useEffect(() => {
    activePicker.current = true;
    return () => {
      activePicker.current = false;
    };
  }, []);
  const creationKey = useRef(crypto.randomUUID());
  const [preview, setPreview] = useState("");
  const [jobs, setJobs] = useState<any[]>([]),
    [ai, setAi] = useState(false);
  useEffect(() => {
    api("/system/status")
      .then((r) => setAi(r.data.backgroundRemoval))
      .catch(() => {});
    if (!item) return;
    const poll = () =>
      api("/items/" + item.id + "/jobs")
        .then((r) => setJobs(r.data))
        .catch(() => {});
    poll();
    const t = setInterval(poll, 2500);
    return () => clearInterval(t);
  }, [item?.id]);
  useEffect(() => {
    if (!files[0]) return;
    const url = URL.createObjectURL(files[0]);
    setPreview(url);
    return () => URL.revokeObjectURL(url);
  }, [files]);
  const set = (key: string, value: unknown) => {
    if (key === "color" || key === "secondaryColor") colorEdits.current++;
    setForm((f) => ({ ...f, [key]: value }));
  };
  const cosmetic = category(form.categoryId)?.slot === "cosmetic";
  const dirty =
    files.length > 0 ||
    JSON.stringify(form) !== JSON.stringify({ ...fresh(), ...item });
  const requestClose = () => {
    if (busy) return;
    if (readOnly || !dirty) onClose();
    else setConfirmClose(true);
  };
  return (
    <Modal
      title={readOnly ? "View shared item" : item ? "Edit item" : "Add item"}
      onClose={requestClose}
      busy={busy}
    >
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          if (readOnly) return;
          setBusy(true);
          setError("");
          try {
            let current = saved;
            const { photos, ...fields } = form;
            current = (
              await api(current ? "/items/" + current.id : "/items", {
                method: current ? "PATCH" : "POST",
                headers: current
                  ? { "If-Match": String(current.revision) }
                  : { "Idempotency-Key": creationKey.current },
                body: JSON.stringify(fields),
              })
            ).data;
            setSaved(current);
            for (const file of files) {
              const body = new FormData();
              body.append("photo", file);
              current = (
                await api("/items/" + current!.id + "/photos", {
                  method: "POST",
                  headers: { "If-Match": String(current!.revision) },
                  body,
                })
              ).data;
              setSaved(current);
              setFiles((f) => f.filter((v) => v !== file));
            }
            await onSaved();
            onClose();
          } catch (e) {
            setError((e as Error).message + " Any item already saved is kept.");
          } finally {
            setBusy(false);
          }
        }}
      >
        {readOnly && (
          <p className="inline-notice">
            Shared by {item?.ownerName || "another account"}. You can view this
            item; its owner manages changes.
          </p>
        )}
        <fieldset className="item-fields" disabled={readOnly || busy}>
          <div className="item-form-grid">
            <div>
              <label className="upload-zone">
                {preview ? (
                  <img src={preview} alt="Selected photo" />
                ) : form.photos[0] ? (
                  <img
                    src={
                      "/api/v1/media/" +
                      form.photos[0].id +
                      "?variant=" +
                      (form.removeBackground === false
                        ? "original"
                        : "thumbnail") +
                      "&itemId=" +
                      saved?.id +
                      "&v=" +
                      encodeURIComponent(jobs.map((j) => j.updatedAt).join(","))
                    }
                    alt={form.name}
                  />
                ) : (
                  <>
                    <div className="round-icon">
                      <Camera />
                    </div>
                    <strong>Item photos</strong>
                    <span>Take a photo or choose a file</span>
                    <small>JPEG, PNG, WebP · up to 12 MB each</small>
                  </>
                )}
                <input
                  type="file"
                  accept="image/jpeg,image/png,image/webp"
                  multiple
                  onChange={(e) => {
                    const selected = Array.from(e.target.files || []);
                    if (selected.length + form.photos.length > 8) {
                      setError("Choose up to eight photos in total.");
                      return;
                    }
                    setFiles(selected);
                  }}
                />
              </label>
              <p className="hint">
                {files.length
                  ? `${files.length} photo${files.length > 1 ? "s" : ""} selected. `
                  : ""}
                Photos retain an original copy; location metadata is removed on
                upload.{" "}
                {ai
                  ? "Local background removal runs after upload. Reopen this item to review results."
                  : "Local removal needs the host’s image model. You can still save and edit items manually."}
              </p>
              {jobs.length > 0 && (
                <div className="processing-status">
                  {jobs.slice(0, 3).map((j) => (
                    <div key={j.id}>
                      <strong>
                        {j.state === "succeeded"
                          ? "Background removed"
                          : j.state === "failed"
                            ? "Original photo retained"
                            : j.state === "running"
                              ? "Removing background…"
                              : "Queued for processing"}
                      </strong>
                      {j.message && <p>{j.message}</p>}
                      {j.suggestions?.colors?.length > 0 && (
                        <>
                          <p>
                            Suggested foreground colors. Choose one to apply:
                          </p>
                          <div className="palette">
                            {j.suggestions.colors.map((c: string) => (
                              <button
                                type="button"
                                key={c}
                                aria-label={"Use suggested color " + c}
                                title={c}
                                style={{ background: c }}
                                onClick={() => set("color", c)}
                              />
                            ))}
                          </div>
                        </>
                      )}
                    </div>
                  ))}
                </div>
              )}
              {item && ai && (
                <button
                  type="button"
                  className="text-button"
                  onClick={async () => {
                    try {
                      await api("/items/" + item.id + "/analysis", {
                        method: "POST",
                        body: "{}",
                      });
                      setError("");
                      setJobs((await api("/items/" + item.id + "/jobs")).data);
                    } catch (e) {
                      setError((e as Error).message);
                    }
                  }}
                >
                  Process photos again <RotateCw size={13} />
                </button>
              )}
              {form.photos.length > 1 && (
                <div className="photo-strip">
                  {form.photos.map((p) => (
                    <img
                      key={p.id}
                      src={
                        "/api/v1/media/" +
                        p.id +
                        "?itemId=" +
                        saved?.id +
                        "&v=" +
                        encodeURIComponent(
                          jobs.map((j) => j.updatedAt).join(","),
                        )
                      }
                      alt="Additional item view"
                    />
                  ))}
                </div>
              )}
            </div>
            <div className="form-fields">
              <label>
                Name <span className="required">required</span>
                <input
                  autoFocus
                  required
                  maxLength={160}
                  value={form.name}
                  onChange={(e) => set("name", e.target.value)}
                  placeholder="e.g. My favorite linen shirt"
                />
              </label>
              <div className="two-col">
                <label>
                  Category
                  <select
                    value={form.categoryId || ""}
                    onChange={(e) => set("categoryId", e.target.value || null)}
                  >
                    <option value="">Not sure yet</option>
                    {categories.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Brand <span className="optional">optional</span>
                  <input
                    value={form.brand}
                    onChange={(e) => set("brand", e.target.value)}
                    placeholder="Who made it?"
                  />
                </label>
              </div>
              <div className="two-col">
                <label>
                  Main color
                  <div className="color-input">
                    <input
                      type="color"
                      value={form.color}
                      onChange={(e) => set("color", e.target.value)}
                    />
                    <span>{form.color.toUpperCase()}</span>
                  </div>
                </label>
                <label>
                  Accent color
                  <div className="color-input">
                    <input
                      type="color"
                      value={form.secondaryColor || "#ffffff"}
                      onChange={(e) => set("secondaryColor", e.target.value)}
                    />
                    <button
                      type="button"
                      className="text-button"
                      onClick={() => set("secondaryColor", "")}
                    >
                      {form.secondaryColor ? "Clear" : "Optional"}
                    </button>
                  </div>
                </label>
              </div>
              <button
                type="button"
                className="button secondary"
                disabled={pickingColors || !saved?.photos.length}
                onClick={async () => {
                  if (!saved) return;
                  setPickingColors(true);
                  setError("");
                  const revision = colorEdits.current;
                  const deadline = Date.now() + 125000;
                  try {
                    for (
                      let n = 0;
                      n < 125 && activePicker.current && Date.now() < deadline;
                      n++
                    ) {
                      const r = await api("/items/" + saved.id + "/colors", {
                        method: "POST",
                        body: JSON.stringify({ photoId: saved.photos[0]?.id }),
                      });
                      if (r.data.state === "ready") {
                        if (
                          activePicker.current &&
                          colorEdits.current === revision
                        )
                          setForm((f) => ({
                            ...f,
                            color: r.data.primary.hex,
                            secondaryColor: r.data.secondary?.hex || "",
                          }));
                        return;
                      }
                      const jobId = r.data.jobId;
                      for (
                        let wait = 0;
                        wait < 125 &&
                        activePicker.current &&
                        Date.now() < deadline;
                        wait++
                      ) {
                        await new Promise((resolve) =>
                          setTimeout(resolve, 1000),
                        );
                        const job = (await api("/jobs/" + jobId)).data;
                        if (job.state === "failed")
                          throw new Error(
                            job.message || "Foreground masking failed.",
                          );
                        if (job.state === "succeeded") break;
                      }
                    }
                    throw new Error(
                      "Color extraction timed out. Try again later.",
                    );
                  } catch (e) {
                    if (activePicker.current) setError((e as Error).message);
                  } finally {
                    if (activePicker.current) setPickingColors(false);
                  }
                }}
              >
                {pickingColors
                  ? "Finding foreground colors…"
                  : "Repick primary & secondary colors"}
              </button>
              <p className="hint">
                Save a photo first. Uses the isolated item, ignores transparent
                pixels, and merges similar shades. A mostly single-color item
                may have no secondary color. Save changes to keep the result.
              </p>
              <section className="field-group">
                <h3>
                  Style tags <span className="muted">(optional)</span>
                </h3>
                <div
                  className="tag-picker"
                  role="group"
                  aria-label="Style tags"
                >
                  {styles.map((s) => (
                    <button
                      type="button"
                      aria-pressed={form.styles.includes(s)}
                      key={s}
                      className={
                        form.styles.includes(s) ? "tag selected" : "tag"
                      }
                      onClick={() =>
                        set(
                          "styles",
                          form.styles.includes(s)
                            ? form.styles.filter((v) => v !== s)
                            : [...form.styles, s],
                        )
                      }
                    >
                      {s}
                    </button>
                  ))}
                </div>
              </section>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={form.removeBackground !== false}
                  onChange={(e) => set("removeBackground", e.target.checked)}
                />
                Automatically remove background for this item
              </label>
              <label>
                Availability
                <select
                  value={form.status}
                  onChange={(e) => set("status", e.target.value)}
                >
                  {["active", "laundry", "unavailable", "archived"].map((s) => (
                    <option key={s} value={s}>
                      {s === "active"
                        ? "Ready to wear"
                        : s.charAt(0).toUpperCase() + s.slice(1)}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </div>
          <label>
            Tags (optional, separated by commas)
            <input
              value={form.tags.join(", ")}
              onChange={(e) =>
                set(
                  "tags",
                  e.target.value.split(",").map((t) => t.trim()),
                )
              }
              onBlur={() =>
                set("tags", [...new Set(form.tags.filter(Boolean))])
              }
            />
          </label>
          <details className="extra-details">
            <summary>
              A few more details <span>size, materials, cosmetics & notes</span>
            </summary>
            <div className="two-col">
              <label>
                {cosmetic ? "Shade name" : "Size label"}
                <input
                  value={cosmetic ? form.shade : form.size}
                  onChange={(e) =>
                    set(cosmetic ? "shade" : "size", e.target.value)
                  }
                />
              </label>
              <label>
                {cosmetic ? "Finish" : "Fabric / material"}
                <input
                  value={cosmetic ? form.finish : form.fabric}
                  onChange={(e) =>
                    set(cosmetic ? "finish" : "fabric", e.target.value)
                  }
                />
              </label>
              <label>
                Occasion
                <input
                  value={form.occasion}
                  onChange={(e) => set("occasion", e.target.value)}
                  placeholder="Everyday, work, a night out…"
                />
              </label>
              {cosmetic ? (
                <>
                  <label>
                    Opened on
                    <input
                      type="date"
                      value={form.openedOn}
                      onChange={(e) => set("openedOn", e.target.value)}
                    />
                  </label>
                  <label>
                    Label expiry date
                    <input
                      type="date"
                      value={form.expiresOn}
                      onChange={(e) => set("expiresOn", e.target.value)}
                    />
                  </label>
                  <label className="check-label">
                    <input
                      type="checkbox"
                      checked={form.avoid}
                      onChange={(e) => set("avoid", e.target.checked)}
                    />
                    Exclude from suggestions
                  </label>
                </>
              ) : (
                <label>
                  Garment measurements
                  <textarea
                    value={form.garmentMeasurements}
                    onChange={(e) => set("garmentMeasurements", e.target.value)}
                    placeholder="e.g. Chest: 54 cm flat; length: 70 cm. Include units and method."
                  />
                </label>
              )}
              <label>
                Notes
                <textarea
                  value={form.notes}
                  onChange={(e) => set("notes", e.target.value)}
                  placeholder="Anything that makes this piece special…"
                />
              </label>
            </div>
          </details>
          {error && (
            <p role="alert" className="error">
              {error}
            </p>
          )}
        </fieldset>
        {confirmClose && (
          <div className="inline-notice discard-notice" role="alert">
            <strong>You have unsaved changes.</strong>
            <p>
              Keep editing, or discard this draft's changes. Saved inventory
              stays unchanged.
            </p>
            <div className="button-row">
              <button
                type="button"
                className="button primary"
                autoFocus
                disabled={busy}
                onClick={(e) => {
                  setConfirmClose(false);
                  e.currentTarget.form
                    ?.querySelector<HTMLInputElement>(
                      'input:not([disabled]):not([type="file"])',
                    )
                    ?.focus();
                }}
              >
                Keep editing
              </button>
              <button
                type="button"
                className="button danger"
                disabled={busy}
                onClick={onClose}
              >
                Discard changes
              </button>
            </div>
          </div>
        )}
        <div className="modal-footer">
          <span>
            <LockKeyhole size={13} /> Your collection stays on your host
          </span>
          <button
            type="button"
            className="button secondary"
            onClick={requestClose}
            disabled={busy}
          >
            {readOnly ? "Close" : "Cancel"}
          </button>
          {!readOnly && (
            <button className="button primary" disabled={busy}>
              {busy ? "Saving…" : saved ? "Save changes" : "Add to my closet"}
              <Check size={16} />
            </button>
          )}
        </div>
      </form>
    </Modal>
  );
}
function Silhouette({ items }: { items: Item[] }) {
  const wearable = items.filter((i) =>
    ["top", "bottom", "onepiece", "outerwear", "footwear"].includes(
      category(i.categoryId)?.slot || "",
    ),
  );
  const priority = ["bottom", "onepiece", "top", "outerwear", "footwear"];
  return (
    <div className="silhouette">
      <svg viewBox="0 0 240 410" aria-hidden="true">
        <g fill="#dcd7cf">
          <ellipse cx="120" cy="42" rx="24" ry="29" />
          <path d="M106 67h28l4 18q36 4 42 42l17 114-14 3-30-103-5 83 15 157h-27l-16-132-16 132H77l15-157-5-83-30 103-14-3 17-114q6-38 42-42z" />
        </g>
      </svg>
      {[...wearable]
        .sort(
          (a, b) =>
            priority.indexOf(category(a.categoryId)?.slot || "") -
            priority.indexOf(category(b.categoryId)?.slot || ""),
        )
        .map((i) => (
          <div
            key={i.id}
            className={"preview-piece " + category(i.categoryId)?.slot}
          >
            <ItemPicture item={i} />
          </div>
        ))}
      {!wearable.length && (
        <span className="silhouette-prompt">Select items to preview.</span>
      )}
    </div>
  );
}
function Composer({
  items,
  outfit,
  onClose,
  onSaved,
  initial = [],
}: {
  items: Item[];
  outfit: Outfit | null;
  onClose: () => void;
  onSaved: () => Promise<void>;
  initial?: string[];
}) {
  const readOnly = !!outfit?.readOnly;
  const [confirmClose, setConfirmClose] = useState(false);
  const [search, setSearch] = useState("");
  const [occasion, setOccasion] = useState(outfit?.occasion || ""),
    [notes, setNotes] = useState(outfit?.notes || "");
  const [ids, setIds] = useState(outfit?.itemIds || initial),
    [name, setName] = useState(outfit?.name || ""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const chosen = items.filter((i) => ids.includes(i.id));
  const dirty =
    name !== (outfit?.name || "") ||
    occasion !== (outfit?.occasion || "") ||
    notes !== (outfit?.notes || "") ||
    JSON.stringify(ids) !== JSON.stringify(outfit?.itemIds || initial);
  const requestClose = () => {
    if (busy) return;
    if (readOnly || !dirty) onClose();
    else setConfirmClose(true);
  };
  const pickerItems = items.filter(
    (i) =>
      (!readOnly || ids.includes(i.id)) &&
      (i.status !== "archived" || ids.includes(i.id)) &&
      [
        i.name,
        i.brand,
        category(i.categoryId)?.label || "",
        ...i.styles,
        ...i.tags,
      ]
        .join(" ")
        .toLowerCase()
        .includes(search.toLowerCase()),
  );
  return (
    <Modal
      title={
        readOnly ? "View shared outfit" : outfit ? "Edit outfit" : "New outfit"
      }
      onClose={requestClose}
      busy={busy}
    >
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          if (readOnly) return;
          setBusy(true);
          try {
            await api(outfit ? "/outfits/" + outfit.id : "/outfits", {
              method: outfit ? "PATCH" : "POST",
              headers: outfit ? { "If-Match": String(outfit.revision) } : {},
              body: JSON.stringify({
                name,
                itemIds: ids,
                occasion,
                notes,
              }),
            });
            await onSaved();
            onClose();
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <label>
          Outfit name
          <input
            required
            readOnly={readOnly}
            maxLength={160}
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Sunday at the flower market"
          />
        </label>
        {readOnly && (
          <p className="inline-notice">
            Shared by {outfit?.ownerName || "another account"}. Changes are
            managed by the owner.
          </p>
        )}
        <div className="two-col">
          <label>
            Occasion (optional)
            <input
              value={occasion}
              readOnly={readOnly}
              onChange={(e) => setOccasion(e.target.value)}
              maxLength={160}
            />
          </label>
          <label>
            Notes (optional)
            <textarea
              rows={2}
              value={notes}
              readOnly={readOnly}
              onChange={(e) => setNotes(e.target.value)}
              maxLength={10000}
            />
          </label>
        </div>
        <div className="composer-grid">
          <div className="preview-panel">
            <Silhouette items={chosen} />
            <p className="hint">
              Illustrative composition. Fit, drape & colors may differ.
            </p>
            {chosen
              .filter((i) => category(i.categoryId)?.slot === "cosmetic")
              .map((i) => (
                <span className="look-chip" key={i.id}>
                  <i style={{ background: i.color }} />
                  {i.name}
                </span>
              ))}
          </div>
          <div>
            <p className="muted">
              {readOnly ? "Outfit pieces" : "Choose pieces from your closet"}{" "}
              <span className="count">{ids.length}</span>
            </p>
            <label>
              Find a piece
              <input
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Name, category or tag"
              />
            </label>
            <div className="composer-items">
              {!!items.length && !pickerItems.length && (
                <p className="hint">
                  No pieces match this search. Try another name, category or
                  tag.
                </p>
              )}
              {items.length === 0 && (
                <p>Add a few pieces to your closet first.</p>
              )}
              {pickerItems.map((i) => (
                <button
                  key={i.id}
                  className={
                    "pick-item " + (ids.includes(i.id) ? "picked" : "")
                  }
                  type="button"
                  disabled={
                    readOnly ||
                    busy ||
                    (!ids.includes(i.id) && ids.length >= 30)
                  }
                  aria-pressed={ids.includes(i.id)}
                  onClick={() =>
                    setIds(
                      ids.includes(i.id)
                        ? ids.filter((id) => id !== i.id)
                        : [...ids, i.id],
                    )
                  }
                >
                  <div className="pick-picture">
                    <ItemPicture item={i} />
                  </div>
                  <span>
                    <strong>{i.name}</strong>
                    <small>
                      {category(i.categoryId)?.label || "Uncategorized"}
                      {i.status !== "active" ? " · " + i.status : ""}
                    </small>
                  </span>
                  {ids.includes(i.id) ? (
                    <CheckCircle2 size={20} />
                  ) : (
                    <Plus size={18} />
                  )}
                </button>
              ))}
            </div>
          </div>
        </div>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {confirmClose && (
          <div className="inline-notice discard-notice" role="alert">
            <strong>You have unsaved changes.</strong>
            <p>
              Keep editing, or discard this draft's changes. Saved inventory
              stays unchanged.
            </p>
            <div className="button-row">
              <button
                type="button"
                className="button primary"
                autoFocus
                disabled={busy}
                onClick={(e) => {
                  setConfirmClose(false);
                  e.currentTarget.form
                    ?.querySelector<HTMLInputElement>(
                      'input:not([disabled]):not([type="file"])',
                    )
                    ?.focus();
                }}
              >
                Keep editing
              </button>
              <button
                type="button"
                className="button danger"
                disabled={busy}
                onClick={onClose}
              >
                Discard changes
              </button>
            </div>
          </div>
        )}
        <div className="modal-footer">
          <span>{chosen.length} pieces selected · maximum 30</span>
          <button
            type="button"
            className="button secondary"
            onClick={requestClose}
            disabled={busy}
          >
            {readOnly ? "Close" : "Cancel"}
          </button>
          {!readOnly && (
            <button className="button primary" disabled={busy}>
              {busy ? "Saving…" : "Save outfit"}
              <Bookmark size={16} />
            </button>
          )}
        </div>
      </form>
    </Modal>
  );
}
function SettingsPanel({
  notify,
  items,
  onChanged,
}: {
  notify: (s: string) => void;
  items: Item[];
  onChanged: () => Promise<void>;
}) {
  const [tab, setTab] = useState("appearance");
  const [profile, setProfile] = useState<{
      unit: string;
      measurements: Record<string, number>;
      revision: number;
    }>({ unit: "cm", measurements: {}, revision: 0 }),
    [preview, setPreview] = useState<any>(null),
    [busy, setBusy] = useState(false);
  useEffect(() => {
    api("/profile/measurements")
      .then((r) => setProfile(r.data))
      .catch((e) => notify(e.message));
  }, []);
  return (
    <div className="settings-workspace">
      <SectionTabs
        id="settings"
        label="Settings section"
        options={[
          ["appearance", "Appearance"],
          ["account", "Account"],
          ["data", "Data"],
          ["backups", "Backups"],
          ["measurements", "Measurements"],
        ]}
        value={tab}
        onChange={setTab}
      />
      <div
        role="tabpanel"
        id="settings-panel"
        aria-labelledby={`settings-tab-${tab}`}
      >
        {tab === "backups" && <BackupSettings onChanged={onChanged} />}
        {tab === "appearance" && (
          <section className="settings-card">
            <h2>Appearance</h2>
            <ThemePicker allowDefaultControls />
            <p className="hint">
              Saved for your account. Black is the installation default until an
              administrator changes it.
            </p>
          </section>
        )}
        {tab === "account" && (
          <>
            <AccountSettings notify={notify} />
            <DeviceManagement ownOnly />
            <PasswordChange />
          </>
        )}

        {tab === "data" && (
          <InventorySettings
            items={items.filter((i) => !i.readOnly)}
            onChanged={onChanged}
            notify={notify}
          />
        )}
        {tab === "measurements" && (
          <>
            <section className="settings-card">
              <span className="eyebrow"></span>
              <h2>Your measurements</h2>
              <p className="muted">
                Entirely optional. Your closet and outfit suggestions work
                without these. Values are for reference, not a fit guarantee.
              </p>
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  setBusy(true);
                  try {
                    const r = await api("/profile/measurements", {
                      method: "PATCH",
                      headers: { "If-Match": String(profile.revision) },
                      body: JSON.stringify({
                        unit: profile.unit,
                        measurements: profile.measurements,
                      }),
                    });
                    setProfile(r.data);
                    notify("Measurements saved.");
                  } catch (e) {
                    notify((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                <label>
                  Display units
                  <select
                    value={profile.unit}
                    onChange={(e) =>
                      setProfile({ ...profile, unit: e.target.value })
                    }
                  >
                    <option value="cm">Centimeters</option>
                    <option value="in">Inches</option>
                  </select>
                </label>
                <div className="two-col">
                  {[
                    "height",
                    "chest",
                    "waist",
                    "hip",
                    "inseam",
                    "shoulder",
                    "foot",
                  ].map((k) => (
                    <label key={k} className="capitalize">
                      {k} <span className="optional">{profile.unit}</span>
                      <input
                        type="number"
                        step="0.1"
                        min="0.1"
                        max={profile.unit === "cm" ? 500 : 196}
                        value={
                          profile.measurements[k] === undefined
                            ? ""
                            : Math.round(
                                (profile.measurements[k] /
                                  (profile.unit === "cm" ? 10 : 25.4)) *
                                  10,
                              ) / 10
                        }
                        onChange={(e) => {
                          const m = { ...profile.measurements };
                          if (e.target.value === "") delete m[k];
                          else
                            m[k] =
                              Number(e.target.value) *
                              (profile.unit === "cm" ? 10 : 25.4);
                          setProfile({ ...profile, measurements: m });
                        }}
                      />
                    </label>
                  ))}
                </div>
                <p className="hint">
                  Chest, waist & hip are body circumferences. Other values are
                  lengths; all are stored internally in millimeters.
                </p>
                <div className="button-row">
                  <button className="button primary" disabled={busy}>
                    Save measurements
                  </button>
                  <button
                    className="text-button"
                    type="button"
                    onClick={async () => {
                      if (!window.confirm("Delete all body measurements?"))
                        return;
                      try {
                        setProfile(
                          (
                            await api("/profile/measurements", {
                              method: "DELETE",
                              headers: { "If-Match": String(profile.revision) },
                            })
                          ).data,
                        );
                        notify("Measurements deleted.");
                      } catch (e) {
                        notify((e as Error).message);
                      }
                    }}
                  >
                    Delete measurements
                  </button>
                </div>
              </form>
            </section>
          </>
        )}
        {tab === "data" && (
          <div>
            <section className="settings-card">
              <span className="eyebrow"></span>
              <h2>Export & restore</h2>
              <p className="muted">
                Download your items, outfits, measurements and photos together.
                Store a copy locally or in your own cloud drive.
              </p>
              <a
                className="button secondary"
                href="/api/v1/backups/export"
                download
              >
                <Download size={17} />
                Export collection
              </a>
              <p className="hint">
                Unencrypted JSON archive. Early release limit: 24 MB of photo
                data. Store it privately.
              </p>
              <hr />
              <label className="button secondary">
                <Upload size={17} />
                Choose backup to restore
                <input
                  className="visually-hidden"
                  type="file"
                  accept="application/json,.json,.gz,application/gzip"
                  onChange={async (e) => {
                    const f = e.target.files?.[0];
                    if (!f) return;
                    if (f.size > 48 * 1024 * 1024) {
                      notify("Backup is too large for this early release.");
                      return;
                    }
                    setBusy(true);
                    try {
                      setPreview(
                        (
                          await api("/backups/preview", {
                            method: "POST",
                            body: await readCollectionFile(f),
                          })
                        ).data,
                      );
                    } catch (e) {
                      notify((e as Error).message);
                    } finally {
                      setBusy(false);
                      e.target.value = "";
                    }
                  }}
                />
              </label>
              {preview && (
                <div className="restore-preview">
                  <strong>
                    {preview.items} items · {preview.outfits} outfits
                  </strong>
                  <p>{preview.message}</p>
                  <p>{preview.conflicts} existing item IDs will be kept.</p>
                  <button
                    className="button primary"
                    disabled={busy}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        const r = await api("/backups/apply", {
                          method: "POST",
                          body: JSON.stringify({ token: preview.token }),
                        });
                        notify(`${r.data.imported} records restored.`);
                        setPreview(null);
                        await onChanged();
                      } catch (e) {
                        notify((e as Error).message);
                      } finally {
                        setBusy(false);
                      }
                    }}
                  >
                    Confirm merge restore
                  </button>
                </div>
              )}
            </section>
          </div>
        )}
      </div>
    </div>
  );
}
const missingLabel: Record<string, string> = {
  top: "tops",
  bottom: "lower-half pieces",
  onepiece: "a dress or one-piece",
  outerwear: "jackets or coats",
  footwear: "shoes",
  accessory: "accessories",
  "total clothing-piece count": "the requested piece count",
  "style cohesion": "style connection",
  "color harmony": "color harmony",
};
const formatMissing = (values: string[]) =>
  [...new Set(values)].map((value) => missingLabel[value] || value).join(", ");
const workspacePages = [
  "Closet",
  "Today",
  "Inspiration",
  "Outfits",
  "Settings",
  "Management",
];
const pageFromHash = () =>
  workspacePages.find(
    (p) => p.toLowerCase() === window.location.hash.slice(1).toLowerCase(),
  ) || "Closet";
function App() {
  const [plan, setPlan] = useState(defaultPlan);
  const [management, setManagement] = useState({
    admin: false,
    allowed: false,
  });
  const [accountLabel, setAccountLabel] = useState("Account");
  const [ready, setReady] = useState<boolean | null>(null),
    [page, setPage] = useState(pageFromHash),
    [items, setItems] = useState<Item[]>([]),
    [outfits, setOutfits] = useState<Outfit[]>([]),
    [query, setQuery] = useState(""),
    [filter, setFilter] = useState("all"),
    [availability, setAvailability] = useState("available"),
    [sort, setSort] = useState("newest"),
    [editItem, setEditItem] = useState<Item | null | undefined>(undefined),
    [editOutfit, setEditOutfit] = useState<Outfit | null | undefined>(
      undefined,
    ),
    [initial, setInitial] = useState<string[]>([]),
    [message, setMessage] = useState(""),
    [loading, setLoading] = useState(false),
    [generating, setGenerating] = useState(false),
    [fitFeedback, setFitFeedback] = useState(""),
    [outfitQuery, setOutfitQuery] = useState(""),
    [occasion, setOccasion] = useState("Everyday"),
    [style, setStyle] = useState("Any style"),
    [generated, setGenerated] = useState<any>(null),
    [locked, setLocked] = useState<string[]>([]),
    [error, setError] = useState(""),
    [mobileNav, setMobileNav] = useState(false);
  const navigationRef = useRef<HTMLElement>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const notify = (s: string) => setMessage(s);
  useEffect(() => {
    const update = () => {
      const next = pageFromHash();
      setPage(next === "Management" && !management.allowed ? "Closet" : next);
    };
    window.addEventListener("hashchange", update);
    return () => window.removeEventListener("hashchange", update);
  }, [management.allowed]);
  useEffect(() => {
    if (!ready) return;
    const hash = "#" + page.toLowerCase();
    if (!window.location.hash) window.history.replaceState(null, "", hash);
    else if (window.location.hash !== hash) window.location.hash = hash;
    headingRef.current?.focus({ preventScroll: true });
  }, [page, ready]);
  useEffect(() => {
    if (!mobileNav) return;
    const active = document.activeElement as HTMLElement;
    navigationRef.current
      ?.querySelector<HTMLButtonElement>(".nav-link")
      ?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMobileNav(false);
        e.preventDefault();
      }
      if (e.key !== "Tab") return;
      const elements = Array.from(
        navigationRef.current?.querySelectorAll<HTMLElement>(
          "a[href],button:not(:disabled)",
        ) || [],
      ).filter((el) => el.getClientRects().length);
      const first = elements[0],
        last = elements[elements.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last?.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first?.focus();
      }
    };
    const resize = () => {
      if (window.innerWidth > 620) setMobileNav(false);
    };
    document.addEventListener("keydown", key);
    window.addEventListener("resize", resize);
    return () => {
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", resize);
      active?.focus();
    };
  }, [mobileNav]);
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [page]);
  const load = async () => {
    setLoading(true);
    try {
      let all: Item[] = [],
        cursor: string | null = null;
      do {
        const r = await api(
          "/items?limit=100" + (cursor ? "&cursor=" + cursor : ""),
        );
        all = [...all, ...r.data];
        cursor = r.meta.nextCursor;
      } while (cursor);
      setItems(all);
      setLocked((previous) =>
        previous.filter((id) => all.some((i) => i.id === id)),
      );
      setGenerated((previous: { itemIds: string[] } | null) =>
        previous &&
        previous.itemIds.every((id: string) => all.some((i) => i.id === id))
          ? previous
          : null,
      );
      setOutfits((await api("/outfits")).data);
      setError("");
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setLoading(false);
    }
  };
  useEffect(() => {
    api("/auth/session")
      .then((r) => {
        setCSRF(r.data.csrf);
        api("/appearance").then((a) =>
          applyAppearance(a.data.personal || a.data.default),
        );
        setReady(true);
      })
      .catch(() => setReady(false));
  }, []);
  useEffect(() => {
    if (ready) {
      load();
      api("/auth/security").then((r) => {
        setAccountLabel(r.data.role === "admin" ? "admin" : r.data.username);
        setManagement({
          admin: r.data.role === "admin",
          allowed: r.data.canManageOthers,
        });
        if (!r.data.canManageOthers)
          setPage((p) => (p === "Management" ? "Closet" : p));
      });
      api("/generation/preferences").then((r) => {
        setPlan({
          ...defaultPlan,
          ...r.data,
          layers: r.data.layers || defaultPlan.layers,
        });
        setOccasion(r.data.occasion);
        setStyle(r.data.style);
      });
    }
  }, [ready]);
  useEffect(() => {
    if (!ready) return;
    const t = setInterval(() => {
      api("/auth/security")
        .then((r) => {
          setManagement({
            admin: r.data.role === "admin",
            allowed: r.data.canManageOthers,
          });
          if (!r.data.canManageOthers)
            setPage((p) => (p === "Management" ? "Closet" : p));
        })
        .catch(() => {});
      api("/processing/versions")
        .then((r) =>
          setItems((previous) =>
            previous.map((i) => ({
              ...i,
              photoVersion: r.data[i.id] || String(i.revision),
            })),
          ),
        )
        .catch(() => {});
    }, 4000);
    return () => clearInterval(t);
  }, [ready]);
  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(""), 7000);
    return () => clearTimeout(t);
  }, [message]);
  if (ready === null)
    return (
      <div className="boot">
        <Shirt />
        <p>Opening your closet…</p>
      </div>
    );
  if (!ready)
    return (
      <Auth
        onReady={() => {
          api("/appearance").then((a) =>
            applyAppearance(a.data.personal || a.data.default),
          );
          setReady(true);
        }}
      />
    );
  const visible = items
    .filter(
      (i) =>
        (availability === "all" ||
          (availability === "available"
            ? i.status !== "archived"
            : i.favorite)) &&
        (filter === "all" ||
          (filter === "cosmetics"
            ? category(i.categoryId)?.slot === "cosmetic"
            : filter === "bottoms"
              ? ["bottoms", "shorts", "skirts"].includes(i.categoryId || "")
              : i.categoryId === filter)) &&
        [i.name, i.brand, ...i.tags, ...i.styles]
          .join(" ")
          .toLowerCase()
          .includes(query.toLowerCase()),
    )
    .sort((a, b) =>
      sort === "name"
        ? a.name.localeCompare(b.name)
        : sort === "favorites"
          ? Number(b.favorite) - Number(a.favorite)
          : 0,
    );
  const filteredOutfits = outfits.filter((o) =>
    [o.name, o.occasion, o.ownerName || ""]
      .join(" ")
      .toLowerCase()
      .includes(outfitQuery.trim().toLowerCase()),
  );
  const current = items.filter((i) => generated?.itemIds.includes(i.id));
  const active = items.filter((i) => i.status !== "archived");
  const tabs = [
    ["all", "All pieces"],
    ["tops", "Tops"],
    ["bottoms", "Lower half"],
    ["onepiece", "Dresses"],
    ["outerwear", "Jackets / coats"],
    ["footwear", "Shoes"],
    ["accessories", "Accessories"],
    ["cosmetics", "Beauty"],
  ];
  const titles: Record<string, [string, string]> = {
    Closet: [
      "Closet",
      `${active.length} ${active.length === 1 ? "item" : "items"}`,
    ],
    Today: ["Outfit generator", "Choose an occasion and style."],
    Inspiration: ["Inspiration", "Explore looks, clothing and beauty."],
    Outfits: ["Outfits", `${outfits.length} saved`],
    Settings: ["Settings", ""],
    Management: [
      "Management",
      "Accounts and permissions you are allowed to manage.",
    ],
  };
  return (
    <div className="app">
      <button className="skip-link" onClick={() => headingRef.current?.focus()}>
        Skip to workspace
      </button>
      {mobileNav && (
        <button
          className="navigation-backdrop"
          aria-label="Dismiss navigation"
          onClick={() => setMobileNav(false)}
        />
      )}
      <aside
        ref={navigationRef}
        id="workspace-navigation"
        aria-label="Workspace navigation"
        role={mobileNav ? "dialog" : undefined}
        aria-modal={mobileNav || undefined}
        className={mobileNav ? "sidebar mobile-open" : "sidebar"}
      >
        <a
          className="brand"
          href="#"
          onClick={(e) => {
            e.preventDefault();
            setPage("Closet");
          }}
        >
          <span className="brand-mark">
            <Shirt size={23} />
          </span>
          fashionably<span>quick</span>
          <i>®</i>
        </a>
        <button
          className="icon-button mobile-close"
          aria-label="Close menu"
          onClick={() => setMobileNav(false)}
        >
          <X size={18} />
        </button>
        <span className="nav-caption">WORKSPACE</span>
        <nav>
          {[
            { name: "Today", icon: Sparkles },
            { name: "Inspiration", icon: Search },
            { name: "Closet", icon: LayoutGrid },
            { name: "Outfits", icon: Bookmark },
            ...(management.allowed
              ? [{ name: "Management", icon: Settings }]
              : []),
          ].map(({ name, icon: Icon }) => (
            <button
              className={page === name ? "nav-link active" : "nav-link"}
              key={name}
              aria-current={page === name ? "page" : undefined}
              onClick={() => {
                setPage(name);
                setMobileNav(false);
              }}
            >
              <Icon size={19} />
              {name}
              {name === "Closet" && <span>{active.length}</span>}
            </button>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <button
            className={page === "Settings" ? "nav-link active" : "nav-link"}
            aria-current={page === "Settings" ? "page" : undefined}
            onClick={() => {
              setPage("Settings");
              setMobileNav(false);
            }}
          >
            <Settings size={18} />
            Settings
          </button>
          <div className="profile">
            <span className="avatar">
              {accountLabel.charAt(0).toUpperCase()}
            </span>
            <div>
              <strong>{accountLabel}</strong>
              <small>
                <span className="status-dot" /> Private collection
              </small>
            </div>
            <button
              className="icon-button"
              aria-label="Sign out"
              onClick={async () => {
                try {
                  await api("/auth/logout", { method: "POST" });
                  setManagement({ admin: false, allowed: false });
                  setMobileNav(false);
                  setPlan(defaultPlan);
                  setOccasion("Everyday");
                  setStyle("Any style");
                  setOutfitQuery("");
                  setQuery("");
                  setFilter("all");
                  setAvailability("available");
                  setFitFeedback("");
                  setAccountLabel("Account");
                  setItems([]);
                  setOutfits([]);
                  setGenerated(null);
                  setLocked([]);
                  setPage("Closet");
                  setReady(false);
                } catch (e) {
                  notify((e as Error).message);
                }
              }}
            >
              <LogOut size={17} />
            </button>
          </div>
        </div>
      </aside>
      <div className="main" inert={mobileNav}>
        <header className="topbar">
          <button
            className="icon-button mobile-menu"
            aria-label="Toggle navigation"
            aria-expanded={mobileNav}
            aria-controls="workspace-navigation"
            onClick={() => setMobileNav(!mobileNav)}
          >
            <Menu />
          </button>
          <span>
            Workspace <span className="breadcrumb">/</span>{" "}
            <strong>{page === "Closet" ? "My closet" : page}</strong>
          </span>
        </header>
        <main className="content">
          <div className="page-heading">
            <div>
              <h1 ref={headingRef} tabIndex={-1}>
                {titles[page][0]}
              </h1>
              <p>{titles[page][1]}</p>
            </div>
            {page !== "Settings" &&
              page !== "Management" &&
              page !== "Inspiration" && (
                <button
                  className="button primary"
                  onClick={() => {
                    if (page === "Outfits") {
                      setInitial([]);
                      setEditOutfit(null);
                    } else setEditItem(null);
                  }}
                >
                  <Plus size={17} />
                  {page === "Outfits" ? "New outfit" : "Add item"}
                </button>
              )}
          </div>
          {error && (
            <div className="error" role="alert">
              {error}
              <button onClick={load}>Retry</button>
            </div>
          )}
          {page === "Closet" && (
            <>
              <div className="collection-heading">
                <div>
                  <h2>
                    Inventory <span className="count">{active.length}</span>
                  </h2>
                  <p></p>
                </div>
                <div className="segmented">
                  <button
                    className={availability === "available" ? "selected" : ""}
                    onClick={() => setAvailability("available")}
                  >
                    Current
                  </button>
                  <button
                    className={availability === "favorites" ? "selected" : ""}
                    onClick={() => setAvailability("favorites")}
                  >
                    Favorites
                  </button>
                  <button
                    className={availability === "all" ? "selected" : ""}
                    onClick={() => setAvailability("all")}
                  >
                    Including archived
                  </button>
                </div>
              </div>
              <div className="collection-controls">
                <div className="tabs" role="group" aria-label="Category">
                  {tabs.map(([id, label]) => (
                    <button
                      key={id}
                      className={filter === id ? "active" : ""}
                      onClick={() => setFilter(id)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                <div className="search-tools">
                  <label className="search">
                    <Search size={16} />
                    <input
                      placeholder="Find a piece…"
                      aria-label="Search your closet"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                    />
                    {query && (
                      <button
                        className="icon-button"
                        onClick={() => setQuery("")}
                        aria-label="Clear search"
                      >
                        <X size={14} />
                      </button>
                    )}
                  </label>
                  <label className="sort">
                    <SlidersHorizontal size={15} />
                    <select
                      aria-label="Sort pieces"
                      value={sort}
                      onChange={(e) => setSort(e.target.value)}
                    >
                      <option value="newest">Newest first</option>
                      <option value="name">Name A–Z</option>
                      <option value="favorites">Favorites first</option>
                    </select>
                  </label>
                </div>
              </div>
              <div className="results-line">
                <span>
                  {loading
                    ? "Opening your collection…"
                    : `${visible.length} ${visible.length === 1 ? "piece" : "pieces"} in view`}
                </span>
                <span>
                  <LockKeyhole size={12} /> Local inventory
                </span>
              </div>
              {visible.length > 0 ? (
                <div className="inventory-grid">
                  {visible.map((i) => (
                    <article className="item-card" key={i.id}>
                      <div
                        className="item-image"
                        style={{ background: i.color + "0e" }}
                      >
                        {!i.readOnly && (
                          <button
                            className={
                              "favorite " + (i.favorite ? "is-favorite" : "")
                            }
                            aria-label={
                              (i.favorite ? "Unfavorite " : "Favorite ") +
                              i.name
                            }
                            onClick={async () => {
                              try {
                                await api("/items/" + i.id, {
                                  method: "PATCH",
                                  headers: { "If-Match": String(i.revision) },
                                  body: JSON.stringify({
                                    favorite: !i.favorite,
                                  }),
                                });
                                await load();
                              } catch (e) {
                                notify((e as Error).message);
                              }
                            }}
                          >
                            <Heart
                              size={16}
                              fill={i.favorite ? "currentColor" : "none"}
                            />
                          </button>
                        )}
                        {i.status !== "active" && (
                          <span className="availability">{i.status}</span>
                        )}
                        <button
                          className="image-button"
                          onClick={() => setEditItem(i)}
                          aria-label={(i.readOnly ? "View " : "Edit ") + i.name}
                        >
                          <ItemPicture item={i} />
                        </button>
                        <span className="card-category">
                          {category(i.categoryId)?.label || "Your piece"}
                        </span>
                      </div>
                      <div className="item-info">
                        <button onClick={() => setEditItem(i)}>{i.name}</button>
                        <span
                          className="color-dot"
                          style={{ background: i.color }}
                          title={"Main color " + i.color}
                        />
                        <p>
                          {[i.brand, i.size || i.shade]
                            .filter(Boolean)
                            .join(" · ") || "No brand or size"}
                        </p>
                        <div className="card-tags">
                          <span>
                            {i.ownerName || "My inventory"}
                            {i.readOnly ? " · shared" : ""}
                          </span>
                          {i.styles.slice(0, 2).map((s) => (
                            <span key={s}>{s}</span>
                          ))}
                        </div>
                      </div>
                    </article>
                  ))}
                </div>
              ) : (
                <section className="empty-state">
                  <div className="empty-illustration">
                    <Garment item={{ categoryId: "tops", color: "#c3b0a0" }} />
                    <span>
                      <Plus size={20} />
                    </span>
                  </div>
                  <span className="eyebrow">
                    {items.length
                      ? "LET’S TRY SOMETHING ELSE"
                      : "EVERY GREAT CLOSET STARTS WITH ONE PIECE"}
                  </span>
                  <h2>{items.length ? "No pieces found." : "No items yet."}</h2>
                  <p>
                    {items.length
                      ? "Try a different search or clear your filters."
                      : "Add clothing or cosmetics to your inventory."}
                  </p>
                  <button
                    className="button primary"
                    onClick={() => {
                      if (items.length) {
                        setQuery("");
                        setFilter("all");
                        setAvailability("all");
                      } else setEditItem(null);
                    }}
                  >
                    <Plus size={16} />
                    {items.length ? "Clear filters" : "Add item"}
                  </button>
                </section>
              )}
            </>
          )}
          {page === "Today" && (
            <div className="today-layout">
              <section className="settings-card generation-controls">
                <fieldset className="generation-fields" disabled={generating}>
                  <div className="generation-heading">
                    <h2>Build a look</h2>{" "}
                    <button
                      className="button primary"
                      disabled={loading || generating}
                      onClick={async () => {
                        setGenerating(true);
                        setFitFeedback("");
                        setGenerated(null);
                        setFitFeedback("");
                        try {
                          await api("/generation/preferences", {
                            method: "PUT",
                            body: JSON.stringify({ ...plan, occasion, style }),
                          });
                          const result = (
                            await api("/outfit-generations", {
                              method: "POST",
                              body: JSON.stringify({
                                ...plan,
                                seed: crypto.randomUUID(),
                                occasion,
                                style,
                                lockedItemIds: locked,
                              }),
                            })
                          ).data;
                          setGenerated(result.itemIds.length ? result : null);
                          if (result.notice)
                            setFitFeedback(
                              result.notice +
                                (result.missing.length
                                  ? " Missing: " + formatMissing(result.missing)
                                  : ""),
                            );
                        } catch (e) {
                          setFitFeedback((e as Error).message);
                        } finally {
                          setGenerating(false);
                        }
                      }}
                    >
                      <Sparkles size={17} />
                      {generating
                        ? "Generating…"
                        : generated
                          ? "Regenerate"
                          : "Generate"}
                    </button>
                  </div>
                  {fitFeedback && (
                    <p role="status" className="inline-notice">
                      {fitFeedback}
                    </p>
                  )}
                  <div className="two-col generation-context">
                    <label>
                      Occasion
                      <select
                        value={occasion}
                        onChange={(e) => {
                          setOccasion(e.target.value);
                          setGenerated(null);
                          setFitFeedback("");
                        }}
                      >
                        {[
                          "Everyday",
                          "Work",
                          "Date night",
                          "Party",
                          "Wedding",
                          "Outdoors",
                          "Travel",
                          "Exercise",
                          "Lounge",
                        ].map((s) => (
                          <option key={s}>{s}</option>
                        ))}
                      </select>
                    </label>
                    <label>
                      Style
                      <select
                        value={style}
                        onChange={(e) => {
                          setStyle(e.target.value);
                          setGenerated(null);
                          setFitFeedback("");
                        }}
                      >
                        {["Any style", ...styles].map((s) => (
                          <option key={s}>{s}</option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <LayerControls
                    value={plan}
                    onChange={(value) => {
                      setPlan(value);
                      setGenerated(null);
                      setFitFeedback("");
                      api("/generation/preferences", {
                        method: "PUT",
                        body: JSON.stringify({ ...value, occasion, style }),
                      }).catch((e) => notify(e.message));
                    }}
                  />
                  <p className="hint">
                    We use the occasion and style tags you’ve given your pieces.
                    Add tags for more personal results.
                  </p>

                  {generated && (
                    <>
                      <hr />
                      <strong>
                        {generated.status === "complete"
                          ? "Complete outfit"
                          : generated.status === "noMatch"
                            ? "Your closet needs a few pieces."
                            : "Partial outfit"}
                      </strong>
                      {generated.missing.length > 0 && (
                        <p className="hint">
                          Missing: {formatMissing(generated.missing)}. Add item
                          or finish this look yourself.
                        </p>
                      )}
                      {generated.reasons.map((s: string) => (
                        <p className="reason" key={s}>
                          <Check size={14} />
                          {s}
                        </p>
                      ))}
                    </>
                  )}
                </fieldset>
              </section>
              <section className="look-result">
                <div className="look-preview">
                  <span className="eyebrow">PREVIEW</span>
                  <Silhouette items={current} />
                  <p className="hint">
                    Illustrative composition, not a fit prediction.
                  </p>
                </div>
                <div className="look-pieces">
                  <h3>Selected items</h3>
                  {current.length === 0 ? (
                    <p className="muted">No result yet.</p>
                  ) : (
                    current.map((i) => (
                      <div className="look-piece" key={i.id}>
                        <div>
                          <ItemPicture item={i} />
                        </div>
                        <span>
                          <strong>{i.name}</strong>
                          <small>{category(i.categoryId)?.label}</small>
                        </span>
                        <button
                          className={
                            "icon-button " +
                            (locked.includes(i.id) ? "locked" : "")
                          }
                          title={
                            locked.includes(i.id)
                              ? "Unlock piece"
                              : "Keep this piece in the next suggestion"
                          }
                          aria-label={
                            (locked.includes(i.id) ? "Unlock " : "Lock ") +
                            i.name
                          }
                          onClick={() =>
                            setLocked(
                              locked.includes(i.id)
                                ? locked.filter((id) => id !== i.id)
                                : [...locked, i.id],
                            )
                          }
                        >
                          {locked.includes(i.id) ? (
                            <Lock size={17} />
                          ) : (
                            <Unlock size={17} />
                          )}
                        </button>
                      </div>
                    ))
                  )}
                  {current.length > 0 && (
                    <div className="button-stack">
                      <button
                        className="button primary"
                        onClick={() => {
                          setInitial(generated.itemIds);
                          setEditOutfit(null);
                        }}
                      >
                        <Bookmark size={16} />
                        Make it an outfit
                      </button>
                      <button
                        className="button secondary"
                        onClick={async () => {
                          try {
                            await api("/wear-events", {
                              method: "POST",
                              body: JSON.stringify({
                                date: new Date().toLocaleDateString("en-CA"),
                                itemIds: generated.itemIds,
                              }),
                            });
                            notify("Today’s look recorded.");
                          } catch (e) {
                            notify((e as Error).message);
                          }
                        }}
                      >
                        <Check size={16} />I wore this
                      </button>
                    </div>
                  )}
                </div>
              </section>
            </div>
          )}
          {page === "Outfits" &&
            (outfits.length ? (
              <>
                <div className="outfit-toolbar">
                  <label>
                    Search outfits
                    <input
                      type="search"
                      value={outfitQuery}
                      onChange={(e) => setOutfitQuery(e.target.value)}
                      placeholder="Name, occasion or owner"
                    />
                  </label>
                  <span className="hint" role="status">
                    {filteredOutfits.length} of {outfits.length} outfits
                  </span>
                  {outfitQuery && (
                    <button
                      className="button secondary"
                      onClick={() => setOutfitQuery("")}
                    >
                      Clear search
                    </button>
                  )}
                </div>
                <div className="outfits-grid">
                  {filteredOutfits.map((o) => (
                    <article className="outfit-card" key={o.id}>
                      <button
                        className="outfit-preview"
                        onClick={() => setEditOutfit(o)}
                        aria-label={(o.readOnly ? "View " : "Edit ") + o.name}
                      >
                        <Silhouette
                          items={items.filter((i) => o.itemIds.includes(i.id))}
                        />
                      </button>
                      <div>
                        <h3>{o.name}</h3>
                        <p className="hint">
                          {o.ownerName || "My outfits"}
                          {o.readOnly ? " · shared" : ""}
                        </p>
                        <p className="muted">
                          {o.itemIds.length} pieces ·{" "}
                          {o.occasion || "Any occasion"}
                        </p>
                        {((o.missingItems?.length || 0) > 0 ||
                          o.itemIds.some(
                            (id) =>
                              !items.find(
                                (i) => i.id === id && i.status === "active",
                              ),
                          )) && (
                          <p className="hint">
                            Some items are missing, unavailable or archived.
                          </p>
                        )}
                        <div className="button-row">
                          <button
                            className="text-button"
                            onClick={() => setEditOutfit(o)}
                          >
                            Open outfit <ArrowUpRight size={15} />
                          </button>
                          {!o.readOnly && (
                            <button
                              className="icon-button"
                              aria-label={"Delete " + o.name}
                              onClick={async () => {
                                if (
                                  !confirm(
                                    "Delete this saved outfit? Your items will stay in your closet.",
                                  )
                                )
                                  return;
                                try {
                                  await api("/outfits/" + o.id, {
                                    method: "DELETE",
                                    headers: { "If-Match": String(o.revision) },
                                  });
                                  await load();
                                } catch (e) {
                                  notify((e as Error).message);
                                }
                              }}
                            >
                              <Trash2 size={16} />
                            </button>
                          )}
                        </div>
                      </div>
                    </article>
                  ))}
                </div>
                {!filteredOutfits.length && (
                  <p className="inline-notice">
                    No outfits match this search. Clear it to see your saved
                    looks.
                  </p>
                )}
              </>
            ) : (
              <section className="empty-state">
                <div className="round-icon">
                  <Bookmark />
                </div>
                <span className="eyebrow"></span>
                <h2>No outfits yet.</h2>
                <p>
                  Choose items from your closet and save a look to wear again.
                </p>
                <button
                  className="button primary"
                  onClick={() => {
                    setInitial([]);
                    setEditOutfit(null);
                  }}
                >
                  <Plus size={16} />
                  Create outfit
                </button>
              </section>
            ))}
          <div hidden={page !== "Inspiration"}>
            <Inspiration />
          </div>
          {page === "Management" && management.allowed && (
            <Management admin={management.admin} />
          )}
          {page === "Settings" && (
            <SettingsPanel notify={notify} items={items} onChanged={load} />
          )}
        </main>
      </div>
      {editItem !== undefined && (
        <ItemForm
          item={editItem}
          onClose={() => setEditItem(undefined)}
          onSaved={load}
        />
      )}{" "}
      {editOutfit !== undefined && (
        <Composer
          items={items}
          outfit={editOutfit}
          initial={initial}
          onClose={() => setEditOutfit(undefined)}
          onSaved={load}
        />
      )}{" "}
      {message && (
        <div className="toast" role="status">
          <CheckCircle2 size={18} />
          <span>{message}</span>
          <button
            aria-label="Dismiss notification"
            onClick={() => setMessage("")}
          >
            <X size={16} />
          </button>
        </div>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
