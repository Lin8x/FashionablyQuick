# Verification and edge-case matrix

This matrix specifies full release checks. Some executable checks now exist in `tests/app.test.js`; current results and gaps are in [STATUS.md](STATUS.md). Do not interpret the entire matrix as passed. Add executable checks when implementing the relevant feature. Use synthetic/licensed sample images, not private wardrobe or body photos. Test meaningful invariants and failure recovery rather than mirroring internal functions.

## Core acceptance matrix
| Area | Cases | Required result |
| --- | --- | --- |
| First use | Empty installation, no model, no profile | Manual name-only entry and outfit composition work |
| Capture | Camera denied, insecure origin, no camera | Upload/manual route remains available |
| File validation | Fake MIME, SVG, animation, HEIC, huge pixel count, corrupt/truncated bytes | Safe rejection; no decoder crash or lost draft |
| Image quality | White/black garment, sheer fabric, metallic packaging, busy background, folded item | Honest editable output; preserve original; uncertain colors allowed |
| Multiple objects | Person wearing clothes, several garments, cosmetics set | User chooses crop/item or manual path; no invisible auto-split |
| Metadata privacy | EXIF GPS/orientation | Correct orientation; GPS absent from stored normalized media/export |
| Async processing | Worker offline, timeout, crash, retry, stale result, cancel | Durable job state, bounded attempts, no overwritten user edits |
| Item input | Blank/long names, Unicode, emoji, duplicate tags, unknown category, custom labels | Documented validation; custom text survives round trip |
| Measurements | Missing/partial data, imperial conversion, flat/circumference mismatch, unusual values | Only relevant comparison gated; no silent conversion or fit claim |
| Cosmetics | No expiry, conflicting dates, PAO missing open date, avoided product, mixed routine | Unknown stays unknown; default exclusions respected; manual review available |
| Generation | Empty/small closet, one-piece, no shoes, laundry, archived piece, conflicting locks | Correct partial/noMatch status and explanations; no invented items |
| Diversity | Same seed/data, new seed, few combinations | Reproducibility; deduplication; honest candidate count |
| Saved looks | Deleted/archived item, unavailable cosmetic, changed name | Visible tombstones/warnings; no broken history or silent replacement |
| Preview | No photo, bad cutout, unusual category, keyboard-only user | Placeholder/manual controls; accessible item list |
| Persistence | Container restart/recreate, worker restart | All committed records/media survive mounted-volume restart |
| Concurrency | Two tabs editing, duplicate POST retry, simultaneous job acceptance | Revision conflicts and idempotency; no silent lost updates |
| Disk failure | Full disk during upload/export/migration/restore | Existing collection intact; actionable storage error |
| Archive attack | Zip slip, symlink, bomb, duplicate path, invalid refs/checksum | Rejected in staging; no out-of-root writes |
| Restore | Same archive twice, ID collisions, merge/remap, replace, stale preview | Defined conflicts, idempotency, complete reference remapping |
| Crash recovery | Kill process before/after restore commit markers | Entire previous or new collection; documented recovery path |
| Authentication | Expired session, CSRF, token scopes, guessed media/job IDs | Unauthorized access blocked, secrets absent from errors/logs |
| Accessibility | 320px width, 200% zoom, keyboard, screen reader, reduced motion | Core flows operable without drag/color-only cues |

## Automated layers
- Unit tests: measurement conversion/method compatibility, validation, scoring constraints, deterministic seeds, expiry calendar rules, conflict remapping.
- API integration: revisions/idempotency, token scopes, owner bootstrap, streaming validation, queue leasing, stale completion, media authorization, backup/restore integrity.
- Browser journeys: add manually; upload with failed analysis; correct suggestion; create/lock/shuffle/save outfit; measurement opt-in/delete; export/preview/restore; interrupted auth.
- Container smoke: clean Compose install, health checks, local port binding, readiness without model, persistence across restart, upgrade from previous schema, restored archive on fresh volume.
- Visual/manual: representative wardrobe/cosmetic images, all form/error/empty states, mobile/desktop, keyboard/screen reader, low-memory CPU-only host.

