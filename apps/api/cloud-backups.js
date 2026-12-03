import { createReadStream } from "node:fs";
import { createGunzip } from "node:zlib";
import {
  mkdir,
  readFile,
  writeFile,
  rename,
  unlink,
  stat,
} from "node:fs/promises";
import { join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { z } from "zod";
import { passwordOwner, consumeFactor } from "./security.js";
const fail = (message, statusCode = 422) =>
  Object.assign(new Error(message), { statusCode, code: "CLOUD_BACKUP" });
const line = z
  .string()
  .max(4096)
  .refine((v) => !/[\r\n\0]/.test(v));
const schema = z.object({
  id: z
    .string()
    .regex(/^[a-zA-Z0-9-]{1,40}$/)
    .optional(),
  label: z
    .string()
    .trim()
    .min(1)
    .max(80)
    .regex(/^[^\r\n\0]+$/)
    .optional(),
  provider: z.enum(["s3", "drive", "onedrive"]),
  folder: z
    .string()
    .min(1)
    .max(240)
    .regex(/^[a-zA-Z0-9_ /.-]+$/)
    .refine((v) => !v.startsWith("/") && !v.split("/").includes("..")),
  bucket: z
    .string()
    .regex(/^[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]$/)
    .optional(),
  region: line.optional(),
  accessKey: line.optional(),
  secretKey: line.optional(),
  token: z.string().max(12000).optional(),
  rootFolderId: line.optional(),
  driveId: line.optional(),
  driveType: z.enum(["personal", "business", "documentLibrary"]).optional(),
});
export async function atomicSecret(path, value) {
  const tmp = `${path}.${randomUUID()}.tmp`;
  try {
    await writeFile(tmp, value, { mode: 0o600, flag: "wx" });
    await rename(tmp, path);
  } finally {
    await unlink(tmp).catch(() => {});
  }
}
export function registerCloudBackups(
  app,
  store,
  root,
  snapshot,
  run = promisify(execFile),
  preview,
) {
  const dir = join(root, "cloud-backups"),
    configPath = join(dir, "settings.json");
  let busy = false;
  const locked = () => !!process.env.BACKUP_CLOUD_JSON;
  const admin = () => {
    if (store.principal()?.role !== "admin")
      throw fail("Only administrators can configure cloud destinations.", 403);
  };
  const version = (c) =>
    createHash("sha256").update(JSON.stringify(c)).digest("hex");
  const destination = (c) =>
    `cloud:${c.provider === "s3" ? c.bucket + "/" : ""}${c.folder.replace(/\/+$/, "")}`;
  const normalize = (value) => {
    const list = Array.isArray(value) ? value : value ? [value] : [];
    if (list.length > 12) throw fail("Use at most 12 cloud destinations.");
    const normalized = list.map((c, i) =>
      validate({ ...c, id: c.id || (i === 0 ? "legacy" : `docker-${i + 1}`) }),
    );
    if (new Set(normalized.map((c) => c.id)).size !== normalized.length)
      throw fail("Destination IDs must be unique.");
    return normalized;
  };
  const read = async () => {
    try {
      return normalize(
        JSON.parse(
          locked()
            ? process.env.BACKUP_CLOUD_JSON
            : await readFile(configPath, "utf8"),
        ),
      );
    } catch (e) {
      if (e.code === "ENOENT" && !locked()) return [];
      throw fail(
        "Cloud configuration is invalid. Check the Docker JSON or saved configuration.",
      );
    }
  };
  const choose = (list, id) => {
    const c = id
      ? list.find((c) => c.id === id)
      : list.length === 1
        ? list[0]
        : null;
    if (!c) throw fail("Select a configured cloud destination.", 409);
    return c;
  };
  const serialized = async (fn) => {
    if (busy)
      throw fail("Another cloud operation is running. Retry shortly.", 409);
    busy = true;
    try {
      return await fn();
    } finally {
      busy = false;
    }
  };
  const readJson = async (path) => {
    try {
      return JSON.parse(await readFile(path, "utf8"));
    } catch (e) {
      if (e.code === "ENOENT") return null;
      throw e;
    }
  };
  const statePath = (c, kind) =>
    join(dir, `${c.id}-${store.principal().id}.${kind}.json`);
  const remoteFile = (c) =>
    destination(c) + "/" + store.principal().id + ".json.gz";
  function validate(value) {
    const r = schema.safeParse(value);
    if (!r.success)
      throw fail("Check the provider fields and destination folder.");
    const c = r.data;
    if (
      c.provider === "s3" &&
      (!c.bucket || !c.region || !c.accessKey || !c.secretKey)
    )
      throw fail("S3 requires bucket, region, access key and secret key.");
    if (c.provider !== "s3") {
      let token;
      try {
        token = JSON.parse(c.token);
      } catch {
        throw fail("Paste the OAuth token JSON from rclone authorization.");
      }
      if (
        !token ||
        typeof token.access_token !== "string" ||
        !token.access_token.trim() ||
        typeof token.refresh_token !== "string" ||
        !token.refresh_token.trim()
      )
        throw fail("OAuth token must contain access_token and refresh_token.");
      if (
        token.expiry !== undefined &&
        (typeof token.expiry !== "string" ||
          !Number.isFinite(Date.parse(token.expiry)))
      )
        throw fail(
          "OAuth token expiry must be a valid timestamp. Copy the full token JSON from rclone config.",
        );
      c.token = JSON.stringify(token);
      if (c.provider === "onedrive" && (!c.driveId || !c.driveType))
        throw fail("OneDrive requires drive ID and drive type.");
    }
    return c;
  }
  function ini(c) {
    const fields =
      c.provider === "s3"
        ? {
            type: "s3",
            provider: "AWS",
            region: c.region,
            access_key_id: c.accessKey,
            secret_access_key: c.secretKey,
            storage_class: "STANDARD",
            no_check_bucket: "true",
          }
        : c.provider === "drive"
          ? {
              type: "drive",
              scope: "drive",
              token: c.token,
              root_folder_id: c.rootFolderId,
            }
          : {
              type: "onedrive",
              token: c.token,
              drive_id: c.driveId,
              drive_type: c.driveType,
            };
    return (
      "[cloud]\n" +
      Object.entries(fields)
        .filter(([, v]) => v)
        .map(([k, v]) => `${k} = ${v}`)
        .join("\n") +
      "\n"
    );
  }
  const execute = async (args, c) => {
    await mkdir(dir, { recursive: true, mode: 0o700 });
    const iniPath = join(dir, `${c.id}.rclone.conf`),
      marker = join(dir, `${c.id}.source.json`);
    const connection = (value) => {
      const { id, label, folder, bucket, ...credentials } = value;
      return credentials;
    };
    // Renaming a destination or changing its archive folder must not reset refreshed tokens.
    const source = JSON.stringify(connection(c));
    let previous;
    try {
      previous = await readFile(marker, "utf8");
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
    }
    if (previous !== source) {
      // Preserve refreshed legacy OAuth tokens when migrating a singleton destination.
      let contents = ini(c);
      if (c.id === "legacy" && !previous) {
        const legacy = await readJson(join(dir, "source.json"));
        if (
          legacy &&
          version(connection(validate({ ...legacy, id: "legacy" }))) ===
            version(connection(c))
        ) {
          try {
            contents = await readFile(join(dir, "rclone.conf"), "utf8");
          } catch (e) {
            if (e.code !== "ENOENT") throw e;
          }
        }
      }
      await atomicSecret(iniPath, contents);
      await atomicSecret(marker, source);
    }
    try {
      return await run(
        "rclone",
        [
          ...args,
          "--config",
          iniPath,
          "--retries",
          "1",
          "--low-level-retries",
          "1",
          "--timeout",
          "30s",
          "--contimeout",
          "10s",
          "--transfers",
          "1",
          "--checkers",
          "1",
          "--stats",
          "0",
        ],
        {
          timeout: 120000,
          maxBuffer: 32768,
          env: { PATH: process.env.PATH, HOME: dir },
        },
      );
    } catch (e) {
      const error = fail(
        "Cloud operation failed. Check authorization, destination permissions, network and rclone installation.",
        502,
      );
      error.remoteMissing = args[0] === "lsjson" && [3, 4].includes(e.code);
      throw error;
    }
  };
  const inspect = async (c) => {
    const checkedAt = new Date().toISOString();
    let remote;
    try {
      const result = await execute(
        ["lsjson", remoteFile(c), "--stat", "--no-mimetype"],
        c,
      );
      let info;
      try {
        info = JSON.parse(result.stdout);
      } catch {
        throw fail("Cloud returned invalid file metadata.", 502);
      }
      if (info === null) remote = { state: "missing", checkedAt };
      else {
        if (
          !info ||
          info.IsDir !== false ||
          !Number.isSafeInteger(info.Size) ||
          info.Size < 0
        )
          throw fail("Cloud returned invalid file metadata.", 502);
        const date = Date.parse(info.ModTime);
        remote = {
          state: "available",
          bytes: info.Size,
          modifiedAt:
            Number.isFinite(date) && date > 0
              ? new Date(date).toISOString()
              : null,
          checkedAt,
        };
      }
    } catch (e) {
      remote = {
        state: e.remoteMissing ? "missing" : "unreachable",
        checkedAt,
      };
      await atomicSecret(
        statePath(c, "remote"),
        JSON.stringify({ ...remote, configVersion: version(c) }),
      );
      if (!e.remoteMissing) throw e;
    }
    await atomicSecret(
      statePath(c, "remote"),
      JSON.stringify({ ...remote, configVersion: version(c) }),
    );
    return remote;
  };
  app.get("/api/v1/backups/cloud", async () => {
    const list = await read(),
      isAdmin = store.principal().role === "admin";
    const destinations = await Promise.all(
      list.map(async (c) => {
        let last = await readJson(statePath(c, "status"));
        if (!last && c.id === "legacy")
          last = await readJson(
            join(dir, store.principal().id + ".status.json"),
          );
        if (last) {
          last.previousDestination = last.configVersion !== version(c);
          delete last.configVersion;
        }
        let remote = await readJson(statePath(c, "remote"));
        if (remote?.configVersion !== version(c)) remote = null;
        if (remote) delete remote.configVersion;
        const { accessKey, secretKey, token, ...fields } = c;
        return {
          id: c.id,
          label:
            c.label ||
            { s3: "Amazon S3", drive: "Google Drive", onedrive: "OneDrive" }[
              c.provider
            ],
          provider: c.provider,
          source: locked() ? "docker" : "app",
          canConfigure: isAdmin && !locked(),
          ...(isAdmin ? { fields } : {}),
          last,
          remote,
        };
      }),
    );
    const times = destinations
      .filter((d) => d.remote?.state === "available" && d.remote.modifiedAt)
      .map((d) => d.remote.modifiedAt);
    const newest = times.sort().at(-1);
    for (const d of destinations)
      d.latest =
        !!newest &&
        d.remote?.modifiedAt === newest &&
        d.remote?.state === "available";
    const first = destinations[0];
    return {
      data: {
        destinations,
        configured: !!list.length,
        source: locked() ? "docker" : list.length ? "app" : "none",
        isAdmin,
        canConfigure: isAdmin && !locked(),
        provider: first?.provider,
        fields: first?.fields,
        last: first?.last,
      },
    };
  });
  app.put(
    "/api/v1/backups/cloud",
    { config: { rateLimit: { max: 10, timeWindow: "1 minute" } } },
    async (req) =>
      serialized(async () => {
        admin();
        if (locked())
          throw fail(
            "Managed by Docker. Change BACKUP_CLOUD_JSON and recreate the container.",
            409,
          );
        const actor = await passwordOwner(store, req.body?.currentPassword);
        consumeFactor(store, actor, req.body?.code);
        await mkdir(dir, { recursive: true, mode: 0o700 });
        const list = await read();
        if (req.body?.disconnect === true) {
          const c = choose(list, req.body.id);
          await atomicSecret(
            configPath,
            JSON.stringify(list.filter((d) => d.id !== c.id)),
          );
          for (const path of [
            join(dir, `${c.id}.rclone.conf`),
            join(dir, `${c.id}.source.json`),
            ...(c.id === "legacy"
              ? [join(dir, "rclone.conf"), join(dir, "source.json")]
              : []),
          ])
            await unlink(path).catch((e) => {
              if (e.code !== "ENOENT") throw e;
            });
          return {
            data: {
              message:
                "Destination disconnected. Existing cloud files are retained.",
            },
          };
        }
        const id =
          req.body?.id ||
          (list.length === 1 && !req.body?.add ? list[0].id : randomUUID());
        const old = list.find((c) => c.id === id);
        if (req.body?.id && !old)
          throw fail("Destination no longer exists.", 409);
        const input = { ...req.body?.config, id };
        if (old?.provider === input.provider)
          for (const key of ["accessKey", "secretKey", "token"])
            if (!input[key]) input[key] = old[key];
        const c = validate(input);
        if (!old && list.length >= 12)
          throw fail("Use at most 12 cloud destinations.");
        await atomicSecret(
          configPath,
          JSON.stringify(
            old ? list.map((d) => (d.id === id ? c : d)) : [...list, c],
          ),
        );
        return {
          data: {
            id,
            message: "Destination saved. Test access before uploading.",
          },
        };
      }),
  );
  app.post("/api/v1/backups/cloud/test", async (req) =>
    serialized(async () => {
      admin();
      const c = choose(await read(), req.body?.id);
      await execute(["lsf", destination(c), "--max-depth", "1"], c);
      return {
        data: {
          message:
            "Destination listing succeeded. Write access is only confirmed by an upload.",
        },
      };
    }),
  );
  app.post("/api/v1/backups/cloud/refresh", async (req) =>
    serialized(async () => {
      const c = choose(await read(), req.body?.id);
      const remote = await inspect(c);
      return {
        data: {
          remote,
          message:
            remote.state === "missing"
              ? "No backup file for your account at this destination."
              : "Cloud file date checked.",
        },
      };
    }),
  );
  app.post("/api/v1/backups/cloud/upload", async (req) =>
    serialized(async () => {
      const c = choose(await read(), req.body?.id);
      await mkdir(dir, { recursive: true, mode: 0o700 });
      const file = join(dir, store.principal().id + ".json.gz"),
        bytes = await snapshot();
      let same = false;
      try {
        same = (await readFile(file)).equals(bytes);
      } catch (e) {
        if (e.code !== "ENOENT") throw e;
      }
      if (!same) await atomicSecret(file, bytes);
      const path = statePath(c, "status"),
        attemptedAt = new Date().toISOString();
      const write = (state) =>
        atomicSecret(
          path,
          JSON.stringify({ ...state, configVersion: version(c) }),
        );
      await write({ state: "uploading", attemptedAt });
      try {
        await execute(["copyto", file, remoteFile(c)], c);
      } catch (e) {
        await write({ state: "failed", attemptedAt });
        throw e;
      }
      const last = {
        state: "uploaded",
        completedAt: new Date().toISOString(),
        bytes: bytes.length,
      };
      await write(last);
      // Invalidate old dates before checking the successfully copied remote file.
      await unlink(statePath(c, "remote")).catch((e) => {
        if (e.code !== "ENOENT") throw e;
      });
      let checked = true;
      try {
        await inspect(c);
      } catch {
        checked = false;
      }
      return {
        data: {
          message: checked
            ? "Cloud copy completed and cloud file date checked."
            : "Cloud copy completed, but its date could not be checked. Retry Check date.",
          last,
        },
      };
    }),
  );
  app.post("/api/v1/backups/cloud/import", async (req) =>
    serialized(async () => {
      const c = choose(await read(), req.body?.id);
      const remote = await inspect(c);
      if (remote.state !== "available")
        throw fail("No backup file found for your account.", 404);
      if (remote.bytes > 48 * 1024 * 1024)
        throw fail("Cloud archive exceeds the 48 MiB download limit.", 413);
      const file = join(dir, `.import-${randomUUID()}.json.gz`);
      try {
        await execute(
          [
            "copyto",
            remoteFile(c),
            file,
            "--max-size",
            "48M",
            "--max-transfer",
            "48M",
            "--cutoff-mode",
            "CAUTIOUS",
          ],
          c,
        );
        const info = await stat(file);
        if (info.size > 48 * 1024 * 1024)
          throw fail("Downloaded backup is too large.", 413);
        const source = createReadStream(file),
          stream = createGunzip();
        source.on("error", (e) => stream.destroy(e));
        source.pipe(stream);
        const chunks = [];
        let total = 0;
        try {
          for await (const chunk of stream) {
            total += chunk.length;
            if (total > 48 * 1024 * 1024)
              throw fail("Expanded backup exceeds 48 MiB.", 413);
            chunks.push(chunk);
          }
        } finally {
          source.destroy();
          stream.destroy();
        }
        let backup;
        try {
          backup = JSON.parse(Buffer.concat(chunks).toString("utf8"));
        } catch {
          throw fail("Cloud file is not valid backup JSON.");
        }
        // Uses the exact local restore validator and scoped ten-minute preview token.
        const result = await preview(backup);
        return {
          data: {
            ...result.data,
            source:
              c.label ||
              { s3: "Amazon S3", drive: "Google Drive", onedrive: "OneDrive" }[
                c.provider
              ],
            modifiedAt: remote.modifiedAt,
            message: result.data.message,
          },
        };
      } catch (e) {
        if (e.statusCode) throw e;
        throw fail(
          "Cloud backup could not be read. The file may be missing, damaged or unsupported.",
        );
      } finally {
        await unlink(file).catch(() => {});
      }
    }),
  );
}
