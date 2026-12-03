// FashionablyQuick service worker: offline app shell, background updates.
// The build replaces the precache list and build ID (see vite.config.ts).
const BUILD = "__BUILD__";
const PRECACHE = "__PRECACHE__";
const CACHE = "fq-app-" + BUILD;
const RUNTIME = "fq-assets";

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(CACHE).then((c) => c.addAll(Array.isArray(PRECACHE) ? PRECACHE : ["/"])));
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k.startsWith("fq-app-") && k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()),
  );
});

self.addEventListener("message", (event) => {
  if (event.data?.type === "skip-waiting") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET" || url.origin !== location.origin) return;
  // Never cache the sync API, the operator page or the migration page.
  if (url.pathname.startsWith("/v1/") || url.pathname.startsWith("/admin") || url.pathname.startsWith("/migrate") || url.pathname === "/version.json") return;
  if (event.request.mode === "navigate") {
    event.respondWith(caches.match("/", { cacheName: CACHE }).then((r) => r || fetch(event.request)));
    return;
  }
  // The large model and inference runtime are cached on first use.
  if (url.pathname.startsWith("/models/") || /^\/assets\/ort[.-]/.test(url.pathname)) {
    event.respondWith(
      caches.open(RUNTIME).then(async (c) => (await c.match(event.request)) || fetch(event.request).then((r) => (r.ok && c.put(event.request, r.clone()), r))),
    );
    return;
  }
  event.respondWith(caches.match(event.request).then((r) => r || fetch(event.request)));
});
