// Settings → Backups: encrypted backup files, automatic backups in this browser, and copies to
// your own WebDAV, HTTP or S3-compatible storage.
import { useEffect, useState } from "react";
import { Download, Upload, CloudUpload, Trash2, CheckCircle2 } from "lucide-react";
import { AwsClient } from "aws4fetch";
import { call } from "./core/client";
import { view } from "./bytes";
import { Strength } from "./start";
import { loadSecret, saveSecret } from "./secrets";

type Target =
  | { id: string; kind: "webdav" | "http"; name: string; url: string; username?: string; password?: string; token?: string }
  | { id: string; kind: "s3"; name: string; endpoint: string; region: string; bucket: string; prefix: string; accessKey: string; secretKey: string };

type Schedule = { every: "off" | "daily" | "weekly"; keep: number; last?: string; lastResult?: string; targets: string[] };

const SCHEDULE = "fashionablyquick.backupSchedule";
const schedule = (): Schedule => ({ every: "weekly", keep: 7, targets: [], ...JSON.parse(localStorage.getItem(SCHEDULE) || "{}") });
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

async function upload(t: Target, name: string, bytes: Uint8Array) {
  if (t.kind === "s3") {
    const aws = new AwsClient({ accessKeyId: t.accessKey, secretAccessKey: t.secretKey, region: t.region || "us-east-1", service: "s3" });
    const url = `${t.endpoint.replace(/\/$/, "")}/${t.bucket}/${(t.prefix || "").replace(/^\/|\/$/g, "")}${t.prefix ? "/" : ""}${name}`;
    const r = await aws.fetch(url, { method: "PUT", body: view(bytes) });
    if (!r.ok) throw new Error(`The storage answered ${r.status}.`);
    return;
  }
  const headers: Record<string, string> = { "content-type": "application/octet-stream" };
  if (t.username) headers.authorization = "Basic " + btoa(`${t.username}:${t.password || ""}`);
  if (t.token) headers.authorization = "Bearer " + t.token;
  const url = t.url.replace(/\/$/, "") + "/" + encodeURIComponent(name);
  const r = await fetch(url, { method: "PUT", headers, body: view(bytes), credentials: "omit" });
  if (!r.ok) throw new Error(`The storage answered ${r.status}.`);
}

async function testTarget(t: Target) {
  try {
    await upload(t, `fashionablyquick-connection-test-${Date.now()}.txt`, new TextEncoder().encode("FashionablyQuick connection test. You can delete this file.\n"));
    return "Connected: a small test file was written.";
  } catch (e) {
    const m = (e as Error).message;
    return m.startsWith("The storage")
      ? m
      : "Couldn't reach it from this browser. The storage must allow this site (CORS) and use HTTPS. " + m;
  }
}

