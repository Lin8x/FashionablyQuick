import { t } from "./i18n";
import { notify as notifyNative } from "./native";
// Sync through a FashionablyQuick relay server. Everything sent is already encrypted and signed
// by the core; the server stores ciphertext only. Optional: the closet works without it.
import { call, core, native } from "./core/client";
import { view } from "./bytes";
import { cutoutId } from "./processing";
import { masterKey, savedCloset, savePending, clearPending, CLOSET } from "./core/keys";

const KEY = "fashionablyquick.sync";

export type SyncState = {
  server: string;
  enabled: boolean;
  cursor: number;
  lastSync?: string;
  lastError?: string;
  uploadedPhotos: string[];
  push?: boolean;
};

export function syncState(): SyncState {
  return { server: "", enabled: false, cursor: 0, uploadedPhotos: [], ...JSON.parse(localStorage.getItem(KEY) || "{}") };
}

function save(s: Partial<SyncState>) {
  const next = { ...syncState(), ...s };
  localStorage.setItem(KEY, JSON.stringify(next));
  for (const f of listeners) f(next);
  return next;
}

const listeners = new Set<(s: SyncState) => void>();
export function onSync(f: (s: SyncState) => void) {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}

const b64 = (bytes: Uint8Array | number[]) => btoa(String.fromCharCode(...(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes))));
const unb64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

let token: { value: string; expires: number } | null = null;

async function request(server: string, path: string, init: RequestInit = {}, auth = true): Promise<Response> {
  const headers = new Headers(init.headers);
  if (auth) headers.set("authorization", `Bearer ${await bearer(server)}`);
  const res = await fetch(server.replace(/\/$/, "") + path, { ...init, headers, credentials: "omit" });
  if (res.status === 401 && auth) {
    token = null;
    throw new Error(t("sync-the-server-didn-t-accept"));
  }
  if (!res.ok) {
    const msg = await res.json().then((j) => j?.error?.message).catch(() => null);
    throw new Error(msg || t("sync-the-server-answered-x", { status: res.status }));
  }
  return res;
}

async function json(server: string, path: string, body?: unknown, auth = true, method = "POST") {
  const res = await request(server, path, body === undefined ? {} : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) }, auth);
  return res.status === 204 ? null : res.json();
}

async function challenge(server: string): Promise<string> {
  return (await json(server, "/v1/auth/challenge", {}, false)).nonce;
}

async function bearer(server: string): Promise<string> {
  if (token && token.expires > Date.now() + 60_000) return token.value;
  const id = await call("identity");
  const nonce = await challenge(server);
  const sig: Uint8Array = await call("signRelayAuth", nonce);
  const r = await json(server, "/v1/auth/token", { device: id.device, nonce, signature: b64(sig) }, false);
  token = { value: r.token, expires: r.expires };
  return token.value;
}

/** The server to suggest: the one this web app came from, or none in the native apps (their
 * pages come from inside the app, not from a server). */
export function defaultServer() {
  return native || !/^https?:$/.test(location.protocol) ? "" : location.origin;
}

/** Checks that a URL is a FashionablyQuick server. */
export async function probe(server: string) {
  const r = await fetch(server.replace(/\/$/, "") + "/v1/info", { credentials: "omit" });
  if (!r.ok) throw new Error(t("sync-that-address-doesn-t-answer"));
  const info = await r.json();
  if (info?.name !== "FashionablyQuick") throw new Error(t("sync-that-address-doesn-t-answer"));
  return info;
}

/** Puts this closet on a server with an invite code from its operator. */
export async function register(server: string, invite: string) {
  await probe(server);
  const id = await call("identity");
  const nonce = await challenge(server);
  const sig: Uint8Array = await call("signRelayAuth", nonce);
  const r = await json(server, "/v1/register", { invite, collection: id.collection, public: b64(id.public), nonce, signature: b64(sig) }, false);
  token = { value: r.token, expires: r.expires };
  save({ server, enabled: true, cursor: 0, uploadedPhotos: [], lastError: undefined });
  await syncNow();
}

let running: Promise<void> | null = null;

