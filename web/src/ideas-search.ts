// Inspiration search, run in the browser only after an explicit Explore tap. Ported from the
// 0.1.0 server (apps/api/ideas.js): fixed provider endpoints, bounded responses, cleaned results
// with source, creator and license kept. Only the typed query and filters are sent: never
// inventory, photos, measurements or account details.

export const ideaCategories = ["outfit", "tops", "bottoms", "dresses", "outerwear", "footwear", "accessories", "cosmetics"] as const;

const names: Record<string, string> = {
  outfit: "outfit",
  tops: "shirt",
  bottoms: "pants shorts skirt",
  dresses: "dress",
  outerwear: "jacket coat",
  footwear: "shoes",
  accessories: "fashion accessories",
  cosmetics: "makeup cosmetics",
};

/** The query text sent to the provider (same order as 0.1.0 and the Rust core). */
export function ideaQuery(input: IdeaInput) {
  return [names[input.category || "outfit"], ...(input.tags || []), input.keywords, input.style, input.occasion, input.color].filter(Boolean).join(" ");
}

export type IdeaInput = {
  tags?: string[];
  keywords?: string;
  style?: string;
  occasion?: string;
  color?: string;
  category?: string;
  provider?: string;
  page?: number;
  onlineConsent?: boolean;
};

export function safeExternalURL(value: unknown): string | null {
  try {
    const url = new URL(String(value));
    if (
      url.protocol !== "https:" ||
      url.username ||
      url.password ||
      url.port ||
      !url.hostname.includes(".") ||
      url.hostname.endsWith(".local") ||
      url.hostname.endsWith(".localhost") ||
      /^[\d.]+$/.test(url.hostname) ||
      url.hostname.includes(":")
    )
      return null;
    return url.href;
  } catch {
    return null;
  }
}

const text = (v: unknown, fallback: string) => (typeof v === "string" && v.trim() ? v.trim().slice(0, 300) : fallback);

function cleanOpenverse(item: any) {
  if (!item || item.mature !== false || typeof item.id !== "string" || !/^[\da-f-]{36}$/i.test(item.id)) return null;
  const thumbnail = safeExternalURL(item.thumbnail);
  if (!thumbnail || new URL(thumbnail).origin !== "https://api.openverse.org" || new URL(thumbnail).pathname !== `/v1/images/${item.id}/thumb/`) return null;
  const sourceURL = safeExternalURL(item.foreign_landing_url),
    licenseURL = safeExternalURL(item.license_url);
  if (!sourceURL || !licenseURL) return null;
  return {
    id: item.id,
    title: text(item.title, "Untitled image"),
    thumbnail,
    sourceURL,
    creator: text(item.creator, "Unknown creator"),
    creatorURL: safeExternalURL(item.creator_url),
    license: text(item.license, "License").toUpperCase(),
    licenseURL,
  };
}

