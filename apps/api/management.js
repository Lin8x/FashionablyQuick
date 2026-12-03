import { randomUUID } from "node:crypto";
import { passwordOwner, consumeFactor } from "./security.js";
const fail = (message, statusCode = 403) =>
  Object.assign(new Error(message), { statusCode, code: "MANAGEMENT_ERROR" });
export function canManage(store, actor, target) {
  if (!actor || !target) return false;
  if (actor.role === "admin" || actor.id === target) return true;
  const row = store.db
    .prepare("SELECT value FROM settings WHERE key=?")
    .get("managers:" + target);
  return !!row && JSON.parse(row.value).includes(actor.id);
}
export function initializeDevices(store) {
  const columns = store.db
    .prepare("PRAGMA table_info(sessions)")
    .all()
    .map((c) => c.name);
  for (const [name, type] of [
    ["device_id", "TEXT"],
    ["device_name", "TEXT"],
    ["created_at", "INTEGER"],
  ])
    if (!columns.includes(name))
      store.db.exec(`ALTER TABLE sessions ADD COLUMN ${name} ${type}`);
  for (const s of store.db
    .prepare("SELECT hash FROM sessions WHERE device_id IS NULL")
    .all())
    store.db
      .prepare(
        "UPDATE sessions SET device_id=?,device_name=?,created_at=? WHERE hash=?",
      )
      .run(randomUUID(), "Existing browser session", Date.now(), s.hash);
}
export function registerManagement(app, store) {
  const target = (req) => {
    const id = req.params.id || store.principal().id;
    if (!store.account(id) || !canManage(store, store.principal(), id))
      throw fail("Account management is not permitted.");
    return id;
  };
  const reauth = async (req) => {
    const actor = await passwordOwner(store, req.body?.currentPassword);
    consumeFactor(store, actor, req.body?.code);
  };
  app.get("/api/v1/managed-users", async () => ({
    data: store
      .accounts()
      .filter((u) => canManage(store, store.principal(), u.id))
      .map((u) => ({
        id: u.id,
        username: u.username,
        name: u.name || u.username,
        role: u.role,
        authenticatorEnabled: !!u.totp,
        deviceCount: store.db
          .prepare(
            "SELECT count(*) AS n FROM sessions WHERE user_id=? AND expires>?",
          )
          .get(u.id, Date.now()).n,
        managers: store.setting("managers:" + u.id) || [],
      })),
  }));
  app.put("/api/v1/users/:id/managers", async (req) => {
    if (store.principal().role !== "admin")
      throw fail("Only administrators can delegate account management.");
    const id = target(req),
      ids = req.body?.managerIds;
    if (
      store.account(id).role === "admin" ||
      !Array.isArray(ids) ||
      ids.length > 100 ||
      ids.some((i) => i === id || !store.account(i))
    )
      throw fail("Choose valid managers for a non-administrator account.", 422);
    store.setting("managers:" + id, [...new Set(ids)]);
    return { data: { ok: true } };
  });
  app.get("/api/v1/users/:id/devices", async (req) => {
    const id = target(req);
    return {
      data: store.db
        .prepare(
          "SELECT device_id AS id,device_name AS name,created_at AS createdAt,expires FROM sessions WHERE user_id=? AND expires>?",
        )
        .all(id, Date.now())
        .map((d) => ({
          ...d,
          current:
            store.db
              .prepare("SELECT hash FROM sessions WHERE device_id=?")
              .get(d.id)?.hash === req.session.hash,
        })),
    };
  });
  app.delete("/api/v1/users/:id/devices/:deviceId", async (req) => {
    const id = target(req),
      row = store.db
        .prepare("SELECT hash FROM sessions WHERE device_id=? AND user_id=?")
        .get(req.params.deviceId, id);
    if (!row) throw fail("Device session not found.", 404);
    store.db.prepare("DELETE FROM sessions WHERE hash=?").run(row.hash);
    return { data: { current: row.hash === req.session.hash } };
  });
  app.post(
    "/api/v1/users/:id/authenticator/remove",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (req) => {
      const id = target(req);
      await reauth(req);
      if (!canManage(store, store.account(store.principal().id), id))
        throw fail("Management permission was revoked.");
      const owner = store.account(id);
      delete owner.totp;
      store.saveAccount(owner);
      store.setting("totpEnrollment:" + id, null);
      store.db.prepare("DELETE FROM sessions WHERE user_id=?").run(id);
      return { data: { ok: true, signedOut: id === store.principal().id } };
    },
  );
}
