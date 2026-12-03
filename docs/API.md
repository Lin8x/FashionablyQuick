# Intended HTTP API v1

Current-state note (2026-11-18): this file includes target requirements beyond the early implementation. Use [STATUS.md](STATUS.md), [DEPLOYMENT.md](DEPLOYMENT.md), current source and generated [OpenAPI](openapi.json) for actual behavior. Multi-user ownership, Black/account themes, automatic Docker-model bundling, optional Inspiration tags and graded cohesion supersede older single-owner or manual-model examples.

This is the target full-application contract. A running subset is implemented; [openapi.json](openapi.json) documents actual v0.1.0 routes and [STATUS.md](STATUS.md) records differences. Implement a machine-readable OpenAPI schema and contract tests alongside routes. Prefix public application endpoints with `/api/v1`. JSON uses camelCase; resource IDs are opaque strings. Media is fetched through authenticated routes, not public filesystem paths.

## Common behavior
Cookie sessions serve the browser; scoped bearer tokens serve integrations. Cookie-authenticated mutations require CSRF protection. Initial scopes: `closet:read`, `closet:write`, `outfits:read`, `outfits:write`, `profile:read`, `profile:write`, `backup:read`, `backup:write`. Token administration requires owner session reauthentication. Backup read can expose the entire collection; show that explicitly when issuing tokens.

Use JSON success envelopes `{ "data": ..., "meta": ... }`; list meta contains `nextCursor` or null. Default list limit 30, maximum 100; opaque cursors include stable sort tie-breakers. Validate filter/sort allowlists. Mutations return authoritative data and an ETag revision. PATCH and DELETE require `If-Match`; missing headers return 428, stale revisions 412. Async operations return 202 with job ID and `Location`. Binary download endpoints return correct MIME and Content-Disposition, not JSON.

Errors use `{ "error": { "code": "VALIDATION_ERROR", "message": "Name is required", "fields": [{ "path": "name", "code": "REQUIRED" }], "requestId": "...", "retryable": false } }`. No stack traces or host paths. Codes/statuses include 400 malformed input, 401 unauthenticated, 403 forbidden, 404 missing, 409 operation/state conflict, 412 revision conflict, 413 size limit, 415 unsupported type, 422 semantic validation, 428 missing precondition, 429 throttled, 503 maintenance/processing unavailable, and 507 storage exhausted. Include Retry-After where meaningful.

POST creation/long-running endpoints accept `Idempotency-Key`. Scope keys by owner/method/path, retain at least 24 hours, and return the original result for the same body hash; a changed body with the same key returns 409. Document client retry behavior. Request cancellation does not imply job cancellation.

## Authentication and settings
| Method and path | Behavior |
| --- | --- |
| GET `/setup/status` | Minimal bootstrap availability; no secrets |
| POST `/setup/owner` | One-time owner creation using bootstrap credential; atomically close setup |
| POST `/auth/login` | Rate-limited session creation |
| POST `/auth/logout` | Revoke current session |
| GET `/auth/session` | Current owner and CSRF/session state |
| GET/POST `/auth/tokens` | List metadata / issue scoped token once after reauthentication |
| DELETE `/auth/tokens/{id}` | Revoke a token |
| GET/PATCH `/settings` | Units, generation defaults, safe processing options; never return secrets |
| GET `/system/status` | Authorized storage, version, worker/model readiness; minimal public health lives outside API |

Local mode uses a locally bootstrapped session with origin/CSRF checks, not a global bypass of authorization. No registration or tenant management endpoints initially.

