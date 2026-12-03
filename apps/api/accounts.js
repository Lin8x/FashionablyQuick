import { canManage } from "./management.js";
import {
  randomUUID,
  randomBytes,
  createHash,
  scrypt as rawScrypt,
} from "node:crypto";
import { promisify } from "node:util";
import { validateUsername, passwordOwner, consumeFactor } from "./security.js";
const scrypt = promisify(rawScrypt),
  hash = (s) => createHash("sha256").update(s).digest("hex");
const fail = (message, statusCode = 422) =>
  Object.assign(new Error(message), { statusCode, code: "ACCOUNT_ERROR" });
export async function passwordFields(password) {
  if (
    typeof password !== "string" ||
    password.length < 6 ||
    password.length > 200
  )
    throw fail("Password must contain 6–200 characters.");
  const salt = randomBytes(16).toString("hex");
  return {
    salt,
    passwordHash: (await scrypt(password, salt, 64)).toString("hex"),
  };
}
export async function initializeAccounts(store, { test }) {
  const columns = store.db.prepare("PRAGMA table_info(sessions)").all();
  if (!columns.some((c) => c.name === "user_id"))
    store.db.exec("ALTER TABLE sessions ADD COLUMN user_id TEXT");
  if (!store.accounts().length) {
    let owner = store.setting("owner");
    if (!owner && !test) {
      if (
        process.env.DEPLOYMENT_MODE === "private-web" &&
        (!process.env.ADMIN_PASSWORD || process.env.ADMIN_PASSWORD.length < 12)
      )
        throw new Error(
          "A fresh private-web installation requires ADMIN_PASSWORD with at least 12 characters. Set it before starting the server.",
        );
      owner = {
        username: validateUsername(process.env.ADMIN_USERNAME || "admin"),
        ...(await passwordFields(process.env.ADMIN_PASSWORD || "fashion")),
      };
    }
    if (owner) {
      const id = randomUUID();
      store.transaction(() => {
        store.saveAccount({
          ...owner,
          username: owner.username || "owner",
          id,
          role: "admin",
        });
        for (const kind of ["item", "outfit", "profile", "wear", "job"])
          for (const row of store.rawAll(kind)) {
            store.put(
              kind,
              kind === "profile" && row.id === "owner" ? id : row.id,
              { ...row, ownerId: id },
            );
            if (kind === "profile" && row.id === "owner")
              store.remove(kind, row.id);
          }
        store.db
          .prepare("UPDATE sessions SET user_id=? WHERE user_id IS NULL")
          .run(id);
        store.setting("owner", null);
      });
    }
  }
}
export function registerAccounts(app, store) {
  const admin = () => {
    if (store.principal()?.role !== "admin")
      throw fail("Administrator access required.", 403);
  };
  const publicUser = (u) => ({
    id: u.id,
    username: u.username,
    name: u.name || u.username,
    role: u.role,
  });
  app.get("/api/v1/users", async () => {
    admin();
    return { data: store.accounts().map(publicUser) };
  });
  app.post("/api/v1/users", async (req) => {
    admin();
    const username = validateUsername(req.body?.username);
    if (store.accounts().some((u) => u.username === username))
      throw fail("Username already exists.", 409);
    const role = req.body?.role === "admin" ? "admin" : "user";
    const u = {
      id: randomUUID(),
      name:
        typeof req.body?.name === "string"
          ? req.body.name.trim().slice(0, 80)
          : username,
      username,
      role,
      ...(await passwordFields(req.body?.password)),
    };
    store.saveAccount(u);
    return { data: publicUser(u) };
  });
  app.post(
    "/api/v1/auth/password",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req) => {
      const owner = await passwordOwner(store, req.body?.currentPassword);
      consumeFactor(store, owner, req.body?.code);
      const fields = await passwordFields(req.body?.password);
      store.saveAccount({ ...store.account(owner.id), ...fields });
      store.db.prepare("DELETE FROM sessions WHERE user_id=?").run(owner.id);
      return { data: { signedOut: true } };
    },
  );
  app.post(
    "/api/v1/users/:id/password-reset",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req) => {
      if (!canManage(store, store.principal(), req.params.id))
        throw fail("Account management is not permitted.", 403);
      if (req.params.id === store.principal().id)
        throw fail(
          "Use Change my password for your own account; reset tokens must be issued by another authorized manager.",
          403,
        );
      const target = store.account(req.params.id);
      if (!target) throw fail("User not found.", 404);
      const actor = await passwordOwner(store, req.body?.currentPassword);
      consumeFactor(store, actor, req.body?.code);
      if (!canManage(store, store.account(actor.id), req.params.id))
        throw fail("Management permission was revoked.", 403);
      const token = randomBytes(32).toString("hex");
      store.setting("reset:" + hash(token), {
        userId: target.id,
        expires: Date.now() + 15 * 60000,
        passwordHash: target.passwordHash,
      });
      return {
        data: { token, expiresInSeconds: 900, username: target.username },
      };
    },
  );
  app.post(
    "/api/v1/auth/password-reset",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req) => {
      const key = "reset:" + hash(String(req.body?.token || "")),
        reset = store.setting(key);
      if (!reset || reset.expires < Date.now())
        throw fail("Reset token is invalid or expired.", 401);
      const fields = await passwordFields(req.body?.password);
      const latest = store.setting(key),
        owner = store.account(reset.userId);
      if (!latest || !owner || owner.passwordHash !== reset.passwordHash)
        throw fail("Reset token is no longer valid.", 401);
      store.transaction(() => {
        store.saveAccount({ ...owner, ...fields });
        store.setting(key, null);
        store.db.prepare("DELETE FROM sessions WHERE user_id=?").run(owner.id);
      });
      return { data: { ok: true } };
    },
  );
  app.get("/api/v1/sharing", async () => {
    admin();
    return {
      data: store.db
        .prepare(
          "SELECT owner_id AS ownerId,viewer_id AS viewerId,kind,resource_id AS resourceId FROM grants",
        )
        .all(),
    };
  });
  app.put("/api/v1/sharing", async (req) => {
    admin();
    const { ownerId, viewerId, kind, resourceIds } = req.body || {};
    if (
      !store.account(ownerId) ||
      !store.account(viewerId) ||
      !["item", "outfit"].includes(kind) ||
      !Array.isArray(resourceIds) ||
      resourceIds.length > 1000
    )
      throw fail("Choose valid users, resource type and items.");
    for (const id of resourceIds)
      if (id !== "*" && store.rawGet(kind, id)?.ownerId !== ownerId)
        throw fail("A selected resource does not belong to that owner.");
    if (resourceIds.includes("*") && resourceIds.length !== 1)
      throw fail("Choose all or specific records.");
    store.transaction(() => {
      store.db
        .prepare(
          "DELETE FROM grants WHERE owner_id=? AND viewer_id=? AND kind=?",
        )
        .run(ownerId, viewerId, kind);
      for (const id of new Set(resourceIds))
        store.db
          .prepare("INSERT INTO grants VALUES(?,?,?,?)")
          .run(ownerId, viewerId, kind, id);
    });
    return { data: { ok: true } };
  });
  const appearance = (value) => {
    const options = ["black", "dark", "midnight", "forest", "light"];
    if (
      !value ||
      !options.includes(value.theme) ||
      typeof value.accents !== "object" ||
      value.accents === null
    )
      throw fail("Invalid appearance settings.");
    const accents = {};
    for (const [k, v] of Object.entries(value.accents)) {
      if (
        !options.includes(k) ||
        typeof v !== "string" ||
        !/^#[0-9a-f]{6}$/i.test(v)
      )
        throw fail("Invalid accent color.");
      accents[k] = v;
    }
    return { theme: value.theme, accents };
  };
  app.get("/api/v1/appearance/default", async () => ({
    data: store.setting("appearanceDefault") || { theme: "black", accents: {} },
  }));
  app.get("/api/v1/appearance", async () => ({
    data: {
      personal: store.setting("appearance:" + store.principal().id),
      default: store.setting("appearanceDefault") || {
        theme: "black",
        accents: {},
      },
    },
  }));
  app.put("/api/v1/appearance", async (req) => {
    const value = req.body?.inherit ? null : appearance(req.body);
    store.setting("appearance:" + store.principal().id, value);
    return { data: { ok: true } };
  });
  app.put("/api/v1/appearance/default", async (req) => {
    admin();
    store.setting("appearanceDefault", appearance(req.body));
    return { data: { ok: true } };
  });
}
