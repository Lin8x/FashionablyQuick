# Product specification

Current-state note (2026-11-18): this file includes target requirements beyond the early implementation. Use [STATUS.md](STATUS.md), [DEPLOYMENT.md](DEPLOYMENT.md), current source and generated [OpenAPI](openapi.json) for actual behavior. Multi-user ownership, Black/account themes, automatic Docker-model bundling, optional Inspiration tags and graded cohesion supersede older single-owner or manual-model examples.

## Outcome
Make “what should I wear?” easy using an owned wardrobe and cosmetics collection. The core loop is capture → review → closet → compose/generate → preview → save/wear. Favor three clear actions over a large form. The application must be useful with ten manually entered items and no analysis service.

## Deployment and ownership
Support local Docker hosting and a private web deployment of the same application. Data resides on the host's persistent volume. A user opening a remotely hosted installation must see that their collection is stored on that server. Local backups download to the browser device; server-side snapshots are a separate operation. Document these locations in the backup screen.

Initial deployment has a single owner. A public installation requires authentication; local mode binds only to loopback by default. No telemetry, advertising, purchase suggestions, or external photo uploads by default.

## Primary flows and acceptance criteria

### Capture and review
1. Add an item using the camera, file picker, or manual entry. Camera access is optional; HTTPS or localhost is required by browsers for camera access. Support desktop and mobile browsers.
2. Accept one or more views, optionally including a garment label, product label, or detail shot. Choose one primary photo. Front/back images belong to one item unless the user splits them.
3. Immediately create an editable draft and show processing progress. Background removal creates a transparent derivative. Keep the original available for comparison and reprocessing.
4. Suggest category, dominant/accent colors, aesthetic tags, and optional label text/brand candidates. Suggestions carry confidence and provenance. Unknown is a valid outcome. Fabric and dimensions require user/label evidence.
5. Require only a nonblank name to save. Permit photo-free items and incomplete categorization. An unreviewed item may be saved but excluded from automatic generation until it has a usable category.
6. Put name, category, photo, and colors first; reveal brand, tags, measurements, fabric, season, care notes, and product details under optional sections. Allow confirmation or rejection per suggestion.

Acceptance: denial of camera permission, unsupported images, no garment detected, a multi-item image, failed background removal, and unavailable models all have manual recovery. The user never loses their draft because a job fails.

### Closet
Grid/list views show cutouts, names, category, availability, and selected colors. Search names, brands, and tags. Combine filters for category, color family, style, season, and availability. Clear filters visibly. Sort by name, newest, recently worn, and least worn where data exists.

Edit any user field; reorder photos; archive, mark in laundry/unavailable, or delete an item. Deletion previews affected outfits. Default to archive for items with outfit history. Duplicate-looking photos produce a suggestion, never automatic merging. Show a useful empty state with Add item and optional clearly labeled demo data.

### Measurements
Ask only when a measurement-based feature is requested or from Profile. Accept metric/imperial input and store canonical millimeters with original input metadata. Allow fields to be omitted or deleted. Explain body versus garment measurements and flat versus circumference measurements.

Missing body measurements disable only numerical body-to-garment comparisons and any future personalized fit tools. They do not block generation, cosmetics, closet access, or the generic silhouette. Incomplete measurements gate comparisons individually. Measurements alone do not establish fit.

### Daily selection
Choose an occasion, mood, aesthetic, and optional temperature/rain context entered manually. Default to “everyday” with no forced aesthetic. Select Generate or choose a saved outfit. Filter unavailable items; optionally prefer less recently worn pieces. Let users lock a piece, exclude pieces, request another suggestion, or edit the composition.

Acceptance: generation uses only owned, active, available items; respects exclusions and locks; returns explanations when constraints cannot be satisfied; never invents a garment. A complete outfit may omit cosmetics and accessories. Manual compositions may be unconventional and must remain saveable.

### Outfits and preview
Compose garments into named slots on a generic silhouette, add cosmetic products to a companion look panel, adjust layering and cutout placement, and save. Offer neutral silhouette choices without inferring gender or body shape. Show fallbacks when photos are absent. Warn when items are archived, unavailable, missing, or deleted. A saved outfit is a reusable reference to inventory, not a duplicate inventory entry.

Record optional “worn on” dates and notes; do not record wear automatically when a user merely views a suggestion. Store history separately from outfits so later edits do not rewrite what was worn.

### Backup and restore
Export a versioned archive containing database records and original/derived media. Preview archive contents and validation errors before restore. Support merge and replace with explicit conflict rules. Create a recovery snapshot before applying either mode. Allow download of failed import reports without exposing secret paths. Restore must be staged and recoverable if interrupted.

Cloud-drive upload can initially happen outside the app using the exported file. Later direct integrations require informed opt-in, encryption decisions, status, failure recovery, and credential revocation. A browser tab closing must not cancel a server-side export.

## Boundaries
No shopping marketplace, social feed, gender classification, automatic weather/location access, medical advice, inferred body dimensions from a photo, guaranteed cosmetic compatibility, or virtual fitting promise. Expiration and period-after-opening reminders are organizational aids using user-entered dates and label data. Unknown dates stay unknown.

## Release-level success criteria
- A new user can manually save an item with only a name and create an outfit without optional profile data.
- A supported photograph can be processed locally, corrected, and retained across Docker restarts.
- A collection exported on one installation restores with every referenced original and no broken outfit references on another compatible installation.
- Every important operation is keyboard accessible and usable at 320 CSS pixels wide.
- Processing failures, low disk space, and interrupted restores produce actionable states without silently discarding previously saved data.
