# Current implementation status

Updated 2026-11-18. Version 0.1.0 remains an early runnable application. This document describes implemented behavior; broader target requirements are not completion claims. Earlier dated status is preserved in HISTORY.md.

## Implemented

| Area | Current behavior |
| --- | --- |
| Runtime | Static React/Vite client, Fastify/Node 24 API, built-in SQLite, filesystem media, local CPU image worker |
| Inventory | Name-required/manual or photographed clothing/cosmetics, categories/tags/colors/metadata, revisions, availability, favorites/search/sort |
| Images | Default-on local background removal, retained original/cutout derivatives, opt-out restoration, foreground-only perceptual primary/secondary repick and editable suggestions |
| Accounts | Username/password, first-boot env admin, legacy migration, display name, TOTP/recovery codes, password changes, short-lived reset tokens, registered-session listing/revocation |
| Authorization | Immutable ownership, per-user profile/preferences/themes, admin visibility, whole/specific read-only grants, referenced-item sharing, target-specific delegated management |
| Today | Strict/closest generation, explicit layer/type/total preferences, zero tops/multiple jackets, cosmetics separate, saved cohesion/palette/anchor, deterministic bounded search and lock preservation |
| Outfits | Named compositions, optional occasion/notes, searchable lists/picker, approximate silhouette, missing-reference warnings and read-only shared views |
| Inspiration | Visible optional style/detail/custom tags, category/text exploration, safe attributed Commons/Openverse search, explicit external requests and Pinterest search links |
| Settings | Personal/global default appearance, account/MFA/devices, bounded export/merge restore, confirmed deletion and optional measurements |
| Management | Permission-gated internal sections, searchable/paginated accounts, devices/resets/delegation/sharing |
| API | Generated OpenAPI for implemented cookie/CSRF endpoints; versioned runtime validation |

## Whole-app UX pass

Today now exposes its primary action before advanced settings, keeps cohesion/total visible, offers layer presets and uses summarized layer/palette disclosures. Strict failures persist inline. Existing tags stay visible. Workspace navigation survives refresh/back/forward, marks the active page and supports keyboard/mobile focus. Native dialogs are named and busy-aware. Shared item/outfit views do not advertise unsupported mutations. Settings/Management use keyboard tabs. Search is available in saved outfits and composition, and Inspiration uses the available form width. UX_REVIEW.md records findings and limits.

## Deployment documentation and safeguards

README, docs index, agent contract, user guide, UX and run/operations guides are consolidated. DEPLOYMENT.md covers server Docker CLI, complete server Compose and Portainer Docker Standalone paths with real manifest/env/Caddy examples, image distribution, exact origin, persistent/existing volumes, proxy networks, backup/restore, upgrade and troubleshooting. Local Compose remains compatible with its existing volume. Fresh server bootstrap rejects a missing/short admin password and a noncanonical HTTPS origin; existing accounts are preserved. The Portainer manifest uses a prebuilt image and publishes no app port.

## Validation

Production TypeScript/Vite build and 40 integration/unit tests pass with the real local model enabled. Tests include bootstrap/origin rejection, Secure cookies and account preservation in server mode, multi-user isolation, grants/media revocation, reauthentication, image/original/palette behavior, deletion/restore and cohesion/search bounds. Local/server/Portainer Compose files pass CLI config validation; this does not contact the daemon or constitute deployment. Disposable browser checks cover sign-in and owner/viewer navigation, layer presets and persistent strict failure, saved-outfit/picker search, named read-only item/outfit views with no invalid mutation controls, Settings/Management keyboard tabs, Black/Light switching, URL refresh, and 320px Today/Outfits/Inspiration layouts (305px document width, all 14 style tags present). The mobile drawer restores focus to its toggle on Escape. A native confirmation used during the draft-close test blocked that preview browser; the final code replaces the new draft guard with inline Keep editing/Discard changes controls. The inline keep-editing interaction still needs a manual check because that browser session could not complete it. Latest frontend build succeeds; other destructive/security flows were not exercised on real data. Past model/browser results are in HISTORY.md.

