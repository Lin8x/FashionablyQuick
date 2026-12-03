import { canManage } from "./management.js";
import * as OTPAuth from "otpauth";
import QRCode from "qrcode";
import {
  randomBytes,
  createHash,
  timingSafeEqual,
  scrypt as scryptCallback,
} from "node:crypto";
import { promisify } from "node:util";
const scrypt = promisify(scryptCallback);
const hash = (value) => createHash("sha256").update(value).digest("hex");
const error = (code, message, statusCode = 422) =>
  Object.assign(new Error(message), { code, statusCode });
export const normalizeUsername = (value) =>
  typeof value === "string" ? value.trim().toLowerCase() : "";
export function validateUsername(value) {
  const username = normalizeUsername(value);
  if (!/^[a-z0-9][a-z0-9_.-]{2,31}$/.test(username))
    throw error(
      "INVALID_USERNAME",
      "Username must be 3–32 letters, numbers, dots, hyphens or underscores.",
    );
  return username;
}
export const makeTotp = (secret, username) =>
  new OTPAuth.TOTP({
    issuer: "FashionablyQuick",
    label: username,
    algorithm: "SHA1",
    digits: 6,
    period: 30,
    secret: OTPAuth.Secret.fromBase32(secret),
  });
export function matchCounter(secret, username, code, now = Date.now()) {
  if (typeof code !== "string" || !/^\d{6}$/.test(code.trim())) return null;
  const delta = makeTotp(secret, username).validate({
    token: code.trim(),
    window: 1,
    timestamp: now,
  });
  return delta === null ? null : Math.floor(now / 30000) + delta;
}
const normalizeRecovery = (value) =>
  String(value || "")
    .toLowerCase()
    .replace(/[\s-]/g, "");
export async function passwordOwner(store, password) {
  const before = store.setting("owner");
  if (typeof password !== "string" || password.length > 200)
    throw error("AUTH_FAILED", "Check your credentials.", 401);
  const actual = await scrypt(password, before?.salt || "not-configured", 64);
  const owner = store.setting("owner");
  if (
    !owner ||
    owner.passwordHash !== before?.passwordHash ||
    !timingSafeEqual(actual, Buffer.from(owner.passwordHash, "hex"))
  )
    throw error("AUTH_FAILED", "Check your credentials.", 401);
  return owner;
}
export function consumeFactor(store, owner, code) {
  if (!owner.totp) return;
  const counter = matchCounter(owner.totp.secret, owner.username, code);
  if (counter !== null && counter > (owner.totp.lastCounter ?? -1)) {
    store.setting("owner", {
      ...owner,
      totp: { ...owner.totp, lastCounter: counter },
    });
    return;
  }
  const recoveryHash = hash(normalizeRecovery(code));
  if (owner.totp.recoveryHashes.includes(recoveryHash)) {
    store.setting("owner", {
      ...owner,
      totp: {
        ...owner.totp,
        recoveryHashes: owner.totp.recoveryHashes.filter(
          (h) => h !== recoveryHash,
        ),
      },
    });
    return;
  }
  throw error(
    "AUTH_FAILED",
    "Enter a current unused authenticator code or an unused recovery code.",
    401,
  );
}
export function registerSecurity(app, store) {
  const limit = { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } };
  const revokeOtherSessions = (req) =>
    store.db
      .prepare("DELETE FROM sessions WHERE hash<>? AND user_id=?")
      .run(req.session.hash, store.principal().id);
  app.get("/api/v1/auth/security", async () => {
    const owner = store.setting("owner");
    return {
      data: {
        username: owner.username,
        role: owner.role,
        canManageOthers:
          owner.role === "admin" ||
          store
            .accounts()
            .some((u) => u.id !== owner.id && canManage(store, owner, u.id)),
        id: owner.id,
        authenticatorEnabled: !!owner.totp,
        recoveryCodesRemaining: owner.totp?.recoveryHashes.length || 0,
      },
    };
  });
  app.patch("/api/v1/auth/username", limit, async (req) => {
    const username = validateUsername(req.body?.username),
      owner = await passwordOwner(store, req.body?.password);
    if (
      store.accounts().some((u) => u.username === username && u.id !== owner.id)
    )
      throw error("USERNAME_TAKEN", "Username already exists.", 409);
    consumeFactor(store, owner, req.body?.code);
    store.setting("owner", { ...store.setting("owner"), username });
    store.setting("totpEnrollment", null);
    revokeOtherSessions(req);
    return { data: { username } };
  });
  app.post("/api/v1/auth/authenticator/setup", limit, async (req) => {
    const owner = await passwordOwner(store, req.body?.password);
    if (owner.totp)
      throw error("ALREADY_ENABLED", "Authenticator is already enabled.", 409);
    const secret = new OTPAuth.Secret({ size: 20 }).base32,
      uri = makeTotp(secret, owner.username).toString();
    const qr = await QRCode.toDataURL(uri, {
      width: 240,
      margin: 2,
      errorCorrectionLevel: "M",
    });
    if (store.setting("owner").totp)
      throw error("ALREADY_ENABLED", "Authenticator is already enabled.", 409);
    store.setting("totpEnrollment", {
      secret,
      sessionHash: req.session.hash,
      expires: Date.now() + 10 * 60000,
    });
    return { data: { secret, qr, expiresInSeconds: 600 } };
  });
  app.delete("/api/v1/auth/authenticator/setup", async (req) => {
    const pending = store.setting("totpEnrollment");
    if (pending?.sessionHash === req.session.hash)
      store.setting("totpEnrollment", null);
    return { data: { canceled: true } };
  });
  app.post("/api/v1/auth/authenticator/confirm", limit, async (req) => {
    const pending = store.setting("totpEnrollment"),
      owner = store.setting("owner");
    if (
      owner.totp ||
      !pending ||
      pending.expires < Date.now() ||
      pending.sessionHash !== req.session.hash
    )
      throw error("SETUP_EXPIRED", "Start authenticator setup again.", 409);
    const counter = matchCounter(
      pending.secret,
      owner.username,
      req.body?.code,
    );
    if (counter === null)
      throw error(
        "INVALID_CODE",
        "Enter the six-digit code shown in your authenticator app. Check your device time.",
        422,
      );
    const recoveryCodes = Array.from({ length: 10 }, () =>
      randomBytes(10)
        .toString("hex")
        .match(/.{1,5}/g)
        .join("-"),
    );
    store.transaction(() => {
      store.setting("owner", {
        ...owner,
        totp: {
          secret: pending.secret,
          lastCounter: counter,
          recoveryHashes: recoveryCodes.map((c) => hash(normalizeRecovery(c))),
        },
      });
      store.setting("totpEnrollment", null);
      revokeOtherSessions(req);
    });
    return { data: { enabled: true, recoveryCodes } };
  });
  app.post("/api/v1/auth/authenticator/disable", limit, async (req) => {
    const owner = await passwordOwner(store, req.body?.password);
    if (!owner.totp)
      throw error("NOT_ENABLED", "Authenticator is not enabled.", 409);
    consumeFactor(store, owner, req.body?.code);
    const latest = store.setting("owner");
    delete latest.totp;
    store.setting("owner", latest);
    store.setting("totpEnrollment", null);
    revokeOtherSessions(req);
    return { data: { enabled: false } };
  });
}
