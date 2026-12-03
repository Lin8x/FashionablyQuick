// The app's data layer. Screens call `api(path, options)` exactly as they called the 0.1.0
// server's REST API; this adapter answers from the local, encrypted closet in the core worker.
// Nothing here talks to a server: sync (src/sync.ts) is separate and optional.
import { call } from "./core/client";
import { enqueue, job, jobsFor, normalize, cutoutId, paletteOf, backgroundRemovalAvailable } from "./processing";
import { searchIdeas } from "./ideas-search";
import { lock } from "./session";

export function setCSRF(_: string) {
  // Kept for the 0.1.0 screens; local calls need no CSRF token.
}

class ApiError extends Error {}
const fail = (message: string): never => {
  throw new ApiError(message);
};

const REVISION = 1; // Local edits are applied in order; revisions only matter to sync, which merges fields.

const withRevision = <T extends object>(v: T) => ({ ...v, revision: REVISION, readOnly: false });

async function items(): Promise<any[]> {
  return call("items");
}

async function itemById(id: string) {
  const all = await items();
  return all.find((i) => i.id === id) || fail("That item no longer exists.");
}

async function saveItem(item: any) {
  const { revision, readOnly, ownerId, ownerName, photoVersion, createdAt, updatedAt, ...rest } = item;
  void revision, readOnly, ownerId, ownerName, photoVersion, createdAt, updatedAt;
  return withRevision(await call("putItem", JSON.stringify(rest)));
}

function body(options: RequestInit): any {
  if (options.body === undefined || options.body instanceof FormData) return undefined;
  try {
    return JSON.parse(String(options.body));
  } catch {
    return String(options.body);
  }
}

const today = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

const appearanceKey = "fashionablyquick.appearance";
const defaultAppearance = { theme: "black", accents: {} as Record<string, string> };

const levelLabels: Record<string, string> = {
  "free-mix": "Free mix",
  relaxed: "Relaxed",
  balanced: "Balanced",
  coordinated: "Coordinated",
  "closely-matched": "Closely matched",
};

let deletionPreview: { token: string; ids: string[] } | null = null;
let restorePreview: { token: string; bytes: Uint8Array; passphrase?: string } | null = null;

