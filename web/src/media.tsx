// Photos come from the encrypted closet as bytes and are shown through object URLs.
import { useEffect, useState } from "react";
import { call } from "./core/client";
import { cutoutId } from "./processing";
import { view } from "./bytes";

const cache = new Map<string, string>();

function remember(key: string, url: string) {
  cache.set(key, url);
  if (cache.size > 300) {
    const [first, old] = cache.entries().next().value as [string, string];
    cache.delete(first);
    URL.revokeObjectURL(old);
  }
}

/** An object URL for a photo, preferring its background-removed cut-out when wanted. */
export function usePhotoURL(photoId: string | undefined, itemId: string | undefined, preferCutout: boolean, version = "") {
  const key = `${photoId}|${preferCutout}|${version}`;
  const [url, setUrl] = useState(() => cache.get(key) || "");
  useEffect(() => {
    if (!photoId || !itemId) return;
    if (cache.has(key)) {
      setUrl(cache.get(key)!);
      return;
    }
    let live = true;
    (async () => {
      let id = photoId;
      if (preferCutout) {
        const cid = await cutoutId(photoId);
        const have: [string, string][] = await call("photosOf", itemId).catch(() => []);
        if (have.some(([p]) => p === cid)) id = cid;
      }
      const bytes: Uint8Array = await call("photo", id);
      const u = URL.createObjectURL(new Blob([view(bytes)], { type: "image/png" }));
      remember(key, u);
      if (live) setUrl(u);
    })().catch(() => {});
    return () => {
      live = false;
    };
  }, [key, itemId]);
  return url;
}

export function Photo({
  photoId,
  itemId,
  cutout = true,
  version,
  alt,
  loading,
}: {
  photoId: string;
  itemId: string;
  cutout?: boolean;
  version?: string;
  alt: string;
  loading?: "lazy" | "eager";
}) {
  const url = usePhotoURL(photoId, itemId, cutout, version);
  return url ? <img src={url} alt={alt} loading={loading} /> : <span className="photo-loading" role="img" aria-label={alt} />;
}
