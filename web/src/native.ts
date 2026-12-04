// The native apps' own services: how this copy was installed, update checks and notifications.
// Only used inside the Tauri apps (see core/client.ts `native`).
import { invoke } from "@tauri-apps/api/core";
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import { native } from "./core/client";
import { t } from "./i18n";

export type Install = { kind: string; selfUpdate: boolean; command: string | null; version: string; handOff: string | null };
export type Available = { version: string; prerelease: boolean; url: string; notes: string };
export type UpdatePrefs = { channel: "stable" | "beta"; auto: "notify" | "off"; last?: string; seen?: string };

const PREFS = "fashionablyquick.updates";
export const updatePrefs = (): UpdatePrefs => ({ channel: "stable", auto: "notify", ...JSON.parse(localStorage.getItem(PREFS) || "{}") });
export const saveUpdatePrefs = (p: Partial<UpdatePrefs>) => localStorage.setItem(PREFS, JSON.stringify({ ...updatePrefs(), ...p }));

export const installInfo = () => invoke<Install>("install_info");
export const releaseFingerprint = () => invoke<string>("release_fingerprint");

export async function checkNative(): Promise<Available | null> {
  const found = await invoke<Available | null>("update_check", { beta: updatePrefs().channel === "beta" });
  saveUpdatePrefs({ last: new Date().toISOString() });
  return found;
}

export const openApp = (pkg: string) => invoke("open_app", { package: pkg });
export const installNative = (version: string) => invoke<string>("update_install", { version });

export async function notify(title: string, body: string) {
  let ok = await isPermissionGranted();
  if (!ok) ok = (await requestPermission()) === "granted";
  if (ok) sendNotification({ title, body });
}

const DAY = 864e5;
let timer: ReturnType<typeof setTimeout> | null = null;
/** Checks once a day at a random time (so release day doesn't hit GitHub at once) and notifies
 * about each new version once. Never installs by itself. */
export function startUpdateChecks() {
  if (!native || timer) return;
  const schedule = () => {
    const p = updatePrefs();
    if (p.auto === "off") return;
    const since = p.last ? Date.now() - Date.parse(p.last) : DAY;
    const wait = Math.max(0, DAY - since) + Math.random() * 2 * 3600e3;
    timer = setTimeout(async () => {
      timer = null;
      try {
        const found = await checkNative();
        if (found && updatePrefs().seen !== found.version) {
          saveUpdatePrefs({ seen: found.version });
          await notify(t("native-update-available-title"), t("native-update-available-body", { version: found.version }));
        }
      } catch {
        // Offline or rate limited: try again tomorrow.
      }
      schedule();
    }, wait);
  };
  schedule();
}
