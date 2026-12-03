import { test, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import sharp from "sharp";
import { createApp } from "../apps/api/server.js";
import { generate, itemSchema } from "../packages/contracts/domain.js";
const roots = [];
after(async () => {
  for (const d of roots) await rm(d, { recursive: true, force: true });
});
async function setup(options = {}) {
  const root = await mkdtemp(join(tmpdir(), "fq-test-"));
  roots.push(root);
  const app = await createApp({ dataDir: root, test: true, ...options });
  const response = await app.inject({
    method: "POST",
    url: "/api/v1/setup/owner",
    payload: { username: "tester", password: "a secure password here" },
  });
  assert.equal(response.statusCode, 200);
  const cookie = response.cookies[0].name + "=" + response.cookies[0].value,
    csrf = response.json().data.csrf;
  const call = async (method, path, body, revision, extra = {}) =>
    app.inject({
      method,
      url: "/api/v1" + path,
      headers: {
        cookie,
        "x-csrf-token": csrf,
        ...(revision !== undefined ? { "if-match": String(revision) } : {}),
        ...extra,
      },
      ...(body !== undefined
        ? {
            payload: /^\/users\/[^/]+\/password-reset$/.test(path)
              ? {
                  ...body,
                  currentPassword:
                    body.currentPassword || "a secure password here",
                }
              : body,
          }
        : {}),
    });
  return { app, call, root, cookie, csrf };
}
test("owner setup, authentication, CSRF and cross-origin rejection", async () => {
  const { app, call } = await setup();
  try {
    assert.equal((await app.inject("/api/v1/items")).statusCode, 401);
    assert.equal(
      (
        await app.inject({
          method: "POST",
          url: "/api/v1/setup/owner",
          payload: { password: "another password" },
        })
      ).statusCode,
      409,
    );
    assert.equal(
      (
        await call("POST", "/items", { name: "Test" }, undefined, {
          "x-csrf-token": "wrong",
        })
      ).statusCode,
      403,
    );
    assert.equal(
      (
        await call("POST", "/items", { name: "Test" }, undefined, {
          origin: "https://evil.test",
        })
      ).statusCode,
      403,
    );
  } finally {
    await app.close();
  }
});
test("manual item validation, revisions, idempotency and persistence", async () => {
  const { app, call, root } = await setup();
  let id;
  try {
    assert.equal(
      (await call("POST", "/items", { name: "  " })).statusCode,
      422,
    );
    const body = { name: "Favorite shirt", categoryId: "tops" },
      a = await call("POST", "/items", body, undefined, {
        "idempotency-key": "same",
      }),
      b = await call("POST", "/items", body, undefined, {
        "idempotency-key": "same",
      });
    assert.equal(a.json().data.id, b.json().data.id);
    assert.equal(
      (
        await call("POST", "/items", { name: "Different" }, undefined, {
          "idempotency-key": "same",
        })
      ).statusCode,
      409,
    );
    id = a.json().data.id;
    assert.equal(
      (await call("PATCH", "/items/" + id, { name: "Edited" })).statusCode,
      428,
    );
    assert.equal(
      (await call("PATCH", "/items/" + id, { name: "Edited" }, 1)).statusCode,
      200,
    );
    assert.equal(
      (await call("PATCH", "/items/" + id, { name: "Stale" }, 1)).statusCode,
      412,
    );
  } finally {
    await app.close();
  }
  const again = await createApp({ dataDir: root, test: true });
  assert.equal(again.store.get("item", id).name, "Edited");
  await again.close();
});
test("generation handles partial wardrobes, locks, unavailable items and reproducibility", () => {
  const make = (id, categoryId, status = "active") => ({
    ...itemSchema.parse({ name: id, categoryId, status }),
    id,
  });
  const items = [
      make("top", "tops"),
      make("bottom", "bottoms"),
      make("shoe", "footwear"),
      make("laundry", "tops", "laundry"),
    ],
    input = {
      seed: "same",
      style: "Any style",
      occasion: "Everyday",
      lockedItemIds: [],
      excludedItemIds: [],
      includeCosmetics: true,
    };
  assert.deepEqual(generate(items, input), generate(items, input));
  const g = generate(items, input);
  assert.equal(g.status, "complete");
  assert.ok(!g.itemIds.includes("laundry"));
  assert.equal(generate([], input).status, "noMatch");
  assert.equal(generate([items[0]], input).status, "noMatch");
  assert.equal(
    generate([items[0]], { ...input, allowPartial: true }).status,
    "partial",
  );
  assert.throws(() =>
    generate(items, { ...input, lockedItemIds: ["laundry"] }),
  );
  assert.throws(() =>
    generate(items, {
      ...input,
      lockedItemIds: ["top"],
      excludedItemIds: ["top"],
    }),
  );
});
test("photo upload validates content and includes media in a portable restore", async () => {
  const { app, call } = await setup();
  const other = await setup();
  try {
    let item = (await call("POST", "/items", { name: "With photo" })).json()
      .data;
    const image = await sharp({
      create: { width: 20, height: 20, channels: 3, background: "#ef3344" },
    })
      .png()
      .toBuffer();
    const boundary = "fq-boundary",
      body = Buffer.concat([
        Buffer.from(
          `--${boundary}\r\nContent-Disposition: form-data; name="photo"; filename="test.png"\r\nContent-Type: image/png\r\n\r\n`,
        ),
        image,
        Buffer.from(`\r\n--${boundary}--\r\n`),
      ]);
    const uploaded = await call(
      "POST",
      "/items/" + item.id + "/photos",
      body,
      item.revision,
      { "content-type": `multipart/form-data; boundary=${boundary}` },
    );
    assert.equal(uploaded.statusCode, 200, uploaded.body);
    item = uploaded.json().data;
    assert.equal(item.photos.length, 1);
    assert.equal(
      (await call("GET", "/media/" + item.photos[0].id)).statusCode,
      200,
    );
    const backup = (await call("GET", "/backups/export")).json();
    const preview = await other.call("POST", "/backups/preview", backup);
    assert.equal(preview.statusCode, 200, preview.body);
    assert.equal((await other.call("GET", "/items")).json().data.length, 0);
    const applied = await other.call("POST", "/backups/apply", {
      token: preview.json().data.token,
    });
    assert.equal(applied.statusCode, 200, applied.body);
    assert.equal(
      (await other.call("GET", "/items")).json().data[0].name,
      item.name,
    );
    assert.equal(
      (await other.call("GET", "/media/" + item.photos[0].id)).statusCode,
      200,
    );
    backup.media[item.photos[0].id].sha256 = "tampered";
    assert.equal(
      (await other.call("POST", "/backups/preview", backup)).statusCode,
      422,
    );
  } finally {
    await app.close();
    await other.app.close();
  }
});
test("profile fields are optional and comparisons do not block outfits", async () => {
  const { app, call } = await setup();
  try {
    assert.equal(
      (await call("POST", "/outfits", { name: "My look", itemIds: [] }))
        .statusCode,
      201,
    );
    assert.equal(
      (
        await call(
          "PATCH",
          "/profile/measurements",
          { unit: "cm", measurements: { height: 1700 } },
          0,
        )
      ).statusCode,
      200,
    );
    assert.equal(
      (
        await call(
          "PATCH",
          "/profile/measurements",
          { unit: "cm", measurements: { height: -1 } },
          1,
        )
      ).statusCode,
      422,
    );
    assert.equal(
      (await call("DELETE", "/profile/measurements", undefined, 1)).statusCode,
      200,
    );
  } finally {
    await app.close();
  }
});

test(
  "optional real local worker preserves user edits and creates a transparent derivative",
  { skip: !process.env.IMAGE_MODEL },
  async () => {
    const { app, call, root } = await setup();
    const { processing } = await import("../apps/api/processing.js");
    const { writeFile } = await import("node:fs/promises");
    const { randomUUID } = await import("node:crypto");
    const photoId = randomUUID();
    let processor;
    try {
      const item = (
        await call("POST", "/items", {
          name: "Synthetic shirt",
          color: "#123456",
        })
      ).json().data;
      await sharp("tests/fixtures/shirt.svg")
        .png()
        .toFile(join(root, "media", photoId + ".png"));
      app.store.put("item", item.id, {
        ...item,
        photos: [{ id: photoId, mime: "image/png" }],
      });
      processor = processing(app.store, root);
      assert.equal(processor.available(), true);
      const job = app.store.rawAll("job").find((j) => j.itemId === item.id);
      assert.ok(job, "existing photo automatically queued");
      const edited = app.store.get("item", item.id);
      app.store.put("item", item.id, {
        ...edited,
        name: "User correction",
        color: "#abcdef",
      });
      let state;
      const deadline = Date.now() + 30000;
      while (Date.now() < deadline) {
        state = app.store.get("job", job.id);
        if (["succeeded", "failed"].includes(state.state)) break;
        await new Promise((r) => setTimeout(r, 100));
      }
      assert.equal(state.state, "succeeded", JSON.stringify(state));
      assert.equal(app.store.get("item", item.id).color, "#abcdef");
      assert.equal(app.store.get("item", item.id).name, "User correction");
      const stats = await sharp(
        join(root, "media", photoId + ".cutout.png"),
      ).stats();
      assert.equal(stats.channels.length, 4);
      assert.equal(stats.channels[3].min, 0);
      assert.ok(state.suggestions.colors.length > 0);
    } finally {
      processor?.close();
      await app.close();
    }
  },
);

test("invalid archive paths, record IDs and scope-free media access are rejected", async () => {
  const { app, call } = await setup();
  try {
    assert.equal(
      (await app.inject("/api/v1/media/12345678-0000-0000-0000-123456789012"))
        .statusCode,
      401,
    );
    const backup = (await call("GET", "/backups/export")).json();
    backup.media["../../escape"] = { data: "", sha256: "" };
    assert.equal(
      (await call("POST", "/backups/preview", backup)).statusCode,
      422,
    );
    const b = (await call("GET", "/backups/export")).json();
    b.records.wear = [{ id: "not-an-id", items: [], date: "2026-11-16" }];
    assert.equal((await call("POST", "/backups/preview", b)).statusCode, 422);
    assert.equal(
      (await call("POST", "/backups/apply", { token: "fake" })).statusCode,
      409,
    );
    assert.equal(
      (await call("POST", "/wear-events", { date: "2026-02-30", itemIds: [] }))
        .statusCode,
      422,
    );
  } finally {
    await app.close();
  }
});

test("username login, authenticator enrollment, replay protection and one-use recovery codes", async () => {
  const { app, call } = await setup();
  const { makeTotp } = await import("../apps/api/security.js");
  const login = (payload) =>
    app.inject({ method: "POST", url: "/api/v1/auth/login", payload });
  try {
    assert.equal(
      (await login({ username: "other", password: "a secure password here" }))
        .statusCode,
      401,
    );
    const started = await call("POST", "/auth/authenticator/setup", {
      password: "a secure password here",
    });
    assert.equal(started.statusCode, 200, started.body);
    const enrollment = started.json().data;
    assert.match(enrollment.qr, /^data:image\/png;base64,/);
    const otp = makeTotp(enrollment.secret, "tester");
    const enabled = await call("POST", "/auth/authenticator/confirm", {
      code: otp.generate(),
    });
    assert.equal(enabled.statusCode, 200, enabled.body);
    const codes = enabled.json().data.recoveryCodes;
    assert.equal(codes.length, 10);
    const exported = (await call("GET", "/backups/export")).body;
    assert.ok(!exported.includes(enrollment.secret));
    assert.ok(!exported.includes(codes[0]));
    assert.equal(
      (await login({ username: "tester", password: "a secure password here" }))
        .statusCode,
      401,
    );
    assert.equal(
      (
        await login({
          username: "tester",
          password: "a secure password here",
          code: otp.generate(),
        })
      ).statusCode,
      401,
      "enrollment code cannot be replayed",
    );
    const next = otp.generate({ timestamp: Date.now() + 30000 });
    assert.equal(
      (
        await login({
          username: "TESTER",
          password: "a secure password here",
          code: next,
        })
      ).statusCode,
      200,
    );
    assert.equal(
      (
        await login({
          username: "tester",
          password: "a secure password here",
          code: next,
        })
      ).statusCode,
      401,
    );
    // Recovery verification uses its own endpoint rate limit and consumes a single code.
    const changed = await call("PATCH", "/auth/username", {
      username: "new.name",
      password: "a secure password here",
      code: codes[0],
    });
    assert.equal(changed.statusCode, 200, changed.body);
    assert.equal(
      (await call("GET", "/auth/security")).json().data.recoveryCodesRemaining,
      9,
    );
    assert.equal(
      (
        await call("POST", "/auth/authenticator/disable", {
          password: "a secure password here",
          code: codes[0],
        })
      ).statusCode,
      401,
    );
    assert.equal(
      (
        await call("POST", "/auth/authenticator/disable", {
          password: "a secure password here",
          code: codes[1],
        })
      ).statusCode,
      200,
    );
    const owner = app.store.setting("owner");
    assert.equal(owner.username, "new.name");
    assert.equal(owner.totp, undefined);
  } finally {
    await app.close();
  }
});

test("legacy owner receives a username without losing existing credentials or inventory", async () => {
  const { app, root } = await setup();
  const owner = app.store.setting("owner");
  delete owner.username;
  app.store.db.prepare("DELETE FROM accounts").run();
  delete owner.id;
  delete owner.role;
  app.store.setting("owner", owner);
  await app.close();
  const migrated = await createApp({ dataDir: root, test: true });
  try {
    assert.equal(migrated.store.setting("owner").username, "owner");
    const response = await migrated.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "owner", password: "a secure password here" },
    });
    assert.equal(response.statusCode, 200);
  } finally {
    await migrated.close();
  }
});

