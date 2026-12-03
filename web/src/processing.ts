// On-device photo processing: normalizes uploads, removes backgrounds with the u2netp model in
// onnxruntime-web, and estimates garment colors from the isolated foreground. Nothing leaves
// the device. Ported from the 0.1.0 Python worker (workers/images/process.py).
import { call, core } from "./core/client";
import { view } from "./bytes";

/** SHA-256 of the u2netp model the app accepts (same pin as 0.1.0). */
export const MODEL_SHA256 = "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8";
const MODEL_URL = "/models/u2netp.onnx";

let session: Promise<any | null> | null = null;

async function sha256Hex(bytes: ArrayBuffer) {
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(h, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Loads the model once, checking its checksum. `null` when unavailable. */
export function modelSession(): Promise<any | null> {
  session ??= (async () => {
    try {
      const res = await fetch(MODEL_URL);
      if (!res.ok) return null;
      const bytes = await res.arrayBuffer();
      if ((await sha256Hex(bytes)) !== MODEL_SHA256) {
        console.warn("The background-removal model doesn't match its pinned checksum; not using it.");
        return null;
      }
      const ort = await import("onnxruntime-web/wasm");
      ort.env.wasm.numThreads = 1;
      return await ort.InferenceSession.create(bytes, { executionProviders: ["wasm"] });
    } catch (e) {
      console.warn("Background removal is unavailable:", e);
      return null;
    }
  })();
  return session;
}

export async function backgroundRemovalAvailable() {
  try {
    const r = await fetch(MODEL_URL, { method: "HEAD" });
    return r.ok;
  } catch {
    return false;
  }
}

function canvas(w: number, h: number) {
  const c = new OffscreenCanvas(w, h);
  return { c, g: c.getContext("2d", { willReadFrequently: true })! };
}

/** Decodes an upload, limits it to 2048 px on its longest side and re-encodes it as PNG. That
 * also drops location and other metadata. */
export async function normalize(file: Blob): Promise<Uint8Array> {
  if (file.size > 12 * 1024 * 1024) throw new Error("Choose photos up to 12 MB each.");
  const bitmap = await createImageBitmap(file, { imageOrientation: "from-image" }).catch(() => {
    throw new Error("That file isn't a JPEG, PNG or WebP image this browser can read.");
  });
  const scale = Math.min(1, 2048 / Math.max(bitmap.width, bitmap.height));
  const w = Math.max(1, Math.round(bitmap.width * scale)),
    h = Math.max(1, Math.round(bitmap.height * scale));
  const { c, g } = canvas(w, h);
  g.drawImage(bitmap, 0, 0, w, h);
  bitmap.close();
  return new Uint8Array(await (await c.convertToBlob({ type: "image/png" })).arrayBuffer());
}

/** Removes the background of a PNG. Returns the cut-out PNG (cropped to the garment). */
export async function removeBackground(png: Uint8Array): Promise<Uint8Array> {
  const s = await modelSession();
  if (!s) throw new Error("Background removal isn't available on this server.");
  const ort = await import("onnxruntime-web/wasm");
  const bitmap = await createImageBitmap(new Blob([view(png)], { type: "image/png" }));
  const scale = Math.min(1, 1600 / Math.max(bitmap.width, bitmap.height));
  const W = Math.round(bitmap.width * scale),
    H = Math.round(bitmap.height * scale);
  const full = canvas(W, H);
  full.g.drawImage(bitmap, 0, 0, W, H);
  const small = canvas(320, 320);
  small.g.drawImage(bitmap, 0, 0, 320, 320);
  bitmap.close();
  const px = small.g.getImageData(0, 0, 320, 320).data;
  let max = 1e-6;
  for (let i = 0; i < px.length; i += 4) max = Math.max(max, px[i], px[i + 1], px[i + 2]);
  const mean = [0.485, 0.456, 0.406],
    std = [0.229, 0.224, 0.225];
  const input = new Float32Array(3 * 320 * 320);
  for (let i = 0; i < 320 * 320; i++)
    for (let ch = 0; ch < 3; ch++) input[ch * 320 * 320 + i] = (px[i * 4 + ch] / max - mean[ch]) / std[ch];
  const out = await s.run({ [s.inputNames[0]]: new ort.Tensor("float32", input, [1, 3, 320, 320]) });
  const pred = out[s.outputNames[0]].data as Float32Array;
  let lo = Infinity,
    hi = -Infinity;
  for (let i = 0; i < 320 * 320; i++) {
    lo = Math.min(lo, pred[i]);
    hi = Math.max(hi, pred[i]);
  }
  if (hi - lo < 1e-6) throw new Error("No usable foreground was found in this photo.");
  const mask = canvas(320, 320);
  const m = mask.g.createImageData(320, 320);
  for (let i = 0; i < 320 * 320; i++) {
    const v = Math.round(Math.min(1, Math.max(0, (pred[i] - lo) / (hi - lo))) * 255);
    m.data[i * 4] = m.data[i * 4 + 1] = m.data[i * 4 + 2] = 255;
    m.data[i * 4 + 3] = v;
  }
  mask.g.putImageData(m, 0, 0);
  // Scale the mask to the photo and keep only the masked pixels.
  full.g.globalCompositeOperation = "destination-in";
  full.g.imageSmoothingQuality = "high";
  full.g.drawImage(mask.c, 0, 0, W, H);
  const img = full.g.getImageData(0, 0, W, H).data;
  let x0 = W,
    y0 = H,
    x1 = -1,
    y1 = -1;
  for (let y = 0; y < H; y++)
    for (let x = 0; x < W; x++)
      if (img[(y * W + x) * 4 + 3] > 8) {
        x0 = Math.min(x0, x);
        y0 = Math.min(y0, y);
        x1 = Math.max(x1, x);
        y1 = Math.max(y1, y);
      }
  if (x1 < 0) throw new Error("No foreground was found in this photo.");
  const crop = canvas(x1 - x0 + 1, y1 - y0 + 1);
  crop.g.drawImage(full.c, x0, y0, x1 - x0 + 1, y1 - y0 + 1, 0, 0, x1 - x0 + 1, y1 - y0 + 1);
  return new Uint8Array(await (await crop.c.convertToBlob({ type: "image/png" })).arrayBuffer());
}

/** Estimates primary and secondary colors from an isolated (transparent-background) PNG. */
export async function paletteOf(cutout: Uint8Array): Promise<{ primary: { hex: string }; secondary: { hex: string } | null }> {
  const bitmap = await createImageBitmap(new Blob([view(cutout)], { type: "image/png" }));
  const scale = Math.min(1, 160 / Math.max(bitmap.width, bitmap.height));
  const w = Math.max(3, Math.round(bitmap.width * scale)),
    h = Math.max(3, Math.round(bitmap.height * scale));
  const { g } = canvas(w, h);
  g.drawImage(bitmap, 0, 0, w, h);
  bitmap.close();
  const data = new Uint8Array(g.getImageData(0, 0, w, h).data.buffer);
  return core("palette", data, w, h);
}

/** A stable ID for an original photo's cut-out, so devices agree on it. */
export async function cutoutId(originalId: string) {
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(originalId + ":cutout")));
  h[6] = (h[6] & 0x0f) | 0x40;
  h[8] = (h[8] & 0x3f) | 0x80;
  const x = Array.from(h.slice(0, 16), (b) => b.toString(16).padStart(2, "0")).join("");
  return `${x.slice(0, 8)}-${x.slice(8, 12)}-${x.slice(12, 16)}-${x.slice(16, 20)}-${x.slice(20, 32)}`;
}