/** Sends local changes, then fetches and applies everything new. */
export function syncNow(): Promise<void> {
  running ??= (async () => {
    const s = syncState();
    if (!s.enabled || !s.server) return;
    try {
      // 1. Local ops. If anything changed, friends' shares get a fresh package.
      let changed = false;
      for (;;) {
        const out = await call("outboxBatch");
        if (!out) break;
        await request(s.server, "/v1/messages", { method: "POST", headers: { "x-fq-kind": "batch" }, body: view(new Uint8Array(out.batch)) });
        await call("markSent", JSON.stringify(out.ids));
        changed = true;
      }
      if (changed) for (const sh of await call<any[]>("shares")) if (!sh.revoked) await call("publishShare", sh.id).catch(() => {});
      // 2. Key updates and share messages.
      await sendOutgoing(s.server);
      // 3. New messages from the closet's other devices.
      const me = (await call("identity")).device;
      let cursor = s.cursor;
      for (;;) {
        const page = await (await request(s.server, `/v1/messages?after=${cursor}&limit=200`)).json();
        for (const m of page.messages) {
          if (m.sender !== me) await call("receive", m.kind, m.sender, undefined, unb64(m.body));
          cursor = m.seq;
        }
        save({ cursor });
        if (!page.more) break;
      }
      // 4. Photos: upload ours, fetch missing ones.
      await syncPhotos(s.server);
      // 5. Shares from friends.
      await receiveShares(s.server);
      save({ lastSync: new Date().toISOString(), lastError: undefined });
    } catch (e) {
      save({ lastError: (e as Error).message });
      throw e;
    } finally {
      running = null;
    }
  })();
  return running;
}

async function sendOutgoing(server: string) {
  const outgoing: { id: string; kind: string; body: number[] }[] = await call("outgoing");
  const shares: any[] = await call("shares");
  const sent: string[] = [];
  for (const m of outgoing) {
    const [kind, target] = m.kind.split(":");
    const body = view(new Uint8Array(m.body));
    try {
      if (kind === "keys") await request(server, "/v1/messages", { method: "POST", headers: { "x-fq-kind": "keys" }, body });
      else if (kind === "share-key") await request(server, `/v1/mailbox/${target}`, { method: "POST", headers: { "x-fq-kind": "share-key" }, body });
      else if (kind === "share") {
        const share = shares.find((x) => x.id === target);
        if (!share || share.revoked) {
          sent.push(m.id);
          continue;
        }
        const readers = share.friends.map((f: any) => f.device).join(",");
        await request(server, `/v1/shares/${target}`, { method: "PUT", headers: { "x-fq-readers": readers }, body });
      } else if (kind === "share-revoke") {
        await request(server, `/v1/shares/${target}`, { method: "DELETE" }).catch(() => {});
        const share = shares.find((x) => x.id === target);
        for (const f of share?.friends || []) await request(server, `/v1/mailbox/${f.device}`, { method: "POST", headers: { "x-fq-kind": "share-revoke" }, body }).catch(() => {});
      }
      sent.push(m.id);
    } catch (e) {
      // A friend's device that isn't on this server yet: try again on the next sync.
      save({ lastError: (e as Error).message });
    }
  }
  if (sent.length) await call("markOutgoingSent", JSON.stringify(sent));
}

const INVITES = "fashionablyquick.shareInvites";
export type ShareInvite = { mailboxId: number; sender: string; public: string; body: string; fingerprint: string };
export function shareInvites(): ShareInvite[] {
  return JSON.parse(localStorage.getItem(INVITES) || "[]");
}
function saveInvites(list: ShareInvite[]) {
  localStorage.setItem(INVITES, JSON.stringify(list));
  for (const f of listeners) f(syncState());
}

async function receiveShares(server: string) {
  const mail = await (await request(server, "/v1/mailbox")).json();
  const invites = shareInvites();
  for (const m of mail.messages) {
    if (m.kind === "share-key" && !invites.some((i) => i.mailboxId === m.id)) {
      const pub = await (await request(server, `/v1/devices/${m.sender}/public`)).json();
      invites.push({ mailboxId: m.id, sender: m.sender, public: pub.public, body: m.body, fingerprint: await fingerprintOf(pub.public) });
      // In the native apps, a new invitation is worth an OS notification when the window is in the background.
      if (native && document.visibilityState !== "visible")
        notifyNative(t("push-notification-title"), t("sharing-invitation-arrived")).catch(() => {});
    } else if (m.kind === "share-revoke") {
      await call("receiveShareRevocation", undefined, undefined, undefined, unb64(m.body)).catch(() => {});
    }
    if (m.kind !== "device-invite") await request(server, `/v1/mailbox/${m.id}`, { method: "DELETE" }).catch(() => {});
  }
  saveInvites(invites);
  for (const sh of await call<any[]>("sharedWithMe")) {
    try {
      const pkg = new Uint8Array(await (await request(server, `/v1/shares/${sh.id}`)).arrayBuffer());
      await call("receiveSharePackage", undefined, undefined, undefined, pkg);
    } catch {
      // Unchanged (an older package is refused), revoked, or not published yet.
    }
  }
}

