// Fetches the background-removal model into public/models/, checking its pinned SHA-256 (the same
// pin as 0.1.0). It isn't committed.
//
//   node scripts/prepare-assets.mjs            (from web/)
//   FQ_MODEL_CACHE=/path node scripts/...       reuse a downloaded copy
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const web = join(dirname(fileURLToPath(import.meta.url)), "..");
const MODEL_URL = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";
const MODEL_SHA256 = "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8";

const modelDst = join(web, "public/models/u2netp.onnx");
const sha = (b) => createHash("sha256").update(b).digest("hex");
mkdirSync(dirname(modelDst), { recursive: true });
if (existsSync(modelDst) && sha(readFileSync(modelDst)) === MODEL_SHA256) {
  console.log("✓ u2netp model (already here)");
} else {
  const cache = process.env.FQ_MODEL_CACHE;
  let bytes = cache && existsSync(cache) ? readFileSync(cache) : null;
  if (!bytes || sha(bytes) !== MODEL_SHA256) {
    if (process.env.FQ_SKIP_MODEL) {
      console.log("• skipping the background-removal model (FQ_SKIP_MODEL); the app will say removal is unavailable");
      process.exit(0);
    }
    const res = await fetch(MODEL_URL, { redirect: "follow", signal: AbortSignal.timeout(120_000) });
    if (!res.ok) throw new Error(`Downloading the model failed: ${res.status}`);
    bytes = Buffer.from(await res.arrayBuffer());
    if (bytes.length > 10_000_000) throw new Error("Unexpected model size");
  }
  if (sha(bytes) !== MODEL_SHA256) throw new Error("The model's checksum doesn't match the pinned value; refusing it.");
  writeFileSync(modelDst, bytes);
  if (cache) writeFileSync(cache, bytes);
  console.log("✓ u2netp model (checksum verified)");
}
