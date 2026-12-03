# Implementation roadmap and handoff

Current status: an early implementation covers portions of phases 1–5; see [STATUS.md](STATUS.md) for actual coverage. No full phase release gate is declared complete. Finish reviewable vertical slices; do not build a polished screen that pretends the backend or AI exists.

## Phase 1 — runnable foundation and manual closet
Create workspace/tooling, shared schemas, React client, Fastify server, migrations, mounted storage, owner setup/auth, Dockerfiles/Compose, and configuration validation. Implement name-only CRUD, category/tags/colors, availability, pagination/search, image upload validation and thumbnails, original media viewing, and revision/idempotency handling.

Exit: a clean install can save/edit/archive items, restart containers without loss, and browse on mobile/desktop. Private-web refuses insecure configuration; local mode binds loopback. Provide actual setup, configuration, storage, and upgrade documentation. No AI claims yet.

## Phase 2 — portable ownership and recovery
Implement complete versioned export/import, staged validation, previews/conflicts, recovery snapshots, operation journaling, crash recovery, and authenticated downloads. Add backup UI with storage-location explanations.

Exit: a collection including photos and custom fields round-trips to a clean installation; invalid/hostile archives cannot mutate storage; process interruption cannot expose half-restored data. Establish this early so subsequent work can be backed up.

## Phase 3 — capture automation
Implement durable jobs, worker leases, licensed local model packaging validated against the combined 900 MB runtime budget, background removal, palette extraction, per-field suggestion provenance/review, retries, and stale-result protections. Evaluate optional OCR/category/style stages separately. Keep unknown/manual outcomes available and document model limits.

Exit: representative clothing and cosmetic packaging images yield usable editable results on a documented CPU-only host; model failure and no internet do not block manual saving. Photo/job changes never overwrite user corrections. Document asset installation and offline operation.

## Phase 4 — outfits, cosmetics, and silhouette
Implement reusable compositions, slot mappings, layer/placement controls, dedicated cosmetic fields/panel, deterministic generation with locks/exclusions/reasons, saved-outfit selection, and wear history. Bundle a neutral accessible silhouette.

Exit: generate from owned inventory, handle one-pieces and partial wardrobes, preserve hard constraints, save/reopen compositions, and show deletion/unavailability warnings. Label the preview's limits.

## Phase 5 — profile and measurement comparisons
Implement optional measurement capture, unit conversion, method-aware raw comparisons, individual feature gates, and full deletion. Add cosmetic date/PAO reminders as opt-in organizational features.

Exit: no-profile journeys remain complete; invalid comparisons are gated; dates and values round-trip through backup; no fit/health claims.

## Phase 6 — deployment polish and release
Complete accessibility, responsive/visual QA, security hardening, performance budgets, upgrade/recovery rehearsals, API/OpenAPI docs, token management, and operator/user guides. Publish supported formats, hardware requirements, limitations, and tested commands.

Exit: all required checks in `TESTING.md` have recorded evidence. Clearly distinguish optional disabled stages from working functionality.

## Later capabilities (require separate design)
Direct encrypted cloud backup connectors and key recovery; multi-owner/household isolation; offline/PWA synchronization; more advanced mask editing; calibrated measurement capture; weather integrations with consent; advanced virtual try-on. None are implied by shipping the baseline.

## Next agent checklist
1. Read `AGENTS.md` and the documentation index; inspect the actual repository before assuming files exist.
2. Start Phase 1. Preserve architecture/privacy constraints and manual fallback.
3. Maintain a feature-status record with implemented, verified, partial, and pending states. Link actual code and evidence.
4. Add machine-readable OpenAPI and migrations with the first API/schema implementation.
5. Add `docs/OPERATIONS.md` and `docs/USER_GUIDE.md` as executable functionality appears, including install/start/stop, model setup, credentials, storage locations, backup/restore, upgrades, and troubleshooting. Never publish invented commands.
6. Update the relevant specification whenever implementation reveals a necessary decision; record material deviations in `docs/README.md`.

## Known decisions to validate during implementation
Choose the exact segmentation/OCR models after quality/license/resource evaluation; choose concrete SQLite bindings and migration tooling after checking runtime packaging; select the public-host reverse proxy and supported deployment instructions. Do not defer the manual experience on these choices. Built-in cloud provider choice and photorealistic try-on are intentionally outside the initial release.
