# Current UI/UX contract

Updated 2026-11-18. See UX_REVIEW.md for the full-app review and STATUS.md for verification. This file describes the current direction, replacing older ivory/green promotional designs and append-only theme/tag instructions.

## Design and navigation

A compact tool with system fonts, restrained borders and clothing imagery as content. Black is default; Match system, Dark, Midnight, Forest and Light remain available. Theme/accent tokens apply to cards, inputs, dialogs and previews, saved per device in Settings → Appearance. No external font/CDN or decorative AI image dependency.

Workspaces are Closet, Today, Outfits, Inspiration and Settings. A command palette (Ctrl+K / ⌘K) reaches every section and common actions. URL fragments preserve the current section on refresh/back/forward. Current navigation is exposed to assistive tech; a skip control and focused workspace heading support keyboard users. On narrow screens, a modal-style navigation drawer supports outside dismissal, Escape, focus containment and focus return. Changing sections closes it; expanding to desktop dismisses it.

## Today

Generate appears at the top of a working setup card, with occasion/style context beside each other where space permits. Cohesion and total clothing-piece count remain visible. Layer presets cover separates, jacket and one-piece; advanced counts/type are under Layers & categories with a visible current summary. Optional color palette/anchor detail has its own summary. Cosmetics/closest-match switches remain explicit. Preserve zero tops, multiple outer layers and saved totals.

The five-stop range control supports pointer, preset buttons and keyboard. Percentage/name/help stay visible. It expresses matching strength, not aesthetic truth. Both style/color signals are evaluated; hard exclusions/availability remain independent. Generation disables its own criteria while running. Changing criteria clears the old candidate. Strict failures and partial shortfalls remain inline, rather than disappearing only in a toast. Results keep a silhouette, selected items, lock actions and save/wear controls. Large-screen previews may stay visible while the setup scrolls; narrow screens stack naturally.

## Closet and item review

Search, category chips, favorites/sort and current/archived views are working controls; collection-empty guidance differs from no-filter-matches. Owner/shared/availability states are visible. Shared records open view-only, with no unsupported favorite/save mutation. A named native dialog manages keyboard focus and busy close protection. Name is required; optional tags and all built-in styles remain visible. Secondary measurements/material/expiry/notes may be disclosed.

Photos show real pending/failure state, original/cutout preference and editable color suggestions. No fake progress/confidence or inferred garment dimensions. Turning removal off restores original bytes; color repicking uses foreground only. Forms retain edits after a save error. Durable draft persistence across reloads is not implemented.

## Outfits

Saved looks have name/occasion/owner search and explicit no-results feedback. First-use creation guidance appears only for an empty collection. Composition has a searchable item picker, selected states/count, editable name/occasion/notes and a silhouette; use at most 30 pieces. Missing/unavailable references are disclosed. Shared outfits offer viewing/close instead of invalid save/delete controls. Owned outfit deletion confirms and preserves clothing. Previews remain illustrative, with no sizing/drape guarantee.

## Inspiration

Use full available panel width for category choices, search, all 14 style chips and eight detail tags. Tags are optional; category-only or free-text exploration is valid. Selected chips can be removed and custom tags added through Enter/Add; clear/reset are distinct. New tag options disable at the ten-tag limit while existing selections remain removable. Pending custom input is included in Explore. Tag groups never live inside disclosures; only secondary occasion/color/provider controls may be collapsed.

No remote search until Explore. Keep provider disclosure, attribution, source links, bounded pagination, broken-image fallback, retry and empty states. Show when filters changed since displayed results. External Pinterest/Openverse searches are explicit links. Results are not closet ownership, availability or fit claims.

## Settings

Use native buttons with proper tablist/tab/tabpanel semantics, roving focus and arrows/Home/End. Settings: Appearance, Sync & devices, Data, Backups, Measurements, About. There are no accounts: the server operator's page (/admin) is separate and never shows closet contents.

Sync & devices shows each paired device with its fingerprint; pairing compares fingerprints on both screens, and removing a device asks first and rotates the closet key. Conflicts are listed with plain choices (keep current, use the other, restore, keep deleted). Data export/restore and deletion retain explicit scope, previews, revisions, typed DELETE and backup/history notices. Measurements are optional reference data.

## Shared accessibility and state rules

Visible labels, keyboard focus, semantic native controls and text alongside colors. Main actions/touch targets remain usable at 320px; chips wrap and advanced forms stack. Dialog footers remain reachable while scrolling, and busy actions cannot be accidentally duplicated/closed. Respect reduced motion. Announce async state and retain form errors; do not communicate errors only through color. A transient generic toast supplements rather than replaces consequential form/generation feedback.

Authentication failure must not discard a saved inventory. Revision conflicts require reopening the newer record. Storage-full, provider outage, unavailable model and empty search have clear recovery paths. Do not imply offline browser synchronization or durable draft autosave. Detailed cosmetics application compatibility, reliable try-on and full history editing remain separate future work.

Item/outfit editors ask before discarding unsaved edits on explicit close/Escape; declining keeps the dialog and draft open. Busy saves block closing. This protects the mounted draft but is not durable autosave across browser reloads.

Backups: download an encrypted file first (optional recovery passphrase with a strength meter), then restore with a preview (counts, identical, kept-as-is conflicts) and a separate confirmation; no record changes at preview. Automatic backups state when they run (while the app is open), how many are kept and the last result. Storage targets (WebDAV, HTTP PUT, S3-compatible) each have Test connection; their credentials stay on the device and are never shown again in full.

Provider setup help is secondary expandable content on forms and cloud cards. Include numbered steps, official setup/permission/pricing links and precise limitations for each supported provider. Do not offer unsupported providers in the selector.
