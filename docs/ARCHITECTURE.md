# Architecture and operations specification

Current-state note (2026-11-18): this file includes target requirements beyond the early implementation. Use [STATUS.md](STATUS.md), [DEPLOYMENT.md](DEPLOYMENT.md), current source and generated [OpenAPI](openapi.json) for actual behavior. Multi-user ownership, Black/account themes, automatic Docker-model bundling, optional Inspiration tags and graded cohesion supersede older single-owner or manual-model examples.

Current implementation deviations and limits are listed in [STATUS.md](STATUS.md); this document retains the full target architecture.

## Baseline decision
Use React + TypeScript + Vite for a responsive web client, Fastify + TypeScript for a REST API, SQLite for structured data, host filesystem storage for media/archives, and a Python worker for bounded local image segmentation. Serve the compiled client from the API for a single browser origin. Avoid a separate distributed database, Redis, Kubernetes, or mandatory hosted AI for the initial release. Pin compatible dependency versions when implementing; none are installed yet.

```mermaid
flowchart LR
  Browser -->|same-origin HTTP| API[Fastify API + static client]
  API --> DB[(SQLite)]
  API --> Files[Persistent media and archives]
  Worker[Python image worker] -->|internal job API| API
  Worker --> Files
  API -. opt-in later .-> Cloud[External processing / backup]
```

The API owns all database mutations. A durable SQLite job table is the queue. The worker leases jobs through an authenticated private endpoint/network and posts structured results; it does not share SQLite write access. Media paths supplied by jobs are server-generated IDs resolved within the data root. Workers cannot fetch arbitrary user-provided URLs. Prefer one image worker with bounded concurrency for low-memory hosts.

## Low-memory deployment target
The preferred runtime target is below 1 GB RAM across all application containers, including local background removal. Use a combined planning ceiling of 900 MB decimal, not 1 GiB. Initial allocations: API/static serving up to 220 MB, image worker up to 600 MB, and 80 MB reserve for any additional application container/overhead. These are budgets, not measured consumption; profile and revise allocations while retaining the combined ceiling. Host OS, Docker engine/Desktop VM, browser, image disk size, and build-time memory are separate from this application budget and must be disclosed. A whole machine with only 1 GB physical RAM is a different and tighter deployment constraint.

React runs in the browser as compiled static assets. Production must not run the Vite development server, build watcher, SSR framework, or a separate frontend Node server. Use multi-stage Docker builds so compilers/build dependencies are absent from runtime images. SQLite avoids a separate database process.

Image inference is the primary resource uncertainty. Evaluate a small CPU ONNX segmentation model before committing to Python/model dependencies; do not assume small model files imply small peak RAM. Run one job at a time across segmentation, thumbnailing, OCR, and palette analysis; bound inference resolution, decoder allocations, thread counts, and export/import buffers. Load the model on demand and release it after an idle timeout (recycle the worker process if needed). Avoid resident PyTorch/TensorFlow stacks in the default low-memory profile. Optional classification/OCR must run sequentially and fit the same budget.

Enforce container memory limits and test their aggregate; limits alone do not prove the app is usable. Test decoder memory on large allowed uploads, reduce accepted dimensions or use safe bounded decoding where necessary, and reject images that cannot be processed within budget. Include authentication hashing, concurrent uploads, exports, and restore in peak-memory tests. If no local segmentation model meets both quality and budget, record that as an unresolved release blocker or an explicitly agreed tradeoff; do not silently remove background removal, require cloud processing, or claim the full app meets the target.

## Planned repository layout
`apps/web`, `apps/api`, `workers/images`, `packages/contracts`, `docs`, `tests`, `docker-compose.yml`, `.env.example`. Share validation schemas and generated types; API runtime validation remains authoritative. Add migration files to the API, and a checked-in OpenAPI document generated or validated against route schemas.

## Persistent volume and configuration
Mount `/data` with `db/closet.sqlite`, `media/originals`, `media/derived`, `staging`, `exports`, and `recovery`. Use atomic rename within the same filesystem. Maintain quotas and free-space checks before writes. Do not bake inventory or credentials into images. The SQLite database must use foreign keys, WAL, busy timeouts, short transactions, and a documented backup/checkpoint procedure. Do not place SQLite on an unsupported network filesystem or scale API replicas against one SQLite volume.

Planned configuration: `DATA_DIR`, `HOST`, `PORT`, `DEPLOYMENT_MODE=local|private-web`, `AUTH_SECRET_FILE`, `MAX_UPLOAD_BYTES` (default 20 MiB/photo), `MAX_IMAGE_PIXELS` (40 million), `MAX_PHOTOS_PER_ITEM` (8), `WORKER_CONCURRENCY` (1), `IMAGE_JOB_TIMEOUT_SECONDS` (120), `MAX_STORAGE_BYTES` (optional), and model/provider settings. Reject invalid configuration at startup. Initial backup upload cap: 2 GiB compressed and 10 GiB expanded, configurable for collection size with explicit free-space checks. Limits must be enforced server-side and documented in UI.

