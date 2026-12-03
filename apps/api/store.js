import { canManage } from "./management.js";
import { AsyncLocalStorage } from "node:async_hooks";
import { DatabaseSync } from "node:sqlite";
import { mkdirSync, chmodSync, existsSync } from "node:fs";
import { join } from "node:path";
export function openStore(root) {
  mkdirSync(root, { recursive: true });
  mkdirSync(join(root, "media"), { recursive: true });
  mkdirSync(join(root, "recovery"), { recursive: true });
  const scope = new AsyncLocalStorage();
  const db = new DatabaseSync(join(root, "closet.sqlite"));
  db.exec(`PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;
 CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY,username TEXT UNIQUE NOT NULL,value TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS grants(owner_id TEXT NOT NULL,viewer_id TEXT NOT NULL,kind TEXT NOT NULL,resource_id TEXT NOT NULL,PRIMARY KEY(owner_id,viewer_id,kind,resource_id));
 CREATE TABLE IF NOT EXISTS migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
 INSERT OR IGNORE INTO migrations VALUES(1,datetime('now'));
 CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS records(kind TEXT NOT NULL,id TEXT NOT NULL,value TEXT NOT NULL,revision INTEGER NOT NULL DEFAULT 1,PRIMARY KEY(kind,id));
 CREATE TABLE IF NOT EXISTS sessions(hash TEXT PRIMARY KEY,csrf TEXT NOT NULL,expires INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS idempotency(key TEXT PRIMARY KEY,hash TEXT NOT NULL,response TEXT NOT NULL,expires INTEGER NOT NULL);`);
  chmodSync(root, 0o700);
  for (const name of [
    "closet.sqlite",
    "closet.sqlite-wal",
    "closet.sqlite-shm",
  ]) {
    const path = join(root, name);
    if (existsSync(path)) chmodSync(path, 0o600);
  }
  const rawAll = (kind) =>
    db
      .prepare(
        "SELECT value,revision FROM records WHERE kind=? ORDER BY rowid DESC",
      )
      .all(kind)
      .map((r) => ({ ...JSON.parse(r.value), revision: r.revision }));
  const rawGet = (kind, id) => {
    const r = db
      .prepare("SELECT value,revision FROM records WHERE kind=? AND id=?")
      .get(kind, id);
    return r ? { ...JSON.parse(r.value), revision: r.revision } : null;
  };
  const account = (id) => {
    if (typeof id !== "string") return null;
    const r = db.prepare("SELECT value FROM accounts WHERE id=?").get(id);
    return r ? JSON.parse(r.value) : null;
  };
  const saveAccount = (value) => {
    const existing = db
      .prepare("SELECT id FROM accounts WHERE username=?")
      .get(value.username);
    if (existing && existing.id !== value.id)
      throw Object.assign(new Error("Username already exists."), {
        statusCode: 409,
        code: "USERNAME_TAKEN",
      });
    db.prepare(
      "INSERT INTO accounts VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET username=excluded.username,value=excluded.value",
    ).run(value.id, value.username, JSON.stringify(value));
    return value;
  };
  const principal = () => scope.getStore()?.user;
  const deny = () => {
    throw Object.assign(
      new Error("You cannot change another user’s records."),
      { statusCode: 403, code: "FORBIDDEN" },
    );
  };
  const canRead = (kind, row) => {
    const user = principal();
    if (!user) return true;
    if (!row) return false;
    if (row.ownerId === user.id) return true;
    if (
      canManage({ db }, user, row.ownerId) &&
      ["item", "outfit", "job"].includes(kind)
    )
      return true;
    if (!["item", "outfit"].includes(kind)) return false;
    if (
      db
        .prepare(
          "SELECT 1 FROM grants WHERE owner_id=? AND viewer_id=? AND kind=? AND resource_id IN (?,?)",
        )
        .get(row.ownerId, user.id, kind, "*", row.id)
    )
      return true;
    return (
      kind === "item" &&
      rawAll("outfit").some(
        (o) =>
          o.itemIds.includes(row.id) &&
          db
            .prepare(
              "SELECT 1 FROM grants WHERE owner_id=? AND viewer_id=? AND kind=? AND resource_id IN (?,?)",
            )
            .get(o.ownerId, user.id, "outfit", "*", o.id),
      )
    );
  };
  const expose = (kind, row) => ({
    ...row,
    ...(["item", "outfit"].includes(kind)
      ? {
          ownerName: account(row.ownerId)?.username || "Unknown",
          readOnly:
            !!principal() && !canManage({ db }, principal(), row.ownerId),
        }
      : {}),
  });
  const profileId = (kind, id) =>
    kind === "profile" && id === "owner" && principal() ? principal().id : id;
  const all = (kind) =>
    rawAll(kind)
      .filter((r) => canRead(kind, r))
      .map((r) => expose(kind, r));
  const get = (kind, id) => {
    const r = rawGet(kind, profileId(kind, id));
    return r && canRead(kind, r) ? expose(kind, r) : null;
  };
  const put = (kind, id, value) => {
    id = profileId(kind, id);
    const old = rawGet(kind, id);
    if (old && principal() && !canManage({ db }, principal(), old.ownerId))
      deny();
    const ownerId =
      old?.ownerId ||
      (principal()?.role === "admin" && account(value.ownerId)
        ? value.ownerId
        : principal()?.id) ||
      value.ownerId;
    const previous = old,
      revision = (old?.revision || 0) + 1;
    const result = {
      ...value,
      ownerId,
      id,
      updatedAt: new Date().toISOString(),
      createdAt: old?.createdAt || value.createdAt || new Date().toISOString(),
    };
    delete result.revision;
    delete result.ownerName;
    delete result.readOnly;
    db.prepare(
      "INSERT INTO records VALUES(?,?,?,?) ON CONFLICT(kind,id) DO UPDATE SET value=excluded.value,revision=excluded.revision",
    ).run(kind, id, JSON.stringify(result), revision);
    return { ...result, revision };
  };
  const setting = (key, value) => {
    if (key === "owner" && !principal() && value === undefined) {
      const first = db.prepare("SELECT value FROM accounts LIMIT 1").get();
      if (first) return JSON.parse(first.value);
    }
    if (key === "owner" && !principal() && value?.id && account(value.id))
      return saveAccount(value);
    if (key === "owner" && principal()) {
      if (value !== undefined)
        return saveAccount({
          ...value,
          id: principal().id,
          role: account(principal().id).role,
        });
      return account(principal().id);
    }
    if (
      principal() &&
      ["totpEnrollment", "restorePreview", "deletionPreview"].includes(key)
    )
      key = key + ":" + principal().id;

    if (value !== undefined)
      db.prepare(
        "INSERT INTO settings VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
      ).run(key, JSON.stringify(value));
    return JSON.parse(
      db.prepare("SELECT value FROM settings WHERE key=?").get(key)?.value ||
        "null",
    );
  };
  return {
    db,
    all,
    get,
    put,
    setting,
    remove: (kind, id) => {
      id = profileId(kind, id);
      const r = rawGet(kind, id);
      if (r && principal() && !canManage({ db }, principal(), r.ownerId))
        deny();
      return db
        .prepare("DELETE FROM records WHERE kind=? AND id=?")
        .run(kind, id);
    },
    scope,
    account,
    saveAccount,
    principal,
    rawAll,
    rawGet,
    canRead,
    accounts: () =>
      db
        .prepare("SELECT value FROM accounts")
        .all()
        .map((r) => JSON.parse(r.value)),

    transaction: (fn) => {
      db.exec("BEGIN IMMEDIATE");
      try {
        const result = fn();
        db.exec("COMMIT");
        return result;
      } catch (e) {
        db.exec("ROLLBACK");
        throw e;
      }
    },
  };
}
