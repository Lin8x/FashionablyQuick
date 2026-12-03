# Operations and security boundaries

Use RUNNING.md for local/native setup and DEPLOYMENT.md for server Docker/Compose/Portainer, reverse proxies, backup commands, upgrades and host recovery. Current coverage is in STATUS.md; old dated instructions live in HISTORY.md and are not operating guidance.

## Runtime

One Node 24/Fastify process serves the built React frontend and versioned API. SQLite/media/recovery state reside on `/data` in Docker. The image runs as `node` (UID/GID 1000) and bundles a checksum-pinned U2NETP CPU model plus Python/ONNX/NumPy/Pillow. Native installs may be manual-only until configured. Image requests/jobs and inference are bounded; originals and cutout derivatives remain separate. Static React executes in the browser, not as a separate production server.

The app container has 900,000,000-byte memory and memory+swap limits, two-CPU allowance, PID bound, dropped capabilities and no-new-privileges. V8 old-space is 160 MB, which is not the whole process/container footprint. No verified aggregate peak-RAM claim exists. Monitor `docker stats` and OOMKilled state during actual photo inference. Browser, proxy, Docker daemon, build and backup helper memory are outside the app cap.

## Deployment and access

Local mode accepts loopback Host names and root Compose binds 127.0.0.1. Server mode requires canonical HTTPS APP_ORIGIN, trusted TLS proxy and Secure cookies. Fresh server bootstrap needs a strong password; old accounts are preserved. Keep one app replica per volume. Separate server and Portainer files are complete deployment alternatives; do not merge them with the local file or blindly create a new data volume during an upgrade.

Cookie sessions plus CSRF/Origin checks protect mutations. Password hashing, TOTP replay protection/recovery codes, session revocation, scoped store access, media authorization and shared-record mutation rejection are covered by tests. Scoped integration bearer tokens are not implemented. Proxy/client IP handling is not fully production-tuned for large installations; the server may see multiple users through one proxy IP. Set proxy body/time limits for file upload and 48 MiB JSON restore requests (a 64 MiB proxy request limit leaves envelope headroom); the API still enforces its own smaller per-file/data bounds.

## Data and privacy

Account IDs own records. Admins can manage all clothing/outfits; assigned managers only authorized accounts; read-only sharing never grants mutation rights. Wardrobe grants do not share passwords, MFA, profiles or sessions. Exports include visible collection data and are sensitive. Full volume archives include accounts/MFA/grants/preferences and must be protected. Portable JSON exports are capped at 24 MiB original photo data and merge restore skips existing IDs. They are not complete installation backups.

Do not send photos/measurements to external services by default. Local model processing stays on the host. Inspiration explicitly sends only submitted search/filter text to its selected public provider and loads remote thumbnails; it is optional. No direct cloud-backup connector is implemented. Do not log cookies, passwords, MFA tokens, request bodies or archive content. Existing Fastify logs include request IDs/paths/status and should be access-controlled.

## Recovery

Back up the stopped entire data volume before schema upgrades; preserve the old image and matching backup for rollback. Restore to a new empty volume, verify it and retain the original until successful. Do not prune volumes or use `down -v` during ordinary maintenance. Bind mounts require correct UID/GID access rather than world-writable modes.

Self password changes and authorized one-use reset tokens preserve TOTP; lost authenticator recovery uses recovery codes or authorized fresh-proof removal. Host recovery is privileged installation access. Environment admin variables are bootstrap-only and are not a password-reset mechanism.

Processing failure: inspect item/job status, worker/model paths, free storage and memory. Preserve originals. API conflict: reopen the latest revision; do not blindly replay destructive writes. Provider failure: retry or use external search; local inventory and Today still work. Empty closet after a move: inspect mounted volume and signed-in account before changing data. Registry DNS failure occurs before app compilation; see DEPLOYMENT troubleshooting rather than editing app code or unrelated runtime DNS options.

## Verification boundary

Local API/schema/build/model checks and disposable browser checks are separate from a real Docker rollout. Compose config validation proves interpolation/structure only. Docker access currently requires interactive sudo, so an image build, Portainer deployment, TLS routing, volume recovery drill and container-memory measurement are not claimed as performed. Source/dependency audit results are dated evidence in REVIEW/HISTORY, not a current guarantee. Authentication, export, restore and ownership changes require meaningful integration checks; reversible UI copy/layout changes use build and browser QA.