test("deletion previews are explicit, reject stale changes, clean photos and preserve outfit/history notes", async () => {
  const { app, call, root } = await setup();
  const { randomUUID } = await import("node:crypto");
  const { writeFile, access } = await import("node:fs/promises");
  try {
    const item = (
        await call("POST", "/items", { name: "Delete this shirt" })
      ).json().data,
      keep = (await call("POST", "/items", { name: "Keep this item" })).json()
        .data;
    const photoId = randomUUID();
    app.store.put("item", item.id, {
      ...item,
      photos: [{ id: photoId, mime: "image/png" }],
    });
    await writeFile(
      join(root, "media", photoId + ".png"),
      await sharp({
        create: { width: 5, height: 5, channels: 3, background: "#fff" },
      })
        .png()
        .toBuffer(),
    );
    const outfit = (
      await call("POST", "/outfits", {
        name: "Saved look",
        itemIds: [item.id, keep.id],
      })
    ).json().data;
    await call("POST", "/wear-events", {
      date: "2026-11-16",
      itemIds: [item.id],
    });
    let preview = (
      await call("POST", "/items/deletion-preview", { itemIds: [item.id] })
    ).json().data;
    assert.equal(preview.outfits.length, 1);
    assert.equal(preview.photoCount, 1);
    assert.equal(app.store.all("item").length, 2);
    assert.equal(
      (
        await call("POST", "/items/delete", {
          token: preview.token,
          confirmation: "no",
        })
      ).statusCode,
      422,
    );
    const changed = app.store.get("item", item.id);
    await call(
      "PATCH",
      "/items/" + item.id,
      { name: "Edited after preview" },
      changed.revision,
    );
    assert.equal(
      (
        await call("POST", "/items/delete", {
          token: preview.token,
          confirmation: "DELETE",
        })
      ).statusCode,
      409,
    );
    preview = (
      await call("POST", "/items/deletion-preview", { itemIds: [item.id] })
    ).json().data;
    const deleted = await call("POST", "/items/delete", {
      token: preview.token,
      confirmation: "DELETE",
    });
    assert.equal(deleted.statusCode, 200, deleted.body);
    assert.equal(deleted.json().data.deleted, 1);
    assert.equal(app.store.get("item", item.id), null);
    assert.ok(app.store.get("item", keep.id));
    await assert.rejects(access(join(root, "media", photoId + ".png")));
    const look = app.store.get("outfit", outfit.id);
    assert.deepEqual(look.itemIds, [keep.id]);
    assert.equal(look.missingItems[0].name, "Edited after preview");
    assert.equal(app.store.all("wear")[0].items[0].name, "Delete this shirt");
    assert.equal(
      (
        await call("POST", "/items/delete", {
          token: preview.token,
          confirmation: "DELETE",
        })
      ).statusCode,
      409,
    );
    const backup = (await call("GET", "/backups/export")).json();
    assert.equal(
      (await call("POST", "/backups/preview", backup)).statusCode,
      200,
      "missing-item notes survive export validation",
    );
  } finally {
    await app.close();
  }
});

