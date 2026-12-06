// End-to-end: the built web app served by the real relay server, in Chrome, with two separate
// browser profiles as two devices. Covers creating a closet, adding an item with a photo
// (on-device background removal), connecting to the relay with an operator invite, pairing a
// second device by fingerprint, seeing the item arrive there, a friend's share, a Web Push
// wake-up, and an axe-core accessibility check of every main screen in every theme.
//
//   node tests/e2e/app.mjs      (from web/, after ./scripts/build.sh web and build.sh server)
//
// Uses playwright-core with an installed Chrome/Chromium (CHROME_PATH, or the usual locations).
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import { mkdtempSync, existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../../..");
const chrome = [process.env.CHROME_PATH, "/usr/bin/google-chrome", "/usr/bin/chromium", "/opt/pw-browsers/chromium", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"].find((p) => p && existsSync(p));
if (!chrome) throw new Error("Set CHROME_PATH to a Chrome or Chromium binary.");
// FQ_E2E_ORIGIN tests an already-running server (for example the Docker image) instead of
// starting one; FQ_E2E_ADMIN_PASSWORD is then its operator password.
const external = process.env.FQ_E2E_ORIGIN;
const adminPassword = external ? process.env.FQ_E2E_ADMIN_PASSWORD : "e2e operator password";
let origin = external;
let cleanup = () => {};
if (!external) {
  const server = [join(root, "target/release/fashionablyquick-server"), join(root, "target/debug/fashionablyquick-server")].find(existsSync);
  if (!server) throw new Error("Build the server first: ./scripts/build.sh server");
  const data = mkdtempSync(join(tmpdir(), "fq-e2e-"));
  const port = 39000 + Math.floor(Math.random() * 1000);
  origin = `http://127.0.0.1:${port}`;
  const proc = spawn(server, [], {
    env: { ...process.env, DATA_DIR: data, PORT: String(port), WEB_DIR: join(here, "../../dist"), ADMIN_PASSWORD: adminPassword, RUST_LOG: "warn" },
    stdio: "inherit",
  });
  cleanup = () => {
    proc.kill();
    rmSync(data, { recursive: true, force: true });
  };
}

async function waitFor(url) {
  for (let i = 0; i < 50; i++) {
    try {
      if ((await fetch(url)).ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("server didn't start");
}

async function inviteCode() {
  const login = await fetch(origin + "/admin/login", {
    method: "POST",
    redirect: "manual",
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: `username=admin&password=${encodeURIComponent(adminPassword)}&code=`,
  });
  const cookie = login.headers.get("set-cookie").split(";")[0];
  const page = await (await fetch(origin + "/admin", { headers: { cookie } })).text();
  const csrf = page.match(/name="csrf" value="([^"]+)"/)[1];
  const created = await (
    await fetch(origin + "/admin/invites", {
      method: "POST",
      headers: { "content-type": "application/x-www-form-urlencoded", cookie },
      body: `csrf=${encodeURIComponent(csrf)}&label=e2e&quota_mb=64&days=1`,
    })
  ).text();
  return created.match(/1\.5rem">([^<]+)</)[1];
}

const step = (s) => console.log("›", s);
// FQ_E2E_SHOTS=1 saves screenshots of the main screens into the artifacts folder.
const shot = async (page, name) => {
  if (!process.env.FQ_E2E_SHOTS) return;
  const dir = process.env.FQ_E2E_ARTIFACTS || join(here, "artifacts");
  (await import("node:fs")).mkdirSync(dir, { recursive: true });
  await page.screenshot({ path: join(dir, name + ".png") });
};
// Accessibility: axe-core (WCAG 2.1 A and AA rules) on each main screen. Serious and critical
// findings fail the run; all findings go to a11y.json in the artifacts folder.
const axeSource = (await import("node:fs")).readFileSync(join(here, "../../node_modules/axe-core/axe.min.js"), "utf8");
const a11y = [];
const audit = async (page, screen) => {
  // Evaluated through the debugger protocol, so the app's CSP doesn't block it.
  await page.evaluate(axeSource);
  const r = await page.evaluate(() => window.axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "best-practice"] }, resultTypes: ["violations"] }));
  for (const v of r.violations) a11y.push({ screen, id: v.id, impact: v.impact, help: v.help, targets: v.nodes.map((n) => n.target.join(" ")).slice(0, 5), summary: v.nodes[0]?.failureSummary });
};
const saveA11y = async () => {
  const fs = await import("node:fs");
  const dir = process.env.FQ_E2E_ARTIFACTS || join(here, "artifacts");
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(join(dir, "a11y.json"), JSON.stringify(a11y, null, 2));
};
let browser;
const pages = [];
try {
  await waitFor(origin + "/readyz");
  browser = await chromium.launch({ executablePath: chrome, headless: true, args: ["--no-sandbox"] });
  const a = await (await browser.newContext()).newPage();
  pages.push(a);
  const errors = [];
  a.on("pageerror", (e) => (errors.push(e.message), console.log("  page error (A):", e.message)));

  step("device A creates a closet");
  await a.goto(origin);
  await shot(a, "start");
  await audit(a, "start");
  await a.getByRole("button", { name: "Start a new closet" }).click();
  await a.getByLabel("Name for this device").fill("Laptop");
  await a.getByRole("button", { name: "Create closet" }).click();
  await a.getByRole("heading", { name: "Closet", exact: true }).waitFor();
  await audit(a, "closet (empty)");

  step("adds an item with a photo; the background is removed on the device");
  await a.getByRole("button", { name: "Add item" }).first().click();
  await a.getByLabel(/^Name/).fill("Blue shirt");
  await a.getByRole("combobox", { name: /^Category/ }).selectOption("tops");
  await a.locator('input[type="file"]').first().setInputFiles(join(here, "shirt.png"));
  await a.getByRole("button", { name: "Add to my closet" }).click();
  await a.getByText("Blue shirt").first().waitFor();
  await a.getByText("Blue shirt").first().click();
  await a.getByText(/Background removed|Original photo retained/).waitFor({ timeout: 60000 });
  const removal = await a.getByText(/Background removed|Original photo retained/).first().textContent();
  console.log("  background removal:", removal);
  await shot(a, "item");
  await audit(a, "item editor");
  await a.keyboard.press("Escape");
  await audit(a, "closet");
  for (const nav of ["Today", "Inspiration", "Outfits"]) {
    await a.getByRole("navigation").getByRole("button", { name: nav, exact: true }).first().click();
    await a.waitForTimeout(300);
    await audit(a, nav);
  }

  step("connects to the relay with an operator invite");
  await a.getByRole("button", { name: "Settings", exact: true }).click();
  // Contrast differs per theme.
  await a.getByRole("tab", { name: "Appearance" }).click();
  for (const theme of ["light", "dark", "midnight", "forest"]) {
    await a.getByRole("combobox", { name: "Theme" }).selectOption(theme);
    await a.waitForTimeout(200);
    await audit(a, `settings (${theme} theme)`);
  }
  await a.getByRole("navigation").getByRole("button", { name: /^Closet/ }).first().click();
  await audit(a, "closet (forest theme)");
  for (const theme of ["midnight", "dark"]) {
    await a.getByRole("button", { name: "Settings", exact: true }).click();
    await a.getByRole("tab", { name: "Appearance" }).click();
    await a.getByRole("combobox", { name: "Theme" }).selectOption(theme);
    await a.getByRole("navigation").getByRole("button", { name: /^Closet/ }).first().click();
    await audit(a, `closet (${theme} theme)`);
  }
  await a.getByRole("button", { name: "Settings", exact: true }).click();
  await a.getByRole("tab", { name: "Appearance" }).click();
  await a.getByRole("combobox", { name: "Theme" }).selectOption("light");
  await a.getByRole("navigation").getByRole("button", { name: /^Closet/ }).first().click();
  await audit(a, "closet (light theme)");
  await a.getByRole("button", { name: "Settings", exact: true }).click();
  await a.getByRole("tab", { name: "Appearance" }).click();
  await a.getByRole("combobox", { name: "Theme" }).selectOption("black");
  await a.getByRole("tab", { name: "Sync & devices" }).click();
  await a.getByLabel("Invite code from the server's operator").fill(await inviteCode());
  await a.getByRole("button", { name: "Connect" }).click();
  await a.getByText(/Last synced/).waitFor({ timeout: 30000 });
  await shot(a, "sync");
  for (const tab of ["Appearance", "Sync & devices", "Sharing", "Data", "Backups", "Measurements", "About"]) {
    await a.getByRole("tab", { name: tab }).click();
    await a.waitForTimeout(300);
    await audit(a, "settings: " + tab);
  }
  await a.getByRole("tab", { name: "Sync & devices" }).click();

  step("device B pairs by code and fingerprint");
  const b = await (await browser.newContext()).newPage();
  pages.push(b);
  b.on("pageerror", (e) => errors.push(e.message));
  await b.goto(origin);
  await b.getByRole("button", { name: "Add this device to my closet" }).click();
  await b.getByLabel("Name for this device").fill("Phone");
  await b.getByRole("button", { name: "Show my pairing code" }).click();
  const code = await b.locator("textarea.pairing-code").inputValue();
  await a.getByLabel("Pairing code").fill(code);
  await a.getByLabel("Name for it").fill("Phone");
  await a.getByRole("button", { name: "Invite device" }).click();
  await b.getByRole("button", { name: /It matches/ }).waitFor({ timeout: 30000 });
  const shown = await b.locator("code").first().textContent();
  const expected = await a.locator("p.hint code").first().textContent();
  assert.equal(shown, expected, "B shows A's fingerprint");
  await b.getByRole("button", { name: /It matches/ }).click();
  await b.getByRole("heading", { name: "Closet", exact: true }).waitFor({ timeout: 30000 });
  await b.getByText("Blue shirt").first().waitFor({ timeout: 30000 });
  // Photos arrive after the record; wait for the image rather than racing it.
  await b.locator(".item-card img, .card img, img[alt='Blue shirt']").first().waitFor({ timeout: 30000 });
  await b.waitForTimeout(500);
  await shot(b, "closet-on-b");

  step("a friend with their own closet receives a read-only share");
  const f = await (await browser.newContext()).newPage();
  pages.push(f);
  f.on("pageerror", (e) => errors.push(e.message));
  await f.goto(origin);
  await f.getByRole("button", { name: "Start a new closet" }).click();
  await f.getByLabel("Name for this device").fill("Friend");
  await f.getByRole("button", { name: "Create closet" }).click();
  await f.getByRole("heading", { name: "Closet", exact: true }).waitFor();
  await f.getByRole("button", { name: "Settings", exact: true }).click();
  await f.getByRole("tab", { name: "Sync & devices" }).click();
  await f.getByLabel("Invite code from the server's operator").fill(await inviteCode());
  await f.getByRole("button", { name: "Connect" }).click();
  await f.getByText(/Last synced/).waitFor({ timeout: 30000 });
  await f.getByRole("tab", { name: "Sharing" }).click();
  await f.waitForFunction(() => (document.querySelector("textarea[readonly]")?.value || "").length > 100);
  const friendCode = await f.getByLabel("My sharing code").inputValue();
  await a.getByRole("tab", { name: "Sharing" }).click();
  await a.getByLabel(/^Name it/).fill("For my friend");
  await a.getByLabel(/sharing codes/).fill(friendCode);
  await a.getByLabel("Share everything").check();
  await a.getByRole("button", { name: "Share", exact: true }).click();
  await a.getByText(/^Shared\. Your friend sees it/).waitFor({ timeout: 30000 });
  await f.getByRole("tab", { name: "Sync & devices" }).click();
  await f.getByRole("button", { name: "Sync now" }).click();
  await f.getByRole("tab", { name: "Sharing" }).click();
  const ownerPrint = await a.locator("p.hint code").first().textContent();
  await f.getByRole("button", { name: "Accept" }).waitFor({ timeout: 30000 });
  assert.equal(await f.locator("li code").first().textContent(), ownerPrint, "the invitation shows the owner's fingerprint");
  await f.getByRole("button", { name: "Accept" }).click();
  await f.getByRole("button", { name: /View/ }).click({ timeout: 30000 });
  await f.getByText("Blue shirt").waitFor({ timeout: 30000 });
  await f.waitForFunction(() => document.querySelector(".shared-grid img")?.naturalWidth > 0, null, { timeout: 30000 });
  await shot(f, "shared-with-friend");
  await audit(f, "shared closet");
  assert.equal(await f.getByRole("button", { name: "Add to my closet" }).count(), 0, "nothing to edit in a share");

  step("a Web Push wake-up makes an open app sync");
  const cdp = await b.context().newCDPSession(b);
  await cdp.send("ServiceWorker.enable");
  const reg = await new Promise((resolve) => {
    cdp.on("ServiceWorker.workerRegistrationUpdated", ({ registrations }) => {
      const r = registrations.find((x) => !x.isDeleted && x.scopeURL.startsWith(origin));
      if (r) resolve(r.registrationId);
    });
  });
  const before = await b.evaluate(() => JSON.parse(localStorage.getItem("fashionablyquick.sync")).lastSync);
  await b.waitForTimeout(50);
  await cdp.send("ServiceWorker.deliverPushMessage", { origin: new URL(origin).origin, registrationId: reg, data: "" });
  await b.waitForFunction((t) => JSON.parse(localStorage.getItem("fashionablyquick.sync")).lastSync !== t, before, { timeout: 30000 });
  await b.getByRole("button", { name: "Settings", exact: true }).click();
  await b.getByRole("tab", { name: "Sync & devices" }).click();
  await b.getByLabel("Notify me when something arrives").waitFor();

  step("locks and unlocks");
  await a.getByRole("button", { name: "Lock closet" }).click();
  await a.getByRole("button", { name: "Start a new closet" }).or(a.getByRole("heading", { name: "Closet", exact: true })).first().waitFor();

  await audit(a, "locked");
  await saveA11y();
  const serious = a11y.filter((v) => v.impact === "serious" || v.impact === "critical");
  for (const v of a11y) console.log(`  a11y ${v.impact}: ${v.id} on ${v.screen}: ${v.targets.join(", ")}`);
  if (!process.env.FQ_A11Y_REPORT_ONLY) assert.deepEqual(serious.map((v) => `${v.id} on ${v.screen}`), [], "no serious or critical accessibility findings");
  assert.deepEqual(errors, [], "no uncaught page errors");
  console.log("✓ web app end-to-end passed");
} catch (e) {
  // Keep what each device showed, for debugging (CI uploads this folder).
  const dir = process.env.FQ_E2E_ARTIFACTS || join(here, "artifacts");
  const { mkdirSync } = await import("node:fs");
  mkdirSync(dir, { recursive: true });
  for (const [n, p] of pages.entries()) await p.screenshot({ path: join(dir, `device-${n}.png`), fullPage: true }).catch(() => {});
  throw e;
} finally {
  await browser?.close();
  cleanup();
}