## Remaining limits

- Docker image execution, actual server TLS/Portainer rollout, stopped-volume restore drill and peak cgroup RAM remain unverified here because Docker access needs interactive sudo. The 900 MB app-container cap is not measured success.
- Preview is approximate composition, not accurate fit/drape/photographic try-on. Dimensions, brand/fabric/style recognition from imagery are not implemented claims. Body measurements are reference data.
- Image masks can be poor, especially clothing worn by a person. Palette results depend on stored/isolated image quality; retain editable originals. Full browser file-upload completion remains a prior QA gap, while API/worker real-model tests pass.
- Portable JSON v0 exports cap original photo bytes at 24 MiB; merge restore skips existing IDs. Compressed owned-collection download/staging and an optional operator-configured rclone uploader are implemented; one-click provider OAuth and streaming archives/full conflict replacement remain pending. Full installation recovery uses the stopped data volume.
- Accounts/items are authorization-scoped but large list rendering/search is mostly client-side; account pagination bounds rendering rather than database transfer. Scoped API bearer tokens, complete history browsing/editing and sophisticated cosmetics application/PAO rules remain pending.
- Heuristic cohesion is not objective fashion accuracy. Search is bounded; missing tags/colors and saved default swatches can reduce useful matching. No external AI/inference is required.
- Inspiration providers can fail/rate-limit or return irrelevant/historic imagery. Commons lacks Openverse's mature flag. No Pinterest scraper/integration, saved inspiration board or durable search history is claimed.
- Forms do not autosave durable drafts across full reloads. Comprehensive assistive-technology/WCAG and load/security audit remain release work; browser keyboard/layout checks are narrower evidence.

## Cloud backups

Settings → Backups supports up to 12 independent named S3/Drive/OneDrive destinations, including repeated providers, in-app setup or read-only Docker object/array overrides. Each account can upload to one/all, check its own cloud files, compare cached provider modification dates and preview import from any source before confirming the existing scoped merge. Latest checked file badges include ties; unknown/unreachable sources are explicit. Singleton configuration/OAuth state migrates to legacy. Credentials stay hidden, settings changes require current admin proof, and transfer/decompression/metadata work is bounded. Drive/OneDrive require imported OAuth tokens; snapshots remain manual. Full cloud restore rollback, one-click OAuth and automatic snapshots are not claimed.

Verification: production build and 40 automated tests pass, covering independent configuration, Docker arrays/locking, scoped preview/merge, date comparison/ties, unreachable/missing files, damaged/oversized/gzip expansion rejection, credential redaction and singleton migration. Provider operations use an in-memory stub in these tests. Disposable fake-provider browser checks passed for newest S3 versus older Drive, check-all, older-source preview/cancel/merge, conflict counts, unchanged IDs on repeat merge, focus recovery and 320px card layout. Real user data was untouched. See UX_REVIEW.md for audit scope. Live cloud credentials/uploads/downloads/restore, Docker image execution and combined app+rclone peak RAM remain unverified.

## Provider and Portainer review

Official documentation was checked for provider fields, Drive scopes/root-folder semantics, OneDrive drive ID/type and S3 existing-bucket permission behavior. Added expandable setup/official-guide links on provider forms/cards, pinned Docker rclone to 1.76.0, skipped S3 bucket checks/creation and rejected empty or malformed OAuth values. Tests verify generated provider settings. BACKUP_PROVIDERS.md distinguishes supported providers from suggested future R2/B2/WebDAV/SFTP adapters. DEPLOYMENT.md explains GitHub source → manually built GHCR image → Portainer Git stack. The new workflow is manual-only, linux/amd64, not executed/published here. Credential/tool directories are excluded from source/build context. Browser review used fake providers to check S3/Drive guide disclosures, link targets and 320px wrapping. Live OAuth/cloud/Docker/GHCR/Portainer/RAM remain unverified.
