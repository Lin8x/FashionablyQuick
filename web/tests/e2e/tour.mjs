// Screenshots of every main screen with sample data, at desktop and phone sizes, in the default
// and light themes: for design review and the README.
//
//   node tests/e2e/tour.mjs [out-dir]     (from web/, after ./scripts/build.sh web and server)
//
// Uses the same server and Chrome as the end-to-end test. Writes PNGs to out-dir
// (tests/e2e/artifacts/tour by default).
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../../..");
const out = process.argv[2] || join(here, "artifacts/tour");
mkdirSync(out, { recursive: true });
const chrome = [process.env.CHROME_PATH, "/usr/bin/google-chrome", "/usr/bin/chromium", "/opt/pw-browsers/chromium"].find((p) => p && existsSync(p));
const server = [join(root, "target/release/fashionablyquick-server"), join(root, "target/debug/fashionablyquick-server")].find(existsSync);
const port = 4100 + Math.floor(Math.random() * 500);
const proc = spawn(server, [], {
  env: { ...process.env, DATA_DIR: mkdtempSync(join(tmpdir(), "fq-tour-")), PORT: String(port), WEB_DIR: join(here, "../../dist"), ADMIN_PASSWORD: "tour-password-123", RUST_LOG: "warn" },
  stdio: "ignore",
});
const origin = `http://127.0.0.1:${port}`;
for (let i = 0; i < 50; i++) {
  try {
    if ((await fetch(origin + "/readyz")).ok) break;
  } catch {}
  await new Promise((r) => setTimeout(r, 200));
}

const browser = await chromium.launch({ executablePath: chrome, headless: true, args: ["--no-sandbox"] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 })).newPage();
const shot = async (name, full = true) => {
  await page.waitForTimeout(700);
  await page.screenshot({ path: join(out, name + ".png"), fullPage: full });
};
const go = async (name) => {
  const tab = page.locator(".tabbar").getByRole("button", { name: new RegExp("^" + name) });
  if (await tab.isVisible()) await tab.click();
  else await page.locator(".sidebar").getByRole("button", { name: new RegExp("^" + name) }).first().click();
  await page.waitForTimeout(500);
};

try {
  await page.goto(origin);
  await shot("01-start");
  await page.getByRole("button", { name: "Start a new closet" }).click();
  await page.getByLabel("Name for this device").fill("Laptop");
  await page.getByRole("button", { name: "Create closet" }).click();
  await page.getByRole("heading", { name: "Closet", exact: true }).waitFor();
  const items = [
    ["White tee", "tops", "tee"],
    ["Dark jeans", "bottoms", "jeans"],
    ["White sneakers", "footwear", "sneakers"],
    ["Leather jacket", "outerwear", "jacket"],
    ["Pleated skirt", "skirts", "skirt"],
    ["Chelsea boots", "footwear", "boots"],
  ];
  for (const [name, category, photo] of items) {
    await page.getByRole("button", { name: "Add item" }).first().click();
    await page.getByLabel(/^Name/).fill(name);
    await page.getByRole("combobox", { name: /^Category/ }).selectOption(category);
    await page.locator('input[type="file"]').first().setInputFiles(join(here, "samples", photo + ".png"));
    if (photo === "tee") await shot("02-add-item", false);
    await page.getByRole("button", { name: "Add to my closet" }).click();
    await page.getByText(name).first().waitFor();
    await page.waitForTimeout(2500);
  }
  await page.waitForTimeout(6000);
  await shot("03-closet");
  await page.getByText("White tee").first().click();
  await page.waitForTimeout(1500);
  await shot("04-item", false);
  await page.keyboard.press("Escape");
  await go("Today");
  await page.getByRole("button", { name: /Generate|Regenerate/ }).first().click();
  await page.waitForTimeout(2000);
  await shot("05-today");
  await page.getByRole("button", { name: /Make it an outfit/ }).click();
  await page.waitForTimeout(1000);
  await page.getByLabel("Outfit name").fill("Weekend");
  await shot("06-outfit-editor", false);
  await page.getByRole("button", { name: /Save outfit/ }).click();
  await page.waitForTimeout(1000);
  await go("Outfits");
  await shot("07-outfits");
  await go("Inspiration");
  await shot("08-inspiration");
  await go("Settings");
  for (const tab of ["Sync & devices", "Backups", "Appearance"]) {
    await page.getByRole("tab", { name: tab }).click();
    await shot("09-settings-" + tab.replace(/\W+/g, "-").toLowerCase());
  }
  await page.setViewportSize({ width: 390, height: 844 });
  for (const name of ["Today", "Closet", "Outfits", "Settings"]) {
    await go(name);
    await shot("20-phone-" + name.toLowerCase(), false);
  }
  await page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
  await go("Today");
  await shot("21-phone-today-light", false);
  console.log("✓ tour in " + out);
} catch (e) {
  await page.screenshot({ path: join(out, "zz-error.png"), fullPage: true });
  throw e;
} finally {
  await browser.close();
  proc.kill();
}
