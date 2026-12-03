import { extractPalette } from "./palette.js";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { rename, unlink } from "node:fs/promises";
import sharp from "sharp";
export function processing(store, root, { disabled = false } = {}) {
  const model = process.env.IMAGE_MODEL || join(root, "models", "u2netp.onnx");
  let activeItemId = null;
  let child = null,
    active = false,
    closed = false;
  const available = () => !disabled && existsSync(model);
  // A killed subprocess leaves a durable job; restart safely queues it again.
  for (const j of store
    .all("job")
    .filter(
      (j) =>
        j.state === "running" ||
        (j.state === "failed" && (j.attempts || 0) < 3),
    ))
    store.put("job", j.id, { ...j, state: "queued" });
  async function tick() {
    if (active || closed || !available()) return;
    const job = store.all("job").find((j) => j.state === "queued");
    if (!job) return;
    job.attempts = (job.attempts || 0) + 1;
    active = true;
    activeItemId = job.itemId;
    store.put("job", job.id, { ...job, state: "running" });
    const temporary = join(root, "media", job.photoId + ".processing.png");
    try {
      const item = store.get("item", job.itemId);
      if (
        (item?.removeBackground === false && !job.paletteOnly) ||
        !item?.photos.some((p) => p.id === job.photoId)
      )
        throw new Error("Photo no longer exists");
      const output = await new Promise((resolveResult, reject) => {
        let stdout = "";
        child = spawn(
          process.env.IMAGE_PYTHON || "python3",
          [
            resolve("workers/images/process.py"),
            join(root, "media", job.photoId + ".png"),
            temporary,
            model,
          ],
          {
            stdio: ["ignore", "pipe", "ignore"],
            env: {
              ...process.env,
              OMP_NUM_THREADS: "1",
              OPENBLAS_NUM_THREADS: "1",
            },
          },
        );
        const timeout = setTimeout(() => {
          child?.kill("SIGKILL");
          reject(new Error("Processing timed out"));
        }, 120000);
        child.stdout.on("data", (b) => {
          stdout += b;
          if (stdout.length > 4096) {
            child?.kill("SIGKILL");
            reject(new Error("Invalid worker response"));
          }
        });
        child.on("error", (e) => {
          clearTimeout(timeout);
          reject(e);
        });
        child.on("close", (code) => {
          clearTimeout(timeout);
          code === 0
            ? resolveResult(stdout)
            : reject(new Error("Background removal could not complete"));
        });
      });
      if (closed) throw new Error("Closing");
      const suggestions = JSON.parse(String(output));
      if (
        (store.get("item", job.itemId)?.removeBackground === false &&
          !job.paletteOnly) ||
        !store.get("item", job.itemId)?.photos.some((p) => p.id === job.photoId)
      )
        throw new Error("Photo no longer exists");
      await rename(temporary, join(root, "media", job.photoId + ".cutout.png"));
      const palette = await extractPalette(
        join(root, "media", job.photoId + ".cutout.png"),
      );
      suggestions.colors = [
        palette.primary.hex,
        ...(palette.secondary ? [palette.secondary.hex] : []),
      ];
      suggestions.palette = palette;
      await sharp(join(root, "media", job.photoId + ".cutout.png"))
        .resize({ width: 600, height: 600, fit: "inside" })
        .webp({ quality: 82 })
        .toFile(join(root, "media", job.photoId + ".cutout.webp"));
      if (store.get("job", job.id))
        store.put("job", job.id, { ...job, state: "succeeded", suggestions });
    } catch {
      if (!closed && store.get("job", job.id))
        store.put("job", job.id, {
          ...job,
          state: job.attempts < 3 ? "queued" : "failed",
          message:
            "Processing failed or timed out. Your original photo is safe. Check model/Python installation, then retry.",
        });
      await unlink(temporary).catch(() => {});
    } finally {
      child = null;
      active = false;
      activeItemId = null;
    }
  }
  // Existing eligible photos are backfilled when a model becomes available.
  const scheduleMissing = () => {
    if (!available()) return;
    const jobs = store.rawAll("job");
    for (const item of store.rawAll("item"))
      if (item.removeBackground !== false)
        for (const photo of item.photos)
          if (
            !existsSync(join(root, "media", photo.id + ".cutout.png")) &&
            !jobs.some(
              (j) =>
                j.photoId === photo.id &&
                ["queued", "running", "failed"].includes(j.state),
            )
          )
            store.put("job", randomUUID(), {
              ownerId: item.ownerId,
              itemId: item.id,
              photoId: photo.id,
              state: "queued",
            });
  };
  scheduleMissing();
  const timer = disabled
    ? null
    : setInterval(() => {
        scheduleMissing();
        tick().catch(() => {});
      }, 1000);
  timer?.unref();
  return {
    available,
    cancelItems: async (ids) => {
      if (
        child &&
        ids.includes(activeItemId) &&
        child.exitCode === null &&
        child.signalCode === null
      ) {
        const stopped = once(child, "close");
        child.kill("SIGKILL");
        await stopped;
      }
      while (active && ids.includes(activeItemId))
        await new Promise((r) => setTimeout(r, 20));
    },
    enqueue: (itemId, photoId, options = {}) => {
      const item = store.get("item", itemId);
      return store.scope.run({ user: null }, () =>
        store.put("job", randomUUID(), {
          ownerId: item.ownerId,
          itemId,
          photoId,
          paletteOnly: !!options.paletteOnly,
          state: "queued",
        }),
      );
    },
    close: () => {
      closed = true;
      if (timer) clearInterval(timer);
      child?.kill("SIGKILL");
    },
  };
}