export type Job = {
  id: string;
  itemId: string;
  photoId: string;
  state: "queued" | "running" | "succeeded" | "failed";
  message?: string;
  suggestions?: { colors: string[] };
  updatedAt: string;
  paletteOnly?: boolean;
};

const jobs = new Map<string, Job>();
let queue: Promise<void> = Promise.resolve();

export function jobsFor(itemId: string) {
  return [...jobs.values()].filter((j) => j.itemId === itemId).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

export function job(id: string) {
  return jobs.get(id);
}

/** Queues background removal (and color estimation) for a photo. One job runs at a time. */
export function enqueue(itemId: string, photoId: string, paletteOnly = false): Job {
  const j: Job = { id: crypto.randomUUID(), itemId, photoId, state: "queued", updatedAt: new Date().toISOString(), paletteOnly };
  jobs.set(j.id, j);
  const touch = (patch: Partial<Job>) => Object.assign(j, patch, { updatedAt: new Date().toISOString() });
  queue = queue.then(async () => {
    touch({ state: "running" });
    try {
      const cid = await cutoutId(photoId);
      const existing: [string, string][] = await call("photosOf", itemId);
      let cut: Uint8Array;
      if (existing.some(([id]) => id === cid)) cut = await call("photo", cid);
      else {
        cut = await removeBackground(await call("photo", photoId));
        await call("putPhotoWithId", cid, itemId, "cutout", cut);
      }
      const p = await paletteOf(cut);
      touch({ state: "succeeded", suggestions: { colors: [p.primary.hex, ...(p.secondary ? [p.secondary.hex] : [])] } });
    } catch (e) {
      touch({ state: "failed", message: (e as Error).message + " The original photo is kept." });
    }
  });
  return j;
}
