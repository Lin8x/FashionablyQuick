import { ideaSearchSchema, ideaQuery } from "../../packages/contracts/ideas.js";
const fail = (code, message, statusCode) =>
  Object.assign(new Error(message), { code, statusCode });
export function safeExternalURL(value) {
  try {
    const url = new URL(value);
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
export function cleanIdeaResult(item) {
  if (
    !item ||
    item.mature !== false ||
    typeof item.id !== "string" ||
    !/^[\da-f-]{36}$/i.test(item.id)
  )
    return null;
  const thumbnail = safeExternalURL(item.thumbnail);
  if (
    !thumbnail ||
    new URL(thumbnail).origin !== "https://api.openverse.org" ||
    new URL(thumbnail).pathname !== `/v1/images/${item.id}/thumb/`
  )
    return null;
  const sourceURL = safeExternalURL(item.foreign_landing_url),
    licenseURL = safeExternalURL(item.license_url);
  if (!sourceURL || !licenseURL) return null;
  const text = (value, fallback) =>
    typeof value === "string" && value.trim()
      ? value.trim().slice(0, 300)
      : fallback;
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
export function cleanCommonsResult(page) {
  const image = page?.imageinfo?.[0];
  if (
    !image ||
    !["image/jpeg", "image/png", "image/webp", "image/gif"].includes(image.mime)
  )
    return null;
  const thumbnail = safeExternalURL(image.thumburl),
    sourceURL = safeExternalURL(image.descriptionurl);
  const metadata = image.extmetadata || {};
  const licenseURL = safeExternalURL(metadata.LicenseUrl?.value);
  if (
    !thumbnail ||
    !["thumb.wikimedia.org", "upload.wikimedia.org"].includes(
      new URL(thumbnail).hostname,
    ) ||
    !new URL(thumbnail).pathname.startsWith("/wikipedia/commons/") ||
    !sourceURL ||
    new URL(sourceURL).hostname !== "commons.wikimedia.org" ||
    !licenseURL
  )
    return null;
  // Metadata is returned as HTML by MediaWiki. Render text only, never HTML.
  const plain = (value, fallback) =>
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
async function boundedJSON(response) {
  if (Number(response.headers.get("content-length")) > 512 * 1024) {
    await response.body?.cancel();
    throw new Error("Response too large");
  }
  const reader = response.body.getReader();
  let bytes = 0,
    chunks = [];
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      bytes += value.byteLength;
      if (bytes > 512 * 1024) throw new Error("Response too large");
      chunks.push(Buffer.from(value));
    }
    return JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } finally {
    await reader.cancel().catch(() => {});
  }
}
export function registerIdeas(
  app,
  store,
  { fetchImages = globalThis.fetch } = {},
) {
  const requests = new Map();
  let active = 0;
  app.post("/api/v1/ideas/search", async (req) => {
    const parsed = ideaSearchSchema.safeParse(req.body);
    if (!parsed.success)
      throw fail(
        "VALIDATION_ERROR",
        "Choose up to 10 tags (up to 40 characters each), valid filters, and allow online search. Tags are optional.",
        422,
      );
    const input = parsed.data,
      query = ideaQuery(input);
    if (query.length > 200)
      throw fail(
        "VALIDATION_ERROR",
        "Search is too long. Use fewer or shorter tags and filters (200 characters total).",
        422,
      );
    const now = Date.now();
    for (const [key, value] of requests)
      if (value.until <= now) requests.delete(key);
    const id = store.principal().id,
      usage = requests.get(id) || { count: 0, until: now + 60000 };
    if (usage.count >= 10)
      throw fail(
        "SEARCH_RATE_LIMIT",
        "Too many image searches. Wait a minute and try again.",
        429,
      );
    if (active >= 2)
      throw fail(
        "SEARCH_BUSY",
        "Image search is busy. Try again shortly.",
        503,
      );
    usage.count++;
    requests.set(id, usage);
    active++;
    const commons = input.provider === "wikimedia";
    const url = new URL(
      commons
        ? "https://commons.wikimedia.org/w/api.php"
        : "https://api.openverse.org/v1/images/",
    );
    url.search = new URLSearchParams(
      commons
        ? {
            action: "query",
            generator: "search",
            gsrsearch: query,
            gsrnamespace: "6",
            gsrlimit: "12",
            gsroffset: String((input.page - 1) * 12),
            prop: "imageinfo",
            iiprop: "url|mime|extmetadata",
            iiurlwidth: "400",
            iiextmetadatafilter: "Artist|LicenseShortName|LicenseUrl",
            format: "json",
          }
        : {
            q: query,
            page: String(input.page),
            page_size: "12",
            mature: "false",
          },
    ).toString();
    try {
      const response = await fetchImages(url, {
        signal: AbortSignal.timeout(25000),
        redirect: "error",
        headers: {
          Accept: "application/json",
          "User-Agent": "FashionablyQuick/0.1 (outfit inspiration)",
        },
      });
      if (response.status === 429)
        throw fail(
          "PROVIDER_RATE_LIMIT",
          "The image provider is busy or rate limited. Try later or open an external search.",
          503,
        );
      if (!response.ok) throw new Error("Provider unavailable");
      const body = await boundedJSON(response);
      if (body.error || (!commons && !Array.isArray(body.results)))
        throw new Error("Invalid response");
      const results = commons
        ? Object.values(body.query?.pages || {})
            .sort((a, b) => (a.index || 0) - (b.index || 0))
            .slice(0, 12)
            .map(cleanCommonsResult)
            .filter(Boolean)
        : body.results.slice(0, 12).map(cleanIdeaResult).filter(Boolean);
      return {
        data: {
          query,
          page: input.page,
          hasMore:
            input.page < 20 &&
            (commons
              ? !!body.continue?.gsroffset
              : input.page < (Number(body.page_count) || 1)),
          results,
          provider: commons ? "Wikimedia Commons" : "Openverse",
        },
      };
    } catch (error) {
      if (error.statusCode) throw error;
      throw fail(
        "SEARCH_UNAVAILABLE",
        "Image search is unavailable or timed out. Retry or use the external search links.",
        503,
      );
    } finally {
      active--;
    }
  });
}