test("canceling authenticator enrollment invalidates the pending secret", async () => {
  const { app, call } = await setup();
  try {
    const started = await call("POST", "/auth/authenticator/setup", {
      password: "a secure password here",
    });
    assert.equal(started.statusCode, 200);
    assert.equal(
      (await call("DELETE", "/auth/authenticator/setup")).statusCode,
      200,
    );
    assert.equal(app.store.setting("totpEnrollment"), null);
    assert.equal(
      (await call("POST", "/auth/authenticator/confirm", { code: "123456" }))
        .statusCode,
      409,
    );
    assert.equal(
      (await call("GET", "/auth/security")).json().data.authenticatorEnabled,
      false,
    );
  } finally {
    await app.close();
  }
});

test("multi-user isolation, admin sharing, owner tags, profiles, revocation and resets", async () => {
  const { app, call } = await setup();
  async function user(username) {
    const c = await call("POST", "/users", {
      username,
      password: "user-password",
    });
    assert.equal(c.statusCode, 200, c.body);
    const login = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username, password: "user-password" },
    });
    assert.equal(login.statusCode, 200, login.body);
    const cookie = login.cookies[0].name + "=" + login.cookies[0].value,
      csrf = login.json().data.csrf;
    return {
      id: c.json().data.id,
      request: (method, path, payload, rev) =>
        app.inject({
          method,
          url: "/api/v1" + path,
          headers: {
            cookie,
            "x-csrf-token": csrf,
            ...(rev ? { "if-match": String(rev) } : {}),
          },
          ...(payload !== undefined ? { payload } : {}),
        }),
    };
  }
  try {
    const alice = await user("alice"),
      bob = await user("bob");
    const shirt = (
      await alice.request("POST", "/items", {
        name: "Alice shirt",
        categoryId: "tops",
      })
    ).json().data;
    assert.equal(shirt.ownerId, alice.id);
    assert.equal((await bob.request("GET", "/items")).json().data.length, 0);
    assert.equal(
      (await bob.request("GET", "/items/" + shirt.id)).statusCode,
      404,
    );
    assert.equal((await bob.request("GET", "/users")).statusCode, 403);
    assert.equal(
      (
        await bob.request("PUT", "/appearance/default", {
          theme: "light",
          accents: {},
        })
      ).statusCode,
      403,
    );
    const adminItems = (await call("GET", "/items")).json().data;
    assert.equal(adminItems[0].ownerName, "alice");
    assert.equal(
      (
        await call("PUT", "/sharing", {
          ownerId: alice.id,
          viewerId: bob.id,
          kind: "item",
          resourceIds: [shirt.id],
        })
      ).statusCode,
      200,
    );
    const shared = (await bob.request("GET", "/items")).json().data;
    assert.equal(shared.length, 1);
    assert.equal(shared[0].readOnly, true);
    assert.equal(
      (
        await bob.request(
          "PATCH",
          "/items/" + shirt.id,
          { name: "Stolen" },
          shirt.revision,
        )
      ).statusCode,
      403,
    );
    assert.equal(
      (
        await bob.request("POST", "/items/deletion-preview", {
          itemIds: [shirt.id],
        })
      ).statusCode,
      403,
    );
    await call("PUT", "/sharing", {
      ownerId: alice.id,
      viewerId: bob.id,
      kind: "item",
      resourceIds: [],
    });
    assert.equal(
      (await bob.request("GET", "/items/" + shirt.id)).statusCode,
      404,
    );
    const outfit = (
      await alice.request("POST", "/outfits", {
        name: "Alice look",
        itemIds: [shirt.id],
      })
    ).json().data;
    await call("PUT", "/sharing", {
      ownerId: alice.id,
      viewerId: bob.id,
      kind: "outfit",
      resourceIds: [outfit.id],
    });
    assert.equal((await bob.request("GET", "/outfits")).json().data.length, 1);
    assert.equal(
      (await bob.request("GET", "/items/" + shirt.id)).statusCode,
      200,
    );
    await alice.request(
      "PATCH",
      "/profile/measurements",
      { unit: "cm", measurements: { height: 1700 } },
      0,
    );
    assert.deepEqual(
      (await bob.request("GET", "/profile/measurements")).json().data
        .measurements,
      {},
    );
    await alice.request("PUT", "/appearance", {
      theme: "forest",
      accents: { forest: "#22aa88" },
    });
    assert.equal(
      (await alice.request("GET", "/appearance")).json().data.personal.theme,
      "forest",
    );
    assert.equal(
      (await bob.request("GET", "/appearance")).json().data.personal,
      null,
    );
    await call("PUT", "/appearance/default", {
      theme: "black",
      accents: { black: "#aaaaee" },
    });
    assert.equal(
      (await app.inject("/api/v1/appearance/default")).json().data.theme,
      "black",
    );
    const reset = (
      await call("POST", "/users/" + bob.id + "/password-reset", {})
    ).json().data;
    const resetResult = await app.inject({
      method: "POST",
      url: "/api/v1/auth/password-reset",
      payload: { token: reset.token, password: "new-password" },
    });
    assert.equal(resetResult.statusCode, 200, resetResult.body);
    assert.equal((await bob.request("GET", "/items")).statusCode, 401);
    assert.equal(
      (
        await app.inject({
          method: "POST",
          url: "/api/v1/auth/password-reset",
          payload: { token: reset.token, password: "another-password" },
        })
      ).statusCode,
      401,
    );
  } finally {
    await app.close();
  }
});

test("shared media grants are enforced and revoked; bootstrap runs once", async () => {
  const { app, call } = await setup();
  const { randomUUID } = await import("node:crypto");
  const { writeFile } = await import("node:fs/promises");
  try {
    const users = [];
    for (const username of ["mediaowner", "mediaviewer"])
      users.push(
        (
          await call("POST", "/users", { username, password: "password123" })
        ).json().data,
      );
    const login = async (username) => {
      const r = await app.inject({
        method: "POST",
        url: "/api/v1/auth/login",
        payload: { username, password: "password123" },
      });
      return {
        cookie: r.cookies[0].name + "=" + r.cookies[0].value,
        "x-csrf-token": r.json().data.csrf,
      };
    };
    const a = await login("mediaowner"),
      b = await login("mediaviewer");
    const i = (
      await app.inject({
        method: "POST",
        url: "/api/v1/items",
        headers: a,
        payload: { name: "Photo" },
      })
    ).json().data;
    const id = randomUUID();
    app.store.scope.run({ user: users[0] }, () =>
      app.store.put("item", i.id, { ...i, photos: [{ id }] }),
    );
    const bytes = await sharp({
      create: { width: 5, height: 5, channels: 3, background: "#fff" },
    })
      .png()
      .toBuffer();
    const root = app.store.db
      .prepare("PRAGMA database_list")
      .get()
      .file.replace(/\/closet.sqlite$/, "");
    await writeFile(join(root, "media", id + ".png"), bytes);
    assert.equal(
      (
        await app.inject({
          url: "/api/v1/media/" + id + "?variant=original",
          headers: b,
        })
      ).statusCode,
      404,
    );
    await call("PUT", "/sharing", {
      ownerId: users[0].id,
      viewerId: users[1].id,
      kind: "item",
      resourceIds: ["*"],
    });
    assert.equal(
      (
        await app.inject({
          url: "/api/v1/media/" + id + "?variant=original",
          headers: b,
        })
      ).statusCode,
      200,
    );
    await call("PUT", "/sharing", {
      ownerId: users[0].id,
      viewerId: users[1].id,
      kind: "item",
      resourceIds: [],
    });
    assert.equal(
      (
        await app.inject({
          url: "/api/v1/media/" + id + "?variant=original",
          headers: b,
        })
      ).statusCode,
      404,
    );
  } finally {
    await app.close();
  }
  const dir = await mkdtemp(join(tmpdir(), "fq-bootstrap-"));
  roots.push(dir);
  let boot = await createApp({ dataDir: dir });
  try {
    assert.equal(boot.store.accounts()[0].username, "admin");
    assert.equal(
      (
        await boot.inject({
          method: "POST",
          url: "/api/v1/auth/login",
          headers: { host: "localhost" },
          payload: { username: "admin", password: "fashion" },
        })
      ).statusCode,
      200,
    );
    assert.equal(
      (await boot.inject("/api/v1/setup/status")).json().data.needsSetup,
      false,
    );
  } finally {
    await boot.close();
  }
});

