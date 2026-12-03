# Functional and security review — 2026-11-16

This is a focused code and automated-test review, not a penetration-test or certification claim. Docker socket access requires interactive sudo in this environment, so the running user container and the original shirt photo were not inspected or modified.

## Findings addressed

| Finding | Resolution |
| --- | --- |
| Background processing was optional infrastructure: Docker contained dependencies but not the model | Docker now downloads the pinned/checksummed model during build and supplies its runtime path. Enabled uploads queue automatically; existing eligible photos are backfilled. Native/local runs still require the documented Python environment/model. |
| Worker overwrote the only thumbnail; UI could keep displaying an original after completion | Separate `.cutout.png`/`.cutout.webp` derivatives, retained originals, authenticated item-specific image selection, and lightweight version polling. |
| No per-item processing opt-out | Enabled by default; disabling stops work for the item, clears queued work and selects original media. Re-enabling allows processing again. |
| Generator ignored jackets/coats entirely, and fixed slots could not express layering | Explicit counts and totals, zero-count slots, multiple outer layers, lower-half type, separate cosmetic inclusion and persistent per-account preferences. Impossible locks/counts report errors; shortages yield partial results. |
| Shorts/skirts had no distinct lower-half categories | Added categories plus a combined Lower half filter. Old mislabeled items need manual recategorization; no fabricated image classification. |
| Manager/delegation model was absent | Named-target, non-transitive management permissions for non-administrator accounts; no ability to grant oneself broader rights or manage an administrator. |
| Reset issuance could be used as a current-password bypass by the signed-in account | Self-issuance is rejected; use Change my password. Other-account issuance requires fresh actor password and enrolled TOTP/recovery verification, with a permission recheck afterward. |
| Session records lacked inspectable/revocable device metadata | Opaque device IDs, bounded display labels, creation/expiry times and account-authorized session revocation. No session token/hash returned to the browser. |
| MFA removal for delegated targets needed an explicit security gate | Verify the acting manager's password and enrolled second factor; recheck delegation; remove only the authorized target's MFA and revoke all target sessions. |
| File metadata parsing preceded format rejection | Check JPEG/PNG/WebP signatures before handing uploads to the decoder; continue enforcing decoder/pixel/byte limits. |

## Tested security boundaries

Cross-user direct record access, shared read-only writes/deletion, media access and revocation, account-private profile/preferences, username collisions, CSRF/origin checks, TOTP/recovery one-use checks, reset token/session invalidation, stale deletion previews, archive checksums/path rejection, manager target isolation and session revocation have executable integration coverage. New tests also cover no-shirt/two-outer-layer requests, shorts filtering, stored counts and default/per-item background-removal state. Real-model tests exercise a synthetic shirt cutout; representative real clothing/cosmetics quality remains unverified.

## Important limitations / remaining work

- The requested `admin` / `fashion` bootstrap is a known default, suitable only until the operator changes it. Public hosting needs replacement credentials and HTTPS. No claim that a weak/default password is safe.
- TOTP/account state and portable exports are not encrypted at rest by the app. Restrict host/volume access and protect backups. Removing an item does not remove downloaded backups, wear snapshots or historical SQLite pages.
- Registered devices are authenticated browser sessions, not cryptographic device enrollment or passkeys. Revocation signs out that session; a person who still has valid credentials can sign in again.
- Native/manual model installations can be missing. Jobs remain visible rather than pretending removal succeeded. Local inference may fail or produce a poor mask; retries are bounded and originals remain available.
- Docker rebuild, bundled-model integration on a Docker host, worst-case aggregate RAM and real-photo quality still need deployment verification. A small synthetic inference test does not establish the 900 MB target.
- Silhouette preview is illustrative; multiple layers can overlap in a 2D composition. It does not simulate drape or establish that garments physically fit together. Structured garment measurement comparisons, true placement editing, OCR/brand/fabric/style classification and PAO reminders remain incomplete.
- Backups remain bounded JSON v0 with merge-only restoration. Full installation backup/restore, large streaming archives, fault-injection recovery and comprehensive accessibility/browser-matrix checks remain release work.
- Management and reset actions do not yet have a dedicated durable security-audit trail. Host/proxy login controls and operational monitoring remain important for remote installations.
- The user can change an accent freely, including low-contrast combinations; a formal contrast guard for custom colors remains future work.

Final verification: 20 integration tests passed, including real-model backfill, explicit layering, saved preferences, delegated-device isolation and freshly verified delegated MFA removal. Production npm audit: zero known vulnerabilities. Python/native-image dependencies were not independently vulnerability-audited in this pass. The general foreground model is not a garment-only/person-removal model; a photograph of someone wearing clothing may retain the person. Photograph a single item against a plain background for the most useful cutout. The browser upload picker stalled, so upload-through-browser completion remains a QA gap even though the image API/worker tests pass.

## Current deployment/UX additions — 2026-11-18
Fresh server bootstrap now requires a password of at least 12 characters and the exact HTTPS origin is validated before opening storage. Existing accounts retain their credentials across env changes. Complete server/Portainer configurations keep explicit external volumes and loopback/no-published app ports. Tests cover rejection, Secure cookies and account preservation. Shared read-only records now have view-only UI controls; backend authorization remains unchanged and authoritative. This is a targeted change review, not a new full dependency/CVE audit. See UX_REVIEW and DEPLOYMENT for the review/deployment boundaries.