/** Accepts a share invitation after the person compared the owner's fingerprint. */
export async function acceptInvite(invite: ShareInvite) {
  await call("acceptShareWith", invite.public, undefined, undefined, unb64(invite.body));
  saveInvites(shareInvites().filter((i) => i.mailboxId !== invite.mailboxId));
  const s = syncState();
  if (s.enabled) await receiveShares(s.server).catch(() => {});
}

export function declineInvite(invite: ShareInvite) {
  saveInvites(shareInvites().filter((i) => i.mailboxId !== invite.mailboxId));
}

async function syncPhotos(server: string) {
  const stored: [string, string, string][] = await call("allPhotos");
  const have = new Set(stored.map(([id]) => id));
  const uploaded = new Set(syncState().uploadedPhotos);
  for (const [id] of stored) {
    if (uploaded.has(id)) continue;
    const sealed: Uint8Array = await call("sealedPhoto", id);
    await request(server, `/v1/blobs/${id}`, { method: "PUT", body: view(sealed) });
    uploaded.add(id);
    save({ uploadedPhotos: [...uploaded] });
  }
  for (const item of await call<any[]>("items")) {
    for (const p of item.photos) {
      // The original, and its background-removed cut-out (named after the original).
      for (const [id, variant] of [[p.id, "original"], [await cutoutId(p.id), "cutout"]]) {
        if (have.has(id)) continue;
        try {
          const sealed = new Uint8Array(await (await request(server, `/v1/blobs/${id}`)).arrayBuffer());
          await call("putSealedPhoto", JSON.stringify([id, item.id, variant]), undefined, undefined, sealed);
          uploaded.add(id);
        } catch {
          // Not uploaded yet by the other device (or no cut-out); try next time.
        }
      }
    }
  }
  save({ uploadedPhotos: [...uploaded] });
}

/** Adds another device (from its pairing code) and leaves its invitation on the server. */
export async function addDevice(pairingCode: string, name: string) {
  const s = syncState();
  if (!s.enabled) throw new Error(t("sync-connect-this-closet-to-a"));
  const pub = unb64(pairingCode.trim());
  const invitation: Uint8Array = await call("invite", name, undefined, undefined, pub);
  const r = await json(s.server, "/v1/devices", { public: b64(pub) });
  await request(s.server, `/v1/mailbox/${r.device}`, { method: "POST", headers: { "x-fq-kind": "device-invite" }, body: view(invitation) });
  await syncNow();
}

/** Removes a device everywhere and rotates the closet key. */
export async function removeDevice(id: string) {
  await call("revokeDevice", id);
  const s = syncState();
  if (s.enabled) {
    await syncNow();
    await request(s.server, `/v1/devices/${id}`, { method: "DELETE" }).catch(() => {});
  }
}

// ------------------------------------------------------------------ joining from a new device

/** Starts pairing this browser with an existing closet: returns the code to enter there. */
export async function startPairing(server: string, deviceName: string, passphrase?: string) {
  await probe(server);
  const master: Uint8Array = await core("newMaster");
  const pending = await core<any>("pendingIdentity", master);
  await savePending(master, pending, deviceName, passphrase);
  save({ server, enabled: false, cursor: 0, uploadedPhotos: [] });
  return { code: b64(pending.public), fingerprint: pending.fingerprint as string };
}

/** Checks whether the invitation has arrived. Returns the inviter's fingerprint to confirm. */
export async function checkPairing(passphrase?: string) {
  const saved = await savedCloset();
  if (!saved?.pending) throw new Error(t("sync-start-pairing-again"));
  const { server } = syncState();
  const master = await masterKey(passphrase);
  const sealed = new Uint8Array(saved.pending.sealed);
  const nonce = await challenge(server);
  const sig: Uint8Array = await core("signPending", master, sealed, nonce);
  let tok: string;
  try {
    tok = (await json(server, "/v1/auth/token", { device: saved.pending.device, nonce, signature: b64(sig) }, false)).token;
  } catch {
    return null; // not added yet
  }
  const authed = (path: string) => fetch(server.replace(/\/$/, "") + path, { headers: { authorization: `Bearer ${tok}` }, credentials: "omit" }).then((r) => r.json());
  const mail = await authed("/v1/mailbox");
  const invite = mail.messages.find((m: any) => m.kind === "device-invite");
  if (!invite) return null;
  const devices = await authed("/v1/devices");
  const inviter = devices.devices.find((d: any) => d.id === invite.sender);
  if (!inviter) return null;
  return { inviterPublic: inviter.public as string, invitation: invite.body as string, mailboxId: invite.id as number, token: tok };
}