test("deleting clothing updates cross-owner outfit references without changing ownership", async () => {
  const { app, call } = await setup();
  try {
    const owner = app.store.accounts()[0];
    const other = (
      await call("POST", "/users", {
        username: "privateuser",
        password: "password123",
      })
    ).json().data;
    const item = (await call("POST", "/items", { name: "Shared item" })).json()
      .data;
    const hidden = app.store.scope.run({ user: other }, () =>
      app.store.put("outfit", crypto.randomUUID(), {
        name: "Private outfit title",
        itemIds: [item.id],
        occasion: "",
        notes: "",
      }),
    );
    const p = (
      await call("POST", "/items/deletion-preview", { itemIds: [item.id] })
    ).json().data;
    assert.equal(
      (
        await call("POST", "/items/delete", {
          token: p.token,
          confirmation: "DELETE",
        })
      ).statusCode,
      200,
    );
    assert.deepEqual(app.store.rawGet("outfit", hidden.id).itemIds, []);
    assert.equal(app.store.rawGet("outfit", hidden.id).ownerId, other.id);
  } finally {
    await app.close();
  }
});

test("self password change revokes sessions and environment bootstrap does not overwrite an existing account", async () => {
  const { app, call, root } = await setup();
  const oldId = app.store.accounts()[0].id;
  try {
    const r = await call("POST", "/auth/password", {
      currentPassword: "a secure password here",
      password: "changed-password",
    });
    assert.equal(r.statusCode, 200, r.body);
    assert.equal((await call("GET", "/items")).statusCode, 401);
  } finally {
    await app.close();
  }
  const reopened = await createApp({ dataDir: root, test: true });
  try {
    assert.equal(reopened.store.accounts()[0].id, oldId);
    const r = await reopened.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "tester", password: "changed-password" },
    });
    assert.equal(r.statusCode, 200, r.body);
  } finally {
    await reopened.close();
  }
});

test("normal owner deletion does not disclose a private administrator outfit", async () => {
  const { app, call } = await setup();
  try {
    await call("POST", "/users", {
      username: "normalowner",
      password: "password123",
    });
    const login = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "normalowner", password: "password123" },
    });
    const headers = {
      cookie: login.cookies[0].name + "=" + login.cookies[0].value,
      "x-csrf-token": login.json().data.csrf,
    };
    const request = (path, payload) =>
      app.inject({ method: "POST", url: "/api/v1" + path, headers, payload });
    const item = (await request("/items", { name: "My shirt" })).json().data;
    const outfit = (
      await call("POST", "/outfits", {
        name: "Private admin look",
        itemIds: [item.id],
      })
    ).json().data;
    const preview = await request("/items/deletion-preview", {
      itemIds: [item.id],
    });
    assert.equal(preview.statusCode, 200, preview.body);
    assert.deepEqual(preview.json().data.outfits, []);
    assert.ok(!preview.body.includes("Private admin look"));
    const deleted = await request("/items/delete", {
      token: preview.json().data.token,
      confirmation: "DELETE",
    });
    assert.equal(deleted.statusCode, 200, deleted.body);
    assert.equal(
      app.store.rawGet("outfit", outfit.id).missingItems[0].name,
      "My shirt",
    );
  } finally {
    await app.close();
  }
});

test("layer counts, no-shirt combinations and lower-half types are explicit", () => {
  const make = (categoryId, n) => ({
    ...itemSchema.parse({ name: categoryId + n, categoryId }),
    id: categoryId + n,
  });
  const pool = [
    make("tops", 1),
    make("outerwear", 1),
    make("outerwear", 2),
    make("bottoms", 1),
    make("shorts", 1),
    make("footwear", 1),
  ];
  const input = {
    seed: "layers",
    occasion: "Everyday",
    style: "Any style",
    lockedItemIds: [],
    excludedItemIds: [],
    includeCosmetics: false,
    pieces: 4,
    layers: {
      top: 0,
      outerwear: 2,
      bottom: 1,
      onepiece: 0,
      footwear: 1,
      accessory: 0,
    },
    lowerType: "shorts",
  };
  const result = generate(pool, input);
  assert.equal(result.status, "complete");
  assert.equal(result.itemIds.length, 4);
  assert.ok(!result.itemIds.includes("tops1"));
  assert.ok(result.itemIds.includes("shorts1"));
  assert.equal(
    result.itemIds.filter((id) => id.startsWith("outerwear")).length,
    2,
  );
  assert.throws(() => generate(pool, { ...input, pieces: 2 }), /require/);
  assert.throws(
    () => generate(pool, { ...input, lockedItemIds: ["tops1"] }),
    /exceed/,
  );
});

test("delegated managers can manage only assigned accounts and revoke registered sessions", async () => {
  const { app, call } = await setup();
  async function add(username) {
    const u = (
      await call("POST", "/users", {
        username,
        password: "password123",
        name: "Name " + username,
      })
    ).json().data;
    const l = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username, password: "password123", deviceName: "Test device" },
    });
    const headers = {
      cookie: l.cookies[0].name + "=" + l.cookies[0].value,
      "x-csrf-token": l.json().data.csrf,
    };
    return {
      ...u,
      req: (method, path, payload) =>
        app.inject({
          method,
          url: "/api/v1" + path,
          headers,
          ...(payload === undefined ? {} : { payload }),
        }),
    };
  }
  try {
    const manager = await add("manager"),
      target = await add("manageduser"),
      other = await add("otheruser");
    assert.equal(
      (await manager.req("GET", "/users/" + target.id + "/devices")).statusCode,
      403,
    );
    assert.equal(
      (
        await call("PUT", "/users/" + target.id + "/managers", {
          managerIds: [manager.id],
        })
      ).statusCode,
      200,
    );
    const list = (
      await manager.req("GET", "/users/" + target.id + "/devices")
    ).json().data;
    assert.equal(list.length, 1);
    assert.equal(list[0].name, "Test device");
    assert.equal(
      (
        await manager.req("PUT", "/users/" + other.id + "/managers", {
          managerIds: [manager.id],
        })
      ).statusCode,
      403,
    );
    assert.equal(
      (
        await manager.req(
          "DELETE",
          "/users/" + other.id + "/devices/" + list[0].id,
        )
      ).statusCode,
      403,
    );
    assert.equal(
      (
        await manager.req(
          "DELETE",
          "/users/" + target.id + "/devices/" + list[0].id,
        )
      ).statusCode,
      200,
    );
    assert.equal((await target.req("GET", "/auth/session")).statusCode, 401);
    assert.equal(
      (
        await manager.req(
          "POST",
          "/users/" + manager.id + "/password-reset",
          {},
        )
      ).statusCode,
      403,
    );
    await call("PUT", "/users/" + target.id + "/managers", { managerIds: [] });
    assert.equal(
      (await manager.req("POST", "/users/" + target.id + "/password-reset", {}))
        .statusCode,
      403,
    );
  } finally {
    await app.close();
  }
});

test("image processing defaults on and can be disabled per item; fit preferences persist per user", async () => {
  const { app, call } = await setup();
  try {
    const i = (
      await call("POST", "/items", { name: "Automatic processing" })
    ).json().data;
    assert.equal(i.removeBackground, true);
    const changed = await call(
      "PATCH",
      "/items/" + i.id,
      { removeBackground: false },
      i.revision,
    );
    assert.equal(changed.json().data.removeBackground, false);
    const preferences = {
      pieces: 4,
      cohesion: 75,
      colorHarmony: "analogous",
      anchorColor: "#345caa",
      layers: {
        top: 1,
        outerwear: 2,
        bottom: 1,
        onepiece: 0,
        footwear: 0,
        accessory: 0,
      },
      lowerType: "shorts",
    };
    assert.equal(
      (await call("PUT", "/generation/preferences", preferences)).statusCode,
      200,
    );
    const saved = (await call("GET", "/generation/preferences")).json().data;
    assert.equal(saved.cohesion, 75);
    assert.equal(saved.colorHarmony, "analogous");
    assert.equal(saved.anchorColor, "#345caa");
    assert.equal(
      (await call("PUT", "/generation/preferences", { cohesion: 55 }))
        .statusCode,
      422,
    );
    assert.equal(saved.pieces, 4);
    assert.equal(saved.layers.outerwear, 2);
    assert.equal(saved.lowerType, "shorts");
  } finally {
    await app.close();
  }
});

