# Using FashionablyQuick

The application stores its database and photos on the application host. Your phone/browser connects to that host; browser storage is not the durable closet. For local startup see RUNNING.md; server operators use DEPLOYMENT.md.

## Sign in and navigate

Fresh local installations use the configured administrator (default admin/fashion). Fresh servers require an explicit strong password. Existing accounts keep their credentials through upgrades. Sign in with username/password, adding an authenticator or recovery code only if enrolled.

Use Closet, Today, Outfits, Inspiration and Settings. Management appears only for admins or assigned account managers. Sections have URL fragments so refresh/back/forward retain your workspace. The mobile navigation has a close button, outside dismiss and Escape support. Keyboard users can skip to the workspace and switch Settings/Management tabs with arrow keys/Home/End.

## Closet: add and find items

1. Choose Add item. Only the name is required. A category helps generation; use custom tags, style choices, brand, colors, size/material/measurements or cosmetic metadata as useful.
2. Optional style and custom tags are visible; they never block saving. Less frequently used measurements/material/expiry/notes are in additional details.
3. Add JPEG, PNG or WebP photos (up to 12 MiB each, eight photos/item). Mobile browsers may offer a camera. Orientation and location metadata are normalized on upload. Save can finish while local processing runs.
4. Background removal is enabled by default. The original is retained. Disable the item switch to restore the original immediately and after saving; re-enable to use the processed cutout when ready. Pending/failed jobs remain visible. Docker builds include the model; native installs need the operator's worker setup.
5. Repick primary & secondary colors analyzes isolated foreground and ignores transparent background pixels. Similar shades are grouped, and a second color is optional. Review editable suggestions and save them deliberately. It does not identify a brand/fabric or infer real-world dimensions.

Search names, brands/tags/styles; use categories, favorites, sort and Current/Including archived views. Laundry/unavailable items remain visible inventory but are excluded from generation. Shared items are labeled and open as view-only; their owner controls edits. Administrators and delegated managers may edit records within their management permissions. Save errors preserve the form; revision conflicts require reopening the newer record.

## Today: build a look from your closet

Generate is near the top. Choose occasion/style, then refine the visible cohesion slider or total piece count. Layer presets quickly choose separates, a jacket or a one-piece. Layers & categories shows an explicit summary and expands to counts for tops, outer layers, lower half, one-pieces, shoes and accessories plus lower-half type. Zero shirts and multiple outer layers are supported. A pair of shoes counts once; cosmetics are separate. Extra total pieces above explicit counts are accessories.

Outfit cohesion snaps to 0/25/50/75/100, with Balanced 50 default. Lower allows freer mixing; higher asks for closer style/color relationships. Color palette expands optional tonal, analogous, complementary, triadic or automatic harmony, and an optional anchor color. Saved tags/swatches drive a heuristic, not an objective quality rating or a fit guarantee. Missing style metadata is uncertain. Measurements and internet are not required.

Generation is strict by default: unmet counts/type/occasion/cohesion return no outfit, with persistent feedback. Allow closest match permits a partial result and names shortfalls. Availability, exclusions, avoided/expired items and contradictory locks remain hard. Large searches are bounded; another seed can reveal a different combination. Lock a selected piece to keep it on regeneration. Changing parameters clears the prior candidate. Save a result with Make it an outfit or explicitly record I wore this.

## Outfits: save and reuse

Search saved outfits by name, occasion or owner. New outfit opens a searchable item picker and approximate silhouette. A composition can include clothing, accessories and cosmetics. Add a name and optional occasion/notes, select pieces and save; the picker supports at most 30 items. Missing/unavailable references are flagged rather than silently removed from the record's history. Shared outfits open view-only and do not offer deletion to viewers. Deleting an owned saved outfit leaves its closet items intact and asks for confirmation.

The silhouette is an illustrative arrangement of cutouts, not a photorealistic try-on, drape simulation or sizing prediction. Pattern scale and overlaps can be approximate. Account measurements are reference values and do not unlock an unimplemented fit engine.

