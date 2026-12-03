import { test, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createApp } from "../apps/api/server.js";
const roots = [];
after(async () => {
  for (const root of roots) await rm(root, { recursive: true, force: true });
});
async function root() {
  const dir = await mkdtemp(join(tmpdir(), "fq-deployment-"));
  roots.push(dir);
  return dir;
}
const keys = [
  "DEPLOYMENT_MODE",
  "APP_ORIGIN",
  "ADMIN_PASSWORD",
  "ADMIN_USERNAME",
];
function environment() {
  const before = Object.fromEntries(keys.map((key) => [key, process.env[key]]));
  return () => {
    for (const key of keys)
      if (before[key] === undefined) delete process.env[key];
      else process.env[key] = before[key];
  };
}

test("private-web rejects noncanonical or insecure public origins before initializing storage", async () => {
  const restore = environment();
  try {
    process.env.DEPLOYMENT_MODE = "private-web";
    for (const origin of [
      "http://closet.example.com",
      "https://closet.example.com/",
      "https://closet.example.com/path",
      "https://user:pass@closet.example.com",
      "https://closet.example.com?query=1",
      "",
    ]) {
      process.env.APP_ORIGIN = origin;
      await assert.rejects(
        createApp({ dataDir: await root(), test: true }),
        /APP_ORIGIN/,
      );
    }
  } finally {
    restore();
  }
});

test("fresh servers require strong bootstrap credentials, set secure cookies and preserve existing accounts", async () => {
  const restore = environment();
  let app;
  try {
    process.env.DEPLOYMENT_MODE = "private-web";
    process.env.APP_ORIGIN = "https://closet.example.com";
    process.env.ADMIN_USERNAME = "serveradmin";
    const dataDir = await root();
    for (const password of ["", "fashion"]) {
      process.env.ADMIN_PASSWORD = password;
      await assert.rejects(createApp({ dataDir }), /ADMIN_PASSWORD/);
    }
    process.env.ADMIN_PASSWORD = "server bootstrap password";
    app = await createApp({ dataDir });
    let response = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      headers: { origin: process.env.APP_ORIGIN },
      payload: {
        username: "serveradmin",
        password: process.env.ADMIN_PASSWORD,
      },
    });
    assert.equal(response.statusCode, 200);
    assert.equal(response.cookies[0].secure, true);
    const original = app.store.accounts()[0].id;
    await app.close();
    app = null;
    process.env.ADMIN_PASSWORD = "";
    app = await createApp({ dataDir });
    assert.equal(app.store.accounts()[0].id, original);
    response = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      headers: { origin: process.env.APP_ORIGIN },
      payload: {
        username: "serveradmin",
        password: "server bootstrap password",
      },
    });
    assert.equal(response.statusCode, 200);
  } finally {
    if (app) await app.close();
    restore();
  }
});
