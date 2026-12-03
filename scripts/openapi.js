import { z } from "zod";
import { ideaSearchSchema } from "../packages/contracts/ideas.js";
import { writeFileSync } from "node:fs";
import {
  itemSchema,
  outfitSchema,
  profileSchema,
  generationSchema,
} from "../packages/contracts/domain.js";
const paths = {};
function add(method, path, summary, schema, options = {}) {
  const mutation = !["get"].includes(method);
  paths[path] ||= {};
  paths[path][method] = {
    summary,
    security: options.public ? [] : [{ session: [] }],
    ...(schema
      ? {
          requestBody: {
            required: true,
            content: { "application/json": { schema } },
          },
        }
      : {}),
    parameters: [
      ...[...path.matchAll(/\{(\w+)\}/g)].map((m) => ({
        name: m[1],
        in: "path",
        required: true,
        schema: { type: "string" },
      })),
      ...(mutation && !options.public
        ? [
            {
              name: "x-csrf-token",
              in: "header",
              required: true,
              schema: { type: "string" },
            },
          ]
        : []),
      ...(["patch", "delete"].includes(method) && !path.startsWith("/auth/")
        ? [
            {
              name: "If-Match",
              in: "header",
              required: true,
              schema: { type: "string" },
            },
          ]
        : []),
    ],
    responses: {
      [method === "post" && ["/items", "/outfits"].includes(path)
        ? "201"
        : "200"]: {
        description: "Success; JSON {data, meta?} except media/download.",
      },
      401: { description: "Session required" },
      422: {
        description:
          "Validation failure; JSON {error:{code,message,requestId,retryable}}",
      },
    },
  };
}
const schema = (s) => z.toJSONSchema(s);
add("get", "/setup/status", "Check whether owner setup is open", null, {
  public: true,
});
add(
  "post",
  "/setup/owner",
  "Create owner once",
  {
    type: "object",
    required: ["username", "password"],
    properties: {
      username: { type: "string", minLength: 3, maxLength: 32 },
      code: { type: "string", maxLength: 40 },
      password: { type: "string", minLength: 12, maxLength: 200 },
      bootstrapSecret: { type: "string" },
    },
  },
  { public: true },
);
add(
  "post",
  "/auth/login",
  "Sign in",
  {
    type: "object",
    required: ["username", "password"],
    properties: {
      username: { type: "string", minLength: 3, maxLength: 32 },
      password: { type: "string", maxLength: 200 },
      code: { type: "string", maxLength: 40 },
    },
  },
  { public: true },
);
add("get", "/auth/session", "Get CSRF token");
add("post", "/auth/logout", "Revoke session");
add("get", "/taxonomy", "Categories and style vocabulary");
add("get", "/system/status", "Processing and storage readiness");
add(
  "get",
  "/items",
  "Paginated closet: q, category, status, limit (max 100), cursor",
);
add(
  "post",
  "/items",
  "Create item; optional Idempotency-Key",
  schema(itemSchema),
);
add("get", "/items/{id}", "Get item");
add("patch", "/items/{id}", "Update item fields", schema(itemSchema.partial()));
add("post", "/items/{id}/photos", "Upload one photo");
paths["/items/{id}/photos"].post.requestBody = {
  required: true,
  content: {
    "multipart/form-data": {
      schema: {
        type: "object",
        required: ["photo"],
        properties: { photo: { type: "string", format: "binary" } },
      },
    },
  },
};
paths["/items/{id}/photos"].post.parameters.push({
  name: "If-Match",
  in: "header",
  required: true,
  schema: { type: "string" },
});
add("delete", "/items/{id}/photos/{photoId}", "Detach photo");
add(
  "get",
  "/media/{id}",
  "Authenticated photo: variant original, thumbnail, cutout",
);
add("post", "/items/{id}/analysis", "Queue local analysis for photos");
add("get", "/items/{id}/jobs", "Item processing jobs");
add("get", "/jobs/{id}", "Processing job state");
add("get", "/outfits", "List saved outfits");
add("post", "/outfits", "Save outfit", schema(outfitSchema));
add("patch", "/outfits/{id}", "Update outfit", schema(outfitSchema.partial()));
add("delete", "/outfits/{id}", "Delete saved outfit");
add(
  "post",
  "/outfit-generations",
  "Seeded available-inventory suggestion",
  schema(generationSchema),
);
add("get", "/profile/measurements", "Get optional body measurements");
add(
  "patch",
  "/profile/measurements",
  "Replace optional dimensions; canonical millimeters",
  schema(profileSchema),
);
add("delete", "/profile/measurements", "Clear dimensions");
add("get", "/wear-events", "List wear history");
add("post", "/wear-events", "Record worn date and selected item snapshots", {
  type: "object",
  required: ["date", "itemIds"],
  properties: {
    date: { type: "string", format: "date" },
    itemIds: {
      type: "array",
      minItems: 1,
      maxItems: 30,
      items: { type: "string", format: "uuid" },
    },
  },
});
add(
  "get",
  "/backups/download",
  "Download own compressed JSON v0 collection with originals",
);
add(
  "get",
  "/backups/status",
  "Read own staged backup status; not cloud delivery status",
);
add(
  "post",
  "/backups/save",
  "Atomically stage own current compressed collection in operator backup folder",
);
add(
  "get",
  "/backups/cloud",
  "Read redacted destinations, own cached file dates/latest ties and upload states",
);
add(
  "put",
  "/backups/cloud",
  "Admin reauthenticated cloud setup/disconnect; Docker overrides are read-only",
);
add("post", "/backups/cloud/test", "Admin bounded destination listing test");
add(
  "post",
  "/backups/cloud/upload",
  "Upload current owned collection to configured destination",
);
add(
  "post",
  "/backups/cloud/refresh",
  "Check current-account file metadata at selected destination",
);
add(
  "post",
  "/backups/cloud/import",
  "Download and validate selected cloud file into scoped merge preview; no record mutation",
);
add("get", "/backups/export", "Download portable JSON v0 with original media");
add(
  "post",
  "/backups/preview",
  "Validate portable JSON v0; returns expiring merge confirmation token",
  { type: "object" },
);
add(
  "post",
  "/backups/apply",
  "Merge missing records; existing IDs kept; recovery snapshot first",
  {
    type: "object",
    required: ["token"],
    properties: { token: { type: "string" } },
  },
);
add(
  "delete",
  "/auth/authenticator/setup",
  "Cancel the current session’s pending enrollment",
);
const credentials = {
  type: "object",
  required: ["password"],
  properties: {
    password: { type: "string", maxLength: 200 },
    code: { type: "string", maxLength: 40 },
  },
};
add(
  "get",
  "/auth/security",
  "Get username and authenticator status; no secrets",
);
add(
  "patch",
  "/auth/username",
  "Change username after password and enabled second factor; revoke other sessions",
  {
    ...credentials,
    required: ["username", "password"],
    properties: {
      ...credentials.properties,
      username: { type: "string", minLength: 3, maxLength: 32 },
    },
  },
);
add(
  "post",
  "/auth/authenticator/setup",
  "Create session-bound QR/setup key after password verification; expires in 10 minutes",
  credentials,
);
add(
  "post",
  "/auth/authenticator/confirm",
  "Verify TOTP, enable authenticator, return ten recovery codes once",
  {
    type: "object",
    required: ["code"],
    properties: { code: { type: "string", pattern: "^[0-9]{6}$" } },
  },
);
add(
  "post",
  "/auth/authenticator/disable",
  "Disable after password and current TOTP or unused recovery code; revoke other sessions",
  credentials,
);
add(
  "post",
  "/items/deletion-preview",
  "Preview selected items, photos and affected outfits; five-minute session-bound token",
  {
    type: "object",
    required: ["itemIds"],
    properties: {
      itemIds: {
        type: "array",
        minItems: 1,
        maxItems: 1000,
        uniqueItems: true,
        items: { type: "string", format: "uuid" },
      },
    },
  },
);
add(
  "post",
  "/items/delete",
  "Delete previewed items only with current fingerprint and explicit DELETE confirmation",
  {
    type: "object",
    required: ["token", "confirmation"],
    properties: {
      token: { type: "string" },
      confirmation: { const: "DELETE" },
    },
  },
);
const userCreate = {
  type: "object",
  required: ["username", "password"],
  properties: {
    name: { type: "string", maxLength: 80 },
    username: { type: "string" },
    password: { type: "string", minLength: 6, maxLength: 200 },
    role: { enum: ["admin", "user"] },
  },
};
add("get", "/users", "Administrator: list account IDs, usernames and roles");
add("post", "/users", "Administrator: create user", userCreate);
add(
  "post",
  "/users/{id}/password-reset",
  "Administrator: issue a 15-minute single-use reset token",
);
add(
  "post",
  "/auth/password",
  "Change own password; verify enrolled second factor and revoke sessions",
  {
    type: "object",
    required: ["currentPassword", "password"],
    properties: {
      currentPassword: { type: "string" },
      password: { type: "string", minLength: 6, maxLength: 200 },
      code: { type: "string" },
    },
  },
);
add(
  "post",
  "/auth/password-reset",
  "Redeem administrator-issued reset token; preserve TOTP and revoke sessions",
  {
    type: "object",
    required: ["token", "password"],
    properties: {
      token: { type: "string" },
      password: { type: "string", minLength: 6, maxLength: 200 },
    },
  },
  { public: true },
);
add("get", "/sharing", "Administrator: list read-only grants");
add(
  "put",
  "/sharing",
  "Administrator: replace owner/viewer/type policy; empty list revokes",
  {
    type: "object",
    required: ["ownerId", "viewerId", "kind", "resourceIds"],
    properties: {
      ownerId: { type: "string" },
      viewerId: { type: "string" },
      kind: { enum: ["item", "outfit"] },
      resourceIds: {
        type: "array",
        maxItems: 1000,
        items: { type: "string" },
        description: 'Use ["*"] for all or explicit IDs',
      },
    },
  },
);
const appearance = {
  type: "object",
  required: ["theme", "accents"],
  properties: {
    theme: { enum: ["black", "dark", "midnight", "forest", "light"] },
    accents: {
      type: "object",
      additionalProperties: { type: "string", pattern: "^#[0-9a-fA-F]{6}$" },
    },
  },
};
add("get", "/appearance", "Get personal appearance and installation fallback");
add(
  "put",
  "/appearance",
  "Save personal appearance or inherit installation default",
  {
    oneOf: [
      appearance,
      {
        type: "object",
        required: ["inherit"],
        properties: { inherit: { const: true } },
      },
    ],
  },
);
add("get", "/appearance/default", "Public login/new-account appearance", null, {
  public: true,
});
add(
  "put",
  "/appearance/default",
  "Administrator: set installation/login appearance",
  appearance,
);
add(
  "get",
  "/generation/preferences",
  "Get saved account-scoped clothing total and layer counts",
);
add(
  "put",
  "/generation/preferences",
  "Save generation preferences",
  schema(generationSchema),
);
add(
  "get",
  "/processing/versions",
  "Visible inventory thumbnail-processing versions",
);
add(
  "get",
  "/managed-users",
  "List accounts the current actor may manage, with display name, MFA status, device count and delegation metadata",
);
add(
  "put",
  "/users/{id}/managers",
  "Administrator: replace named managers for a non-administrator account",
  {
    type: "object",
    required: ["managerIds"],
    properties: {
      managerIds: {
        type: "array",
        maxItems: 100,
        items: { type: "string", format: "uuid" },
      },
    },
  },
);
add(
  "get",
  "/users/{id}/devices",
  "Owner/admin/delegated manager: list active browser sessions without tokens",
);
add(
  "delete",
  "/users/{id}/devices/{deviceId}",
  "Owner/admin/delegated manager: revoke the selected browser session",
);
paths["/users/{id}/devices/{deviceId}"].delete.parameters = paths[
  "/users/{id}/devices/{deviceId}"
].delete.parameters.filter((p) => p.name !== "If-Match");
add(
  "post",
  "/users/{id}/authenticator/remove",
  "Remove target MFA after fresh actor password/second-factor proof; revoke all target sessions",
  {
    type: "object",
    required: ["currentPassword"],
    properties: {
      currentPassword: { type: "string" },
      code: { type: "string" },
    },
  },
);
const managerProof = {
  type: "object",
  required: ["currentPassword"],
  properties: { currentPassword: { type: "string" }, code: { type: "string" } },
};
paths["/users/{id}/password-reset"].post.requestBody = {
  required: true,
  content: { "application/json": { schema: managerProof } },
};
add(
  "post",
  "/items/{id}/colors",
  "Repick distinct prominent foreground colors; returns candidates, never overwrites item fields",
  {
    type: "object",
    properties: { photoId: { type: "string", format: "uuid" } },
  },
);
paths["/items/{id}/colors"].post.responses["202"] = {
  description:
    "Foreground mask queued; poll returned jobId and retry after success. Works without changing removeBackground.",
};
add(
  "post",
  "/ideas/search",
  "Search Wikimedia Commons or Openverse inspiration after explicit online consent; optional tags, safe attributed thumbnails, 12 results/page; no inventory transmitted",
  z.toJSONSchema(ideaSearchSchema, { io: "input" }),
);
// Input-mode JSON Schema omits defaults across transforms; retain the real tag default.
paths["/ideas/search"].post.requestBody.content[
  "application/json"
].schema.properties.tags.default = ideaSearchSchema.parse({
  onlineConsent: true,
}).tags;
paths["/ideas/search"].post.responses["503"] = {
  description:
    "Provider unavailable, timeout, bounded response rejected, or provider rate limit. Use external search or retry.",
};
paths["/ideas/search"].post.responses["429"] = {
  description: "Ten online searches per account per minute exceeded.",
};
writeFileSync(
  "docs/openapi.json",
  JSON.stringify(
    {
      openapi: "3.1.0",
      info: {
        title: "FashionablyQuick implemented API",
        version: "0.1.0",
        description:
          "Early local-first release. This file documents actual routes; API.md includes future requirements. Session cookies and CSRF tokens only; scoped integration tokens are pending.",
      },
      servers: [{ url: "/api/v1" }],
      components: {
        securitySchemes: {
          session: { type: "apiKey", in: "cookie", name: "fq_session" },
        },
      },
      paths,
    },
    null,
    2,
  ) + "\n",
);
console.log(`Documented ${Object.keys(paths).length} implemented API paths.`);