test("a delegated manager must reauthenticate to remove target MFA and cannot manage admins", async () => {
  const { app, call } = await setup();
  const { makeTotp } = await import("../apps/api/security.js");
  async function add(username) {
    const u = (
      await call("POST", "/users", { username, password: "password123" })
    ).json().data;
    const l = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username, password: "password123" },
    });
    const h = {
      cookie: l.cookies[0].name + "=" + l.cookies[0].value,
      "x-csrf-token": l.json().data.csrf,
    };
    return {
      ...u,
      req: (method, path, payload) =>
        app.inject({
          method,
          url: "/api/v1" + path,
          headers: h,
          ...(payload === undefined ? {} : { payload }),
        }),
    };
  }
  try {
    const manager = await add("mfamanager"),
      target = await add("mfatarget");
    const setup = (
      await target.req("POST", "/auth/authenticator/setup", {
        password: "password123",
      })
    ).json().data;
    assert.equal(
      (
        await target.req("POST", "/auth/authenticator/confirm", {
          code: makeTotp(setup.secret, "mfatarget").generate(),
        })
      ).statusCode,
      200,
    );
    await call("PUT", "/users/" + target.id + "/managers", {
      managerIds: [manager.id],
    });
    assert.equal(
      (
        await manager.req(
          "POST",
          "/users/" + target.id + "/authenticator/remove",
          { currentPassword: "wrong" },
        )
      ).statusCode,
      401,
    );
    assert.ok(app.store.account(target.id).totp);
    assert.equal(
      (
        await manager.req(
          "POST",
          "/users/" + target.id + "/authenticator/remove",
          { currentPassword: "password123" },
        )
      ).statusCode,
      200,
    );
    assert.equal(app.store.account(target.id).totp, undefined);
    assert.equal((await target.req("GET", "/auth/session")).statusCode, 401);
    const admin = app.store.accounts().find((a) => a.role === "admin");
    assert.equal(
      (
        await call("PUT", "/users/" + admin.id + "/managers", {
          managerIds: [manager.id],
        })
      ).statusCode,
      422,
    );
    assert.equal(
      (
        await manager.req(
          "POST",
          "/users/" + admin.id + "/authenticator/remove",
          { currentPassword: "password123" },
        )
      ).statusCode,
      403,
    );
  } finally {
    await app.close();
  }
});

test("perceptual palette ignores transparent RGB and merges white shade variations", async () => {
  const { paletteFromPixels } = await import("../apps/api/palette.js");
  function pixels(fn) {
    const data = Buffer.alloc(40 * 40 * 4);
    for (let y = 0; y < 40; y++)
      for (let x = 0; x < 40; x++) {
        const rgb = fn(x, y);
        for (let i = 0; i < 4; i++) data[(y * 40 + x) * 4 + i] = rgb[i];
      }
    return data;
  }
  const image = pixels((x, y) =>
    x < 5 || y < 5 || x >= 35 || y >= 35
      ? [0, 255, 0, 0]
      : x < 27
        ? [
            (x + y) % 2 ? 250 : 235,
            (x + y) % 2 ? 250 : 235,
            (x + y) % 2 ? 250 : 235,
            255,
          ]
        : [210, 25, 35, 255],
  );
  const p = paletteFromPixels(image, 40, 40);
  assert.match(p.primary.hex, /^#/);
  const rgb = p.primary.hex
    .slice(1)
    .match(/../g)
    .map((v) => parseInt(v, 16));
  assert.ok(rgb.every((v) => v > 225));
  assert.ok(p.secondary);
  const secondary = p.secondary.hex
    .slice(1)
    .match(/../g)
    .map((v) => parseInt(v, 16));
  assert.ok(secondary[0] > 180 && secondary[1] < 60 && secondary[2] < 60);
  const whites = paletteFromPixels(
    pixels((x, y) => [
      (x + y) % 2 ? 255 : 238,
      (x + y) % 2 ? 255 : 238,
      (x + y) % 2 ? 255 : 238,
      255,
    ]),
    40,
    40,
  );
  assert.equal(whites.secondary, null);
  assert.throws(
    () =>
      paletteFromPixels(
        pixels(() => [255, 0, 255, 0]),
        40,
        40,
      ),
    /foreground/,
  );
});

test("background-off restores original bytes and color repick uses the isolated foreground", async () => {
  const { app, call, root } = await setup();
  const { randomUUID } = await import("node:crypto");
  const { writeFile } = await import("node:fs/promises");
  try {
    const created = (
      await call("POST", "/items", { name: "Switchable shirt" })
    ).json().data;
    const id = randomUUID();
    const original = await sharp({
      create: { width: 40, height: 40, channels: 3, background: "#00ff00" },
    })
      .png()
      .toBuffer();
    await writeFile(join(root, "media", id + ".png"), original);
    await sharp({
      create: {
        width: 40,
        height: 40,
        channels: 4,
        background: { r: 220, g: 30, b: 40, alpha: 1 },
      },
    })
      .png()
      .toFile(join(root, "media", id + ".cutout.png"));
    await sharp({
      create: {
        width: 40,
        height: 40,
        channels: 4,
        background: { r: 220, g: 30, b: 40, alpha: 1 },
      },
    })
      .webp()
      .toFile(join(root, "media", id + ".cutout.webp"));
    const item = app.store.put("item", created.id, {
      ...created,
      photos: [{ id }],
    });
    const processed = await call("GET", "/media/" + id + "?itemId=" + item.id);
    assert.equal(processed.headers["content-type"], "image/webp");
    const disabled = (
      await call(
        "PATCH",
        "/items/" + item.id,
        { removeBackground: false },
        item.revision,
      )
    ).json().data;
    const restored = await call("GET", "/media/" + id + "?itemId=" + item.id);
    assert.equal(restored.headers["content-type"], "image/png");
    assert.deepEqual(restored.rawPayload, original);
    const palette = await call("POST", "/items/" + item.id + "/colors", {});
    assert.equal(palette.statusCode, 200, palette.body);
    assert.equal(palette.json().data.primary.hex, "#dc1e28");
    assert.equal(palette.json().data.secondary, null);
    assert.equal(app.store.get("item", item.id).removeBackground, false);
    assert.equal(
      app.store.get("item", item.id).color,
      disabled.color,
      "explicit repick returns candidates without silently saving",
    );
  } finally {
    await app.close();
  }
});

test("strict generation never returns an unmet outfit; closest-match is explicit and preserves hard exclusions", () => {
  const items = [
    {
      ...itemSchema.parse({
        name: "Casual shirt",
        categoryId: "tops",
        styles: ["Casual"],
      }),
      id: "shirt",
    },
  ];
  const base = {
    seed: "strict",
    occasion: "Everyday",
    style: "Any style",
    lockedItemIds: [],
    excludedItemIds: [],
    includeCosmetics: false,
    pieces: 3,
  };
  const strict = generate(items, base);
  assert.equal(strict.status, "noMatch");
  assert.deepEqual(strict.itemIds, []);
  assert.equal(strict.matchedAllParameters, false);
  assert.ok(strict.notice.includes("No outfit generated"));
  const partial = generate(items, { ...base, allowPartial: true });
  assert.equal(partial.status, "partial");
  assert.deepEqual(partial.itemIds, ["shirt"]);
  assert.ok(partial.notice.includes("did not meet all"));
  assert.deepEqual(
    generate(items, { ...base, allowPartial: true, excludedItemIds: ["shirt"] })
      .itemIds,
    [],
  );
  const one = {
    ...base,
    pieces: 1,
    layers: {
      top: 1,
      bottom: 0,
      onepiece: 0,
      outerwear: 0,
      footwear: 0,
      accessory: 0,
    },
  };
  assert.equal(generate(items, one).status, "complete");
  assert.equal(generate(items, { ...one, style: "Formal" }).status, "noMatch");
  assert.equal(
    generate(items, { ...one, style: "Formal", allowPartial: true }).status,
    "partial",
  );
  assert.equal(
    generate(items, { ...one, occasion: "Wedding" }).status,
    "noMatch",
  );
});

test("management-tab capability excludes ordinary users and follows delegation and revocation", async () => {
  const { app, call } = await setup();
  try {
    assert.equal(
      (await call("GET", "/auth/security")).json().data.canManageOthers,
      true,
    );
    const a = (
        await call("POST", "/users", {
          username: "navmanager",
          password: "password123",
        })
      ).json().data,
      b = (
        await call("POST", "/users", {
          username: "navtarget",
          password: "password123",
        })
      ).json().data;
    const login = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "navmanager", password: "password123" },
    });
    const headers = {
      cookie: login.cookies[0].name + "=" + login.cookies[0].value,
    };
    const status = () => app.inject({ url: "/api/v1/auth/security", headers });
    assert.equal((await status()).json().data.canManageOthers, false);
    await call("PUT", "/users/" + b.id + "/managers", { managerIds: [a.id] });
    assert.equal((await status()).json().data.canManageOthers, true);
    await call("PUT", "/users/" + b.id + "/managers", { managerIds: [] });
    assert.equal((await status()).json().data.canManageOthers, false);
    assert.equal(
      (await app.inject({ url: "/api/v1/users", headers })).statusCode,
      403,
    );
  } finally {
    await app.close();
  }
});