## Image pipeline
1. Stream upload to staging under random IDs; check byte size, magic bytes, decoder validity, frame count, and pixel limits. Initial support: JPEG, PNG, WebP, including transparent PNG. Reject animated formats and SVG; offer conversion guidance for HEIC/HEIF until a reviewed decoder is included.
2. Normalize EXIF orientation; strip GPS and other EXIF metadata from retained normalized originals and derivatives. Explain that “original” means the original visual content after privacy normalization, not necessarily byte-identical camera files. Do not retain an extra raw source silently.
3. Create thumbnails promptly; enqueue segmentation and analysis. Photo processing must not execute inside the upload HTTP request.
4. Run a pinned, licensed local segmentation model on a bounded-resolution copy. Record model identity/version and quality outcome. Select the model after checking apparel and cosmetic packaging examples, CPU memory/runtime, distribution rights, and mask quality. Model downloads must be explicit; offline instructions must state where assets are placed and their checksums.
5. Produce RGBA cutout and thumbnail. Compute a small perceptual palette from foreground pixels, ignoring transparent/background pixels and recording multicolor/low-confidence outcomes. Never label exact fabric or dimensions based solely on pixels.
6. Optional local OCR/classifier stages propose label text, brand, category, and aesthetic tags. If those stages are unavailable, mark “not analyzed”; do not return fabricated predictions. No external provider fallback without opt-in.
7. Commit derivative references and suggestion records through the API with input revision checks. Ignore stale results from replaced photos. Never overwrite a user-edited field.
8. Retain errors with safe reason codes and retry guidance. Retry transient failures up to three attempts with backoff; permanent decode/model incompatibility waits for user action. Lease expiry recovers crashed workers. Cancellation invalidates subsequent output.

## Security and privacy
Local mode binds to `127.0.0.1` by default; private-web mode must refuse startup without authentication configuration. Use an owner bootstrap secret/setup flow available only before an owner exists, memory-hard password hashing, server-side revocable sessions, HttpOnly/SameSite cookies, CSRF protection, and Secure cookies behind HTTPS. Enforce origin checks, same-origin CORS by default, login throttling, upload quotas, and authorization on every media/export/job endpoint. An API client uses separately issued scoped, hashed, revocable tokens; no tokens in URLs.

Run containers as non-root with minimal filesystem permissions and no privileged host access. Expose only the API; worker endpoints require internal credentials. Use a reverse proxy for public TLS, document trusted proxy headers, and never bind worker services publicly. Add CSP and safe media content types. Escape notes/labels; never render OCR or filenames as HTML. Avoid logging photos, body measurements, full tokens, or sensitive payloads. Logs use request/job IDs and sanitized reason codes.

Backups are sensitive. Local export is plaintext unless explicit archive encryption is implemented; communicate this before export. Do not claim encryption at rest without implementation. TLS protects private-web transport, and host disk encryption is the operator's responsibility. Any future direct cloud backup must encrypt before upload with documented key custody and recovery; losing an encryption key may make backups irrecoverable.

## Jobs and consistency
Durable job states: queued, running, succeeded, failed, canceled. Track progress stage, attempts, lease, heartbeat, and safe errors. The API transaction allocates a job and its entity references; workers finalize only current revisions. Garbage collection removes unreferenced staged files after a grace period. Use an operation journal and staging directory for multi-file mutations. On startup, reconcile incomplete operations before accepting conflicting writes.

Exports must represent a consistent database snapshot and its media manifest. Pin referenced media against garbage collection until export finishes. Use SQLite's supported backup interface, not a raw copy of a live WAL database. Portable archives contain logical versioned records, not a blindly trusted executable database. Restore validates into isolated staging, reserves disk space, obtains an exclusive maintenance lock, creates a recovery snapshot, and switches data with a crash-recoverable journal. Readers may use the pre-restore snapshot; writes during the final restore window return a retriable maintenance error.

## Operations acceptance
Compose must provide health/readiness checks, restart policies, persistent volumes, and documented model setup. API liveness does not require a healthy analysis model; readiness requires accessible storage and a usable schema. Processing readiness is separate. Support graceful shutdown, bounded jobs, migration rollback/recovery guidance, host backup, upgrade procedures, and a restore rehearsal. Store schema version and refuse unsupported downgrades. Before every migration take a verified snapshot. Document exact commands once executable files exist; do not invent working commands now.
