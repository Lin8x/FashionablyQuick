import { t } from "../i18n";
// Where the browser keeps a closet's master key.
//
// Browsers have no OS keystore. The master key is wrapped (AES-GCM) by a non-extractable
// WebCrypto key; both live in this site's IndexedDB. Scripts on this origin could use the key,
// but it can't be read out as bytes. A passphrase lock adds Argon2id (256 MiB) on top, so the
// closet can't be opened without the passphrase. See docs/encryption.md.
import { core } from "./client";
import { view } from "../bytes";

const DB = "fashionablyquick";
const STORE = "keys";

type Stored = {
  name: string;
  deviceName: string;
  wrapped: ArrayBuffer;
  iv: Uint8Array;
  wrappingKey: CryptoKey;
  passphrase?: boolean;
  pending?: { sealed: number[]; public: number[]; fingerprint: string; device: string };
};

function db(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE, { keyPath: "name" });
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

async function tx<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const d = await db();
  return new Promise((resolve, reject) => {
    const r = f(d.transaction(STORE, mode).objectStore(STORE));
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

export const CLOSET = "closet";

export async function savedCloset(): Promise<Stored | undefined> {
  return tx("readonly", (s) => s.get(CLOSET) as IDBRequest<Stored | undefined>);
}

async function store(master: Uint8Array, deviceName: string, passphrase?: string, pending?: Stored["pending"]) {
  const wrappingKey = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const inner = passphrase ? await core<Uint8Array>("wrapMaster", master, passphrase) : master;
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const wrapped = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, wrappingKey, view(inner));
  const v: Stored = { name: CLOSET, deviceName, wrapped, iv, wrappingKey, passphrase: !!passphrase, pending };
  await tx("readwrite", (s) => s.put(v));
}

/** Makes and keeps a new master key. */
export async function newMasterKey(deviceName: string, passphrase?: string): Promise<Uint8Array> {
  const master = await core<Uint8Array>("newMaster");
  await store(master, deviceName, passphrase);
  return master;
}

/** Gets the master key (asking for the passphrase if the closet is locked with one). */
export async function masterKey(passphrase?: string): Promise<Uint8Array> {
  const s = await savedCloset();
  if (!s) throw new Error(t("keys-there-s-no-closet-on"));
  const inner = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: view(s.iv) }, s.wrappingKey, s.wrapped));
  if (!s.passphrase) return inner;
  if (!passphrase) throw new Error(t("keys-enter-your-passphrase"));
  return core<Uint8Array>("unwrapMaster", inner, passphrase);
}

/** Turns the passphrase lock on (with a passphrase) or off (without). */
export async function setPassphrase(master: Uint8Array, passphrase?: string) {
  const s = await savedCloset();
  await store(master, s?.deviceName || "Browser", passphrase, s?.pending);
}

export async function savePending(master: Uint8Array, pending: NonNullable<Stored["pending"]>, deviceName: string, passphrase?: string) {
  await store(master, deviceName, passphrase, pending);
}

export async function clearPending() {
  const s = await savedCloset();
  if (s) {
    delete s.pending;
    await tx("readwrite", (st) => st.put(s));
  }
}

/** Forgets the key. The encrypted closet in this browser can no longer be opened. */
export async function forgetKey() {
  await tx("readwrite", (s) => s.delete(CLOSET));
}
