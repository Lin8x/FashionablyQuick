# Data model and portable storage

Current-state note (2026-11-18): this file includes target requirements beyond the early implementation. Use [STATUS.md](STATUS.md), [DEPLOYMENT.md](DEPLOYMENT.md), current source and generated [OpenAPI](openapi.json) for actual behavior. Multi-user ownership, Black/account themes, automatic Docker-model bundling, optional Inspiration tags and graded cohesion supersede older single-owner or manual-model examples.

Use opaque UUIDs, UTC RFC 3339 timestamps, foreign keys, and integer revisions for mutable resources. Calendar dates (worn/opened/expiry) are `YYYY-MM-DD` without timezone conversion. Explicit null clears an optional value; an omitted PATCH field leaves it unchanged. Store editable display labels separately from canonical taxonomy IDs.

## Entities
| Entity | Important fields and constraints |
| --- | --- |
| Owner | ID, login identifier, password hash, createdAt; initial install supports one owner |
| Session / ApiToken | Owner ID, hashed credential, scopes, expiry, revokedAt; never exported |
| Item | ID, name, family/category nullable, brand, description, status, quantity, favorite, typed details, revision, createdAt/updatedAt, archivedAt |
| ItemColor | Item ID, order, hex nullable, family/finish/name, proportion nullable, provenance |
| ItemTag | Item ID, tag ID; tags have kind user/style/occasion/season and stable IDs |
| Media | ID, item ID, role front/back/label/detail, order, primary, storage key, MIME, dimensions, bytes, hash, derivative references, revision |
| Suggestion | Item/photo revision, field path, candidate value, confidence nullable, provider/model version, evidence, pending/accepted/rejected/superseded |
| GarmentMeasurement | Item ID, dimension key, valueMm, method flat/circumference/length/custom, source user/label, original unit/value, notes |
| MaterialComponent | Item ID, component/lining, material label, percentage nullable |
| BodyMeasurement | Owner ID, dimension, valueMm, method, original unit/value, measuredOn nullable, revision |
| Outfit | ID, name, notes, tags, silhouette settings, revision, createdAt/updatedAt, archivedAt |
| OutfitEntry | Outfit ID, item ID nullable after hard deletion, slot, layer, placement, snapshot name/category; no duplicate entry ID |
| WearEvent | Date, outfit ID nullable, immutable selected-item snapshots, notes; user created |
| Preferences | Units, generation defaults, exclusions, coverage/comfort rules, preview preferences |
| Job | Type, target ID/revision, state, attempts, lease, timestamps, progress stage, result reference, safe error |
| BackupOperation | Export/restore mode, manifest version, job ID, validation report, confirmation token hash/expiry, state |
| OperationJournal | Operation ID, stage, previous/current roots, durable commit markers for recovery |

Use normalized relationships for searchable attributes and references. Versioned JSON is acceptable for category-specific details and silhouette placement, validated against runtime schemas. Never store arbitrary unvalidated JSON as a shortcut for the entire model.

## Field validation and lifecycle
- Name: trimmed, 1–160 characters. Notes up to 10,000 characters. Tags up to 64 characters, 50 per item; deduplicate case-insensitively while preserving display casing. Cosmetic shade/size labels remain text.
- Quantity is a positive integer up to 10,000; it is informational initially and does not simulate stock consumption. Availability is active, laundry, unavailable, or archived. Draft versus saved is a separate workflow flag.
- Category and family must be compatible when set. Unknown/custom categories can be saved but automatic generation requires an explicit slot mapping.
- Material percentages lie in 0–100; known totals cannot exceed 100; partial/unknown compositions are allowed and labeled.
- Color hex must be valid sRGB; known proportions lie in 0–1 with totals at most 1 (rounding tolerance documented). Manual color lists need no proportions.
- Measurement values must be finite and positive; store decimal millimeters with explicit conversion precision, never binary float equality as a validity check. Use generous bounds with confirmation for unusual entries rather than excluding body differences. Never convert flat width to circumference silently.
- Opened dates later than expiry and future wear dates show review warnings. Invalid calendar dates are rejected. Label expiry is not inferred from purchase/open dates. PAO months must be positive; remaining amount is optional 0–100 percent.
- At most eight photos; primary media must belong to the same item. Jobs reference immutable input revision. Deleting a photo supersedes pending suggestions and schedules its unreferenced derivatives for cleanup.
- PATCH requires resource revision via `If-Match`. A stale write returns 412 with the current revision. Bulk changes require per-item results, never silent partial success.
- Archive retains references. Permanent deletion requires a preview and confirmation; outfit entries become tombstones with snapshot names, and wear snapshots remain intact. Allow deleting retained history explicitly. Media is removed only when no active reference or pinned backup job needs it.

## Portable backup v1
Archive structure: `manifest.json`, `records/*.json`, `media/<opaque-id>.<ext>`. Manifest includes format version, app/schema version, export time, entity counts, every payload path, byte length, and SHA-256 checksum. Logical records include IDs, relationships, taxonomy/custom labels, originals, derivatives, outfits, wear history, preferences, measurements, and provenance. Exclude session/API/cloud credentials, server paths, model weights, temporary jobs, and bootstrap secrets. Offer an explicit option to omit body measurements and warn about resulting comparison limitations.

Validation rejects unknown major formats, malformed records, invalid references, duplicate IDs/paths, checksum mismatches, symlinks, absolute paths, path traversal, excessive entry counts, compression bombs, unsupported media, and archives above configured limits. Never execute archive content. SHA-256 catches corruption; it does not authenticate an archive's author.

Merge defaults: create missing IDs; skip byte-identical records; present colliding IDs with differing content as conflicts. Default conflict action is keep current. Choices are keep current, import as new (remap all imported references consistently), or replace selected current records after explicit confirmation. Do not auto-merge based on timestamps or image similarity. Replace mode replaces the logical collection only after a preview and recovery snapshot; current login credentials remain unchanged. Imports are idempotent by operation ID and archive hash. Interrupted restores must either resume safely or return to the previous collection; never expose a half-imported inventory.

## Implemented multi-user extension
The implementation adds an `accounts` table (immutable ID, unique normalized username, validated account JSON), a `user_id` session column, and a composite-key `grants` table (`owner_id`, `viewer_id`, `kind`, `resource_id`). A `*` resource ID grants all records of that kind for an owner; explicit IDs grant only those records. Each inventory/outfit/profile/wear/job record carries `ownerId`. Public responses for items/outfits add computed `ownerName` and `readOnly` fields; these are not authoritative stored ownership fields.

Storage is request-scoped using per-store AsyncLocalStorage initialized in Fastify's onRequest hook and populated only after session validation. Ordinary `all/get/put/remove` calls enforce ownership/grants; caller-provided owner IDs cannot reassign records. `rawAll/rawGet`, account operations and system-context operations require explicit administrator authorization or a narrowly defined background/integrity operation. Never expose raw database access through ordinary-user endpoints. Workers preserve the existing record owner. Item deletion updates cross-owner outfit references in a system context without revealing private outfit names to the deleting user.

Personal appearance settings, enrollment staging and restore/deletion previews are keyed by account ID. Installation appearance is a distinct public configuration. Password-reset tokens are stored under SHA-256-derived keys, bound to a user and credential hash, expire after 15 minutes and are removed on redemption; password changes also invalidate outstanding tokens by changing the bound hash. Account credentials/TOTP/grants are excluded from portable collection archives. A complete stopped-volume backup preserves all accounts, grants and ownership; portable collection restore has narrower semantics described in RUNNING.md.