## Closet, media, taxonomy
| Method and path | Behavior |
| --- | --- |
| GET `/items` | Search/filter by query, family, category, tag, color family, availability; cursor/sort |
| POST `/items` | Create draft or saved item; name required when saved |
| GET/PATCH `/items/{id}` | Read/update editable fields and typed details |
| POST `/items/{id}/deletion-preview` | Return affected outfits/media/history policy and short-lived confirmation token |
| DELETE `/items/{id}` | Permanent deletion with revision and preview token; archive uses PATCH |
| POST `/items/{id}/photos` | Multipart upload, bounded validated bytes; return media and queued job references |
| PATCH `/items/{id}/photos/{photoId}` | Primary/order/role changes; crop/rotation creates a new input revision |
| DELETE `/items/{id}/photos/{photoId}` | Remove reference and supersede jobs |
| GET `/media/{id}?variant=original\|cutout\|thumbnail` | Authorized bytes; allowlisted variants, safe caching |
| POST `/items/{id}/analysis` | Reanalyze selected photo IDs/current revisions; optional stages |
| GET `/items/{id}/suggestions` | Pending/accepted/rejected candidates and evidence |
| POST `/items/{id}/suggestions/{suggestionId}/review` | Accept/reject with target revision; explicit field conflict handling |
| GET `/taxonomy` | Versioned categories, fields, tags, slot mappings, and allowed custom extension rules |
| POST `/tags` | Create custom tag; no arbitrary executable taxonomy definitions |

Duplicate detection returns optional warnings on photo/item creation, never automatic merge. A failed analysis request cannot roll back a successfully saved manual item.

Example saved item creation:
```json
{
  "name": "Navy linen shirt",
  "categoryId": "tops.shirt",
  "status": "active",
  "colors": [{ "hex": "#24374B", "family": "blue", "source": "user" }],
  "details": { "sizeLabel": "M" },
  "tags": ["style.classic"]
}
```
Name-only `{ "name": "Favorite piece" }` is valid. Server defaults status to active and leaves category unknown. Provenance `user` is server-assigned for user edits; clients cannot forge model confidence/evidence.

## Profile, outfits, generation
| Method and path | Behavior |
| --- | --- |
| GET/PATCH `/profile/measurements` | Read/update optional dimensions with units/methods; explicit null clears a dimension |
| DELETE `/profile/measurements` | Clear all body dimensions with explicit confirmation and profile revision |
| GET/POST `/outfits` | List/search / create named composition |
| GET/PATCH/DELETE `/outfits/{id}` | Read/edit/delete saved outfit with revisions |
| POST `/outfit-generations` | Generate from constraints, return candidates/seed/reasons/partial status |
| POST `/outfit-previews` | Validate a composition and return layer/placement description and warnings; client renders silhouette |
| GET/POST `/wear-events` | List history / explicitly record worn date and item snapshots |
| PATCH/DELETE `/wear-events/{id}` | Correct/delete user-entered history with revision |

Generation request example:
```json
{
  "source": "inventory",
  "occasion": "everyday",
  "mood": "relaxed",
  "styleTags": ["style.minimalist"],
  "lockedItemIds": [],
  "excludedItemIds": [],
  "includeCosmetics": true,
  "weather": { "temperatureC": 18, "rain": false },
  "seed": "2026-11-16-a",
  "count": 3
}
```
`source` supports `inventory` or `savedOutfits`. Count is 1–10. Weather is optional manual context. Response candidates include entries, score components, reasons, warnings, missing slots, and `complete|partial|noMatch`. Contradictory locks return 422 with conflicts. No database mutation occurs until an outfit or wear event is explicitly saved. Preserve inventory revision fingerprint and algorithm version to reproduce results against the same data.

## Jobs, exports, and restore
| Method and path | Behavior |
| --- | --- |
| GET `/jobs/{id}` | Authorized job status/stage/result reference |
| POST `/jobs/{id}/cancel` | Best-effort cancellation with final state; disallow cancel after restore commit begins |
| POST `/jobs/{id}/retry` | New attempt only for eligible failures, preserving idempotency |
| POST `/backups/exports` | Create consistent portable archive job; optional omit measurements |
| GET `/backups/exports/{id}/download` | Authenticated archive download after success; fixed retention shown to user |
| POST `/backups/imports` | Stream archive to staging; validate async; collection unchanged |
| GET `/backups/imports/{id}/preview` | Counts, schema compatibility, conflicts, warnings, validation result |
| POST `/backups/imports/{id}/apply` | Mode, conflict resolutions, unexpired preview token, current collection revision; async recovery snapshot and atomic apply |
| GET/DELETE `/backups/exports/{id}` | Metadata / remove retained archive |

