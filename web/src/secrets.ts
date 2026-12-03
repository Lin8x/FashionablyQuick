// Backup target credentials, kept on this device only: AES-GCM under a non-extractable WebCrypto
// key in IndexedDB. They're never synced and never part of a backup.
const DB = "fashionablyquick-secrets";

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore("s");
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

async function idb<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const d = await open();
  return new Promise((resolve, reject) => {
    const r = f(d.transaction("s", mode).objectStore("s"));
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

async function key(): Promise<CryptoKey> {
  let k = await idb<CryptoKey | undefined>("readonly", (s) => s.get("key"));
  if (!k) {
    k = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
    await idb("readwrite", (s) => s.put(k, "key"));
  }
  return k;
}

export async function saveSecret(name: string, value: unknown) {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const data = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await key(), new TextEncoder().encode(JSON.stringify(value)));
  await idb("readwrite", (s) => s.put({ iv, data }, name));
}

export async function loadSecret<T>(name: string): Promise<T | null> {
  const v = await idb<{ iv: Uint8Array; data: ArrayBuffer } | undefined>("readonly", (s) => s.get(name));
  if (!v) return null;
  const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: v.iv as Uint8Array<ArrayBuffer> }, await key(), v.data);
  return JSON.parse(new TextDecoder().decode(plain));
}
