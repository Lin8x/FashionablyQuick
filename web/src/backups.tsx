import { t } from "./i18n";
// Settings → Backups: encrypted backup files, automatic backups in this browser, and copies to
// your own WebDAV, HTTP or S3-compatible storage.
import { useEffect, useState } from "react";
import { Download, Upload, CloudUpload, Trash2, CheckCircle2 } from "lucide-react";
import { AwsClient } from "aws4fetch";
import { call, native } from "./core/client";
import { invoke } from "@tauri-apps/api/core";
import { view } from "./bytes";
import { Strength } from "./start";
import { loadSecret, saveSecret } from "./secrets";

type Target =
  | { id: string; kind: "webdav" | "http"; name: string; url: string; username?: string; password?: string; token?: string }
  | { id: string; kind: "s3"; name: string; endpoint: string; region: string; bucket: string; prefix: string; accessKey: string; secretKey: string }
  // Native apps only: SSH file transfer, with the server's key pinned on the first test.
  | { id: string; kind: "sftp"; name: string; host: string; port?: number; user: string; password?: string; key?: string; dir: string; hostKey?: string };

function b64(bytes: Uint8Array) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

type Schedule = {
  every: "off" | "daily" | "weekly";
  keep: number;
  last?: string;
  lastResult?: string;
  targets: string[];
  // Android: run with WorkManager while the app is closed, with these conditions.
  background?: boolean;
  wifiOnly?: boolean;
  chargingOnly?: boolean;
};

const android = native && /Android/.test(navigator.userAgent);

/** Android: hands the schedule (and its secrets, encrypted on the device) to WorkManager. */
async function syncBackgroundPlan(s: Schedule) {
  if (!android) return;
  if (!s.background || s.every === "off") {
    await invoke("backup_schedule", { hours: 0, wifiOnly: false, chargingOnly: false });
    await invoke("backup_plan_clear");
    return;
  }
  const all = (await loadSecret<Target[]>("targets")) || [];
  const kek = await loadSecret<{ passphrase: string }>("recovery");
  const plan = { every: s.every, keep: s.keep, passphrase: kek?.passphrase ?? null, targets: all.filter((x) => s.targets.includes(x.id)), last: 0, lastResult: "" };
  try {
    await invoke("backup_plan_set", { plan });
  } catch (e) {
    throw new Error(String(e).includes("background-needs-unlocked-key") ? t("backups-background-needs-unlocked") : String(e));
  }
  await invoke("backup_schedule", { hours: s.every === "daily" ? 24 : 168, wifiOnly: !!s.wifiOnly, chargingOnly: !!s.chargingOnly });
}

const SCHEDULE = "fashionablyquick.backupSchedule";
export const schedule = (): Schedule => ({ every: "weekly", keep: 7, targets: [], ...JSON.parse(localStorage.getItem(SCHEDULE) || "{}") });
const saveSchedule = (s: Schedule) => localStorage.setItem(SCHEDULE, JSON.stringify(s));

const fileName = () => `fashionablyquick-${new Date().toISOString().slice(0, 10)}.fqbackup`;

