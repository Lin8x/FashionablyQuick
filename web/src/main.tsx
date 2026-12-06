import { t } from "./i18n";
import { BackupSettings, runScheduledBackup } from "./backups";
import { startUpdateChecks } from "./native";
import { LockSettings } from "./settings-lock";
import { SafetyCard } from "./safety";
import { SectionTabs } from "./tabs";
import { LayerControls, defaultPlan } from "./layers";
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
import { categories, styles } from "./taxonomy";
import { Photo } from "./media";
import "./style.css";
import "./design.css";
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
import { api } from "./api";
import { applyAppearance, ThemePicker, InventorySettings } from "./controls";
import { Start } from "./start";
import { SyncSettings } from "./settings-sync";
import { About } from "./about";
import { SharingSettings } from "./settings-sharing";
import { CommandPalette } from "./palette";
import { registerServiceWorker, onUpdate, applyUpdate } from "./updates";
import { startAutoSync, syncNow, syncState } from "./sync";
import { isOpen } from "./session";
import { call, native } from "./core/client";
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
      aria-label={item.name || t("main-item-illustration")}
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
    <Photo
      photoId={item.photos[0].id}
      itemId={item.id}
      cutout={item.removeBackground !== false}
      version={item.photoVersion || String(item.revision)}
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
          <span className="eyebrow">{t("main-your-personal-collection")}</span>
          <h2 id={titleId}>{title}</h2>
        </div>
        <button
          className="icon-button"
          onClick={onClose}
          aria-label={t("main-close-dialog")}
          disabled={busy}
        >
          <X size={21} />
        </button>
      </div>
      {children}
    </dialog>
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
      title={readOnly ? t("main-view-shared-item") : item ? t("main-edit-item") : t("main-add-item")}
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
            setError(t("main-x-any-item-already-saved", { message: (e as Error).message }));
          } finally {
            setBusy(false);
          }
        }}
      >
        {readOnly && (
          <p className="inline-notice">
            {t("main-shared-item", { owner: item?.ownerName || t("main-another-account") })}</p>
        )}
        <fieldset className="item-fields" disabled={readOnly || busy}>
          <div className="item-form-grid">
            <div>
              <label className="upload-zone">
                {preview ? (
                  <img src={preview} alt={t("main-selected-photo")} />
                ) : form.photos[0] && saved ? (
                  <Photo
                    photoId={form.photos[0].id}
                    itemId={saved.id}
                    cutout={form.removeBackground !== false}
                    version={jobs.map((j) => j.updatedAt).join(",")}
                    alt={form.name}
                  />
                ) : (
                  <>
                    <div className="round-icon">
                      <Camera />
                    </div>
                    <strong>{t("main-item-photos")}</strong>
                    <span>{t("main-take-a-photo-or-choose")}</span>
                    <small>{t("main-jpeg-png-webp-up-to")}</small>
                  </>
                )}
                <input
                  type="file"
                  accept="image/jpeg,image/png,image/webp"
                  multiple
                  onChange={(e) => {
                    const selected = Array.from(e.target.files || []);
                    if (selected.length + form.photos.length > 8) {
                      setError(t("main-choose-up-to-eight-photos"));
                      return;
                    }
                    setFiles(selected);
                  }}
                />
              </label>
              <p className="hint">
                {files.length
                  ? `${t("main-photos-selected", { count: files.length })} `
                  : ""}
                {t("main-photos-retain-an-original-copy")} {ai
                  ? t("main-local-background-removal-runs-after")
                  : t("main-local-removal-needs-the-host")}
              </p>
              {jobs.length > 0 && (
                <div className="processing-status">
                  {jobs.slice(0, 3).map((j) => (
                    <div key={j.id}>
                      <strong>
                        {j.state === "succeeded"
                          ? t("main-background-removed")
                          : j.state === "failed"
                            ? t("main-original-photo-retained")
                            : j.state === "running"
                              ? t("main-removing-background")
                              : t("main-queued-for-processing")}
                      </strong>
                      {j.message && <p>{j.message}</p>}
                      {j.suggestions?.colors?.length > 0 && (
                        <>
                          <p>
                            {t("main-suggested-foreground-colors-choose-one")}</p>
                          <div className="palette">
                            {j.suggestions.colors.map((c: string) => (
                              <button
                                type="button"
                                key={c}
                                aria-label={t("main-use-suggested-color-x", { c })}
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
                  {t("main-process-photos-again")}{" "}<RotateCw size={13} />
                </button>
              )}
              {form.photos.length > 1 && (
                <div className="photo-strip">
                  {form.photos.map((p) =>
                    saved ? (
                      <Photo
                        key={p.id}
                        photoId={p.id}
                        itemId={saved.id}
                        cutout={false}
                        version={jobs.map((j) => j.updatedAt).join(",")}
                        alt={t("main-additional-item-view")}
                      />
                    ) : null,
                  )}
                </div>
              )}
            </div>
            <div className="form-fields">
              <label>
                {t("main-name")}{" "}<span className="required">{t("main-required")}</span>
                <input
                  autoFocus
                  required
                  maxLength={160}
                  value={form.name}
                  onChange={(e) => set("name", e.target.value)}
                  placeholder={t("main-e-g-my-favorite-linen")}
                />
              </label>
              <div className="two-col">
                <label>
                  {t("main-category")}<select
                    value={form.categoryId || ""}
                    onChange={(e) => set("categoryId", e.target.value || null)}
                  >
                    <option value="">{t("main-not-sure-yet")}</option>
                    {categories.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {t("main-brand")}{" "}<span className="optional">{t("main-optional")}</span>
                  <input
                    value={form.brand}
                    onChange={(e) => set("brand", e.target.value)}
                    placeholder={t("main-who-made-it")}
                  />
                </label>
              </div>
              <div className="two-col">
                <label>
                  {t("main-main-color")}<div className="color-input">
                    <input
                      type="color"
                      value={form.color}
                      onChange={(e) => set("color", e.target.value)}
                    />
                    <span>{form.color.toUpperCase()}</span>
                  </div>
                </label>
                <label>
                  {t("main-accent-color")}<div className="color-input">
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
                      {form.secondaryColor ? t("main-clear") : t("main-optional-2")}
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
                            job.message || t("main-foreground-masking-failed"),
                          );
                        if (job.state === "succeeded") break;
                      }
                    }
                    throw new Error(
                      t("main-color-extraction-timed-out-try"),
                    );
                  } catch (e) {
                    if (activePicker.current) setError((e as Error).message);
                  } finally {
                    if (activePicker.current) setPickingColors(false);
                  }
                }}
              >
                {pickingColors
                  ? t("main-finding-foreground-colors")
                  : t("main-repick-primary-secondary-colors")}
              </button>
              <p className="hint">
                {t("main-save-a-photo-first-uses")}</p>
              <section className="field-group">
                <h3>
                  {t("main-style-tags")}{" "}<span className="muted">{t("main-optional-3")}</span>
                </h3>
                <div
                  className="tag-picker"
                  role="group"
                  aria-label={t("main-style-tags")}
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
                {t("main-automatically-remove-background-for-this")}</label>
              <label>
                {t("main-availability")}<select
                  value={form.status}
                  onChange={(e) => set("status", e.target.value)}
                >
                  {["active", "laundry", "unavailable", "archived"].map((s) => (
                    <option key={s} value={s}>
                      {s === "active"
                        ? t("main-ready-to-wear")
                        : s.charAt(0).toUpperCase() + s.slice(1)}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </div>
          <label>
            {t("main-tags-optional-separated-by-commas")}<input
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
              {t("main-a-few-more-details")}{" "}<span>{t("main-size-materials-cosmetics-notes")}</span>
            </summary>
            <div className="two-col">
              <label>
                {cosmetic ? t("main-shade-name") : t("main-size-label")}
                <input
                  value={cosmetic ? form.shade : form.size}
                  onChange={(e) =>
                    set(cosmetic ? "shade" : "size", e.target.value)
                  }
                />
              </label>
              <label>
                {cosmetic ? t("main-finish") : t("main-fabric-material")}
                <input
                  value={cosmetic ? form.finish : form.fabric}
                  onChange={(e) =>
                    set(cosmetic ? "finish" : "fabric", e.target.value)
                  }
                />
              </label>
              <label>
                {t("main-occasion")}<input
                  value={form.occasion}
                  onChange={(e) => set("occasion", e.target.value)}
                  placeholder={t("main-everyday-work-a-night-out")}
                />
              </label>
              {cosmetic ? (
                <>
                  <label>
                    {t("main-opened-on")}<input
                      type="date"
                      value={form.openedOn}
                      onChange={(e) => set("openedOn", e.target.value)}
                    />
                  </label>
                  <label>
                    {t("main-label-expiry-date")}<input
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
                    {t("main-exclude-from-suggestions")}</label>
                </>
              ) : (
                <label>
                  {t("main-garment-measurements")}<textarea
                    value={form.garmentMeasurements}
                    onChange={(e) => set("garmentMeasurements", e.target.value)}
                    placeholder={t("main-e-g-chest-54-cm")}
                  />
                </label>
              )}
              <label>
                {t("main-notes")}<textarea
                  value={form.notes}
                  onChange={(e) => set("notes", e.target.value)}
                  placeholder={t("main-anything-that-makes-this-piece")}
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
            <strong>{t("main-you-have-unsaved-changes")}</strong>
            <p>
              {t("main-keep-editing-or-discard-this")}</p>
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
                {t("main-keep-editing")}</button>
              <button
                type="button"
                className="button danger"
                disabled={busy}
                onClick={onClose}
              >
                {t("main-discard-changes")}</button>
            </div>
          </div>
        )}
        <div className="modal-footer">
          <span>
            <LockKeyhole size={13} /> {" "}{t("main-your-collection-stays-on-your")}</span>
          <button
            type="button"
            className="button secondary"
            onClick={requestClose}
            disabled={busy}
          >
            {readOnly ? t("main-close") : t("main-cancel")}
          </button>
          {!readOnly && (
            <button className="button primary" disabled={busy}>
              {busy ? t("main-saving") : saved ? t("main-save-changes") : t("main-add-to-my-closet")}
              <Check size={16} />
            </button>
          )}
        </div>
      </form>
    </Modal>
  );
}
/** An outfit as a flat lay: every piece in the same-size square tile, in dressing order
 * (outer layer, one-piece or top, bottom, shoes, then accessories and cosmetics), so photos of
 * any shape line up. Replaces the body silhouette, which sized pieces differently. */
const LAY_ORDER = ["outerwear", "onepiece", "top", "base", "bottom", "footwear", "accessory", "cosmetic", "other"];
function FlatLay({
  items,
  compact = false,
  label,
  locked,
  onToggleLock,
}: {
  items: Item[];
  compact?: boolean;
  label?: string;
  locked?: string[];
  onToggleLock?: (id: string) => void;
}) {
  const sorted = [...items].sort(
    (a, b) => LAY_ORDER.indexOf(category(a.categoryId)?.slot || "other") - LAY_ORDER.indexOf(category(b.categoryId)?.slot || "other"),
  );
  if (!sorted.length)
    return (
      <div className={compact ? "flat-lay compact empty" : "flat-lay empty"}>
        <span>{t("main-select-items-to-preview")}</span>
      </div>
    );
  return (
    <ul className={compact ? "flat-lay compact" : "flat-lay"} aria-label={label}>
      {sorted.map((i) => (
        <li key={i.id} className="flat-lay-tile">
          <span className="flat-lay-picture">
            <ItemPicture item={i} />
          </span>
          {!compact && <span className="flat-lay-name">{i.name}</span>}
          {onToggleLock && (
            <button
              type="button"
              className={locked?.includes(i.id) ? "flat-lay-lock locked" : "flat-lay-lock"}
              title={locked?.includes(i.id) ? t("main-unlock-piece") : t("main-keep-this-piece-in-the")}
              aria-label={locked?.includes(i.id) ? t("outfit-unlock-x", { name: i.name }) : t("outfit-lock-x", { name: i.name })}
              aria-pressed={!!locked?.includes(i.id)}
              onClick={() => onToggleLock(i.id)}
            >
              {locked?.includes(i.id) ? <Lock size={16} /> : <Unlock size={16} />}
            </button>
          )}
        </li>
      ))}
    </ul>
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
        readOnly ? t("main-view-shared-outfit") : outfit ? t("main-edit-outfit") : t("main-new-outfit")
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
          {t("main-outfit-name")}<input
            required
            readOnly={readOnly}
            maxLength={160}
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t("main-sunday-at-the-flower-market")}
          />
        </label>
        {readOnly && (
          <p className="inline-notice">
            {t("main-shared-outfit", { owner: outfit?.ownerName || t("main-another-account") })}</p>
        )}
        <div className="two-col">
          <label>
            {t("main-occasion-optional")}<input
              value={occasion}
              readOnly={readOnly}
              onChange={(e) => setOccasion(e.target.value)}
              maxLength={160}
            />
          </label>
          <label>
            {t("main-notes-optional")}<textarea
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
            <FlatLay items={chosen} />
            <p className="hint">
              {t("main-illustrative-composition-fit-drape-colors")}</p>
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
              {readOnly ? t("main-outfit-pieces") : t("main-choose-pieces-from-your-closet")}{" "}
              <span className="count">{ids.length}</span>
            </p>
            <label>
              {t("main-find-a-piece")}<input
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t("main-name-category-or-tag")}
              />
            </label>
            <div className="composer-items">
              {!!items.length && !pickerItems.length && (
                <p className="hint">
                  {t("main-no-pieces-match-this-search")}</p>
              )}
              {items.length === 0 && (
                <p>{t("main-add-a-few-pieces-to")}</p>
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
                      {category(i.categoryId)?.label || t("main-uncategorized")}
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
            <strong>{t("main-you-have-unsaved-changes")}</strong>
            <p>
              {t("main-keep-editing-or-discard-this")}</p>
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
                {t("main-keep-editing")}</button>
              <button
                type="button"
                className="button danger"
                disabled={busy}
                onClick={onClose}
              >
                {t("main-discard-changes")}</button>
            </div>
          </div>
        )}
        <div className="modal-footer">
          <span>{t("main-x-pieces-selected-maximum-30", { length: chosen.length })}</span>
          <button
            type="button"
            className="button secondary"
            onClick={requestClose}
            disabled={busy}
          >
            {readOnly ? t("main-close") : t("main-cancel")}
          </button>
          {!readOnly && (
            <button className="button primary" disabled={busy}>
              {busy ? t("main-saving") : t("main-save-outfit")}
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
  const [tab, setTab] = useState(() => {
    const asked = sessionStorage.getItem("fashionablyquick.settingsTab");
    sessionStorage.removeItem("fashionablyquick.settingsTab");
    return asked || "sync";
  });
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
        label={t("settings-section")}
        options={[
          ["sync", t("settings-tab-sync")],
          ["backups", t("settings-tab-backups")],
          ["sharing", t("settings-tab-sharing")],
          ["appearance", t("settings-tab-appearance")],
          ["data", t("settings-tab-data")],
          ["measurements", t("settings-tab-measurements")],
          ["about", t("settings-tab-about")],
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
            <h2>{t("main-appearance")}</h2>
            <ThemePicker allowDefaultControls />
            <p className="hint">
              {t("main-saved-on-this-device-black")}</p>
          </section>
        )}
        {tab === "sync" && <SyncSettings notify={notify} onChanged={onChanged} />}
        {tab === "about" && <About notify={notify} />}
        {tab === "sharing" && <SharingSettings notify={notify} />}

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
              <h2>{t("main-your-measurements")}</h2>
              <p className="muted">
                {t("main-entirely-optional-your-closet-and")}</p>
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
                    notify(t("main-measurements-saved"));
                  } catch (e) {
                    notify((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                <label>
                  {t("main-display-units")}<select
                    value={profile.unit}
                    onChange={(e) =>
                      setProfile({ ...profile, unit: e.target.value })
                    }
                  >
                    <option value="cm">{t("main-centimeters")}</option>
                    <option value="in">{t("main-inches")}</option>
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
                  {t("main-chest-waist-hip-are-body")}</p>
                <div className="button-row">
                  <button className="button primary" disabled={busy}>
                    {t("main-save-measurements")}</button>
                  <button
                    className="text-button"
                    type="button"
                    onClick={async () => {
                      if (!window.confirm(t("main-delete-all-body-measurements")))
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
                        notify(t("main-measurements-deleted"));
                      } catch (e) {
                        notify((e as Error).message);
                      }
                    }}
                  >
                    {t("main-delete-measurements")}</button>
                </div>
              </form>
            </section>
          </>
        )}
        {tab === "data" && (
          <div>
            <LockSettings notify={notify} />
            <section className="settings-card">
              <span className="eyebrow"></span>
              <h2>{t("main-export-restore")}</h2>
              <p className="muted">
                {t("main-download-your-items-outfits-measurements")}</p>
              <button
                className="button secondary"
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  try {
                    const bytes: Uint8Array = await call("backup");
                    const url = URL.createObjectURL(new Blob([bytes as Uint8Array<ArrayBuffer>]));
                    Object.assign(document.createElement("a"), {
                      href: url,
                      download: `fashionablyquick-${new Date().toISOString().slice(0, 10)}.fqbackup`,
                    }).click();
                    setTimeout(() => URL.revokeObjectURL(url), 10000);
                  } catch (e) {
                    notify((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                <Download size={17} />
                {t("main-export-collection")}</button>
              <hr />
              <label className="button secondary">
                <Upload size={17} />
                {t("main-choose-backup-to-restore")}<input
                  className="visually-hidden"
                  type="file"
                  accept=".fqbackup,application/json,.json,.gz,application/gzip,application/octet-stream"
                  onChange={async (e) => {
                    const f = e.target.files?.[0];
                    if (!f) return;
                    setBusy(true);
                    try {
                      setPreview(
                        (
                          await api("/backups/preview", {
                            method: "POST",
                            body: await f.arrayBuffer(),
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
                    {t("main-x-items-x-outfits", { items: preview.items, outfits: preview.outfits })}</strong>
                  <p>{preview.message}</p>
                  <p>{t("main-x-existing-item-ids-will", { conflicts: preview.conflicts })}</p>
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
                        notify(t("main-x-records-restored", { imported: r.data.imported }));
                        setPreview(null);
                        await onChanged();
                      } catch (e) {
                        notify((e as Error).message);
                      } finally {
                        setBusy(false);
                      }
                    }}
                  >
                    {t("main-confirm-merge-restore")}</button>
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
    [style, setStyle] = useState("Any style"), // i18n-ignore (value the core understands)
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
  const [updateReady, setUpdateReady] = useState(false);
  useEffect(() => {
    api("/appearance").then((a) =>
      applyAppearance(a.data.personal || a.data.default),
    );
    setReady(isOpen());
    // The native apps ship the UI inside the app; there's no service worker to update.
    if (!native) registerServiceWorker().catch(() => {});
    const off = onUpdate(setUpdateReady);
    return () => {
      off();
    };
  }, []);
  useEffect(() => {
    if (!ready) return;
    startAutoSync();
    startUpdateChecks();
    runScheduledBackup().catch(() => {});
  }, [ready]);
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
        <p>{t("main-opening-your-closet")}</p>
      </div>
    );
  if (!ready)
    return <Start onReady={() => setReady(true)} />;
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
    ["all", t("closet-filter-all")],
    ["tops", t("closet-filter-tops")],
    ["bottoms", t("closet-filter-bottoms")],
    ["onepiece", t("closet-filter-onepiece")],
    ["outerwear", t("closet-filter-outerwear")],
    ["footwear", t("closet-filter-footwear")],
    ["accessories", t("closet-filter-accessories")],
    ["cosmetics", t("closet-filter-cosmetics")],
  ];
  const titles: Record<string, [string, string]> = {
    Closet: [t("nav-closet"), t("page-closet-count", { count: active.length })],
    Today: [t("page-today-title"), t("page-today-subtitle")],
    Inspiration: [t("nav-inspiration"), t("page-inspiration-subtitle")],
    Outfits: [t("nav-outfits"), t("page-outfits-count", { count: outfits.length })],
    Settings: [t("nav-settings"), ""],
    Management: [t("nav-settings"), ""],
  };
  // Today first: it's the everyday screen. Phones show the same pages as a bottom tab bar.
  const navPages = [
    { name: "Today", icon: Sparkles },
    { name: "Closet", icon: LayoutGrid },
    { name: "Outfits", icon: Bookmark },
    { name: "Inspiration", icon: Search },
  ];
  return (
    <div className="app">
      <button className="skip-link" onClick={() => headingRef.current?.focus()}>
        {t("main-skip-to-workspace")}</button>
      <CommandPalette
        commands={[
          ...["Closet", "Today", "Outfits", "Inspiration", "Settings"].map(
            (p) => ({ id: "go-" + p, label: t("command-go-to", { page: t("nav-" + p.toLowerCase()) }), run: () => setPage(p) }),
          ),
          { id: "add-item", label: t("command-add-item"), hint: t("nav-closet"), run: () => (setPage("Closet"), setEditItem(null)) },
          { id: "new-outfit", label: t("command-new-outfit"), run: () => (setPage("Outfits"), setInitial([]), setEditOutfit(null)) },
          { id: "sync", label: t("command-sync"), run: () => syncNow().then(() => (notify(t("main-synced")), load())).catch((e) => notify(e.message)) },
          { id: "lock", label: t("command-lock"), run: () => api("/auth/logout", { method: "POST" }).then(() => setReady(false)) },
        ]}
      />
      {updateReady && (
        <div className="update-banner" role="status">
          {t("main-a-new-version-is-ready")}<button className="button primary small" onClick={applyUpdate}>
            {t("main-reload")}</button>
        </div>
      )}
      {mobileNav && (
        <button
          className="navigation-backdrop"
          aria-label={t("main-dismiss-navigation")}
          onClick={() => setMobileNav(false)}
        />
      )}
      <aside
        ref={navigationRef}
        id="workspace-navigation"
        aria-label={t("main-workspace-navigation")}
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
          <img className="brand-icon" src="/icon.svg" alt="" width="28" height="28" />
          {t("main-fashionably")}<span>{t("main-quick")}</span>
        </a>
        <button
          className="icon-button mobile-close"
          aria-label={t("main-close-menu")}
          onClick={() => setMobileNav(false)}
        >
          <X size={18} />
        </button>
        <span className="nav-caption">{t("main-workspace")}</span>
        <nav>
          {navPages.map(({ name, icon: Icon }) => (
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
              {t("nav-" + name.toLowerCase())}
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
            {t("main-settings")}</button>
          <div className="profile">
            <span className="avatar">
              {accountLabel.charAt(0).toUpperCase()}
            </span>
            <div>
              <strong>{accountLabel}</strong>
              <small>
                <span className="status-dot" />{" "}
                {syncState().enabled ? t("main-synced-closet") : t("main-on-this-device")}
              </small>
            </div>
            <button
              className="icon-button"
              aria-label={t("main-lock-closet")}
              title={t("main-lock-closet")}
              onClick={async () => {
                try {
                  await api("/auth/logout", { method: "POST" });
                  setManagement({ admin: false, allowed: false });
                  setMobileNav(false);
                  setPlan(defaultPlan);
                  setOccasion("Everyday");
                  setStyle("Any style"); // i18n-ignore (value)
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
              <Lock size={17} />
            </button>
          </div>
        </div>
      </aside>
      <div className="main" inert={mobileNav}>
        <main className="content">
          <div className="page-heading">
            <div>
              <h1 ref={headingRef} tabIndex={-1}>
                {titles[page][0]}
              </h1>
              <p>{titles[page][1]}</p>
            </div>
            {(page === "Closet" || page === "Outfits") && (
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
                  {page === "Outfits" ? t("main-new-outfit") : t("main-add-item")}
                </button>
              )}
          </div>
          {error && (
            <div className="error" role="alert">
              {error}
              <button onClick={load}>{t("main-retry")}</button>
            </div>
          )}
          {page === "Closet" && (
            <>
              {active.length > 0 && (
                <SafetyCard
                  openSettings={(tab) => {
                    sessionStorage.setItem("fashionablyquick.settingsTab", tab);
                    setPage("Settings");
                  }}
                />
              )}
              <div className="collection-heading">
                <div>
                  <h2>
                    {t("main-inventory")}{" "}<span className="count">{active.length}</span>
                  </h2>
                  <p></p>
                </div>
                <div className="segmented">
                  <button
                    className={availability === "available" ? "selected" : ""}
                    onClick={() => setAvailability("available")}
                  >
                    {t("main-current")}</button>
                  <button
                    className={availability === "favorites" ? "selected" : ""}
                    onClick={() => setAvailability("favorites")}
                  >
                    {t("main-favorites")}</button>
                  <button
                    className={availability === "all" ? "selected" : ""}
                    onClick={() => setAvailability("all")}
                  >
                    {t("main-including-archived")}</button>
                </div>
              </div>
              <div className="collection-controls">
                <div className="tabs" role="group" aria-label={t("main-category")}>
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
                      placeholder={t("main-find-a-piece-2")}
                      aria-label={t("main-search-your-closet")}
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                    />
                    {query && (
                      <button
                        className="icon-button"
                        onClick={() => setQuery("")}
                        aria-label={t("main-clear-search")}
                      >
                        <X size={14} />
                      </button>
                    )}
                  </label>
                  <label className="sort">
                    <SlidersHorizontal size={15} />
                    <select
                      aria-label={t("main-sort-pieces")}
                      value={sort}
                      onChange={(e) => setSort(e.target.value)}
                    >
                      <option value="newest">{t("main-newest-first")}</option>
                      <option value="name">{t("main-name-a-z")}</option>
                      <option value="favorites">{t("main-favorites-first")}</option>
                    </select>
                  </label>
                </div>
              </div>
              <div className="results-line">
                <span>
                  {loading
                    ? t("main-opening-your-collection")
                    : t("main-pieces-in-view", { count: visible.length })}
                </span>
                <span>
                  <LockKeyhole size={12} /> {" "}{t("main-local-inventory")}</span>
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
                          {category(i.categoryId)?.label || t("main-your-piece")}
                        </span>
                      </div>
                      <div className="item-info">
                        <button onClick={() => setEditItem(i)}>{i.name}</button>
                        <span
                          className="color-dot"
                          style={{ background: i.color }}
                          title={t("main-main-color-x", { color: i.color })}
                        />
                        <p>
                          {[i.brand, i.size || i.shade]
                            .filter(Boolean)
                            .join(" · ") || category(i.categoryId)?.label || ""}
                        </p>
                        <div className="card-tags">
                          <span>
                            {i.ownerName || t("main-my-inventory")}
                            {i.readOnly ? t("main-shared") : ""}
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
                      ? t("main-let-s-try-something-else")
                      : t("main-every-great-closet-starts-with")}
                  </span>
                  <h2>{items.length ? t("main-no-pieces-found") : t("main-no-items-yet")}</h2>
                  <p>
                    {items.length
                      ? t("main-try-a-different-search-or")
                      : t("main-add-clothing-or-cosmetics-to")}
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
                    {items.length ? t("main-clear-filters") : t("main-add-item")}
                  </button>
                </section>
              )}
            </>
          )}
          {page === "Today" && (
            <>
              <SafetyCard
                openSettings={(tab) => {
                  sessionStorage.setItem("fashionablyquick.settingsTab", tab);
                  setPage("Settings");
                }}
              />
            <div className="today-layout">
              <section className="look-result">
                <div className="look-preview">
                  <span className="eyebrow">{t("main-preview")}</span>
                  <FlatLay
                    items={current}
                    locked={locked}
                    onToggleLock={(id) => setLocked(locked.includes(id) ? locked.filter((x) => x !== id) : [...locked, id])}
                  />
                  <p className="hint">
                    {t("main-illustrative-composition-not-a-fit")}</p>
                </div>
                <div className="look-pieces">
                  <h3>{t("main-selected-items")}</h3>
                  {current.length === 0 ? (
                    <p className="muted">{t("main-no-result-yet")}</p>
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
                              ? t("main-unlock-piece")
                              : t("main-keep-this-piece-in-the")
                          }
                          aria-label={locked.includes(i.id) ? t("outfit-unlock-x", { name: i.name }) : t("outfit-lock-x", { name: i.name })}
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
                        {t("main-make-it-an-outfit")}</button>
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
                            notify(t("main-today-s-look-recorded"));
                          } catch (e) {
                            notify((e as Error).message);
                          }
                        }}
                      >
                        <Check size={16} />{t("main-i-wore-this")}</button>
                    </div>
                  )}
                </div>
              </section>
              <section className="settings-card generation-controls">
                <fieldset className="generation-fields" disabled={generating}>
                  <div className="generation-heading">
                    <h2>{t("main-build-a-look")}</h2>{" "}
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
                                  ? " " + t("main-missing-finish", { missing: formatMissing(result.missing) })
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
                        ? t("main-generating")
                        : generated
                          ? t("main-regenerate")
                          : t("main-generate")}
                    </button>
                  </div>
                  {fitFeedback && (
                    <p role="status" className="inline-notice">
                      {fitFeedback}
                    </p>
                  )}
                  <div className="two-col generation-context">
                    <label>
                      {t("main-occasion")}<select
                        value={occasion}
                        onChange={(e) => {
                          setOccasion(e.target.value);
                          setGenerated(null);
                          setFitFeedback("");
                        }}
                      >
                        {[
                          "Everyday", // i18n-ignore (occasion values items store; labels below)
                          "Work",
                          "Date night", // i18n-ignore (value)
                          "Party",
                          "Wedding",
                          "Outdoors",
                          "Travel",
                          "Exercise",
                          "Lounge",
                        ].map((s) => (
                          <option key={s} value={s}>
                            {t("occasion-" + s.toLowerCase().replace(" ", "-"))}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label>
                      {t("main-style")}<select
                        value={style}
                        onChange={(e) => {
                          setStyle(e.target.value);
                          setGenerated(null);
                          setFitFeedback("");
                        }}
                      >
                        {["Any style", ...styles].map((s) => ( // i18n-ignore (value)
                          <option key={s} value={s}>
                            {s === "Any style" ? t("style-any") : t("style-" + s.toLowerCase())} {/* i18n-ignore */}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <details className="adjust">
                    <summary>{t("today-adjust")}</summary>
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
                    {t("main-we-use-the-occasion-and")}</p>
                  </details>

                  {generated && (
                    <>
                      <hr />
                      <strong>
                        {generated.status === "complete"
                          ? t("main-complete-outfit")
                          : generated.status === "noMatch"
                            ? t("main-your-closet-needs-a-few")
                            : t("main-partial-outfit")}
                      </strong>
                      {generated.missing.length > 0 && (
                        <p className="hint">
                          {t("main-missing-finish", { missing: formatMissing(generated.missing) })}</p>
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
            </div>
            </>
          )}
          {page === "Outfits" &&
            (outfits.length ? (
              <>
                <div className="outfit-toolbar">
                  <label>
                    {t("main-search-outfits")}<input
                      type="search"
                      value={outfitQuery}
                      onChange={(e) => setOutfitQuery(e.target.value)}
                      placeholder={t("main-name-occasion-or-owner")}
                    />
                  </label>
                  <span className="hint" role="status">
                    {t("main-x-of-x-outfits", { length: filteredOutfits.length, length2: outfits.length })}</span>
                  {outfitQuery && (
                    <button
                      className="button secondary"
                      onClick={() => setOutfitQuery("")}
                    >
                      {t("main-clear-search")}</button>
                  )}
                </div>
                <div className="outfits-grid">
                  {filteredOutfits.map((o) => (
                    <article className="outfit-card" key={o.id}>
                      <button
                        className="outfit-preview"
                        onClick={() => setEditOutfit(o)}
                        aria-label={o.readOnly ? t("outfit-view-x", { name: o.name }) : t("outfit-edit-x", { name: o.name })}
                      >
                        <FlatLay compact items={items.filter((i) => o.itemIds.includes(i.id))} />
                      </button>
                      <div>
                        <h3>{o.name}</h3>
                        <p className="hint">
                          {o.ownerName || t("main-my-outfits")}
                          {o.readOnly ? t("main-shared") : ""}
                        </p>
                        <p className="muted">
                          {t("main-x-pieces", { length: o.itemIds.length })}{o.occasion || t("main-any-occasion")}
                        </p>
                        {((o.missingItems?.length || 0) > 0 ||
                          o.itemIds.some(
                            (id) =>
                              !items.find(
                                (i) => i.id === id && i.status === "active",
                              ),
                          )) && (
                          <p className="hint">
                            {t("main-some-items-are-missing-unavailable")}</p>
                        )}
                        <div className="button-row">
                          <button
                            className="text-button"
                            onClick={() => setEditOutfit(o)}
                          >
                            {t("main-open-outfit")}{" "}<ArrowUpRight size={15} />
                          </button>
                          {!o.readOnly && (
                            <button
                              className="icon-button"
                              aria-label={t("main-delete-x", { name: o.name })}
                              onClick={async () => {
                                if (
                                  !confirm(
                                    t("main-delete-this-saved-outfit-your"),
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
                    {t("main-no-outfits-match-this-search")}</p>
                )}
              </>
            ) : (
              <section className="empty-state">
                <div className="round-icon">
                  <Bookmark />
                </div>
                <span className="eyebrow"></span>
                <h2>{t("main-no-outfits-yet")}</h2>
                <p>
                  {t("main-choose-items-from-your-closet")}</p>
                <button
                  className="button primary"
                  onClick={() => {
                    setInitial([]);
                    setEditOutfit(null);
                  }}
                >
                  <Plus size={16} />
                  {t("main-create-outfit")}</button>
              </section>
            ))}
          <div hidden={page !== "Inspiration"}>
            <Inspiration />
          </div>

          {page === "Settings" && (
            <SettingsPanel notify={notify} items={items} onChanged={load} />
          )}
        </main>
        <nav className="tabbar" aria-label={t("main-workspace-navigation")}>
          {[...navPages, { name: "Settings", icon: Settings }].map(({ name, icon: Icon }) => (
            <button
              key={name}
              className={page === name ? "tab active" : "tab"}
              aria-current={page === name ? "page" : undefined}
              onClick={() => setPage(name)}
            >
              <Icon size={22} aria-hidden="true" />
              <span>{t("nav-" + name.toLowerCase())}</span>
            </button>
          ))}
        </nav>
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
            aria-label={t("main-dismiss-notification")}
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
