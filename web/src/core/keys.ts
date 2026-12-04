import { t } from "../i18n";
// Where the browser keeps a closet's master key.
//
// Browsers have no OS keystore. The master key is wrapped (AES-GCM) by a non-extractable
// WebCrypto key; both live in this site's IndexedDB. Scripts on this origin could use the key,
// but it can't be read out as bytes. A passphrase lock adds Argon2id (256 MiB) on top, so the
// closet can't be opened without the passphrase. See docs/encryption.md.
//
// In the native apps the key itself goes to the OS keystore (or, with a passphrase lock, to a
// passphrase-sealed file); IndexedDB keeps only the device name and pairing state.
import { core, native } from "./client";
import { invoke } from "@tauri-apps/api/core";
import { view } from "../bytes";

const DB = "fashionablyquick";
const STORE = "keys";

type Stored = {
  name: string;
  deviceName: string;
  wrapped?: ArrayBuffer;
  iv?: Uint8Array;
  wrappingKey?: CryptoKey;
  native?: boolean;
  biometric?: boolean;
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

const b64 = (b: Uint8Array) => btoa(String.fromCharCode(...b));
const unb64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

async function store(master: Uint8Array, deviceName: string, passphrase?: string, pending?: Stored["pending"], biometric = false) {
  if (native) {
    const inner = passphrase ? await core<Uint8Array>("wrapMaster", master, passphrase) : master;
    try {
      await invoke("key_store", { bytes: b64(inner), sealed: !!passphrase, biometric: biometric && !passphrase });
    } catch (e) {
      if (String(e).startsWith("keystore-unavailable")) throw new Error(t("keys-keystore-unavailable"));
      if (String(e).includes("unlock-cancelled")) throw new Error(t("keys-unlock-cancelled"));
      throw e;
    }
    await tx("readwrite", (s) => s.put({ name: CLOSET, deviceName, native: true, passphrase: !!passphrase, biometric: biometric && !passphrase, pending } satisfies Stored));
    return;
  }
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
  if (s.native) {
    const k = await invoke<{ kind: string; key?: string; sealed?: string }>("key_load").catch((e) => {
      if (String(e).includes("unlock-cancelled")) throw new Error(t("keys-unlock-cancelled"));
      if (String(e).includes("biometric-invalidated")) throw new Error(t("keys-biometric-invalidated"));
      throw e;
    });
    if (k.kind === "keystore") return unb64(k.key!);
    if (k.kind !== "passphrase") throw new Error(t("keys-there-s-no-closet-on"));
    if (!passphrase) throw new Error(t("keys-enter-your-passphrase"));
    return core<Uint8Array>("unwrapMaster", unb64(k.sealed!), passphrase);
  }
  const inner = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: view(s.iv!) }, s.wrappingKey!, s.wrapped!));
  if (!s.passphrase) return inner;
  if (!passphrase) throw new Error(t("keys-enter-your-passphrase"));
  return core<Uint8Array>("unwrapMaster", inner, passphrase);
}

/** Turns the passphrase lock on (with a passphrase) or off (without). */
export async function setPassphrase(master: Uint8Array, passphrase?: string) {
  const s = await savedCloset();
  await store(master, s?.deviceName || "Browser", passphrase, s?.pending);
}

/** Native apps: turns the fingerprint / face / Windows Hello / Touch ID check on or off. */
export async function setBiometric(master: Uint8Array, on: boolean) {
  const s = await savedCloset();
  await store(master, s?.deviceName || "Device", undefined, s?.pending, on);
}

/** Whether this device offers that check (native apps only). */
export async function biometricAvailable(): Promise<boolean> {
  return native ? invoke<boolean>("biometric_available").catch(() => false) : false;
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
  if (native) await invoke("key_forget");
  await tx("readwrite", (s) => s.delete(CLOSET));
}
