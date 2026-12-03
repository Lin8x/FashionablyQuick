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
  if (event.data?.type === "push-text") event.waitUntil(caches.open(RUNTIME).then((c) => c.put(PUSH_TEXT, new Response(JSON.stringify(event.data.text)))));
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

// Web Push. The relay sends empty pushes ("something arrived"), never content. If the app is open
// it syncs; otherwise one notification (in the person's language, stored when they turned
// notifications on) replaces the last.
const PUSH_TEXT = "/__push-text";
self.addEventListener("push", (event) => {
  event.waitUntil(
    (async () => {
      const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
      const visible = windows.filter((w) => w.visibilityState === "visible");
      for (const w of windows) w.postMessage({ type: "sync" });
      if (visible.length) return;
      const stored = await caches.open(RUNTIME).then((c) => c.match(PUSH_TEXT));
      const text = stored ? await stored.json() : { title: "FashionablyQuick", body: "Something new arrived for your closet." };
      await self.registration.showNotification(text.title, { body: text.body, tag: "fq-sync", icon: "/icon-192.png", badge: "/icon-192.png" });
    })(),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((ws) => (ws.length ? ws[0].focus() : self.clients.openWindow("/"))),
  );
});
