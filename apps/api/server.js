import { registerCloudBackups } from "./cloud-backups.js";
import { gzip as gzipCallback } from "node:zlib";
import { mkdir, rename } from "node:fs/promises";
import { registerIdeas } from "./ideas.js";
import { extractPalette } from "./palette.js";
import { initializeDevices, registerManagement } from "./management.js";
import {
  initializeAccounts,
  registerAccounts,
  passwordFields,
} from "./accounts.js";
import Fastify from "fastify";
import cookie from "@fastify/cookie";
import multipart from "@fastify/multipart";
import rateLimit from "@fastify/rate-limit";
import serveStatic from "@fastify/static";
import sharp from "sharp";
import {
  randomUUID,
  randomBytes,
  createHash,
  scrypt as scryptCallback,
  timingSafeEqual,
} from "node:crypto";
import { promisify } from "node:util";
import { readFile, writeFile, unlink, stat } from "node:fs/promises";
import { existsSync } from "node:fs";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
import { openStore } from "./store.js";
import { processing } from "./processing.js";
import { registerDeletion } from "./deletion.js";
import {
  registerSecurity,
  validateUsername,
  normalizeUsername,
  passwordOwner,
  consumeFactor,
} from "./security.js";
import {
  categories,
  styles,
  itemSchema,
  outfitSchema,
  profileSchema,
  generationSchema,
  generate,
} from "../../packages/contracts/domain.js";
const scrypt = promisify(scryptCallback),
  hash = (v) => createHash("sha256").update(v).digest("hex");
const fail = (code, message, statusCode = 400) =>
  Object.assign(new Error(message), { code, statusCode });