function cleanCommons(page: any) {
  const image = page?.imageinfo?.[0];
  if (!image || !["image/jpeg", "image/png", "image/webp", "image/gif"].includes(image.mime)) return null;
  const thumbnail = safeExternalURL(image.thumburl),
    sourceURL = safeExternalURL(image.descriptionurl);
  const metadata = image.extmetadata || {};
  const licenseURL = safeExternalURL(metadata.LicenseUrl?.value);
  if (
    !thumbnail ||
    !["thumb.wikimedia.org", "upload.wikimedia.org"].includes(new URL(thumbnail).hostname) ||
    !new URL(thumbnail).pathname.startsWith("/wikipedia/commons/") ||
    !sourceURL ||
    new URL(sourceURL).hostname !== "commons.wikimedia.org" ||
    !licenseURL
  )
    return null;
  // MediaWiki returns metadata as HTML. Render text only, never HTML.
  const plain = (value: unknown, fallback: string) =>
    typeof value === "string"
      ? value
          .replace(/<[^>]*>/g, " ")
          .replace(/&amp;/g, "&")
          .replace(/&quot;/g, '"')
          .replace(/&#39;/g, "'")
          .replace(/&lt;/g, "<")
          .replace(/&gt;/g, ">")
          .replace(/\s+/g, " ")
          .trim()
          .replace(/Unknown author(?:\s+Unknown author)+/gi, "Unknown author")
          .slice(0, 300) || fallback
      : fallback;
  return {
    id: "commons:" + page.pageid,
    title: plain(page.title, "Untitled image").replace(/^File:/, ""),
    thumbnail,
    sourceURL,
    creator: plain(metadata.Artist?.value, "Unknown creator"),
    creatorURL: null,
    license: plain(metadata.LicenseShortName?.value, "License"),
    licenseURL,
  };
}

async function boundedJSON(response: Response) {
  if (Number(response.headers.get("content-length")) > 512 * 1024) {
    await response.body?.cancel();
    throw new Error("Response too large");
  }
  const reader = response.body!.getReader();
  const chunks: Uint8Array[] = [];
  let bytes = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      bytes += value.byteLength;
      if (bytes > 512 * 1024) throw new Error("Response too large");
      chunks.push(value);
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
  const all = new Uint8Array(bytes);
  let o = 0;
  for (const c of chunks) {
    all.set(c, o);
    o += c.byteLength;
  }
  return JSON.parse(new TextDecoder().decode(all));
}

const recent: number[] = [];
let active = 0;

export class SearchError extends Error {}

export async function searchIdeas(raw: IdeaInput) {
  if (raw.onlineConsent !== true) throw new SearchError("Tap Explore to search online.");
  const tags = [...new Set((raw.tags || []).map((t) => t.trim().toLowerCase()).filter(Boolean))];
  if (tags.length > 10 || tags.some((t) => t.length > 40)) throw new SearchError("Choose up to 10 tags (up to 40 characters each). Tags are optional.");
  const category = ideaCategories.includes((raw.category || "outfit") as any) ? raw.category || "outfit" : "outfit";
  const page = Math.min(20, Math.max(1, Math.floor(raw.page || 1)));
  const query = [names[category], ...tags, raw.keywords?.trim().slice(0, 80), raw.style?.trim().slice(0, 40), raw.occasion?.trim().slice(0, 40), raw.color?.trim().slice(0, 30)]
    .filter(Boolean)
    .join(" ");
  if (query.length > 200) throw new SearchError("Search is too long. Use fewer or shorter tags and filters (200 characters total).");
  const now = Date.now();
  while (recent.length && recent[0] < now - 60000) recent.shift();
  if (recent.length >= 10) throw new SearchError("Too many image searches. Wait a minute and try again.");
  if (active >= 2) throw new SearchError("Image search is busy. Try again shortly.");
  recent.push(now);
  active++;
  const commons = raw.provider !== "openverse";
  const url = new URL(commons ? "https://commons.wikimedia.org/w/api.php" : "https://api.openverse.org/v1/images/");
  url.search = new URLSearchParams(
    commons
      ? {
          action: "query",
          generator: "search",
          gsrsearch: query,
          gsrnamespace: "6",
          gsrlimit: "12",
          gsroffset: String((page - 1) * 12),
          prop: "imageinfo",
          iiprop: "url|mime|extmetadata",
          iiurlwidth: "400",
          iiextmetadatafilter: "Artist|LicenseShortName|LicenseUrl",
          format: "json",
          origin: "*",
        }
      : { q: query, page: String(page), page_size: "12", mature: "false" },
  ).toString();
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(25000), redirect: "error", credentials: "omit", referrerPolicy: "no-referrer", headers: { Accept: "application/json" } });
    if (response.status === 429) throw new SearchError("The image provider is busy or rate limited. Try later or open an external search.");
    if (!response.ok) throw new Error("Provider unavailable");
    const body = await boundedJSON(response);
    if (body.error || (!commons && !Array.isArray(body.results))) throw new Error("Invalid response");
    const results = commons
      ? Object.values<any>(body.query?.pages || {})
          .sort((a, b) => (a.index || 0) - (b.index || 0))
          .slice(0, 12)
          .map(cleanCommons)
          .filter(Boolean)
      : body.results.slice(0, 12).map(cleanOpenverse).filter(Boolean);
    return {
      query,
      page,
      hasMore: page < 20 && (commons ? !!body.continue?.gsroffset : page < (Number(body.page_count) || 1)),
      results,
      provider: commons ? "Wikimedia Commons" : "Openverse",
    };
  } catch (error) {
    if (error instanceof SearchError) throw error;
    throw new SearchError("Image search is unavailable or timed out. Retry or use the external search links.");
  } finally {
    active--;
  }
}