test("Inspiration permits broad searches, requires consent, bounds tags and retains source attribution", async () => {
  const id = "273f7824-75e8-4b8a-b2ef-6eb106be7169";
  const image = {
    id,
    title: "Linen suit",
    thumbnail: `https://api.openverse.org/v1/images/${id}/thumb/`,
    foreign_landing_url: "https://example.org/photo",
    creator: "Test creator",
    creator_url: "https://example.org/creator",
    license: "by-sa",
    license_url: "https://creativecommons.org/licenses/by-sa/4.0/",
    mature: false,
  };
  let calls = 0,
    mode = "success";
  const { app, call } = await setup({
    ideasFetch: async (url, options) => {
      calls++;
      assert.equal(url.origin, "https://api.openverse.org");
      assert.equal(url.pathname, "/v1/images/");
      assert.equal(url.searchParams.get("mature"), "false");
      assert.equal(url.searchParams.get("page_size"), "12");
      assert.equal(options.redirect, "error");
      assert.equal(options.headers.Cookie, undefined);
      if (mode === "timeout")
        throw new DOMException("timed out", "TimeoutError");
      if (mode === "rate") return new Response("", { status: 429 });
      if (mode === "oversize") return new Response("x".repeat(513 * 1024));
      return Response.json({
        page_count: 99,
        results: [
          image,
          { ...image, thumbnail: "https://evil.example/track" },
          { ...image, foreign_landing_url: "javascript:alert(1)" },
          { ...image, mature: true },
        ],
      });
    },
  });
  try {
    assert.equal(
      (
        await app.inject({
          method: "POST",
          url: "/api/v1/ideas/search",
          payload: {
            tags: ["linen"],
            provider: "openverse",
            onlineConsent: true,
          },
        })
      ).statusCode,
      401,
    );
    for (const body of [
      {
        tags: Array(11).fill("linen"),
        provider: "openverse",
        onlineConsent: true,
      },
      { tags: ["  "], provider: "openverse", onlineConsent: true },
      { tags: ["linen"] },
      { tags: ["x".repeat(41)], provider: "openverse", onlineConsent: true },
      { tags: ["linen"], page: 21, provider: "openverse", onlineConsent: true },
      {
        tags: ["linen"],
        provider: "openverse",
        onlineConsent: true,
        inventory: ["private"],
      },
    ]) {
      assert.equal((await call("POST", "/ideas/search", body)).statusCode, 422);
    }
    assert.equal(calls, 0);
    for (const tags of [undefined, []]) {
      const broad = await call("POST", "/ideas/search", {
        ...(tags ? { tags } : {}),
        provider: "openverse",
        onlineConsent: true,
      });
      assert.equal(broad.statusCode, 200);
      assert.equal(broad.json().data.query, "outfit");
    }
    const result = await call("POST", "/ideas/search", {
      tags: [" Linen ", "linen"],
      color: "navy",
      provider: "openverse",
      onlineConsent: true,
    });
    assert.equal(result.statusCode, 200);
    const data = result.json().data;
    assert.equal(data.results.length, 1);
    assert.equal(data.results[0].creator, "Test creator");
    assert.equal(data.results[0].sourceURL, image.foreign_landing_url);
    assert.equal(data.results[0].licenseURL, image.license_url);
    assert.equal(data.query, "outfit linen navy");
    assert.equal(data.hasMore, true);
    assert.equal(
      (
        await call("POST", "/ideas/search", {
          tags: ["linen"],
          page: 20,
          provider: "openverse",
          onlineConsent: true,
        })
      ).json().data.hasMore,
      false,
    );
    for (mode of ["timeout", "rate", "oversize"])
      assert.equal(
        (
          await call("POST", "/ideas/search", {
            tags: ["linen"],
            provider: "openverse",
            onlineConsent: true,
          })
        ).statusCode,
        503,
      );
    mode = "success";
    for (let i = calls; i < 10; i++)
      assert.equal(
        (
          await call("POST", "/ideas/search", {
            tags: ["linen"],
            provider: "openverse",
            onlineConsent: true,
          })
        ).statusCode,
        200,
      );
    assert.equal(
      (
        await call("POST", "/ideas/search", {
          tags: ["linen"],
          provider: "openverse",
          onlineConsent: true,
        })
      ).statusCode,
      429,
    );
    assert.equal(calls, 10);
  } finally {
    await app.close();
  }
});

test("Ideas Commons search uses a fixed endpoint and strips external HTML while enforcing thumbnail hosts", async () => {
  const page = {
    pageid: 42,
    index: 1,
    title: "File:Linen jacket.jpg",
    imageinfo: [
      {
        mime: "image/jpeg",
        thumburl:
          "https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/Jacket.jpg/400px-Jacket.jpg",
        descriptionurl: "https://commons.wikimedia.org/wiki/File:Jacket.jpg",
        extmetadata: {
          Artist: {
            value: '<a href="javascript:alert(1)">Creator &amp; artist</a>',
          },
          LicenseShortName: { value: "CC BY 4.0" },
          LicenseUrl: { value: "https://creativecommons.org/licenses/by/4.0/" },
        },
      },
    ],
  };
  const { app, call } = await setup({
    ideasFetch: async (url, options) => {
      assert.equal(url.origin, "https://commons.wikimedia.org");
      assert.equal(url.pathname, "/w/api.php");
      assert.equal(url.searchParams.get("gsroffset"), "12");
      assert.equal(url.searchParams.get("gsrnamespace"), "6");
      assert.equal(url.searchParams.get("gsrsearch"), "outfit linen");
      assert.equal(options.redirect, "error");
      return Response.json({
        continue: { gsroffset: 24 },
        query: {
          pages: {
            42: page,
            43: {
              ...page,
              imageinfo: [
                {
                  ...page.imageinfo[0],
                  thumburl: "https://evil.example/pixel",
                },
              ],
            },
          },
        },
      });
    },
  });
  try {
    const response = await call("POST", "/ideas/search", {
      tags: ["linen"],
      page: 2,
      onlineConsent: true,
    });
    assert.equal(response.statusCode, 200);
    const data = response.json().data;
    assert.equal(data.provider, "Wikimedia Commons");
    assert.equal(data.hasMore, true);
    assert.equal(data.results.length, 1);
    assert.equal(data.results[0].creator, "Creator & artist");
    assert.equal(data.results[0].title, "Linen jacket.jpg");
    assert.equal(data.results[0].creatorURL, null);
    const headers = (await app.inject("/")).headers;
    assert.ok(
      headers["content-security-policy"].includes(
        "https://thumb.wikimedia.org",
      ),
    );
    assert.ok(!headers["content-security-policy"].includes("img-src *"));
  } finally {
    await app.close();
  }
});

test("cohesion preferences add legacy defaults and remain isolated between accounts", async () => {
  const { app, call } = await setup();
  try {
    const self = (await call("GET", "/auth/security")).json().data;
    app.store.setting("generation:" + self.id, {
      pieces: 3,
      style: "Any style",
      occasion: "Everyday",
    });
    const legacy = (await call("GET", "/generation/preferences")).json().data;
    assert.equal(legacy.cohesion, 50);
    assert.equal(legacy.colorHarmony, "automatic");
    assert.equal(legacy.anchorColor, "");
    assert.equal(
      (
        await call("PUT", "/generation/preferences", {
          ...legacy,
          cohesion: 75,
        })
      ).statusCode,
      200,
    );
    await call("POST", "/users", {
      username: "cohesionuser",
      password: "password123",
    });
    const login = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "cohesionuser", password: "password123" },
    });
    const cookie = login.cookies[0].name + "=" + login.cookies[0].value;
    const other = await app.inject({
      method: "GET",
      url: "/api/v1/generation/preferences",
      headers: { cookie },
    });
    assert.equal(other.json().data.cohesion, 50);
    assert.equal(
      (await call("GET", "/generation/preferences")).json().data.cohesion,
      75,
    );
    assert.equal(
      (await call("POST", "/outfit-generations", { cohesion: 55 })).statusCode,
      422,
    );
  } finally {
    await app.close();
  }
});

