// The open closet for this browser tab.
import { core } from "./core/client";
import { CLOSET, masterKey, newMasterKey, savedCloset } from "./core/keys";

type Listener = (open: boolean) => void;
const listeners = new Set<Listener>();
let open = false;

export function onSessionChange(f: Listener) {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
}

function set(v: boolean) {
  open = v;
  for (const f of listeners) f(v);
}

export const isOpen = () => open;

export async function hasCloset() {
  return !!(await savedCloset());
}

export async function needsPassphrase() {
  return !!(await savedCloset())?.passphrase;
}

/** Creates a new, empty closet on this device. */
export async function createCloset(deviceName: string, passphrase?: string) {
  const master = await newMasterKey(deviceName, passphrase);
  await core("create", CLOSET, master, deviceName);
  localStorage.setItem("fashionablyquick.deviceName", deviceName);
  set(true);
}

/** Opens the closet saved on this device. */
export async function unlock(passphrase?: string) {
  const master = await masterKey(passphrase);
  await core("open", CLOSET, master);
  set(true);
}

/** Closes the closet; the key stays saved (and passphrase-locked closets ask again). */
export async function lock() {
  await core("close");
  set(false);
}
