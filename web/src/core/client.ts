// The page's side of the core: the WebAssembly worker in browsers, or the native core in the
// desktop and Android apps (Tauri), with the same operations.
import { invoke } from "@tauri-apps/api/core";

/** Running inside the native app. */
export const native = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

let worker: Worker | null = null;
let next = 1;
const pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();

function get(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module", name: "fashionablyquick-core" });
  worker.onmessage = (e) => {
    const { id, result, error } = e.data;
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    if (error !== undefined) p.reject(new Error(error));
    else p.resolve(result);
  };
  worker.onerror = (e) => {
    for (const p of pending.values()) p.reject(new Error(e.message || "The closet engine stopped."));
    pending.clear();
  };
  return worker;
}

function b64(bytes: Uint8Array) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

// The native core answers with a tag byte: 0 text, 1 bytes, 2 JSON, 3 true, 4 false, 5 null.
async function nativeCore(op: string, args: unknown[]): Promise<any> {
  const wire = args.map((a) => (a instanceof Uint8Array ? { $b: b64(a) } : a instanceof ArrayBuffer ? { $b: b64(new Uint8Array(a)) } : a ?? null));
  const raw = new Uint8Array(await invoke<ArrayBuffer>("core", { op, args: wire }));
  const body = raw.subarray(1);
  switch (raw[0]) {
    case 0:
      return new TextDecoder().decode(body);
    case 1:
      return body.slice();
    case 2:
      return JSON.parse(new TextDecoder().decode(body));
    case 3:
      return true;
    case 4:
      return false;
    default:
      return null;
  }
}

export function core<T = any>(op: string, ...args: unknown[]): Promise<T> {
  if (native) return nativeCore(op, args);
  const id = next++;
  return new Promise<T>((resolve, reject) => {
    pending.set(id, { resolve, reject });
    get().postMessage({ id, op, args });
  });
}

/** Calls a method of the open closet. JSON results are parsed. */
export async function call<T = any>(method: string, a?: string, b?: string, c?: string, bytes?: Uint8Array): Promise<T> {
  const r = await core<any>("call", method, a, b, c, bytes);
  if (typeof r === "string") {
    try {
      return JSON.parse(r);
    } catch {
      return r as T;
    }
  }
  return r;
}
