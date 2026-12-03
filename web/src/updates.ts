// The service worker: the app works offline and updates itself. A new version installs in the
// background and is offered as "Update ready"; it takes over only when the person reloads.
type Listener = (waiting: boolean) => void;
const listeners = new Set<Listener>();
let registration: ServiceWorkerRegistration | null = null;

export function onUpdate(f: Listener) {
  listeners.add(f);
  if (registration?.waiting) f(true);
  return () => {
    listeners.delete(f);
  };
}

function announce() {
  for (const f of listeners) f(!!registration?.waiting);
}

export async function registerServiceWorker() {
  if (!("serviceWorker" in navigator) || import.meta.env.DEV) return;
  registration = await navigator.serviceWorker.register("/sw.js", { scope: "/" });
  registration.addEventListener("updatefound", () => {
    registration?.installing?.addEventListener("statechange", announce);
  });
  announce();
  // Reload only when an update replaces a running version, not when the first one takes over.
  const hadController = !!navigator.serviceWorker.controller;
  let reloading = false;
  navigator.serviceWorker.addEventListener("controllerchange", () => {
    if (hadController && !reloading) {
      reloading = true;
      location.reload();
    }
  });
  setInterval(() => registration?.update().catch(() => {}), 60 * 60 * 1000);
}

/** Checks the server for a newer version now. */
export async function checkForUpdate(): Promise<boolean> {
  if (!registration) return false;
  await registration.update();
  await new Promise((r) => setTimeout(r, 1500));
  announce();
  return !!(registration.waiting || registration.installing);
}

/** Switches to the waiting version (the page reloads). */
export function applyUpdate() {
  registration?.waiting?.postMessage({ type: "skip-waiting" });
}
