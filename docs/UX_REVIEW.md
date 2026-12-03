# UI/UX review — 2026-11-18

This review covers the implemented application. Verification and remaining limits are recorded in STATUS.md. Product specifications describe broader future work; they are not completion claims.

| Area | Finding | Change in this pass |
| --- | --- | --- |
| Navigation | Refresh loses the workspace; mobile menu has weak keyboard context | Addressable sections, current-page semantics, skip control, focus handling and dismissible mobile drawer |
| Today | Narrow, very long form; Generate below every option; failure only in a short-lived toast | Compact setup, early primary action, layer presets with explicit summaries, optional palette/layer detail, persistent feedback |
| Styling | Important cohesion slider mixed with every technical option | Keep slider visible; disclose palette detail with an active-value summary |
| Closet | Shared records look editable; misleading My pieces label for admins | Explicit shared viewing and read-only controls, accurate inventory labels |
| Item entry | Modal unnamed to assistive tech; busy/readonly states inconsistent | Named native dialogs, view-only shared items, busy close protection, inline draft-discard choice, visible optional tags retained |
| Outfits | No saved-outfit or composer search; shared outfits offer invalid mutation actions | Searchable saved list and picker, missing-item warnings, view-only shared composition |
| Inspiration | Full-width panel still inherits a narrow form rule | Let the search and all tag groups use available width; maintain optional visible tags and explicit online action |
| Settings | Sections are visually tabs but not keyboard tabs; unsafe actions mixed with ordinary preferences | Reusable keyboard tabs; keep Appearance/Account/Data/Measurements and explicit data-deletion confirmation |
| Management | Same tab issue; account focus is important with many users | Keyboard section tabs; retain account search/pagination and clearly scoped security actions |
| Feedback | Errors/strict failures can disappear before users act | Persistent generation feedback; retain inline form errors and dismissible generic notifications |
| Deployment | Contradictory instructions and missing server/Portainer path | Consolidated current docs, complete server/Portainer manifests and environment examples |

## Interaction rules

Black is the default; theme/accent preferences are per account, with admin-controlled login/new-account fallback in Settings → Appearance. Use plain labels and short contextual help. Keep one primary action per working area, reachable before advanced options. Do not collapse tags. Native range, disclosure, file chooser and dialog behavior are preferred over heavy UI libraries. Keep keyboard focus visible, options operable without dragging, and controls within a 320px viewport.

Shared views must not advertise unsupported editing. Admin/delegation visibility does not replace backend authorization. Destructive data actions retain their current preview, revision checks and typed confirmation. Review/testing never authorizes deleting actual inventory or changing actual account permissions.

## Explicit remaining limits

Silhouette previews are approximate compositions. No accurate fit, fabric/brand recognition, garment geometry or virtual try-on is claimed. Forms do not yet autosave drafts across a full browser reload. User/account lists are authorized but fetched in full before client pagination. Native file upload works through the browser; the last full upload browser test stalled, while API/worker upload and real-model behavior are covered by integration tests. Large archive streaming, scoped API tokens and built-in cloud backup remain pending. Portainer deployment and total container peak RAM require a Docker host test; manifest validation alone is not a running deployment.

## Verification from this pass
Build and 40 automated tests pass, including real-model inference and new server-origin/bootstrap checks. Local/server/Portainer Compose config resource/storage/exposure checks pass without contacting the daemon. Browser coverage includes presets/strict feedback, saved outfit/picker search, role-correct shared views, keyboard tabs, theme switching, route refresh and mobile drawer/layout. The old native unsaved-close confirmation blocked a preview browser; it was replaced with inline controls. Interaction of the final inline keep-editing prompt is a remaining manual-QA check; no successful decline/recovery interaction is claimed. No actual inventory/accounts/grants, live Docker service or external server deployment were changed.

Backup UX: independent named cloud cards show provider, Docker/app source, checked file dates, upload attempts and Latest checked file badges with tie/unknown caveats. Add/edit/view setup is secondary; provider credentials remain hidden. Import preview identifies the source/date and requires explicit merge confirmation, with conflict counts, keyboard focus and cancellation recovery. Check-all and backup-all process sequentially and preserve per-source failures.

Verification: 40 API/model/unit tests and production build pass. Tests cover two independent providers, timestamp comparison/ties/outage/missing metadata, Docker arrays and singleton migration, own-account remote filenames, cross-account preview-token rejection, preview without mutation, explicit merge, malformed gzip/JSON/schema, compressed/expanded size rejection and temporary-file cleanup. Provider commands are stubbed. Disposable browser QA used fake S3/Drive files: newer S3 badge, check-all dates, older Drive preview, cancel keeping one item, confirm adding the missing item, repeated merge preserving existing IDs and focus returning after cancel/apply. Cards were visually reviewed at 320px and desktop widths. No live provider credentials/uploads/downloads, remote restore drill, actual Docker execution or combined peak RAM measurement was performed. Real accounts/inventory were untouched.

Provider-help review: expandable instructions and official links sit beside setup fields and existing destination cards, including Docker-managed cards. S3/Drive disclosures and link targets were verified in a disposable fake-cloud browser; expanded instructions and links wrap at 320px. OneDrive guide content matches official config fields; no live authorization was attempted. Provider adapter tests check S3 no_check_bucket, Drive scope/root, OneDrive ID/type and token expiry; all 40 tests/build pass. New manual publishing workflow was parsed/checked but not run; no registry upload or Portainer deployment is claimed.