## Initial performance targets
Use a documented CPU-only host with 2 CPU cores and enforce a combined application-container budget of 900 MB decimal, without relying on swap. Host OS/engine/browser memory is separate. Use a dataset of 1,000 items with realistic thumbnails. Record aggregate cgroup peak memory (including accounted cache/native allocations), container limits, OOM events, and idle memory; a single sampled `docker stats` reading or Node heap metric is insufficient. Exercise cold/warm model inference, maximum allowed photos, repeated jobs, concurrent browsing/login/upload, and backup/restore under the same limits. Passing requires completed operations without OOM kills or corrupted data. The sub-1-GB target is unverified until these checks pass. Target paginated closet responses under 500 ms p95 and normal generation under 1 second p95, excluding network and uploads. Render only visible thumbnails; do not load originals into the inventory grid. Measure cold/warm model processing time and peak memory before choosing the segmentation backend; report actual hardware and results rather than promising real-time processing. API remains responsive while a job runs. Enforce the specified processing timeout and bounds.

## Release evidence
Record exact commands, environment, fixtures, results, and unresolved limitations. A release needs a successful export/restore round trip on a fresh volume, restore crash-recovery rehearsal, authorization checks, and core keyboard/mobile journeys. Scan shipped dependencies and model licenses before distributing a Docker image. Do not call a release complete while a required check is skipped without a recorded blocker.

## Multi-user verification added
The suite now includes normal users and an administrator, denied cross-user record/media/mutation access, explicit item and outfit grants, immediate revocation, read-only enforcement, owner labels, profile isolation, independent appearance settings, admin-only installation defaults, default-credential bootstrap, credential persistence across restart, self password change, administrator-issued reset-token redemption/reuse and session revocation. Cross-owner deletion checks ensure reference integrity and prevent private outfit names leaking through previews. Latest run: 16 tests passed with real local image inference enabled. Browser QA checked Black (`rgb(0,0,0)`), regular Dark, independent per-theme accent flags, administrator/login defaults, administration screens and 320px settings layout. Docker execution and aggregate memory remain unverified.

## Management and online inspiration checks
Verify separate Management sections and role-limited visibility; account search/pagination/selected identity; no theme controls in Management and one theme editor in Settings. Check expanded optional style/custom item tags. Ideas requires tags and explicit Search action, preserves query through in-app navigation, handles empty/error/broken-image states, and shows source/creator/license attribution. Mock provider tests cover authentication, tag/consent validation, query normalization, URL/mature filtering, timeout, oversize response, provider and local rate limits, and page bounds. Test live provider connectivity separately without transmitting user data.

## Cohesion acceptance checks
Verify all five schema stops/defaults and invalid values; per-account persistence and old-preference defaults; exact/related/unrelated/missing style tags; tonal, analogous, traditional complementary, three-family triadic, neutrals and anchor presence (including secondary accents). A second color cannot satisfy a three-family triadic request. Cover coordinated alternative selection, strict no-match versus explicit closest-match, hard exclusions/locks, deterministic output and bounded large-wardrobe search. Browser-check drag/tap/keyboard snapping, preset buttons, theme accent, conditional anchor input, saved values after reload, below-threshold notices and 320px overflow. No real inventory or account preferences need modification for verification.

## Inspiration redesign checks
The API accepts omitted/empty tags and category-only searches, while rejecting empty tag strings, more than ten tags, excessive lengths, invalid filters and missing online consent. Existing provider isolation/limits/security checks still apply. Browser-check all 14 styles visible, click/keyboard select and deselect, custom Enter/Add/pending-search inclusion, chip removal, max-limit recovery, clear/reset, default no-tag Explore enabled, preserved in-app state, More filters containing no tags, stale result notice and 320px wrapping. No remote request should occur merely from selecting a chip.

## Whole-app review and server safeguards — 2026-11-18
See UX_REVIEW for the current screen-by-screen audit. Validate named/read-only dialogs, saved-outfit and picker search, persistent strict-generation feedback, presets and advanced summaries, keyboard tab semantics, addressable sections and mobile Escape/focus handling. Shared viewers must have no save/favorite/delete affordances. Fresh private-web bootstrap now requires a password of at least 12 characters and a canonical HTTPS origin; existing accounts/legacy migrations remain preserved. Server/Portainer manifests and storage/proxy instructions live in DEPLOYMENT.md. Manifest validation does not prove a running deployment or memory budget.