test("compressed collection backups are scoped, restorable, stable and atomically staged", async () => {
  const { gunzipSync } = await import("node:zlib");
  const { readFile, readdir } = await import("node:fs/promises");
  const before = process.env.BACKUP_DIR;
  const { app, call, root } = await setup();
  try {
    delete process.env.BACKUP_DIR;
    assert.equal((await call("POST", "/backups/save")).statusCode, 409);
    await call("POST", "/items", { name: "My shirt" });
    const other = "11111111-1111-4111-8111-111111111111";
    app.store.put("item", other, {
      ...itemSchema.parse({ name: "Not mine" }),
      ownerId: "someone-else",
    });
    const response = await call("GET", "/backups/download");
    assert.equal(response.statusCode, 200);
    const backup = JSON.parse(gunzipSync(response.rawPayload));
    assert.deepEqual(
      backup.records.item.map((i) => i.name),
      ["My shirt"],
    );
    assert.equal(backup.records.account, undefined);
    assert.equal(
      (await call("POST", "/backups/preview", backup)).statusCode,
      200,
    );
    process.env.BACKUP_DIR = join(root, "staged");
    assert.equal(
      (await call("POST", "/backups/save")).json().data.unchanged,
      false,
    );
    assert.equal(
      (await call("POST", "/backups/save")).json().data.unchanged,
      true,
    );
    const files = await readdir(process.env.BACKUP_DIR);
    assert.equal(files.length, 1);
    assert.ok(files[0].endsWith(".json.gz"));
    assert.deepEqual(
      await readFile(join(process.env.BACKUP_DIR, files[0])),
      response.rawPayload,
    );
    assert.ok(
      (await call("GET", "/backups/status")).json().data.saved.bytes > 0,
    );
    assert.equal(
      (await app.inject("/api/v1/backups/download")).statusCode,
      401,
    );
  } finally {
    if (before === undefined) delete process.env.BACKUP_DIR;
    else process.env.BACKUP_DIR = before;
    await app.close();
  }
});

test("in-app cloud settings redact secrets, respect Docker overrides and track bounded uploads", async () => {
  const before = process.env.BACKUP_CLOUD_JSON;
  delete process.env.BACKUP_CLOUD_JSON;
  let failRun = false;
  const runs = [];
  const { app, call } = await setup({
    cloudRun: async (...args) => {
      runs.push(args);
      if (failRun) throw new Error("secret provider diagnostics");
      return { stdout: "", stderr: "" };
    },
  });
  const config = {
    provider: "s3",
    folder: "closet",
    bucket: "private-closet",
    region: "us-east-1",
    accessKey: "PRIVATE_KEY",
    secretKey: "PRIVATE_SECRET",
  };
  try {
    assert.equal((await call("POST", "/backups/cloud/upload")).statusCode, 409);
    assert.equal(
      (
        await call("PUT", "/backups/cloud", {
          config,
          currentPassword: "wrong",
        })
      ).statusCode,
      401,
    );
    assert.equal(
      (
        await call("PUT", "/backups/cloud", {
          config,
          currentPassword: "a secure password here",
        })
      ).statusCode,
      200,
    );
    const status = await call("GET", "/backups/cloud");
    assert.equal(status.json().data.source, "app");
    assert.ok(!status.body.includes("PRIVATE_"));
    assert.equal((await call("POST", "/backups/cloud/test")).statusCode, 200);
    assert.equal((await call("POST", "/backups/cloud/upload")).statusCode, 200);
    assert.equal(
      (await call("GET", "/backups/cloud")).json().data.last.state,
      "uploaded",
    );
    assert.equal(runs[1][0], "rclone");
    assert.equal(runs[1][1][0], "copyto");
    assert.ok(runs[1][1][2].startsWith("cloud:private-closet/closet/"));
    assert.equal(runs[1][2].timeout, 120000);
    failRun = true;
    const failed = await call("POST", "/backups/cloud/upload");
    assert.equal(failed.statusCode, 502);
    assert.ok(!failed.body.includes("secret provider"));
    assert.equal(
      (await call("GET", "/backups/cloud")).json().data.last.state,
      "failed",
    );
    process.env.BACKUP_CLOUD_JSON = JSON.stringify(config);
    const docker = (await call("GET", "/backups/cloud")).json().data;
    assert.equal(docker.source, "docker");
    assert.equal(docker.canConfigure, false);
    assert.equal(
      (await call("PUT", "/backups/cloud", { config })).statusCode,
      409,
    );
    delete process.env.BACKUP_CLOUD_JSON;
    // Separate normal account uses its own cookie; installation settings must remain admin-only.
    const created = await call("POST", "/users", {
      username: "cloudviewer",
      password: "another secure password",
    });
    assert.equal(created.statusCode, 200);
    const login = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: { username: "cloudviewer", password: "another secure password" },
    });
    const cookie = login.cookies[0].name + "=" + login.cookies[0].value;
    const viewer = async (method, path) =>
      app.inject({
        method,
        url: "/api/v1" + path,
        headers: { cookie, "x-csrf-token": login.json().data.csrf },
      });
    assert.equal(
      (await viewer("GET", "/backups/cloud")).json().data.fields,
      undefined,
    );
    assert.equal((await viewer("POST", "/backups/cloud/test")).statusCode, 403);
    assert.equal((await app.inject("/api/v1/backups/cloud")).statusCode, 401);
  } finally {
    if (before === undefined) delete process.env.BACKUP_CLOUD_JSON;
    else process.env.BACKUP_CLOUD_JSON = before;
    await app.close();
  }
});