Restore confirmation binds archive hash, current collection revision, mode, and chosen conflict resolutions. Changed collection or expired token requires a fresh preview (409). Recovery snapshots are not silently removed while they are the only rollback path. Current bounded collection cloud endpoints (including multi-destination import previews) are documented in [BACKUPS.md](BACKUPS.md) and generated OpenAPI; the streaming archive APIs above remain target requirements.

Private worker lease/heartbeat/complete endpoints are not owner-facing API features and must be isolated and authenticated. Health `/health/live` and `/health/ready` disclose only status, never inventory or configuration. Poll jobs with bounded exponential backoff; SSE is optional later.

## Implemented interface/security additions
Current OpenAPI now includes username login, `/auth/security`, `/auth/username`, `/auth/authenticator/setup`, `/auth/authenticator/confirm`, `/auth/authenticator/disable`, `/items/deletion-preview` and `/items/delete`. These cookie/CSRF-protected routes supersede password-only login. Enrollment and deletion tokens are session-bound and time-limited. The delete action is POST with explicit token and `confirmation: "DELETE"`; it uses preview fingerprints rather than an If-Match header. See `openapi.json` and `OPERATIONS.md` for actual semantics.

## Multi-user revision
Current implemented OpenAPI additionally covers users, administrator-issued reset tokens, self password change, public reset redemption, sharing policies, personal appearance and installation appearance. Data endpoints scope access to the authenticated account and explicit grants; administrators see all clothing/outfits with owner labels. Shared records are read-only, and outfit grants include minimal referenced item/media access. Account/default appearance APIs are server-side. See RUNNING.md for bootstrap and migration semantics.

## Implemented Ideas endpoint
POST `/ideas/search` accepts `tags` (optional, default `[]`, 0–10 strings of 1–40 trimmed characters), `onlineConsent: true` (required), optional `keywords` (80 chars), `style`/`occasion` (40), `color` (30), `category` (outfit/tops/bottoms/dresses/outerwear/footwear/accessories/cosmetics), `provider` (wikimedia by default, or openverse), and `page` (1–20). Unknown fields are rejected. The constructed query must fit 200 characters. Returns `{data:{query,page,hasMore,provider,results:[{id,title,thumbnail,sourceURL,creator,creatorURL,license,licenseURL}]}}`. Results contain at most 12 safe attributed images from the selected provider. Authentication/CSRF apply; no inventory is consulted or sent. 422 invalid parameters/consent, 429 per-account search limit, 503 busy/unavailable/timeout/provider limit. Only two provider requests may run concurrently; each is bounded to 25 seconds and 512 KiB. This search is outside strict inventory-generation semantics. See [IDEAS.md](IDEAS.md) and the generated OpenAPI.

## Implemented cohesion generation parameters — 2026-11-18
`POST /outfit-generations` and `GET/PUT /generation/preferences` now include `cohesion` (0,25,50,75,100 only; default 50), `colorHarmony` (automatic/tonal/analogous/complementary/triadic; default automatic), and `anchorColor` (empty string or six-digit hex; default empty). Existing saved preferences acquire these defaults on read. All fields are account-scoped alongside the clothing plan.

Generation returns `cohesion:{threshold,style,color,passed,label,colorHarmony}` (scores 0–100, heuristic), `search:{bounded,evaluated,maxCompositions}` and `algorithmVersion: cohesion-0.3`. Both style and color must meet the threshold, plus normal strict constraints; below-threshold results are empty in strict mode or partial with named shortfalls under `allowPartial`. Style is now graded by cohesion rather than always requiring an exact tag; occasion remains an exact strict filter. No swatches/closet records are sent externally. See [RECOMMENDATIONS.md](RECOMMENDATIONS.md) for the versioned heuristic and bounded-search semantics. OpenAPI request schemas are generated from the shared contract.

Inspiration now permits broad category-only searches; tags may be omitted or empty. The visible Ideas tab was renamed Inspiration, while `/ideas/search` remains stable. Online consent, validation, attribution, limits and isolation are unchanged.