/** Answers an API path as the 0.1.0 server did, from the local closet. */
export async function api(path: string, options: RequestInit = {}): Promise<any> {
  const method = (options.method || "GET").toUpperCase();
  const url = new URL(path, "http://local");
  const parts = url.pathname.split("/").filter(Boolean);
  const b = body(options);
  const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
  const route = `${method} /${parts.map((p) => (uuid.test(p) ? ":id" : p)).join("/")}`;

  switch (route) {
    case "GET /auth/session":
      return { data: { csrf: "" } };
    case "GET /auth/security":
      return { data: { role: "owner", username: localStorage.getItem("fashionablyquick.deviceName") || "This device", canManageOthers: false } };
    case "POST /auth/logout":
      await lock();
      return { data: { ok: true } };
    case "GET /appearance": {
      const personal = JSON.parse(localStorage.getItem(appearanceKey) || "null");
      return { data: { personal, default: defaultAppearance } };
    }
    case "PUT /appearance":
      localStorage.setItem(appearanceKey, JSON.stringify(b));
      return { data: b };
    case "GET /appearance/default":
      return { data: defaultAppearance };
    case "GET /system/status":
      return { data: { backgroundRemoval: await backgroundRemovalAvailable() } };

    case "GET /items":
      return { data: (await items()).map(withRevision), meta: { nextCursor: null } };
    case "POST /items": {
      const item = { ...b, id: crypto.randomUUID(), photos: [] };
      return { data: await saveItem(item) };
    }
    case "PATCH /items/:id": {
      const current = await itemById(parts[1]);
      return { data: await saveItem({ ...current, ...b, id: current.id, photos: current.photos }) };
    }
    case "POST /items/:id/photos": {
      const current = await itemById(parts[1]);
      const file = (options.body as FormData).get("photo") as File | null;
      if (!file) fail("Choose a photo.");
      if (current.photos.length >= 8) fail("Items can have up to eight photos.");
      const png = await normalize(file!);
      const id: string = await call("putPhoto", current.id, "original", undefined, png);
      const saved = await saveItem({ ...current, photos: [...current.photos, { id, mime: "image/png" }] });
      if (current.removeBackground !== false && (await backgroundRemovalAvailable())) enqueue(current.id, id);
      return { data: saved };
    }
    case "DELETE /items/:id/photos/:id": {
      const current = await itemById(parts[1]);
      return { data: await saveItem({ ...current, photos: current.photos.filter((p: any) => p.id !== parts[3]) }) };
    }
    case "GET /items/:id/jobs":
      return { data: jobsFor(parts[1]) };
    case "POST /items/:id/analysis": {
      const current = await itemById(parts[1]);
      if (!(await backgroundRemovalAvailable())) fail("Background removal isn't available on this server.");
      for (const p of current.photos) enqueue(current.id, p.id);
      return { data: { queued: current.photos.length } };
    }
    case "POST /items/:id/colors": {
      const current = await itemById(parts[1]);
      const photoId = b?.photoId || current.photos[0]?.id || fail("Add a photo first.");
      const cid = await cutoutId(photoId);
      const have: [string, string][] = await call("photosOf", current.id);
      if (have.some(([id]) => id === cid)) {
        const p = await paletteOf(await call("photo", cid));
        return { data: { state: "ready", primary: p.primary, secondary: p.secondary } };
      }
      if (!(await backgroundRemovalAvailable())) fail("Colors come from the isolated item, and background removal isn't available here.");
      return { data: { state: "queued", jobId: enqueue(current.id, photoId, true).id } };
    }
    case "GET /jobs/:id":
      return { data: job(parts[1]) || fail("That job is gone. Try again.") };
    case "GET /processing/versions": {
      const out: Record<string, string> = {};
      for (const i of await items()) out[i.id] = jobsFor(i.id).map((j) => j.updatedAt).join(",") || "1";
      return { data: out };
    }
    case "POST /items/deletion-preview": {
      const ids: string[] = b?.itemIds || [];
      const all = await items();
      const chosen = all.filter((i) => ids.includes(i.id));
      const outfits: any[] = (await call<any[]>("outfits")).filter((o) => o.itemIds.some((id: string) => ids.includes(id)));
      deletionPreview = { token: crypto.randomUUID(), ids: chosen.map((i) => i.id) };
      return {
        data: {
          token: deletionPreview.token,
          items: chosen.map((i) => ({ id: i.id, name: i.name })),
          photoCount: chosen.reduce((n, i) => n + i.photos.length, 0),
          outfits: outfits.map((o) => ({ id: o.id, name: o.name })),
          message:
            "Deleted items leave your closet on this device and, after syncing, on your other devices. Outfits keep a note of removed pieces. Backups made earlier still contain them.",
        },
      };
    }
    case "POST /items/delete": {
      if (!deletionPreview || b?.token !== deletionPreview.token || b?.confirmation !== "DELETE") fail("Review the deletion again.");
      const ids = deletionPreview!.ids;
      deletionPreview = null;
      const all = await items();
      for (const o of await call<any[]>("outfits")) {
        if (!o.itemIds.some((id: string) => ids.includes(id))) continue;
        const missing = [...(o.missingItems || []), ...o.itemIds.filter((id: string) => ids.includes(id)).map((id: string) => ({ id, name: all.find((i) => i.id === id)?.name || "Removed item" }))];
        await call("putOutfit", JSON.stringify({ ...o, itemIds: o.itemIds.filter((id: string) => !ids.includes(id)), missingItems: missing }));
      }
      for (const id of ids) await call("delete", "item", id);
      return { data: { deleted: ids.length, cleanupFailures: 0 } };
    }

    case "GET /outfits":
      return { data: (await call<any[]>("outfits")).map(withRevision) };
    case "POST /outfits":
      return { data: withRevision(await call("putOutfit", JSON.stringify({ ...b, id: crypto.randomUUID() }))) };
    case "PATCH /outfits/:id": {
      const current = (await call<any[]>("outfits")).find((o) => o.id === parts[1]) || fail("That outfit no longer exists.");
      return { data: withRevision(await call("putOutfit", JSON.stringify({ ...current, ...b, id: current.id }))) };
    }
    case "DELETE /outfits/:id":
      await call("delete", "outfit", parts[1]);
      return { data: { deleted: true } };

    case "GET /profile/measurements":
      return { data: withRevision(await call("profile")) };
    case "PATCH /profile/measurements":
      await call("putProfile", JSON.stringify({ unit: b.unit, measurements: b.measurements }));
      return { data: withRevision(await call("profile")) };
    case "DELETE /profile/measurements":
      await call("putProfile", JSON.stringify({ unit: "cm", measurements: {} }));
      return { data: withRevision(await call("profile")) };

    case "GET /generation/preferences":
      return { data: await call("preferences") };
    case "PUT /generation/preferences": {
      const { seed, lockedItemIds, excludedItemIds, ...prefs } = b || {};
      void seed, lockedItemIds, excludedItemIds;
      return { data: await call("putPreferences", JSON.stringify(prefs)) };
    }
    case "POST /outfit-generations": {
      let r: any;
      try {
        r = await call("generate", JSON.stringify(b), today());
      } catch (e) {
        throw new ApiError(String((e as Error).message).split("|").slice(1).join("|") || (e as Error).message);
      }
      const label = levelLabels[r.cohesionLevel] || "Balanced";
      return {
        data: {
          ...r,
          notice:
            r.notice === "noMatch"
              ? "No outfit generated: no match was found for all selected parameters. Lower Outfit cohesion, adjust your choices, or enable Allow closest match."
              : r.notice === "closestMatch"
                ? "This outfit did not meet all parameters; this is the closest available match."
                : null,
          cohesion: { ...r.cohesion, label, colorHarmony: r.colorHarmony },
          reasons: [
            "Uses only your available inventory.",
            `Outfit cohesion: ${label} (${r.cohesion.threshold}%).`,
            ...(r.clothingPieces ? [`Style connection ${r.cohesion.style}% · color harmony ${r.cohesion.color}% (styling estimates).`] : []),
            ...(r.search.bounded ? ["Search is bounded; another seed may find a different combination."] : []),
          ],
        },
      };
    }

    case "GET /wear-events":
      return { data: await call("wear") };
    case "POST /wear-events": {
      const all = await items();
      const chosen = (b.itemIds || []).map((id: string) => all.find((i) => i.id === id)).filter(Boolean);
      if (!chosen.length || !/^\d{4}-\d{2}-\d{2}$/.test(b.date || "")) fail("Provide a date and at least one item.");
      const event = { id: crypto.randomUUID(), date: b.date, items: chosen.map((i: any) => ({ id: i.id, name: i.name })) };
      await call("putWear", JSON.stringify(event));
      return { data: event };
    }

    case "POST /backups/preview": {
      const bytes = typeof options.body === "string" ? new TextEncoder().encode(options.body) : new Uint8Array(options.body as ArrayBuffer);
      const r = await call("restoreFrom", undefined, "preview", undefined, bytes);
      restorePreview = { token: crypto.randomUUID(), bytes };
      return {
        data: {
          token: restorePreview.token,
          items: r.items,
          outfits: r.outfits,
          conflicts: r.conflicts,
          mode: "merge",
          message: "Existing items and outfits are kept. Only missing records are added.",
        },
      };
    }
    case "POST /backups/apply": {
      if (!restorePreview || b?.token !== restorePreview.token) fail("Preview your backup again.");
      const r = await call("restoreFrom", restorePreview!.passphrase, "apply", undefined, restorePreview!.bytes);
      restorePreview = null;
      return { data: { imported: r.items + r.outfits + r.wear + Number(r.profile) + Number(r.preferences) } };
    }

    case "POST /ideas/search":
      return { data: await searchIdeas(b) };
  }
  throw new ApiError(`This screen asked for something the app doesn't do (${method} ${url.pathname}).`);
}
