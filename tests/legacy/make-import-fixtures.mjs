// Builds real 0.1.0 data for the importer tests in crates/fq-core, by running the 0.1.0 server
// (apps/api) in test mode: two accounts, items with colors, styles and a photo, an outfit, wear
// history, measurements and generation preferences. Writes:
//
//   crates/fq-core/tests/fixtures/legacy-volume/   closet.sqlite and media/, as in the Docker volume
//   crates/fq-core/tests/fixtures/v0-export.json   Settings > Data export (admin: all visible records)
//   crates/fq-core/tests/fixtures/v0-collection.json.gz   Settings > Backups download (own records)
//
// The 0.1.0 code is no longer on main. To regenerate, check out the frozen snapshot, copy this
// script in, install its dependencies and run it from that checkout's root:
//   git worktree add ../fq-legacy v0.1.0-legacy && cd ../fq-legacy && npm ci
//   node path/to/make-import-fixtures.mjs     (then copy crates/fq-core/tests/fixtures back)
import { mkdtemp, mkdir, rm, cp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import sharp from "sharp";
import { DatabaseSync } from "node:sqlite";
import { createApp } from "../../apps/api/server.js";

const out = "crates/fq-core/tests/fixtures";
const root = await mkdtemp(join(tmpdir(), "fq-fixture-"));
const app = await createApp({ dataDir: root, test: true });

async function session(res) {
  const cookie = res.cookies.find((c) => c.name === "fq_session");
  return { cookie: `${cookie.name}=${cookie.value}`, csrf: res.json().data.csrf };
}
const setup = await app.inject({ method: "POST", url: "/api/v1/setup/owner", payload: { username: "tester", password: "a secure password here" } });
if (setup.statusCode !== 200) throw new Error(setup.body);
const admin = await session(setup);
const call = (s) => async (method, path, payload, revision, extra = {}) => {
  const r = await app.inject({
    method,
    url: "/api/v1" + path,
    headers: { cookie: s.cookie, "x-csrf-token": s.csrf, ...(revision !== undefined ? { "if-match": String(revision) } : {}), ...extra },
    ...(payload !== undefined ? { payload } : {}),
  });
  if (r.statusCode >= 400) throw new Error(`${method} ${path}: ${r.statusCode} ${r.body}`);
  return r.headers["content-type"]?.includes("json") ? r.json() : r.rawPayload;
};
const a = call(admin);

const shirt = (await a("POST", "/items", { name: "Linen shirt", categoryId: "tops", color: "#f4f1ea", styles: ["Minimalist", "Classic"], tags: ["summer"], brand: "Acme", size: "M", fabric: "Linen" })).data;
const jeans = (await a("POST", "/items", { name: "Dark jeans", categoryId: "bottoms", color: "#1f2a44", styles: ["Casual"] })).data;
const shoes = (await a("POST", "/items", { name: "White sneakers", categoryId: "footwear", color: "#ffffff", status: "laundry" })).data;
await a("POST", "/items", { name: "Red lipstick", categoryId: "lips", color: "#b0102a", shade: "Ruby 04", finish: "satin", expiresOn: "2027-06-30" });
const image = await sharp({ create: { width: 24, height: 24, channels: 3, background: "#f4f1ea" } }).png().toBuffer();
const boundary = "fq-boundary";
const body = Buffer.concat([
  Buffer.from(`--${boundary}\r\nContent-Disposition: form-data; name="photo"; filename="shirt.png"\r\nContent-Type: image/png\r\n\r\n`),
  image,
  Buffer.from(`\r\n--${boundary}--\r\n`),
]);
await a("POST", `/items/${shirt.id}/photos`, body, shirt.revision, { "content-type": `multipart/form-data; boundary=${boundary}` });
await a("POST", "/outfits", { name: "Weekend", itemIds: [shirt.id, jeans.id, shoes.id], occasion: "Everyday", notes: "Roll the sleeves" });
await a("POST", "/wear-events", { date: "2026-11-20", itemIds: [shirt.id, jeans.id] });
await a("PATCH", "/profile/measurements", { unit: "cm", measurements: { waist: 81, height: 178 } }, 0);
await a("PUT", "/generation/preferences", { cohesion: 75, colorHarmony: "analogous", pieces: 4, layers: { top: 1, outerwear: 1, bottom: 1, onepiece: 0, footwear: 1, accessory: 0 } });

// A second account with its own closet.
await a("POST", "/users", { username: "friend", password: "another secure password", currentPassword: "a secure password here" });
const login = await app.inject({ method: "POST", url: "/api/v1/auth/login", payload: { username: "friend", password: "another secure password" } });
if (login.statusCode !== 200) throw new Error(login.body);
const f = call(await session(login));
await f("POST", "/items", { name: "Green scarf", categoryId: "accessories", color: "#2e7d32", styles: ["Bohemian"] });

const exported = await a("GET", "/backups/export");
const collection = await a("GET", "/backups/download");
await app.close();

// No credential material in the fixture, even for throwaway accounts: the importer must not
// need it, and the tests check none of it comes through.
const db = new DatabaseSync(join(root, "closet.sqlite"));
db.exec("DELETE FROM sessions; DELETE FROM idempotency;");
for (const row of db.prepare("SELECT id, value FROM accounts").all()) {
  const v = JSON.parse(row.value);
  for (const k of ["passwordHash", "salt", "totp", "recoveryCodes"]) if (k in v) v[k] = "redacted-for-fixture";
  db.prepare("UPDATE accounts SET value=? WHERE id=?").run(JSON.stringify(v), row.id);
}
db.exec("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;");
db.close();
await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });
await cp(root, join(out, "legacy-volume"), { recursive: true, filter: (p) => !p.includes("recovery") && !/-(wal|shm)$/.test(p) });
await writeFile(join(out, "v0-export.json"), JSON.stringify(exported, null, 1) + "\n");
await writeFile(join(out, "v0-collection.json.gz"), collection);
await rm(root, { recursive: true, force: true });
console.log("wrote", out);