test("multiple cloud copies rank checked dates and import through scoped merge previews", async () => {
  const { readFile, writeFile, readdir } = await import("node:fs/promises");
  const { gzipSync } = await import("node:zlib");
  const before = process.env.BACKUP_CLOUD_JSON;
  const config = {
    provider: "s3",
    bucket: "private-closet",
    region: "us-east-1",
    folder: "closet",
    accessKey: "PRIVATE_KEY",
    secretKey: "PRIVATE_SECRET",
  };
  process.env.BACKUP_CLOUD_JSON = JSON.stringify([
    { ...config, id: "s3", label: "S3 archive" },
    {
      provider: "drive",
      id: "drive",
      label: "Drive copy",
      folder: "closet",
      token: JSON.stringify({
        access_token: "PRIVATE_OAUTH",
        refresh_token: "PRIVATE_REFRESH",
      }),
    },
  ]);
  const files = new Map();
  let failedSource = null;
  const { app, call, root } = await setup({
    cloudRun: async (command, args) => {
      if (args[0] === "lsjson") {
        if (args[1] === failedSource) throw new Error("SECRET diagnostics");
        const file = files.get(args[1]);
        return {
          stdout: JSON.stringify(
            file
              ? {
                  Size: file.size ?? file.bytes.length,
                  ModTime: file.date,
                  IsDir: false,
                }
              : null,
          ),
        };
      }
      if (args[0] === "copyto") {
        if (args[1].startsWith("cloud:"))
          await writeFile(args[2], files.get(args[1]).bytes);
        else
          files.set(args[2], {
            bytes: await readFile(args[1]),
            date: "2026-11-18T12:00:00Z",
          });
      }
      return { stdout: "" };
    },
  });
  try {
    const me = (await call("GET", "/auth/security")).json().data.id;
    const s3 = `cloud:private-closet/closet/${me}.json.gz`,
      drive = `cloud:closet/${me}.json.gz`;
    assert.equal((await call("POST", "/backups/cloud/upload")).statusCode, 409);
    assert.equal(
      (await call("POST", "/backups/cloud/upload", { id: "../../escape" }))
        .statusCode,
      409,
    );
    await call("POST", "/items", { name: "Cloud shirt" });
    const owned = JSON.parse((await call("GET", "/backups/export")).body);
    files.set(s3, {
      bytes: gzipSync(JSON.stringify(owned)),
      date: "2026-11-18T11:00:00Z",
    });
    files.set(drive, {
      bytes: gzipSync(JSON.stringify(owned)),
      date: "2026-11-17T11:00:00Z",
    });
    let list = (await call("GET", "/backups/cloud")).json().data.destinations;
    assert.equal(list.filter((d) => d.latest).length, 0);
    for (const id of ["s3", "drive"])
      assert.equal(
        (await call("POST", "/backups/cloud/refresh", { id })).statusCode,
        200,
      );
    list = (await call("GET", "/backups/cloud")).json().data.destinations;
    assert.equal(list.find((d) => d.id === "s3").latest, true);
    assert.equal(list.find((d) => d.id === "drive").latest, false);
    assert.ok(!JSON.stringify(list).includes("PRIVATE_"));
    // Import an older source by explicit choice; preview has no mutation side effects.
    const fresh = {
      ...owned.records.item[0],
      id: "22222222-2222-4222-8222-222222222222",
      name: "Recovered shirt",
    };
    const oldBackup = {
      ...owned,
      records: { ...owned.records, item: [fresh] },
    };
    files.get(drive).bytes = gzipSync(JSON.stringify(oldBackup));
    const imported = await call("POST", "/backups/cloud/import", {
      id: "drive",
    });
    assert.equal(imported.statusCode, 200, imported.body);
    assert.equal(imported.json().data.source, "Drive copy");
    await call("POST", "/users", {
      username: "otherimporter",
      password: "another secure password",
    });
    const otherLogin = await app.inject({
      method: "POST",
      url: "/api/v1/auth/login",
      payload: {
        username: "otherimporter",
        password: "another secure password",
      },
    });
    const otherHeaders = {
      cookie: otherLogin.cookies[0].name + "=" + otherLogin.cookies[0].value,
      "x-csrf-token": otherLogin.json().data.csrf,
    };
    const otherRequest = (url, payload) =>
      app.inject({
        method: "POST",
        url: "/api/v1" + url,
        headers: otherHeaders,
        payload,
      });
    assert.equal(
      (
        await otherRequest("/backups/cloud/import", {
          id: "drive",
          userId: me,
          filename: me + ".json.gz",
        })
      ).statusCode,
      404,
    );
    assert.equal(
      (
        await otherRequest("/backups/apply", {
          token: imported.json().data.token,
        })
      ).statusCode,
      409,
    );
    assert.equal((await call("GET", "/items")).json().data.length, 1);
    assert.equal(
      (
        await call("POST", "/backups/apply", {
          token: imported.json().data.token,
        })
      ).statusCode,
      200,
    );
    assert.equal((await call("GET", "/items")).json().data.length, 2);
    // Equal dates are honest ties, and outages must not retain a 'latest' badge.
    files.get(drive).date = files.get(s3).date;
    await call("POST", "/backups/cloud/refresh", { id: "drive" });
    assert.equal(
      (await call("GET", "/backups/cloud"))
        .json()
        .data.destinations.filter((d) => d.latest).length,
      2,
    );
    failedSource = s3;
    assert.equal(
      (await call("POST", "/backups/cloud/refresh", { id: "s3" })).statusCode,
      502,
    );
    list = (await call("GET", "/backups/cloud")).json().data.destinations;
    assert.equal(list.find((d) => d.id === "s3").remote.state, "unreachable");
    assert.equal(list.find((d) => d.id === "s3").latest, false);
    failedSource = null;
    files.delete(s3);
    assert.equal(
      (await call("POST", "/backups/cloud/refresh", { id: "s3" })).json().data
        .remote.state,
      "missing",
    );
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id: "s3" })).statusCode,
      404,
    );
    files.get(drive).size = 49 * 1024 * 1024;
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id: "drive" })).statusCode,
      413,
    );
    delete files.get(drive).size;
    files.get(drive).bytes = Buffer.from("corrupted gzip");
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id: "drive" })).statusCode,
      422,
    );
    files.get(drive).bytes = gzipSync(
      JSON.stringify({ format: "wrong", version: 0 }),
    );
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id: "drive" })).statusCode,
      422,
    );
    files.get(drive).bytes = gzipSync(" ".repeat(49 * 1024 * 1024));
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id: "drive" })).statusCode,
      413,
    );
    assert.equal(
      (await readdir(join(root, "cloud-backups"))).some((n) =>
        n.startsWith(".import-"),
      ),
      false,
    );
    assert.equal((await app.inject("/api/v1/backups/cloud")).statusCode, 401);
  } finally {
    if (before === undefined) delete process.env.BACKUP_CLOUD_JSON;
    else process.env.BACKUP_CLOUD_JSON = before;
    await app.close();
  }
});

test("cloud destinations can be added, edited and disconnected independently with singleton migration", async () => {
  const { writeFile, mkdir, readFile } = await import("node:fs/promises");
  const before = process.env.BACKUP_CLOUD_JSON;
  delete process.env.BACKUP_CLOUD_JSON;
  const { app, call, root } = await setup();
  const original = {
    provider: "s3",
    folder: "closet",
    bucket: "private-closet",
    region: "us-east-1",
    accessKey: "PRIVATE_A",
    secretKey: "PRIVATE_B",
  };
  const proof = { currentPassword: "a secure password here" };
  try {
    await mkdir(join(root, "cloud-backups"));
    await writeFile(
      join(root, "cloud-backups", "settings.json"),
      JSON.stringify(original),
    );
    assert.equal(
      (await call("GET", "/backups/cloud")).json().data.destinations[0].id,
      "legacy",
    );
    const add = await call("PUT", "/backups/cloud", {
      ...proof,
      add: true,
      config: { ...original, label: "Second S3", folder: "other" },
    });
    assert.equal(add.statusCode, 200);
    const id = add.json().data.id;
    assert.equal(
      (await call("GET", "/backups/cloud")).json().data.destinations.length,
      2,
    );
    const edit = await call("PUT", "/backups/cloud", {
      ...proof,
      id: "legacy",
      config: { ...original, label: "First", accessKey: "", secretKey: "" },
    });
    assert.equal(edit.statusCode, 200);
    const stored = JSON.parse(
      await readFile(join(root, "cloud-backups", "settings.json"), "utf8"),
    );
    assert.equal(stored.find((d) => d.id === "legacy").secretKey, "PRIVATE_B");
    assert.equal(
      (await call("PUT", "/backups/cloud", { ...proof, disconnect: true, id }))
        .statusCode,
      200,
    );
    assert.equal(
      (await call("GET", "/backups/cloud")).json().data.destinations.length,
      1,
    );
    assert.equal(
      (await call("POST", "/backups/cloud/import", { id })).statusCode,
      409,
    );
    process.env.BACKUP_CLOUD_JSON = JSON.stringify([
      { ...original, id: "duplicate" },
      { ...original, id: "duplicate" },
    ]);
    assert.equal((await call("GET", "/backups/cloud")).statusCode, 422);
  } finally {
    if (before === undefined) delete process.env.BACKUP_CLOUD_JSON;
    else process.env.BACKUP_CLOUD_JSON = before;
    await app.close();
  }
});

test("provider adapters generate documented settings and reject invalid OAuth token values", async () => {
  const { readFile } = await import("node:fs/promises");
  const before = process.env.BACKUP_CLOUD_JSON;
  const token = {
    access_token: "FAKE_ACCESS",
    refresh_token: "FAKE_REFRESH",
    token_type: "Bearer",
    expiry: "2026-12-01T12:00:00Z",
  };
  const configs = [
    {
      id: "aws",
      provider: "s3",
      region: "us-west-2",
      bucket: "private-closet",
      folder: "closet",
      accessKey: "FAKE_KEY",
      secretKey: "FAKE_SECRET",
    },
    {
      id: "google",
      provider: "drive",
      folder: "closet",
      rootFolderId: "FAKE_FOLDER",
      token: JSON.stringify(token),
    },
    {
      id: "microsoft",
      provider: "onedrive",
      folder: "closet",
      driveId: "FAKE_DRIVE",
      driveType: "business",
      token: JSON.stringify(token),
    },
  ];
  process.env.BACKUP_CLOUD_JSON = JSON.stringify(configs);
  const ini = [];
  const { app, call } = await setup({
    cloudRun: async (command, args) => {
      ini.push(await readFile(args[args.indexOf("--config") + 1], "utf8"));
      return { stdout: "" };
    },
  });
  try {
    for (const c of configs)
      assert.equal(
        (await call("POST", "/backups/cloud/test", { id: c.id })).statusCode,
        200,
      );
    assert.match(ini[0], /provider = AWS/);
    assert.match(ini[0], /region = us-west-2/);
    assert.match(ini[0], /no_check_bucket = true/);
    assert.doesNotMatch(ini[0], /acl =/);
    assert.match(ini[1], /scope = drive\n/);
    assert.match(ini[1], /root_folder_id = FAKE_FOLDER/);
    assert.match(ini[1], /"expiry":"2026-12-01T12:00:00Z"/);
    assert.match(ini[2], /drive_type = business/);
    assert.match(ini[2], /drive_id = FAKE_DRIVE/);
    for (const bad of [
      { ...token, access_token: "" },
      { ...token, refresh_token: "" },
      { ...token, expiry: "invalid" },
    ]) {
      process.env.BACKUP_CLOUD_JSON = JSON.stringify({
        ...configs[1],
        token: JSON.stringify(bad),
      });
      assert.equal((await call("GET", "/backups/cloud")).statusCode, 422);
    }
  } finally {
    if (before === undefined) delete process.env.BACKUP_CLOUD_JSON;
    else process.env.BACKUP_CLOUD_JSON = before;
    await app.close();
  }
});
