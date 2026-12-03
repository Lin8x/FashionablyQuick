import { BackupProviderGuide } from "./backup-guides";
import { useEffect, useState, useRef } from "react";
import { api } from "./api";

export async function readCollectionFile(file: File): Promise<string> {
  if (!file.name.endsWith(".gz")) return file.text();
  const reader = file
    .stream()
    .pipeThrough(new DecompressionStream("gzip"))
    .getReader();
  const parts: Uint8Array[] = [];
  let size = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      size += value.length;
      if (size > 48 * 1024 * 1024)
        throw new Error("Expanded backup exceeds 48 MB.");
      parts.push(value);
    }
    const combined = new Uint8Array(size);
    let offset = 0;
    for (const part of parts) {
      combined.set(part, offset);
      offset += part.length;
    }
    return new TextDecoder().decode(combined);
  } finally {
    await reader.cancel();
  }
}

export function BackupSettings({
  onChanged,
}: {
  onChanged: () => Promise<void>;
}) {
  const [status, setStatus] = useState<any>(null),
    [cloud, setCloud] = useState<any>(null);
  const [message, setMessage] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState("");
  const [config, setConfig] = useState<any>({
    provider: "s3",
    folder: "fashionablyquick",
    region: "us-east-1",
  });
  const [editingId, setEditingId] = useState<string | null>(null),
    [showSetup, setShowSetup] = useState(false);
  const [preview, setPreview] = useState<any>(null);
  const previewHeading = useRef<HTMLHeadingElement>(null);
  const setupHeading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (showSetup) {
      setupHeading.current?.focus();
      setupHeading.current?.scrollIntoView({ block: "center" });
    }
  }, [showSetup, editingId]);
  const importTrigger = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    if (busy) return;
    if (preview) {
      previewHeading.current?.focus();
      previewHeading.current?.scrollIntoView({ block: "center" });
    } else if (importTrigger.current) {
      importTrigger.current.focus();
      importTrigger.current = null;
    }
  }, [preview, busy]);
  const [password, setPassword] = useState(""),
    [code, setCode] = useState("");
  const load = async () => {
    const [local, remote] = await Promise.all([
      api("/backups/status"),
      api("/backups/cloud"),
    ]);
    setStatus(local.data);
    setCloud(remote.data);
  };
  useEffect(() => {
    load().catch((e) => setError(e.message));
  }, []);
  const act = async (name: string, path: string, options: RequestInit = {}) => {
    if (name === "import") setPreview(null);
    setBusy(name);
    setMessage("");
    setError("");
    try {
      const r = await api(path, { method: "POST", ...options });
      setMessage(
        r.data.message ||
          (name === "apply" ? `${r.data.imported} records imported.` : "Done."),
      );
      if (name === "import") setPreview(r.data);
      if (name === "apply") {
        setPreview(null);
        await onChanged();
      }
      if (name === "save" || name === "disconnect") {
        setShowSetup(false);
        setEditingId(null);
        setPassword("");
        setCode("");
        setConfig((c: any) => ({
          ...c,
          accessKey: "",
          secretKey: "",
          token: "",
        }));
      }
      await load();
    } catch (e) {
      setError((e as Error).message);
      await load().catch(() => {});
    } finally {
      setBusy("");
    }
  };
  const providerName = (provider: string) =>
    ({ s3: "Amazon S3", drive: "Google Drive", onedrive: "OneDrive" })[
      provider
    ] || provider;
  const batch = async (operation: "upload" | "refresh") => {
    setBusy(`batch-${operation}`);
    setError("");
    setMessage("");
    const failed: string[] = [];
    for (const d of cloud.destinations) {
      setMessage(
        `${operation === "upload" ? "Backing up to" : "Checking"} ${d.label}…`,
      );
      try {
        await api(`/backups/cloud/${operation}`, {
          method: "POST",
          body: JSON.stringify({ id: d.id }),
        });
      } catch {
        failed.push(d.label);
      }
      await load().catch(() => {});
    }
    setMessage(
      failed.length
        ? "Finished with some errors."
        : operation === "upload"
          ? "Cloud copies completed. Check cloud dates to compare files."
          : "Cloud dates checked.",
    );
    if (failed.length)
      setError(
        `Could not ${operation === "upload" ? "back up to" : "check"}: ${failed.join(", ")}. Other destinations were still processed.`,
      );
    setBusy("");
  };
  const field = (
    key: string,
    label: string,
    secret = false,
    required = false,
  ) => (
    <label>
      {label}
      <input
        type={secret ? "password" : "text"}
        autoComplete={secret ? "new-password" : "off"}
        required={required}
        value={config[key] || ""}
        placeholder={secret && !!editingId ? "Saved · leave blank to keep" : ""}
        onChange={(e) => setConfig({ ...config, [key]: e.target.value })}
      />
    </label>
  );
  return (
    <div className="backup-workspace" aria-busy={!!busy}>
      <section className="settings-card">
        <h2>Backups</h2>
        <p>
          Your collection in one compressed file. Includes owned items, outfits,
          measurements, wear history and original photos.
        </p>
        <div className="inline-notice">
          <strong>
            {cloud?.destinations?.length
              ? `${cloud.destinations.length} cloud destination${cloud.destinations.length === 1 ? "" : "s"}`
              : "No cloud destinations"}
          </strong>
          <p>
            {cloud?.source === "docker"
              ? "Managed by Docker · setup is read-only here."
              : "Keep a copy with more than one provider, and choose where to import from."}
          </p>
        </div>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <p role="status">{message || (busy ? "Working…" : "")}</p>
        <div className="button-row">
          <a
            className="button secondary"
            href="/api/v1/backups/download"
            download
          >
            Download collection
          </a>
          <button
            className="button primary"
            disabled={!!busy || !cloud?.configured}
            onClick={() => batch("upload")}
          >
            {busy === "batch-upload" ? "Backing up…" : "Back up to all"}
          </button>
          <button
            className="button secondary"
            disabled={!!busy || !cloud?.configured}
            onClick={() => batch("refresh")}
          >
            {busy === "batch-refresh" ? "Checking…" : "Check cloud dates"}
          </button>
        </div>
        <p className="hint">
          One current .json.gz file per account. Saving again replaces it;
          historical copies are not kept by the app. Backups are unencrypted.
        </p>
      </section>
      <section className="settings-card">
        <div className="button-row">
          <h3>Cloud copies</h3>
          {cloud?.canConfigure && (
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => {
                setEditingId(null);
                setConfig({
                  provider: "s3",
                  folder: "fashionablyquick",
                  region: "us-east-1",
                  driveType: "personal",
                  label: "",
                });
                setPassword("");
                setCode("");
                setShowSetup(true);
              }}
            >
              Add destination
            </button>
          )}
        </div>
        <p className="hint">
          Latest checked file compares provider modification dates, not backup
          contents. Unknown or unreachable destinations may contain a newer
          file. Dates stay cached until you check again; equal dates share the
          badge.
        </p>
        {!cloud?.configured && (
          <p>
            {cloud?.isAdmin
              ? "Add a destination to begin."
              : "An administrator can connect cloud storage for this installation."}
          </p>
        )}
        <div className="backup-destinations">
          {cloud?.destinations?.map((d: any) => (
            <article className="backup-destination" key={d.id}>
              <div className="button-row">
                <h4>{d.label}</h4>
                {d.latest && (
                  <span className="backup-latest">Latest checked file</span>
                )}
              </div>
              <p className="hint">
                {providerName(d.provider)} ·{" "}
                {d.source === "docker" ? "Managed by Docker" : "Managed in app"}
              </p>
              <p>
                {d.remote?.state === "available" ? (
                  <>
                    <strong>Cloud file:</strong>{" "}
                    {d.remote.modifiedAt
                      ? new Date(d.remote.modifiedAt).toLocaleString()
                      : "Date unavailable"}{" "}
                    · {(d.remote.bytes / 1024 / 1024).toFixed(2)} MiB
                  </>
                ) : d.remote?.state === "missing" ? (
                  "No file for your account"
                ) : d.remote?.state === "unreachable" ? (
                  "Could not reach this destination — check again"
                ) : (
                  "Cloud file not checked"
                )}
              </p>
              {d.remote?.checkedAt && (
                <p className="hint">
                  Checked {new Date(d.remote.checkedAt).toLocaleString()}
                </p>
              )}
              {d.last && (
                <p className="hint">
                  Last upload attempt
                  {d.last.previousDestination ? " (previous setup)" : ""}:{" "}
                  {d.last.state === "uploaded"
                    ? "Completed"
                    : d.last.state === "failed"
                      ? "Failed"
                      : "In progress or interrupted"}{" "}
                  ·{" "}
                  {new Date(
                    d.last.completedAt || d.last.attemptedAt,
                  ).toLocaleString()}
                </p>
              )}
              <div className="button-row">
                <button
                  className="button primary"
                  disabled={!!busy}
                  onClick={() =>
                    act("upload", "/backups/cloud/upload", {
                      body: JSON.stringify({ id: d.id }),
                    })
                  }
                >
                  Back up here
                </button>
                <button
                  className="button secondary"
                  disabled={!!busy}
                  onClick={(event) => {
                    importTrigger.current = event.currentTarget;
                    act("import", "/backups/cloud/import", {
                      body: JSON.stringify({ id: d.id }),
                    });
                  }}
                >
                  Preview import
                </button>
                <button
                  className="button secondary"
                  disabled={!!busy}
                  onClick={() =>
                    act("refresh", "/backups/cloud/refresh", {
                      body: JSON.stringify({ id: d.id }),
                    })
                  }
                >
                  Check date
                </button>
                {cloud.isAdmin && (
                  <>
                    <button
                      className="button secondary"
                      disabled={!!busy}
                      onClick={() => {
                        setEditingId(d.id);
                        setConfig(d.fields);
                        setPassword("");
                        setCode("");
                        setShowSetup(true);
                      }}
                    >
                      {d.canConfigure ? "Edit setup" : "View setup"}
                    </button>
                    <button
                      className="button secondary"
                      disabled={!!busy}
                      onClick={() =>
                        act("test", "/backups/cloud/test", {
                          body: JSON.stringify({ id: d.id }),
                        })
                      }
                    >
                      Test access
                    </button>
                  </>
                )}
              </div>
              <BackupProviderGuide provider={d.provider} />
            </article>
          ))}
        </div>
      </section>
      {preview && (
        <section
          className="settings-card restore-preview"
          aria-label="Cloud import preview"
        >
          <h3 ref={previewHeading} tabIndex={-1}>
            Review import from {preview.source}
          </h3>
          <p>
            Cloud file:{" "}
            {preview.modifiedAt
              ? new Date(preview.modifiedAt).toLocaleString()
              : "Date unavailable"}
          </p>
          <strong>
            {preview.items} items · {preview.outfits} outfits
          </strong>
          <p>{preview.message}</p>
          <p>
            {preview.conflicts} existing item IDs will be kept. This is a merge,
            not a rollback. Your closet has not changed yet.
          </p>
          <div className="button-row">
            <button
              className="button primary"
              disabled={!!busy}
              onClick={() =>
                act("apply", "/backups/apply", {
                  body: JSON.stringify({ token: preview.token }),
                })
              }
            >
              Confirm merge import
            </button>
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => {
                setPreview(null);
                setMessage("Import cancelled. Your closet is unchanged.");
              }}
            >
              Cancel import
            </button>
          </div>
        </section>
      )}
      {cloud?.isAdmin && showSetup && (
        <section className="settings-card">
          <h3 ref={setupHeading} tabIndex={-1}>
            {editingId ? "Destination setup" : "Add cloud destination"}
          </h3>
          <p>
            Installation-wide destination; each user uploads only their own
            collection. Normal users cannot view credentials or change setup.
          </p>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              act("save", "/backups/cloud", {
                method: "PUT",
                body: JSON.stringify({
                  config,
                  id: editingId || undefined,
                  add: !editingId,
                  currentPassword: password,
                  code,
                }),
              });
            }}
          >
            <fieldset disabled={!!busy || !cloud.canConfigure}>
              {field("label", "Destination name", false, true)}
              <label>
                Provider
                <select
                  value={config.provider}
                  onChange={(e) =>
                    setConfig({
                      label: config.label,
                      provider: e.target.value,
                      folder: "fashionablyquick",
                      region: "us-east-1",
                      driveType: "personal",
                    })
                  }
                >
                  <option value="s3">Amazon S3</option>
                  <option value="drive">Google Drive</option>
                  <option value="onedrive">OneDrive</option>
                </select>
              </label>
              <BackupProviderGuide provider={config.provider} />
              <div className="form-grid">
                {field("folder", "Backup folder / prefix", false, true)}
                {config.provider === "s3" ? (
                  <>
                    {field("bucket", "Bucket", false, true)}
                    {field("region", "AWS region", false, true)}
                    {field("accessKey", "Access key ID", true)}
                    {field("secretKey", "Secret access key", true)}
                  </>
                ) : (
                  <>
                    {config.provider === "drive" ? (
                      field("rootFolderId", "Root folder ID (optional)")
                    ) : (
                      <>
                        {field("driveId", "Drive ID", false, true)}
                        <label>
                          Drive type
                          <select
                            value={config.driveType || "personal"}
                            onChange={(e) =>
                              setConfig({
                                ...config,
                                driveType: e.target.value,
                              })
                            }
                          >
                            <option value="personal">Personal</option>
                            <option value="business">Business</option>
                            <option value="documentLibrary">
                              Document library
                            </option>
                          </select>
                        </label>
                      </>
                    )}
                    {field("token", "OAuth token JSON", true)}
                  </>
                )}
              </div>
              {config.provider !== "s3" && (
                <p className="hint">
                  Use the setup guide above to copy the matching authorization
                  fields. The token must allow both upload and download.
                </p>
              )}
              {config.provider === "s3" && (
                <p className="hint">
                  Uses an existing bucket and S3 Standard. Keep the bucket
                  private and limit this key to the backup prefix. Provider
                  versioning may retain additional copies and costs.
                </p>
              )}
              <div className="form-grid">
                <label>
                  Your current password
                  <input
                    type="password"
                    autoComplete="current-password"
                    value={password}
                    required
                    onChange={(e) => setPassword(e.target.value)}
                  />
                </label>
                <label>
                  Authenticator / recovery code (if enabled)
                  <input
                    autoComplete="one-time-code"
                    value={code}
                    onChange={(e) => setCode(e.target.value)}
                  />
                </label>
              </div>
              <div className="button-row">
                <button className="button primary" type="submit">
                  {busy === "save" ? "Saving…" : "Save cloud setup"}
                </button>
                {editingId && (
                  <button
                    className="button secondary"
                    type="button"
                    disabled={!password}
                    onClick={() =>
                      act("disconnect", "/backups/cloud", {
                        method: "PUT",
                        body: JSON.stringify({
                          disconnect: true,
                          id: editingId,
                          currentPassword: password,
                          code,
                        }),
                      })
                    }
                  >
                    Disconnect (keep cloud files)
                  </button>
                )}
              </div>
            </fieldset>
          </form>
          {cloud.source === "docker" && (
            <p className="hint">
              Change BACKUP_CLOUD_JSON in Docker and recreate the app container.
              Saved app configuration is preserved underneath the override.
            </p>
          )}
          <button
            className="button secondary"
            disabled={!!busy}
            onClick={() => {
              setShowSetup(false);
              setPassword("");
              setCode("");
              setConfig({
                provider: "s3",
                folder: "fashionablyquick",
                region: "us-east-1",
              });
            }}
          >
            Close setup
          </button>
        </section>
      )}
      <section className="settings-card">
        <h3>Local copy & recovery</h3>
        {status?.externalUploader && (
          <p className="inline-notice">
            Docker external uploader configured. Server copies are transferred
            separately; cloud delivery from that uploader is not monitored here.
          </p>
        )}
        <p>
          Restore a downloaded .json.gz in Settings → Data, preview, then merge.
          Existing IDs are skipped. Photo data is limited to 24 MiB; cutouts can
          be regenerated.
        </p>
        {status?.enabled && (
          <>
            <button
              className="button secondary"
              disabled={!!busy}
              onClick={() => act("local", "/backups/save")}
            >
              Save extra server copy
            </button>
            {status.saved && (
              <p>
                Local copy: {new Date(status.saved.savedAt).toLocaleString()} ·{" "}
                {(status.saved.bytes / 1024 / 1024).toFixed(2)} MiB
              </p>
            )}
          </>
        )}
        <p className="hint">
          Collections exclude accounts, permissions and security configuration.
          Full installation recovery requires a stopped-volume backup. Cloud
          snapshots are manual; no background schedule is enabled.
        </p>
      </section>
    </div>
  );
}