function download(bytes: Uint8Array, name: string) {
  const url = URL.createObjectURL(new Blob([view(bytes)], { type: "application/octet-stream" }));
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

async function backupsDir() {
  const root = await navigator.storage.getDirectory();
  return root.getDirectoryHandle("backups", { create: true });
}

/** Backups kept in this browser's private storage, newest first. */
async function localBackups(): Promise<{ name: string; size: number }[]> {
  const dir = await backupsDir();
  const out: { name: string; size: number }[] = [];
  for await (const [name, h] of (dir as any).entries()) if (h.kind === "file") out.push({ name, size: (await (h as FileSystemFileHandle).getFile()).size });
  return out.sort((a, b) => b.name.localeCompare(a.name));
}

async function upload(target: Target, name: string, bytes: Uint8Array) {
  if (target.kind === "sftp") {
    await invoke("sftp_put", { target, name, bytes: b64(bytes) });
    return;
  }
  if (target.kind === "s3") {
    const aws = new AwsClient({ accessKeyId: target.accessKey, secretAccessKey: target.secretKey, region: target.region || "us-east-1", service: "s3" });
    const url = `${target.endpoint.replace(/\/$/, "")}/${target.bucket}/${(target.prefix || "").replace(/^\/|\/$/g, "")}${target.prefix ? "/" : ""}${name}`;
    const r = await aws.fetch(url, { method: "PUT", body: view(bytes) });
    if (!r.ok) throw new Error(t("backups-the-storage-answered-x", { status: r.status }));
    return;
  }
  const headers: Record<string, string> = { "content-type": "application/octet-stream" };
  if (target.username) headers.authorization = "Basic " + btoa(`${target.username}:${target.password || ""}`);
  if (target.token) headers.authorization = "Bearer " + target.token;
  const url = target.url.replace(/\/$/, "") + "/" + encodeURIComponent(name);
  const r = await fetch(url, { method: "PUT", headers, body: view(bytes), credentials: "omit" });
  if (!r.ok) throw new Error(t("backups-the-storage-answered-x", { status: r.status }));
}

async function testTarget(target: Target) {
  if (target.kind === "sftp") {
    try {
      const { hostKey } = await invoke<{ hostKey: string }>("sftp_test", { target: { ...target, hostKey: target.hostKey || null } });
      if (!target.hostKey) {
        if (!confirm(t("backups-sftp-confirm-key", { key: hostKey }))) return t("backups-sftp-key-not-kept");
        const all = ((await loadSecret<Target[]>("targets")) || []).map((x) => (x.id === target.id ? { ...x, hostKey } : x));
        await saveSecret("targets", all);
      }
      return t("backups-sftp-connected", { key: hostKey });
    } catch (e) {
      return String((e as Error).message ?? e);
    }
  }
  try {
    await upload(target, `fashionablyquick-connection-test-${Date.now()}.txt`, new TextEncoder().encode("FashionablyQuick connection test. You can delete this file.\n"));
    return t("backups-test-connected");
  } catch (e) {
    const m = (e as Error).message;
    return m.startsWith(t("backups-storage-answered-prefix"))
      ? m
      : t("backups-test-unreachable", { error: m });
  }
}

/** Makes a backup now: kept in this browser (with retention) and sent to chosen targets. */
export async function runScheduledBackup(force = false): Promise<string | null> {
  const s = schedule();
  if (!force) {
    if (s.every === "off") return null;
    // Android's background job makes these; the app doesn't add its own on top.
    if (android && s.background) return null;
    const due = s.last ? Date.parse(s.last) + (s.every === "daily" ? 864e5 : 7 * 864e5) : 0;
    if (Date.now() < due) return null;
  }
  const kek = await loadSecret<{ passphrase: string }>("recovery");
  const bytes: Uint8Array = await call("backup", kek?.passphrase);
  const name = fileName().replace(".fqbackup", `-${Date.now()}.fqbackup`);
  const dir = await backupsDir();
  const w = await (await dir.getFileHandle(name, { create: true })).createWritable();
  await w.write(view(bytes));
  await w.close();
  for (const old of (await localBackups()).slice(Math.max(1, s.keep))) await dir.removeEntry(old.name);
  const targets = (await loadSecret<Target[]>("targets")) || [];
  const problems: string[] = [];
  for (const target of targets.filter((x) => s.targets.includes(x.id))) {
    try {
      await upload(target, name, bytes);
    } catch (e) {
      problems.push(`${target.name}: ${(e as Error).message}`);
    }
  }
  const result = problems.length ? t("backups-saved-not-sent", { problems: problems.join("; ") }) : s.targets.length ? t("backups-saved-and-sent") : t("backups-saved");
  saveSchedule({ ...schedule(), last: new Date().toISOString(), lastResult: result });
  return result;
}

export function BackupSettings({ onChanged }: { onChanged: () => Promise<void> }) {
  const [sched, setSched] = useState(schedule);
  const [local, setLocal] = useState<{ name: string; size: number }[]>([]);
  const [targets, setTargets] = useState<Target[]>([]);
  const [pass, setPass] = useState(""),
    [recovery, setRecovery] = useState(false);
  const [msg, setMsg] = useState(""),
    [busy, setBusy] = useState(false),
    [preview, setPreview] = useState<any>(null),
    [file, setFile] = useState<{ bytes: Uint8Array; pass?: string } | null>(null);
  const [draft, setDraft] = useState<any>({ kind: "webdav", name: "", url: "" });
  const refresh = async () => {
    setLocal(await localBackups().catch(() => []));
    setTargets((await loadSecret<Target[]>("targets")) || []);
    setRecovery(!!(await loadSecret("recovery")));
  };
  useEffect(() => {
    refresh();
  }, []);
  const [auto, setAuto] = useState<[string, number][]>([]);
  const update = (s: Partial<Schedule>) => {
    const next = { ...sched, ...s };
    saveSchedule(next);
    setSched(next);
    if (android) syncBackgroundPlan(next).catch((e) => setMsg((e as Error).message));
  };
  useEffect(() => {
    if (android) invoke<[string, number][]>("backup_auto_list").then(setAuto).catch(() => {});
  }, []);
  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    setMsg("");
    try {
      await f();
    } catch (e) {
      setMsg((e as Error).message);
    } finally {
      setBusy(false);
      refresh();
    }
  };
  return (
    <div>
      <section className="settings-card">
        <h2>{t("backups-backup-file")}</h2>
        <p className="muted">{t("backups-an-encrypted-copy-of-your")}</p>
        <label>
          {t("backups-recovery-passphrase-for-this-file")}<input type="password" autoComplete="new-password" value={pass} onChange={(e) => setPass(e.target.value)} />
        </label>
        <Strength value={pass} />
        <div className="button-row">
          <button className="button primary" disabled={busy || (pass.length > 0 && pass.length < 12)} onClick={() => act(async () => download(await call("backup", pass || undefined), fileName()))}>
            <Download size={16} /> {" "}{t("backups-download-backup")}</button>
          <button
            className="button secondary"
            disabled={busy || pass.length < 12}
            onClick={() => act(async () => (await saveSecret("recovery", { passphrase: pass }), setMsg(t("backups-automatic-backups-will-also-open"))))}
          >
            {t("backups-use-for-automatic-backups")}</button>
        </div>
        <p className="hint">
          {recovery ? t("backups-automatic-backups-include-your-recovery") : t("backups-automatic-backups-open-only-on")} {" "}{t("backups-keep-the-passphrase-somewhere-safe")}</p>
      </section>

      <section className="settings-card">
        <h2>{t("backups-restore")}</h2>
        <p className="muted">{t("backups-adds-what-s-missing-from")}</p>
        <label className="button secondary">
          <Upload size={16} /> {" "}{t("backups-choose-a-backup-file")}<input
            className="visually-hidden"
            type="file"
            accept=".fqbackup,.json,.gz,application/json,application/gzip,application/octet-stream"
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = "";
              if (!f) return;
              act(async () => {
                const bytes = new Uint8Array(await f.arrayBuffer());
                let p: string | undefined;
                for (let attempt = 0; ; attempt++) {
                  try {
                    setPreview(await call("restoreFrom", p, "preview", undefined, bytes));
                    setFile({ bytes, pass: p });
                    return;
                  } catch (err) {
                    if (attempt > 2 || !/can't be opened|passphrase/i.test((err as Error).message)) throw err;
                    p = window.prompt(t("backups-this-backup-needs-its-recovery")) || undefined;
                    if (!p) throw err;
                  }
                }
              });
            }}
          />
        </label>
        {preview && file && (
          <div className="restore-preview">
            <strong>
              {t("backups-x-items-x-outfits-x", { items: preview.items, outfits: preview.outfits, photos: preview.photos })}</strong>
            <p>{t("backups-x-already-here-x-that", { identical: preview.identical, conflicts: preview.conflicts })}</p>
            <button className="button primary" disabled={busy} onClick={() => act(async () => (await call("restoreFrom", file.pass, "apply", undefined, file.bytes), setPreview(null), setMsg(t("backups-restored")), await onChanged()))}>
              {t("main-add-to-my-closet")}</button>
          </div>
        )}
      </section>

      <section className="settings-card">
        <h2>{t("backups-automatic-backups")}</h2>
        <p className="muted">{t("backups-made-while-the-app-is")}</p>
        <div className="two-col">
          <label>
            {t("backups-how-often")}<select value={sched.every} onChange={(e) => update({ every: e.target.value as Schedule["every"] })}>
              <option value="off">{t("backups-off")}</option>
              <option value="daily">{t("backups-daily")}</option>
              <option value="weekly">{t("backups-weekly")}</option>
            </select>
          </label>
          <label>
            {t("backups-keep-the-last")}<input type="number" min={1} max={60} value={sched.keep} onChange={(e) => update({ keep: Math.min(60, Math.max(1, Number(e.target.value) || 1)) })} />
          </label>
        </div>
        {android && (
          <fieldset className="share-choices">
            <label className="check">
              <input type="checkbox" checked={!!sched.background} onChange={(e) => update({ background: e.target.checked })} /> {t("backups-background")}
            </label>
            {sched.background && (
              <>
                <label className="check">
                  <input type="checkbox" checked={!!sched.wifiOnly} onChange={(e) => update({ wifiOnly: e.target.checked })} /> {t("backups-wifi-only")}
                </label>
                <label className="check">
                  <input type="checkbox" checked={!!sched.chargingOnly} onChange={(e) => update({ chargingOnly: e.target.checked })} /> {t("backups-charging-only")}
                </label>
                <p className="hint">{t("backups-background-help")}</p>
              </>
            )}
          </fieldset>
        )}
        {auto.length > 0 && (
          <ul className="plain-list" aria-label={t("backups-background-made")}>
            {auto.map(([name, size]) => (
              <li key={name}>
                <span>
                  {name} <span className="muted">{t("about-x-mb", { value: (size / 1048576).toFixed(1) })}</span>
                </span>
                <button className="text-button" onClick={() => act(async () => download(new Uint8Array(await invoke<ArrayBuffer>("backup_auto_read", { name })), name))}>
                  <Download size={14} /> {t("action-download")}
                </button>
              </li>
            ))}
          </ul>
        )}
        <p className="hint">{sched.last ? t("backups-last-x-x", { value: new Date(sched.last).toLocaleString(), lastResult: sched.lastResult ?? "" }) : t("backups-no-automatic-backup-yet")}</p>
        <button className="button secondary" disabled={busy} onClick={() => act(async () => setMsg((await runScheduledBackup(true)) || ""))}>
          {t("backups-back-up-now")}</button>
        {local.length > 0 && (
          <ul className="plain-list">
            {local.map((b) => (
              <li key={b.name}>
                <span>
                  {b.name} · {(b.size / 1024 / 1024).toFixed(1)} {" "}{t("backups-mb")}</span>
                <button className="text-button" onClick={() => act(async () => download(new Uint8Array(await (await (await (await backupsDir()).getFileHandle(b.name)).getFile()).arrayBuffer()), b.name))}>
                  {t("backups-download")}</button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="settings-card">
        <h2>{t("backups-your-storage")}</h2>
        <p className="muted">
          {t("backups-copies-go-to-webdav-nextcloud")}</p>
        {targets.map((target) => (
          <div key={target.id} className="target-row">
            <label className="check">
              <input
                type="checkbox"
                checked={sched.targets.includes(target.id)}
                onChange={(e) => update({ targets: e.target.checked ? [...sched.targets, target.id] : sched.targets.filter((x) => x !== target.id) })}
              />
              {target.name} <span className="muted">({target.kind === "s3" ? "S3" : target.kind === "sftp" ? t("backups-sftp") : target.kind === "webdav" ? t("backups-webdav") : t("backups-http-put")})</span>
            </label>
            <button className="text-button" onClick={() => act(async () => setMsg(await testTarget(target)))}>
              <CheckCircle2 size={14} /> {" "}{t("backups-test-connection")}</button>
            <button
              className="icon-button"
              aria-label={t("backups-remove-x", { name: target.name })}
              onClick={() => act(async () => (await saveSecret("targets", targets.filter((x) => x.id !== target.id)), update({ targets: sched.targets.filter((x) => x !== target.id) })))}
            >
              <Trash2 size={15} />
            </button>
          </div>
        ))}
        <form
          className="target-form"
          onSubmit={(e) => {
            e.preventDefault();
            act(async () => {
              const target = { ...draft, id: crypto.randomUUID() } as Target;
              if (target.kind === "sftp" && draft.port) (target as any).port = Number(draft.port);
              if ((target.kind === "webdav" || target.kind === "http") && !/^https:\/\//.test((target as any).url)) throw new Error(t("backups-use-an-https-address"));
              if (target.kind === "s3" && !/^https:\/\//.test(target.endpoint)) throw new Error(t("backups-use-an-https-endpoint"));
              await saveSecret("targets", [...targets, target]);
              setDraft({ kind: "webdav", name: "", url: "" });
              setMsg(await testTarget(target));
            });
          }}
        >
          <h3>{t("backups-add-storage")}</h3>
          <div className="two-col">
            <label>
              {t("backups-type")}<select value={draft.kind} onChange={(e) => setDraft({ kind: e.target.value, name: draft.name })}>
                <option value="webdav">{t("backups-webdav")}</option>
                <option value="http">{t("backups-http-put")}</option>
                <option value="s3">{t("backups-s3-compatible")}</option>
                {native && <option value="sftp">{t("backups-sftp")}</option>}
              </select>
            </label>
            <label>
              {t("main-name")}<input required maxLength={60} value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </label>
          </div>
          {draft.kind === "sftp" ? (
            <>
              <div className="two-col">
                <label>
                  {t("backups-sftp-host")}<input required autoComplete="off" value={draft.host || ""} onChange={(e) => setDraft({ ...draft, host: e.target.value })} />
                </label>
                <label>
                  {t("backups-sftp-port")}<input type="number" min={1} max={65535} placeholder="22" value={draft.port || ""} onChange={(e) => setDraft({ ...draft, port: e.target.value })} />
                </label>
                <label>
                  {t("backups-sftp-user")}<input required autoComplete="off" value={draft.user || ""} onChange={(e) => setDraft({ ...draft, user: e.target.value })} />
                </label>
                <label>
                  {t("backups-sftp-password")}<input type="password" autoComplete="off" value={draft.password || ""} onChange={(e) => setDraft({ ...draft, password: e.target.value })} />
                </label>
              </div>
              <label>
                {t("backups-sftp-key")}<textarea rows={3} autoComplete="off" value={draft.key || ""} onChange={(e) => setDraft({ ...draft, key: e.target.value })} />
              </label>
              <label>
                {t("backups-sftp-dir")}<input autoComplete="off" value={draft.dir || ""} onChange={(e) => setDraft({ ...draft, dir: e.target.value })} />
              </label>
            </>
          ) : draft.kind === "s3" ? (
            <div className="two-col">
              {(["endpoint", "region", "bucket", "prefix", "accessKey", "secretKey"] as const).map((k) => (
                <label key={k}>
                  {t("backups-s3-" + k.toLowerCase())}
                  <input
                    type={k === "secretKey" ? "password" : "text"}
                    required={k !== "prefix" && k !== "region"}
                    autoComplete="off"
                    value={draft[k] || ""}
                    onChange={(e) => setDraft({ ...draft, [k]: e.target.value })}
                  />
                </label>
              ))}
            </div>
          ) : (
            <>
              <label>
                {t("backups-folder-address-https")}<input type="url" required value={draft.url || ""} onChange={(e) => setDraft({ ...draft, url: e.target.value })} />
              </label>
              <div className="two-col">
                <label>
                  {t("backups-username-optional")}<input autoComplete="off" value={draft.username || ""} onChange={(e) => setDraft({ ...draft, username: e.target.value })} />
                </label>
                <label>
                  {t("backups-password-or-app-password-optional")}<input type="password" autoComplete="off" value={draft.password || ""} onChange={(e) => setDraft({ ...draft, password: e.target.value })} />
                </label>
              </div>
            </>
          )}
          <button className="button secondary" disabled={busy}>
            <CloudUpload size={16} /> {" "}{t("backups-add-and-test")}</button>
        </form>
      </section>
      {msg && (
        <p className="inline-notice" role="status">
          {msg}
        </p>
      )}
    </div>
  );
}