/** Finishes pairing after the person compared fingerprints. */
export async function finishPairing(found: NonNullable<Awaited<ReturnType<typeof checkPairing>>>, passphrase?: string) {
  const saved = (await savedCloset())!;
  const master = await masterKey(passphrase);
  await core("join", CLOSET, master, new Uint8Array(saved.pending!.sealed), unb64(found.inviterPublic), unb64(found.invitation));
  await clearPending();
  const { server } = syncState();
  await fetch(server.replace(/\/$/, "") + `/v1/mailbox/${found.mailboxId}`, { method: "DELETE", headers: { authorization: `Bearer ${found.token}` } }).catch(() => {});
  localStorage.setItem("fashionablyquick.deviceName", saved.deviceName);
  save({ enabled: true, cursor: 0 });
  await syncNow();
}

/** Fingerprint of a base64 public identity, for comparing on both screens. */
export async function fingerprintOf(publicB64: string): Promise<string> {
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", unb64(publicB64)));
  return Array.from(h.slice(0, 16), (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .match(/.{4}/g)!
    .join(" ");
}

/** Whether this browser could receive Web Push at all. */
export function pushSupported() {
  // Android: UnifiedPush through the person's distributor. Desktop apps have no push channel
  // (they sync while open). Browsers: Web Push.
  if (native) return /Android/.test(navigator.userAgent);
  return "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
}

function urlB64(s: string) {
  const b = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat((4 - (s.length % 4)) % 4));
  return Uint8Array.from(b, (c) => c.charCodeAt(0));
}

/** Turns notifications on: asks the browser, subscribes, and gives the relay the endpoint only. */
export async function enablePush() {
  const s = syncState();
  if (!pushSupported()) throw new Error(t("push-unsupported"));
  if (native) {
    const { isPermissionGranted, requestPermission } = await import("@tauri-apps/plugin-notification");
    if (!(await isPermissionGranted()) && (await requestPermission()) !== "granted") throw new Error(t("push-blocked"));
    const { invoke } = await import("@tauri-apps/api/core");
    const endpoint = await invoke<string>("push_register").catch((e) => {
      throw new Error(String(e).includes("no-distributor") ? t("push-no-distributor") : String(e));
    });
    await json(s.server, "/v1/push", { endpoint }, true, "PUT").catch((e) => {
      throw new Error(`${(e as Error).message} ${t("push-host-hint", { host: new URL(endpoint).host })}`);
    });
    save({ push: true });
    return;
  }
  const info = await (await request(s.server, "/v1/info", {}, false)).json();
  if (!info.pushKey) throw new Error(t("push-server-off"));
  if ((await Notification.requestPermission()) !== "granted") throw new Error(t("push-blocked"));
  const reg = await navigator.serviceWorker.ready;
  reg.active?.postMessage({ type: "push-text", text: { title: t("push-notification-title"), body: t("push-notification-body") } });
  let sub = await reg.pushManager.getSubscription();
  const key = urlB64(info.pushKey);
  if (sub && !sameKey(sub.options.applicationServerKey, key)) await sub.unsubscribe().then(() => (sub = null));
  sub ??= await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
  await json(s.server, "/v1/push", { endpoint: sub.endpoint }, true, "PUT");
  save({ push: true });
}

function sameKey(a: ArrayBuffer | null, b: Uint8Array) {
  if (!a) return false;
  const x = new Uint8Array(a);
  return x.length === b.length && x.every((v, i) => v === b[i]);
}

/** Turns notifications off here and on the relay. */
export async function disablePush() {
  const s = syncState();
  save({ push: false });
  if (native) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("push_unregister").catch(() => {});
    if (s.enabled) await request(s.server, "/v1/push", { method: "DELETE" }).catch(() => {});
    return;
  }
  const sub = await navigator.serviceWorker?.ready.then((r) => r.pushManager.getSubscription()).catch(() => null);
  await sub?.unsubscribe().catch(() => {});
  if (s.enabled) await request(s.server, "/v1/push", { method: "DELETE" }).catch(() => {});
}

export function disconnect() {
  if (syncState().push) disablePush().catch(() => {});
  token = null;
  save({ enabled: false });
}

let timer: ReturnType<typeof setInterval> | null = null;
/** Syncs every few minutes and when the browser comes back online, while the app is open. */
export function startAutoSync() {
  if (timer) return;
  const tick = () => {
    if (navigator.onLine && syncState().enabled) syncNow().catch(() => {});
  };
  timer = setInterval(tick, 3 * 60_000);
  window.addEventListener("online", tick);
  document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && tick());
  // A Web Push wake-up from the relay while the app is open.
  navigator.serviceWorker?.addEventListener("message", (e) => e.data?.type === "sync" && tick());
  tick();
}
