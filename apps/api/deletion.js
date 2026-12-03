import { randomBytes, createHash } from "node:crypto";
import { unlink } from "node:fs/promises";
import { join } from "node:path";
import { z } from "zod";
const hash = (value) => createHash("sha256").update(value).digest("hex");
const fail = (code, message, statusCode = 422) =>
  Object.assign(new Error(message), { code, statusCode });
export function registerDeletion(app, store, processor, root) {
  let deleting = false;
  app.addHook("preHandler", async (req) => {
    if (
      deleting &&
      !["GET", "HEAD"].includes(req.method) &&
      /^\/api\/v1\/(items|outfits|outfit-generations|backups|wear-events)/.test(
        req.url,
      )
    )
      throw fail(
        "MAINTENANCE",
        "Clothing deletion is in progress. Retry shortly.",
        503,
      );
  });
  const selectionSchema = z.object({
    itemIds: z
      .array(z.string().uuid())
      .min(1)
      .max(1000)
      .refine((a) => new Set(a).size === a.length),
  });
  const state = (ids) => {
    const selected = ids.map((id) => store.get("item", id));
    if (selected.some((i) => i?.readOnly))
      throw fail("FORBIDDEN", "Shared items cannot be deleted.", 403);
    if (selected.some((i) => !i))
      throw fail(
        "SELECTION_CHANGED",
        "An item no longer exists. Review your selection.",
        409,
      );
    const affected = store
      .rawAll("outfit")
      .filter((o) => o.itemIds.some((id) => ids.includes(id)));
    const fingerprint = hash(
      JSON.stringify({
        items: selected.map((i) => [i.id, i.revision]),
        outfits: affected.map((o) => [o.id, o.revision]),
      }),
    );
    return { selected, affected, fingerprint };
  };
  app.post("/api/v1/items/deletion-preview", async (req) => {
    const result = selectionSchema.safeParse(req.body);
    if (!result.success)
      throw fail("INVALID_SELECTION", "Select 1–1,000 distinct items.");
    const { itemIds } = result.data,
      { selected, affected, fingerprint } = state(itemIds),
      token = randomBytes(32).toString("hex");
    store.setting("deletionPreview", {
      tokenHash: hash(token),
      sessionHash: req.session.hash,
      expires: Date.now() + 5 * 60000,
      itemIds,
      fingerprint,
    });
    return {
      data: {
        token,
        items: selected.map((i) => ({ id: i.id, name: i.name })),
        outfits: affected
          .filter((o) => store.canRead("outfit", o))
          .map((o) => ({ id: o.id, name: o.name })),
        photoCount: new Set(selected.flatMap((i) => i.photos.map((p) => p.id)))
          .size,
        message:
          "Selected items and their unshared photos will be deleted. Affected outfits keep a missing-item note. Wear history, downloaded backups and existing recovery snapshots are retained.",
      },
    };
  });
  app.post("/api/v1/items/delete", async (req) => {
    const p = store.setting("deletionPreview");
    if (
      !p ||
      p.expires < Date.now() ||
      p.sessionHash !== req.session.hash ||
      typeof req.body?.token !== "string" ||
      hash(req.body.token) !== p.tokenHash
    )
      throw fail(
        "PREVIEW_EXPIRED",
        "Review your deletion selection again.",
        409,
      );
    if (req.body.confirmation !== "DELETE")
      throw fail("CONFIRMATION_REQUIRED", "Type DELETE to confirm.");
    const initial = state(p.itemIds);
    if (initial.fingerprint !== p.fingerprint)
      throw fail(
        "SELECTION_CHANGED",
        "Selected items or outfits changed. Review the deletion again.",
        409,
      );
    deleting = true;
    try {
      await processor.cancelItems(p.itemIds);
      const { selected, affected, fingerprint } = state(p.itemIds);
      if (fingerprint !== p.fingerprint)
        throw fail(
          "SELECTION_CHANGED",
          "Selected items or outfits changed. Review the deletion again.",
          409,
        );
      const removed = new Map(selected.map((i) => [i.id, i.name]));
      store.transaction(() => {
        for (const o of affected)
          store.scope.run({ user: null }, () =>
            store.put("outfit", o.id, {
              ...o,
              itemIds: o.itemIds.filter((id) => !removed.has(id)),
              missingItems: [
                ...(o.missingItems || []),
                ...o.itemIds
                  .filter((id) => removed.has(id))
                  .map((id) => ({ id, name: removed.get(id) })),
              ],
            }),
          );
        for (const i of selected) store.remove("item", i.id);
        for (const job of store.rawAll("job"))
          if (removed.has(job.itemId))
            store.scope.run({ user: null }, () => store.remove("job", job.id));
        store.db.prepare("DELETE FROM idempotency").run();
        store.setting("deletionPreview", null);
      });
      const retained = new Set(
        store.rawAll("item").flatMap((i) => i.photos.map((p) => p.id)),
      );
      let cleanupFailures = 0;
      for (const id of new Set(
        selected.flatMap((i) => i.photos.map((p) => p.id)),
      ))
        if (!retained.has(id))
          for (const suffix of [
            ".png",
            ".webp",
            ".cutout.png",
            ".cutout.webp",
            ".processing.png",
          ]) {
            try {
              await unlink(join(root, "media", id + suffix));
            } catch (e) {
              if (e.code !== "ENOENT") cleanupFailures++;
            }
          }
      return {
        data: {
          deleted: selected.length,
          affectedOutfits: affected.filter((o) => store.canRead("outfit", o))
            .length,
          cleanupFailures,
        },
      };
    } finally {
      deleting = false;
    }
  });
}
