// The page's side of the core worker: promises over postMessage.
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

export function core<T = any>(op: string, ...args: unknown[]): Promise<T> {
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