## Inspiration: browse beyond your inventory

Explore a category immediately, enter search text, or select visible style/fabric/fit/season tags. Tags are optional; all 14 built-in styles are visible. Click a tag again to deselect, remove selected chips, or use Clear tags. Add your own tag with Enter/Add tag; Explore also includes a typed custom tag. Maximum ten tags, 40 characters each. More filters contains secondary occasion/color/provider choices, not hidden tags. Reset search clears the form/results; navigation preserves the mounted view during the signed-in session.

Explore images is the explicit online action. Only submitted search/filter text goes to Wikimedia Commons (default) or Openverse; thumbnail requests contact that provider. Your inventory/photos/measurements are not sent. Results show source/creator/license credits and may include unrelated/historic catalog imagery. They do not imply ownership, fit or product availability. Pinterest/Openverse links open external searches. No remote search occurs on opening the tab or selecting tags. Provider failures/rate limits offer retry/external search; the local closet and Today still work. See IDEAS.md for provider details.

## Settings

- **Appearance:** Black, Dark, Midnight, Forest or Light, with optional accent override for each theme. Saved per account. Inherit the installation default or, as admin, apply the current appearance as the installation/login default here.
- **Account:** change your username/password, enroll and prove a TOTP authenticator, store one-use recovery codes privately, view/revoke your signed-in browser sessions. A device means a browser session, not a hardware trust/passkey registration. Credential changes can sign out sessions.
- **Data:** export visible collection data, preview merge restore or preview/confirm selected/all item deletion. Export supports up to 24 MiB of original photo data. JSON restore skips existing IDs and does not restore accounts/grants/themes; full installation recovery uses a stopped-volume backup. Deletion requires a fresh preview and typed DELETE and shows affected outfits. Existing backup files/history are not erased by item deletion.
- **Measurements:** optional cm/in dimensions, recorded for reference. Closet and generation work without them. No automatic dimension/fit inference is claimed.

## Management

Admins see Users & devices, Sharing, Management access and Add user. Delegated managers see only authorized other accounts under Users & devices. Search/pagination and a selected-account heading make the action target explicit. Own account/device controls remain in Settings.

Sharing grants read-only access to all current/future clothing/outfits or specific records; outfit grants include the minimum referenced item/photo access. Management access grants account management to named non-admin accounts. Managers cannot delegate onward or manage administrators. Sensitive resets/MFA removal require fresh actor credentials; revoking a device signs out that browser session. Removing MFA revokes target sessions. A password reset token lasts 15 minutes, works once, and preserves TOTP.

## Recovery and limits

Forgot your password? Ask an authorized administrator/manager for a reset token, then use Reset password on the login screen. Keep authenticator recovery codes separately. Changing Docker environment credentials is not a password reset. Host-admin recovery and whole-volume backups are in DEPLOYMENT.md.

Forms are not durable drafts across full reloads; save before leaving. Collection exports may include inventory visible through admin/management/sharing permissions; protect exports and installation backups. A network error should be retried without repeating destructive confirmation blindly. Storage-full or processing failures should be resolved without deleting retained originals. Known feature/verification limits are in STATUS.md.

Item/outfit editors ask before discarding unsaved edits on explicit close/Escape; declining keeps the dialog and draft open. Busy saves block closing. This protects the mounted draft but is not durable autosave across browser reloads.

See [collection backups and cloud copies](BACKUPS.md) for the Backups tab, single-file compression and administrator in-app S3/Drive/OneDrive setup, Docker configuration overrides and optional external uploader.

Cloud copies: Settings → Backups supports multiple destinations. Use Check cloud dates to compare checked file times; Preview import on any card opens a source-labeled merge review, and Confirm merge import applies it. Older copies remain selectable. Latest checked file is based on provider time, not content comparison. Unknown/unreachable destinations may be newer. Existing IDs are retained. See BACKUPS.md.