const parse = (schema, value) => {
  const r = schema.safeParse(value);
  if (!r.success)
    throw fail(
      "VALIDATION_ERROR",
      r.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`).join("; "),
      422,
    );
  return r.data;
};
sharp.cache(false);
sharp.concurrency(1);
export async function createApp({
  dataDir = process.env.DATA_DIR || "data",
  test = false,
  ideasFetch,
  cloudRun,
} = {}) {
  const webMode = process.env.DEPLOYMENT_MODE === "private-web";
  if (webMode) {
    let valid = false;
    try {
      const origin = new URL(process.env.APP_ORIGIN);
      valid =
        origin.protocol === "https:" &&
        origin.origin === process.env.APP_ORIGIN &&
        !origin.username &&
        !origin.password;
    } catch {}
    if (!valid)
      throw new Error(
        "private-web requires APP_ORIGIN=https://your-domain with no trailing slash, path, query or credentials.",
      );
  }
  const root = resolve(dataDir),
    store = openStore(root),
    app = Fastify({ logger: !test, bodyLimit: 128 * 1024 });
  await app.register(cookie);
  await app.register(multipart, {
    limits: { fileSize: 12 * 1024 * 1024, files: 1, fields: 0 },
  });
  await app.register(rateLimit, {
    global: true,
    max: 300,
    timeWindow: "1 minute",
  });
  app.decorate("store", store);
  try {
    await initializeAccounts(store, { test });
  } catch (error) {
    store.db.close();
    throw error;
  }
  initializeDevices(store);
  registerManagement(app, store);
  app.addHook("onRequest", (req, reply, done) =>
    store.scope.run({ user: null }, done),
  );
  registerAccounts(app, store);
  registerSecurity(app, store);
  registerIdeas(app, store, { fetchImages: ideasFetch });
  const processor = processing(store, root, { disabled: test });
  registerDeletion(app, store, processor, root);
  let heavyRequest = false;
  app.addHook("onRequest", async (req) => {
    if (
      req.method === "POST" &&
      (req.url.includes("/photos") ||
        req.url.includes("/backups/") ||
        req.url === "/api/v1/items/delete")
    ) {
      if (heavyRequest)
        throw fail(
          "BUSY",
          "Another photo or restore is being processed. Retry shortly.",
          503,
        );
      heavyRequest = true;
      req.heavy = true;
    }
  });
  app.addHook("onResponse", async (req) => {
    if (req.heavy) heavyRequest = false;
  });
  app.setErrorHandler((e, req, reply) => {
    if (e.code === "SQLITE_FULL")
      e = fail("STORAGE_FULL", "Storage is full. Free space and retry.", 507);
    reply.code(e.statusCode || 500).send({
      error: {
        code: e.statusCode ? e.code || "REQUEST_ERROR" : "INTERNAL_ERROR",
        message: e.statusCode
          ? e.message
          : "Something went wrong. Your saved collection is unchanged.",
        requestId: req.id,
        retryable: (e.statusCode || 500) >= 500,
      },
    });
  });
  app.addHook("onSend", async (req, reply, payload) => {
    reply
      .header("X-Content-Type-Options", "nosniff")
      .header("Referrer-Policy", "same-origin")
      .header("X-Frame-Options", "DENY")
      .header(
        "Content-Security-Policy",
        "default-src 'self'; img-src 'self' data: blob: https://api.openverse.org https://thumb.wikimedia.org https://upload.wikimedia.org; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
      );
    if (req.url.startsWith("/api/")) reply.header("Cache-Control", "no-store");
    return payload;
  });
  app.addHook("preHandler", async (req) => {
    if (
      !webMode &&
      !test &&
      !/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(req.headers.host || "")
    )
      throw fail(
        "HOST_REJECTED",
        "Local mode accepts only localhost. Use private-web mode behind HTTPS for remote access.",
        403,
      );
    if (!req.routeOptions.url?.startsWith("/api/")) return;
    const mutating = !["GET", "HEAD", "OPTIONS"].includes(req.method);
    if (mutating) {
      const origin = req.headers.origin;
      const allowed = process.env.APP_ORIGIN || `http://${req.headers.host}`;
      if (origin && origin !== allowed)
        throw fail(
          "ORIGIN_REJECTED",
          "This request origin is not allowed.",
          403,
        );
      if (!origin && req.headers["sec-fetch-site"] === "cross-site")
        throw fail("ORIGIN_REJECTED", "Cross-site request rejected.", 403);
    }
    if (
      [
        "/api/v1/setup/status",
        "/api/v1/setup/owner",
        "/api/v1/auth/login",
        "/api/v1/auth/password-reset",
        "/api/v1/appearance/default",
      ].includes(req.url)
    ) {
      if (req.url !== "/api/v1/appearance/default" || req.method === "GET")
        return;
    }
    const token = req.cookies.fq_session;
    if (!token) throw fail("UNAUTHENTICATED", "Please sign in.", 401);
    const session = store.db
      .prepare("SELECT * FROM sessions WHERE hash=? AND expires>?")
      .get(hash(token), Date.now());
    if (!session)
      throw fail(
        "UNAUTHENTICATED",
        "Your session expired. Please sign in again.",
        401,
      );
    if (mutating && req.headers["x-csrf-token"] !== session.csrf)
      throw fail("CSRF_REJECTED", "Refresh the page and try again.", 403);
    const user = store.account(session.user_id);
    if (!user) throw fail("UNAUTHENTICATED", "Please sign in again.", 401);
    store.scope.getStore().user = user;
    req.session = session;
  });
  const session = async (reply, req) => {
    const token = randomBytes(32).toString("hex"),
      csrf = randomBytes(24).toString("hex");
    store.db.prepare("DELETE FROM sessions WHERE expires<?").run(Date.now());
    store.db
      .prepare(
        "INSERT INTO sessions(hash,csrf,expires,user_id,device_id,device_name,created_at) VALUES(?,?,?,?,?,?,?)",
      )
      .run(
        hash(token),
        csrf,
        Date.now() + 7 * 86400000,
        store.principal().id,
        randomUUID(),
        String(
          req?.body?.deviceName || req?.headers["user-agent"] || "Browser",
        ).slice(0, 120),
        Date.now(),
      );
    reply.setCookie("fq_session", token, {
      httpOnly: true,
      sameSite: "strict",
      secure: webMode,
      path: "/",
      maxAge: 7 * 86400,
    });
    return { data: { csrf } };
  };
  const checkRevision = (req, record) => {
    if (record?.readOnly)
      throw fail("FORBIDDEN", "Shared items are read-only.", 403);
    if (!record) throw fail("NOT_FOUND", "This record no longer exists.", 404);
    if (!req.headers["if-match"])
      throw fail(
        "PRECONDITION_REQUIRED",
        "Reload this record before editing.",
        428,
      );
    if (req.headers["if-match"] !== String(record.revision))
      throw fail(
        "REVISION_CONFLICT",
        "This record was changed in another tab. Reload and try again.",
        412,
      );
  };
  const requireItem = (id) => {
    const i = store.get("item", id);
    if (!i) throw fail("NOT_FOUND", "Item not found.", 404);
    return i;
  };
  app.get("/health/live", async () => ({ status: "ok" }));
  app.get("/health/ready", async () => {
    store.db.prepare("SELECT 1").get();
    return { status: "ok" };
  });
  app.get("/api/v1/setup/status", async () => ({
    data: { needsSetup: !store.accounts().length, bootstrapRequired: webMode },
  }));
  app.post(
    "/api/v1/setup/owner",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req, reply) => {
      if (store.accounts().length)
        throw fail("SETUP_CLOSED", "An owner already exists.", 409);
      if (
        webMode &&
        (!process.env.BOOTSTRAP_SECRET ||
          req.body?.bootstrapSecret !== process.env.BOOTSTRAP_SECRET)
      )
        throw fail("FORBIDDEN", "A valid bootstrap secret is required.", 403);
      const username = validateUsername(req.body?.username);
      const password = req.body?.password;
      if (
        typeof password !== "string" ||
        password.length < 12 ||
        password.length > 200
      )
        throw fail(
          "VALIDATION_ERROR",
          "Choose a password between 12 and 200 characters.",
          422,
        );
      const salt = randomBytes(16).toString("hex"),
        derived = await scrypt(password, salt, 64);
      // Check again after the asynchronous hash to prevent concurrent owner creation.
      if (store.accounts().length)
        throw fail("SETUP_CLOSED", "An owner already exists.", 409);
      const owner = {
        id: randomUUID(),
        role: "admin",
        username,
        salt,
        passwordHash: derived.toString("hex"),
      };
      store.saveAccount(owner);
      store.scope.getStore().user = owner;
      return session(reply, req);
    },
  );
  app.post(
    "/api/v1/auth/login",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req, reply) => {
      const candidate = store
        .accounts()
        .find((u) => u.username === normalizeUsername(req.body?.username));
      if (!candidate) {
        await scrypt(
          String(req.body?.password || "").slice(0, 200),
          "invalid",
          64,
        );
        throw fail("LOGIN_FAILED", "Check your credentials.", 401);
      }
      store.scope.getStore().user = candidate;
      const owner = await passwordOwner(store, req.body?.password);
      if (normalizeUsername(req.body?.username) !== owner.username)
        throw fail(
          "LOGIN_FAILED",
          "Check your username, password and authenticator code.",
          401,
        );
      consumeFactor(store, owner, req.body?.code);
      return session(reply, req);
    },
  );
  app.get("/api/v1/auth/session", async (req) => ({
    data: {
      csrf: req.session.csrf,
      user: {
        id: store.principal().id,
        username: store.principal().username,
        role: store.principal().role,
      },
    },
  }));
  app.post("/api/v1/auth/logout", async (req, reply) => {
    store.db.prepare("DELETE FROM sessions WHERE hash=?").run(req.session.hash);
    reply.clearCookie("fq_session", { path: "/" });
    return { data: { ok: true } };
  });
  app.get("/api/v1/taxonomy", async () => ({ data: { categories, styles } }));
  app.get("/api/v1/system/status", async () => ({
    data: {
      version: "0.1.0",
      storage: "Application host volume",
      processing: processor.available() ? "local-u2netp" : "manual",
      backgroundRemoval: processor.available(),
      memoryTargetMB: 900,
      memoryVerified: false,
    },
  }));
  app.get("/api/v1/items", async (req) => {
    let items = store.all("item");
    const q = String(req.query.q || "").toLowerCase();
    if (q)
      items = items.filter((i) =>
        [i.name, i.brand, ...i.tags].join(" ").toLowerCase().includes(q),
      );
    if (req.query.category)
      items = items.filter((i) => i.categoryId === req.query.category);
    if (req.query.status)
      items = items.filter((i) => i.status === req.query.status);
    const limit = Math.min(100, Math.max(1, Number(req.query.limit) || 100)),
      offset = Math.max(0, Number(req.query.cursor) || 0);
    return {
      data: items.slice(offset, offset + limit),
      meta: {
        nextCursor:
          offset + limit < items.length ? String(offset + limit) : null,
        total: items.length,
      },
    };
  });
  app.post("/api/v1/items", async (req, reply) => {
    const data = parse(itemSchema, req.body),
      key = req.headers["idempotency-key"];
    if (key && String(key).length > 160)
      throw fail("VALIDATION_ERROR", "Invalid idempotency key.");
    const bodyHash = hash(JSON.stringify(data));
    if (key) {
      const old = store.db
        .prepare("SELECT * FROM idempotency WHERE key=? AND expires>?")
        .get(`item:${store.principal().id}:${key}`, Date.now());
      if (old) {
        if (old.hash !== bodyHash)
          throw fail(
            "IDEMPOTENCY_CONFLICT",
            "This request key was already used with different values.",
            409,
          );
        return JSON.parse(old.response);
      }
    }
    return store.transaction(() => {
      const result = {
        data: store.put("item", randomUUID(), { ...data, photos: [] }),
      };
      if (key)
        store.db
          .prepare("INSERT OR REPLACE INTO idempotency VALUES(?,?,?,?)")
          .run(
            `item:${store.principal().id}:${key}`,
            bodyHash,
            JSON.stringify(result),
            Date.now() + 86400000,
          );
      reply.code(201).header("ETag", String(result.data.revision));
      return result;
    });
  });
  app.get("/api/v1/items/:id", async (req, reply) => {
    const data = requireItem(req.params.id);
    return reply.header("ETag", String(data.revision)).send({ data });
  });
  app.patch("/api/v1/items/:id", async (req, reply) => {
    const old = requireItem(req.params.id);
    checkRevision(req, old);
    const parsed = parse(itemSchema, { ...old, ...req.body });
    if (parsed.removeBackground === false) {
      await processor.cancelItems([old.id]);
      checkRevision(req, requireItem(old.id));
      for (const job of store
        .rawAll("job")
        .filter((j) => j.itemId === old.id && j.state === "queued"))
        store.scope.run({ user: null }, () => store.remove("job", job.id));
    }
    const data = store.put("item", old.id, { ...old, ...parsed });
    if (data.removeBackground !== false && old.removeBackground === false)
      for (const photo of data.photos) processor.enqueue(data.id, photo.id);
    return reply.header("ETag", String(data.revision)).send({ data });
  });
  app.post("/api/v1/items/:id/photos", async (req) => {
    const old = requireItem(req.params.id);
    checkRevision(req, old);
    if (old.photos.length >= 8)
      throw fail("PHOTO_LIMIT", "Maximum eight photos per item.", 422);
    const part = await req.file();
    if (!part)
      throw fail("MISSING_FILE", "Choose a JPEG, PNG, or WebP photo.", 422);
    const bytes = await part.toBuffer();
    const signature = bytes.subarray(0, 12);
    if (
      !(signature[0] === 255 && signature[1] === 216 && signature[2] === 255) &&
      !signature
        .subarray(0, 8)
        .equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])) &&
      !(
        signature.toString("ascii", 0, 4) === "RIFF" &&
        signature.toString("ascii", 8, 12) === "WEBP"
      )
    )
      throw fail(
        "INVALID_IMAGE",
        "Choose a real JPEG, PNG or WebP image.",
        415,
      );
    let normal, thumbnail;
    try {
      const image = sharp(bytes, {
        limitInputPixels: 16000000,
        animated: false,
      });
      const meta = await image.metadata();
      if (
        !["jpeg", "png", "webp"].includes(meta.format) ||
        (meta.pages || 1) > 1
      )
        throw new Error("Unsupported");
      normal = await image
        .rotate()
        .resize({
          width: 2400,
          height: 2400,
          fit: "inside",
          withoutEnlargement: true,
        })
        .png()
        .toBuffer();
      thumbnail = await sharp(normal)
        .resize({
          width: 600,
          height: 600,
          fit: "inside",
          withoutEnlargement: true,
        })
        .webp({ quality: 80 })
        .toBuffer();
    } catch {
      throw fail(
        "INVALID_IMAGE",
        "Use a non-animated JPEG, PNG, or WebP under 12 MB and 16 megapixels.",
        415,
      );
    }
    // Recheck after decoding: edits may have occurred while awaiting Sharp.
    checkRevision(req, requireItem(old.id));
    const id = randomUUID();
    await writeFile(join(root, "media", `${id}.png`), normal, { flag: "wx" });
    await writeFile(join(root, "media", `${id}.webp`), thumbnail, {
      flag: "wx",
    });
    checkRevision(req, requireItem(old.id));
    const data = store.put("item", old.id, {
      ...old,
      photos: [...old.photos, { id, mime: "image/png" }],
    });
    if (old.removeBackground !== false) processor.enqueue(old.id, id);
    return { data };
  });
  app.get("/api/v1/media/:id", async (req, reply) => {
    const id = req.params.id;
    if (
      !/^[0-9a-f-]{36}$/.test(id) ||
      !store.all("item").some((i) => i.photos.some((p) => p.id === id))
    )
      throw fail("NOT_FOUND", "Photo not found.", 404);
    const contextItem = req.query.itemId
      ? store.get("item", req.query.itemId)
      : store.all("item").find((i) => i.photos.some((p) => p.id === id));
    if (!contextItem?.photos.some((p) => p.id === id))
      throw fail("NOT_FOUND", "Photo not found.", 404);
    const original =
        req.query.variant === "original" ||
        contextItem.removeBackground === false,
      cutout = !original && req.query.variant === "cutout";
    const derivative = join(root, "media", id + ".cutout.webp");
    let path = join(
      root,
      "media",
      id +
        (original
          ? ".png"
          : cutout
            ? ".cutout.png"
            : existsSync(derivative)
              ? ".cutout.webp"
              : ".webp"),
    );
    if (!existsSync(path))
      throw fail("NOT_FOUND", "Photo is missing from storage.", 404);
    return reply
      .type(original || cutout ? "image/png" : "image/webp")
      .send(await readFile(path));
  });
  app.delete("/api/v1/items/:id/photos/:photoId", async (req) => {
    const old = requireItem(req.params.id);
    checkRevision(req, old);
    return {
      data: store.put("item", old.id, {
        ...old,
        photos: old.photos.filter((p) => p.id !== req.params.photoId),
      }),
    };
  });
  app.post("/api/v1/items/:id/colors", async (req, reply) => {
    const item = requireItem(req.params.id);
    if (item.readOnly)
      throw fail("FORBIDDEN", "Shared items are read-only.", 403);
    const photo = item.photos.find(
      (p) => p.id === (req.body?.photoId || item.photos[0]?.id),
    );
    if (!photo) throw fail("NO_PHOTO", "Add a photo first.", 422);
    const cutout = join(root, "media", photo.id + ".cutout.png");
    let source = cutout;
    if (!existsSync(source)) {
      const original = join(root, "media", photo.id + ".png");
      const stats = await sharp(original).stats();
      const alpha = stats.channels[3];
      if (alpha && alpha.min < 245 && alpha.max >= 245) source = original;
      else {
        if (!processor.available())
          throw fail(
            "MODEL_UNAVAILABLE",
            "Foreground masking is unavailable. Rebuild the Docker image with its bundled model.",
            503,
          );
        const pending = store
          .rawAll("job")
          .find(
            (j) =>
              j.photoId === photo.id &&
              ["queued", "running"].includes(j.state) &&
              (item.removeBackground !== false || j.paletteOnly),
          );
        const job =
          pending ||
          processor.enqueue(item.id, photo.id, { paletteOnly: true });
        return reply
          .code(202)
          .send({ data: { state: "queued", jobId: job.id } });
      }
    }
    try {
      return {
        data: {
          state: "ready",
          photoId: photo.id,
          ...(await extractPalette(source)),
        },
      };
    } catch {
      throw fail(
        "NO_FOREGROUND",
        "No reliable foreground colors found. Try a clearer photo or choose colors manually.",
        422,
      );
    }
  });
  app.get("/api/v1/items/:id/jobs", async (req) => {
    requireItem(req.params.id);
    return { data: store.all("job").filter((j) => j.itemId === req.params.id) };
  });
  app.get("/api/v1/jobs/:id", async (req) => {
    const job = store.get("job", req.params.id);
    if (!job) throw fail("NOT_FOUND", "Job not found.", 404);
    return { data: job };
  });
  app.post("/api/v1/items/:id/analysis", async (req) => {
    const item = requireItem(req.params.id);
    if (item.readOnly)
      throw fail("FORBIDDEN", "Shared items are read-only.", 403);
    if (!processor.available())
      throw fail(
        "MODEL_UNAVAILABLE",
        "Install the local image model first. Your manual items are unaffected.",
        503,
      );
    if (!item.photos.length) throw fail("NO_PHOTO", "Add a photo first.", 422);
    const jobs = store.all("job");
    const result = [];
    for (const photo of item.photos) {
      if (
        jobs.some(
          (j) =>
            j.photoId === photo.id && ["running", "queued"].includes(j.state),
        )
      )
        continue;
      result.push(processor.enqueue(item.id, photo.id));
    }
    return { data: result };
  });
  app.get("/api/v1/generation/preferences", async () => ({
    data: generationSchema.parse(
      store.setting("generation:" + store.principal().id) || {},
    ),
  }));
  app.put("/api/v1/generation/preferences", async (req) => {
    const data = parse(generationSchema, req.body);
    store.setting("generation:" + store.principal().id, data);
    return { data };
  });
  app.get("/api/v1/processing/versions", async () => {
    const allowed = new Set(store.all("item").map((i) => i.id)),
      result = {};
    for (const job of store.rawAll("job").reverse())
      if (allowed.has(job.itemId))
        result[job.itemId] = job.state + ":" + job.updatedAt;
    return { data: result };
  });
  app.get("/api/v1/outfits", async () => ({ data: store.all("outfit") }));
  app.post("/api/v1/outfits", async (req, reply) => {
    const data = parse(outfitSchema, req.body);
    data.itemIds.forEach(requireItem);
    return reply
      .code(201)
      .send({ data: store.put("outfit", randomUUID(), data) });
  });
  app.patch("/api/v1/outfits/:id", async (req) => {
    const old = store.get("outfit", req.params.id);
    checkRevision(req, old);
    const data = parse(outfitSchema, { ...old, ...req.body });
    data.itemIds.forEach(requireItem);
    return { data: store.put("outfit", old.id, data) };
  });
  app.delete("/api/v1/outfits/:id", async (req) => {
    checkRevision(req, store.get("outfit", req.params.id));
    store.remove("outfit", req.params.id);
    return { data: { ok: true } };
  });
  app.post("/api/v1/outfit-generations", async (req) => {
    try {
      return {
        data: generate(store.all("item"), parse(generationSchema, req.body)),
      };
    } catch (e) {
      if (e.statusCode) throw e;
      throw fail("CONSTRAINT_CONFLICT", e.message, 422);
    }
  });
  app.get("/api/v1/profile/measurements", async () => ({
    data: store.get("profile", "owner") || {
      id: "owner",
      unit: "cm",
      measurements: {},
      revision: 0,
    },
  }));
  app.patch("/api/v1/profile/measurements", async (req) => {
    checkRevision(req, store.get("profile", "owner") || { revision: 0 });
    return {
      data: store.put("profile", "owner", parse(profileSchema, req.body)),
    };
  });
  app.delete("/api/v1/profile/measurements", async (req) => {
    checkRevision(req, store.get("profile", "owner"));
    return {
      data: store.put("profile", "owner", { unit: "cm", measurements: {} }),
    };
  });
  app.get("/api/v1/wear-events", async () => ({ data: store.all("wear") }));
  app.post("/api/v1/wear-events", async (req) => {
    const { date, itemIds } = req.body || {};
    if (
      typeof date !== "string" ||
      !/^\d{4}-\d{2}-\d{2}$/.test(date) ||
      !Number.isFinite(Date.parse(date)) ||
      new Date(date).toISOString().slice(0, 10) !== date ||
      !Array.isArray(itemIds) ||
      !itemIds.length ||
      itemIds.length > 30
    )
      throw fail(
        "VALIDATION_ERROR",
        "Provide a date and at least one item.",
        422,
      );
    const items = itemIds
      .map(requireItem)
      .map((i) => ({ id: i.id, name: i.name }));
    return { data: store.put("wear", randomUUID(), { date, items }) };
  });
  async function snapshot(ownOnly = false) {
    const records = Object.fromEntries(
      ["item", "outfit", "profile", "wear"].map((k) => [
        k,
        store
          .all(k)
          .filter(
            (r) => !ownOnly || r.ownerId === store.scope.getStore()?.user?.id,
          ),
      ]),
    );
    const media = {};
    let total = 0;
    for (const item of records.item)
      for (const photo of item.photos) {
        if (media[photo.id]) continue;
        const b = await readFile(join(root, "media", `${photo.id}.png`));
        total += b.length;
        if (total > 24 * 1024 * 1024)
          throw fail(
            "EXPORT_TOO_LARGE",
            "This early export supports up to 24 MB of photo data. Use an offline volume backup for larger collections.",
            413,
          );
        media[photo.id] = { data: b.toString("base64"), sha256: hash(b) };
      }
    return {
      format: "fashionablyquick-portable",
      version: 0,
      createdAt: new Date().toISOString(),
      records,
      media,
    };
  }
  app.get("/api/v1/backups/export", async (req, reply) =>
    reply
      .header(
        "Content-Disposition",
        'attachment; filename="fashionablyquick-backup.json"',
      )
      .send(await snapshot()),
  );
  const compressedSnapshot = async () => {
    const backup = await snapshot(true);
    // Stable output means unchanged collections do not cause another cloud upload.
    delete backup.createdAt;
    return promisify(gzipCallback)(JSON.stringify(backup), { level: 6 });
  };
  app.get("/api/v1/backups/download", async (req, reply) =>
    reply
      .type("application/gzip")
      .header(
        "Content-Disposition",
        'attachment; filename="fashionablyquick-collection.json.gz"',
      )
      .send(await compressedSnapshot()),
  );
  app.get("/api/v1/backups/status", async () => {
    const id = store.scope.getStore().user.id;
    let saved = null;
    if (process.env.BACKUP_DIR) {
      try {
        const info = await stat(
          join(resolve(process.env.BACKUP_DIR), `${id}.json.gz`),
        );
        saved = { bytes: info.size, savedAt: info.mtime.toISOString() };
      } catch (e) {
        if (e.code !== "ENOENT") throw e;
      }
    }
    return {
      data: {
        enabled: !!process.env.BACKUP_DIR,
        saved,
        cloudVerified: false,
        externalUploader: !!process.env.BACKUP_EXTERNAL_REMOTE,
      },
    };
  });
  app.post("/api/v1/backups/save", async () => {
    if (!process.env.BACKUP_DIR)
      throw fail(
        "BACKUP_DISABLED",
        "The server operator must configure BACKUP_DIR first.",
        409,
      );
    const dir = resolve(process.env.BACKUP_DIR),
      id = store.scope.getStore().user.id;
    const bytes = await compressedSnapshot(),
      target = join(dir, `${id}.json.gz`);
    await mkdir(dir, { recursive: true, mode: 0o700 });
    let unchanged = false;
    try {
      unchanged = (await readFile(target)).equals(bytes);
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
    }
    if (!unchanged) {
      const temporary = join(dir, `.${randomUUID()}.tmp`);
      try {
        await writeFile(temporary, bytes, { mode: 0o600, flag: "wx" });
        await rename(temporary, target);
      } finally {
        await unlink(temporary).catch(() => {});
      }
    }
    return {
      data: {
        unchanged,
        bytes: bytes.length,
        message:
          "Saved on the server. Cloud delivery is handled separately; this is not confirmation of upload.",
      },
    };
  });
  registerCloudBackups(
    app,
    store,
    root,
    compressedSnapshot,
    cloudRun,
    (backup) => previewBackup({ body: backup }),
  );
  // Restore is merge-only in this release. Existing records are never replaced.
  const previewBackup = async (req) => {
    const backup = req.body;
    if (backup?.format !== "fashionablyquick-portable" || backup.version !== 0)
      throw fail("INVALID_BACKUP", "Unsupported backup format.", 422);
    if (
      !backup.records ||
      !backup.media ||
      Object.keys(backup.media).length > 1000
    )
      throw fail("INVALID_BACKUP", "Invalid records or media.", 422);
    for (const kind of ["item", "outfit", "profile", "wear"])
      if (
        !Array.isArray(backup.records[kind]) ||
        backup.records[kind].length > 10000
      )
        throw fail("INVALID_BACKUP", "Invalid record count.", 422);
    const ids = new Set();
    for (const i of backup.records.item) {
      parse(itemSchema, i);
      if (
        !/^[0-9a-f-]{36}$/.test(i.id) ||
        ids.has(i.id) ||
        !Array.isArray(i.photos) ||
        i.photos.length > 8
      )
        throw fail("INVALID_BACKUP", "Invalid or duplicate item.", 422);
      ids.add(i.id);
      for (const p of i.photos)
        if (!/^[0-9a-f-]{36}$/.test(p.id) || !backup.media[p.id])
          throw fail("INVALID_BACKUP", "Missing photo.", 422);
    }
    for (const o of backup.records.outfit) {
      parse(outfitSchema, o);
      if (
        o.missingItems !== undefined &&
        (!Array.isArray(o.missingItems) ||
          o.missingItems.length > 1000 ||
          o.missingItems.some(
            (m) =>
              typeof m.id !== "string" ||
              typeof m.name !== "string" ||
              m.name.length > 160,
          ))
      )
        throw fail("INVALID_BACKUP", "Invalid missing-item notes.", 422);
      if (
        !/^[0-9a-f-]{36}$/.test(o.id) ||
        !o.itemIds.every((id) => ids.has(id))
      )
        throw fail("INVALID_BACKUP", "Outfit references a missing item.", 422);
    }
    if (backup.records.profile.length > 1)
      throw fail("INVALID_BACKUP", "Only one owner profile is supported.", 422);
    for (const p of backup.records.profile) parse(profileSchema, p);
    for (const kind of ["outfit", "wear"]) {
      const seen = new Set();
      for (const r of backup.records[kind]) {
        if (
          typeof r.id !== "string" ||
          !/^[0-9a-f-]{36}$/.test(r.id) ||
          seen.has(r.id)
        )
          throw fail(
            "INVALID_BACKUP",
            "Invalid or duplicate record identifier.",
            422,
          );
        seen.add(r.id);
        if (
          kind === "wear" &&
          (!Array.isArray(r.items) ||
            r.items.length > 30 ||
            r.items.some(
              (i) => typeof i.id !== "string" || typeof i.name !== "string",
            ) ||
            typeof r.date !== "string" ||
            !/^\d{4}-\d{2}-\d{2}$/.test(r.date))
        )
          throw fail("INVALID_BACKUP", "Invalid wear history.", 422);
      }
    }
    let total = 0;
    for (const [id, m] of Object.entries(backup.media)) {
      if (!/^[0-9a-f-]{36}$/.test(id) || typeof m.data !== "string")
        throw fail("INVALID_BACKUP", "Invalid media identifier.", 422);
      const bytes = Buffer.from(m.data, "base64");
      total += bytes.length;
      if (total > 24 * 1024 * 1024 || hash(bytes) !== m.sha256)
        throw fail("INVALID_BACKUP", "Photo checksum or size is invalid.", 422);
      try {
        const meta = await sharp(bytes, {
          limitInputPixels: 16000000,
        }).metadata();
        if (meta.format !== "png") throw new Error();
      } catch {
        throw fail("INVALID_BACKUP", "Invalid photo data.", 422);
      }
    }
    const token = randomBytes(32).toString("hex");
    store.setting("restorePreview", {
      tokenHash: hash(token),
      backup,
      expires: Date.now() + 600000,
    });
    return {
      data: {
        token,
        items: backup.records.item.length,
        outfits: backup.records.outfit.length,
        conflicts: backup.records.item.filter((i) => store.get("item", i.id))
          .length,
        mode: "merge",
        message:
          "Existing items and outfits are kept. Only missing records are imported.",
      },
    };
  };
  app.post(
    "/api/v1/backups/preview",
    { bodyLimit: 48 * 1024 * 1024 },
    previewBackup,
  );
  app.post("/api/v1/backups/apply", async (req) => {
    const p = store.setting("restorePreview");
    if (
      !p ||
      p.expires < Date.now() ||
      hash(String(req.body?.token)) !== p.tokenHash
    )
      throw fail("PREVIEW_EXPIRED", "Preview your backup again.", 409);
    const recovery = await snapshot();
    await writeFile(
      join(root, "recovery", `${Date.now()}.json`),
      JSON.stringify(recovery),
      { flag: "wx" },
    );
    const b = p.backup;
    for (const [id, m] of Object.entries(b.media)) {
      const original = join(root, "media", `${id}.png`);
      if (!existsSync(original)) {
        const bytes = Buffer.from(m.data, "base64");
        await writeFile(original, bytes, { flag: "wx" });
        await writeFile(
          join(root, "media", `${id}.webp`),
          await sharp(bytes)
            .resize({ width: 600, height: 600, fit: "inside" })
            .webp()
            .toBuffer(),
          { flag: "wx" },
        );
      } else if (hash(await readFile(original)) !== m.sha256)
        throw fail(
          "MEDIA_CONFLICT",
          "A photo identifier conflicts with current media. No records were imported.",
          409,
        );
    }
    const imported = store.transaction(() => {
      let count = 0;
      for (const kind of ["item", "outfit", "profile", "wear"])
        for (const r of b.records[kind]) {
          const id = kind === "profile" ? "owner" : r.id;
          if (
            kind === "wear" &&
            (!r.id || !Array.isArray(r.items) || typeof r.date !== "string")
          )
            throw fail("INVALID_BACKUP", "Invalid wear record.", 422);
          if (
            !(kind === "profile" ? store.get(kind, id) : store.rawGet(kind, id))
          ) {
            if (kind === "outfit") r.itemIds.forEach(requireItem);
            store.put(kind, id, r);
            count++;
          }
        }
      store.setting("restorePreview", null);
      return count;
    });
    return { data: { imported } };
  });
  const dist = resolve("dist");
  if (existsSync(dist)) {
    await app.register(serveStatic, { root: dist });
    app.setNotFoundHandler((req, reply) =>
      req.url.startsWith("/api/")
        ? reply.code(404).send({
            error: { code: "NOT_FOUND", message: "Endpoint not found." },
          })
        : reply.sendFile("index.html"),
    );
  }
  app.addHook("onClose", async () => {
    processor.close();
    store.db.close();
  });
  return app;
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const app = await createApp();
  await app.listen({
    port: Number(process.env.PORT) || 3000,
    host: process.env.HOST || "127.0.0.1",
  });
  for (const signal of ["SIGINT", "SIGTERM"])
    process.on(signal, async () => {
      await app.close();
      process.exit(0);
    });
}