/** Makes a backup now: kept in this browser (with retention) and sent to chosen targets. */
export async function runScheduledBackup(force = false): Promise<string | null> {
  const s = schedule();
  if (!force) {
    if (s.every === "off") return null;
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
  for (const t of targets.filter((t) => s.targets.includes(t.id))) {
    try {
      await upload(t, name, bytes);
    } catch (e) {
      problems.push(`${t.name}: ${(e as Error).message}`);
    }
  }
  const result = problems.length ? "Saved here; not sent to " + problems.join("; ") : "Saved" + (s.targets.length ? " and sent" : "");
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
  const update = (s: Partial<Schedule>) => {
    const next = { ...sched, ...s };
    saveSchedule(next);
    setSched(next);
  };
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
        <h2>Backup file</h2>
        <p className="muted">An encrypted copy of your whole closet, including photos. Any of your paired devices can open it; with a recovery passphrase, so can you on a new device.</p>
        <label>
          Recovery passphrase for this file (optional)
          <input type="password" autoComplete="new-password" value={pass} onChange={(e) => setPass(e.target.value)} />
        </label>
        <Strength value={pass} />
        <div className="button-row">
          <button className="button primary" disabled={busy || (pass.length > 0 && pass.length < 12)} onClick={() => act(async () => download(await call("backup", pass || undefined), fileName()))}>
            <Download size={16} /> Download backup
          </button>
          <button
            className="button secondary"
            disabled={busy || pass.length < 12}
            onClick={() => act(async () => (await saveSecret("recovery", { passphrase: pass }), setMsg("Automatic backups will also open with this passphrase.")))}
          >
            Use for automatic backups
          </button>
        </div>
        <p className="hint">
          {recovery ? "Automatic backups include your recovery passphrase slot." : "Automatic backups open only on your paired devices until you set a recovery passphrase."} Keep the passphrase somewhere safe; it can't be recovered.
        </p>
      </section>

      <section className="settings-card">
        <h2>Restore</h2>
        <p className="muted">Adds what's missing from a backup or a 0.1.0 export. Items you already have are kept as they are.</p>
        <label className="button secondary">
          <Upload size={16} /> Choose a backup file
          <input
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
                    p = window.prompt("This backup needs its recovery passphrase:") || undefined;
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
              {preview.items} items · {preview.outfits} outfits · {preview.photos} photos to add
            </strong>
            <p>{preview.identical} already here; {preview.conflicts} that differ are kept as you have them.</p>
            <button className="button primary" disabled={busy} onClick={() => act(async () => (await call("restoreFrom", file.pass, "apply", undefined, file.bytes), setPreview(null), setMsg("Restored."), await onChanged()))}>
              Add to my closet
            </button>
          </div>
        )}
      </section>

      <section className="settings-card">
        <h2>Automatic backups</h2>
        <p className="muted">Made while the app is open, kept in this browser's private storage, and optionally sent to your own storage.</p>
        <div className="two-col">
          <label>
            How often
            <select value={sched.every} onChange={(e) => update({ every: e.target.value as Schedule["every"] })}>
              <option value="off">Off</option>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
            </select>
          </label>
          <label>
            Keep the last
            <input type="number" min={1} max={60} value={sched.keep} onChange={(e) => update({ keep: Math.min(60, Math.max(1, Number(e.target.value) || 1)) })} />
          </label>
        </div>
        <p className="hint">{sched.last ? `Last: ${new Date(sched.last).toLocaleString()} · ${sched.lastResult}` : "No automatic backup yet."}</p>
        <button className="button secondary" disabled={busy} onClick={() => act(async () => setMsg((await runScheduledBackup(true)) || ""))}>
          Back up now
        </button>
        {local.length > 0 && (
          <ul className="plain-list">
            {local.map((b) => (
              <li key={b.name}>
                <span>
                  {b.name} · {(b.size / 1024 / 1024).toFixed(1)} MB
                </span>
                <button className="text-button" onClick={() => act(async () => download(new Uint8Array(await (await (await (await backupsDir()).getFileHandle(b.name)).getFile()).arrayBuffer()), b.name))}>
                  Download
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="settings-card">
        <h2>Your storage</h2>
        <p className="muted">
          Copies go to WebDAV (Nextcloud, ownCloud…), any HTTPS address that accepts PUT, or S3-compatible storage. The storage must allow this site (CORS). Credentials stay on this device, encrypted. SFTP needs the desktop app.
        </p>
        {targets.map((t) => (
          <div key={t.id} className="target-row">
            <label className="check">
              <input
                type="checkbox"
                checked={sched.targets.includes(t.id)}
                onChange={(e) => update({ targets: e.target.checked ? [...sched.targets, t.id] : sched.targets.filter((x) => x !== t.id) })}
              />
              {t.name} <span className="muted">({t.kind === "s3" ? "S3" : t.kind === "webdav" ? "WebDAV" : "HTTP PUT"})</span>
            </label>
            <button className="text-button" onClick={() => act(async () => setMsg(await testTarget(t)))}>
              <CheckCircle2 size={14} /> Test connection
            </button>
            <button
              className="icon-button"
              aria-label={"Remove " + t.name}
              onClick={() => act(async () => (await saveSecret("targets", targets.filter((x) => x.id !== t.id)), update({ targets: sched.targets.filter((x) => x !== t.id) })))}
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
              const t = { ...draft, id: crypto.randomUUID() } as Target;
              if (t.kind !== "s3" && !/^https:\/\//.test((t as any).url)) throw new Error("Use an https:// address.");
              if (t.kind === "s3" && !/^https:\/\//.test(t.endpoint)) throw new Error("Use an https:// endpoint.");
              await saveSecret("targets", [...targets, t]);
              setDraft({ kind: "webdav", name: "", url: "" });
              setMsg(await testTarget(t));
            });
          }}
        >
          <h3>Add storage</h3>
          <div className="two-col">
            <label>
              Type
              <select value={draft.kind} onChange={(e) => setDraft({ kind: e.target.value, name: draft.name })}>
                <option value="webdav">WebDAV</option>
                <option value="http">HTTP PUT</option>
                <option value="s3">S3-compatible</option>
              </select>
            </label>
            <label>
              Name
              <input required maxLength={60} value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </label>
          </div>
          {draft.kind === "s3" ? (
            <div className="two-col">
              {(["endpoint", "region", "bucket", "prefix", "accessKey", "secretKey"] as const).map((k) => (
                <label key={k}>
                  {{ endpoint: "Endpoint (https://…)", region: "Region", bucket: "Bucket", prefix: "Folder (optional)", accessKey: "Access key", secretKey: "Secret key" }[k]}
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
                Folder address (https://…)
                <input type="url" required value={draft.url || ""} onChange={(e) => setDraft({ ...draft, url: e.target.value })} />
              </label>
              <div className="two-col">
                <label>
                  Username (optional)
                  <input autoComplete="off" value={draft.username || ""} onChange={(e) => setDraft({ ...draft, username: e.target.value })} />
                </label>
                <label>
                  Password or app password (optional)
                  <input type="password" autoComplete="off" value={draft.password || ""} onChange={(e) => setDraft({ ...draft, password: e.target.value })} />
                </label>
              </div>
            </>
          )}
          <button className="button secondary" disabled={busy}>
            <CloudUpload size={16} /> Add and test
          </button>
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
