# Backups, cloud destinations and imports

Updated 2026-11-18. Settings → Backups supports one compressed collection file per account per destination, with up to 12 configured destinations. Connect multiple S3 buckets, Google Drives or OneDrives, including multiple destinations of the same provider. They remain independent; the app does not synchronize providers with one another.

## Backup and import workflow

1. Administrators use **Add destination**, give it a recognizable name, choose a provider and fill its fields. Saving or disconnecting requires the administrator's current password and authenticator/recovery code when enabled. Delegated managers cannot configure installation storage. Normal accounts see named destinations and their own files/status, but not credentials or destination paths.
2. **Back up here** writes your current owned collection to that destination. **Back up to all** processes each destination sequentially, continues after a provider failure, and reports partial failures. Each successful upload checks the remote file date. Snapshots are manual; there is no automatic backup schedule.
3. **Check cloud dates** checks the current account's file in all destinations sequentially; **Check date** checks just one. These actions fetch metadata, not full archives. Opening the tab reads cached status without contacting providers. Each card shows when it was checked, the provider's file modification time, file size and separate last-upload-attempt state.
4. **Latest checked file** marks the newest available provider modification timestamp among checked destinations. Equal times share the badge. Unknown dates, unchecked/missing files and unreachable providers are excluded; an unknown or unreachable source may be newer. This is not content comparison, a claim of globally newest inventory, or proof of successful restoration. Uploaded unchanged data may retain an earlier file time because rclone skips identical files. Provider clocks/mtime semantics and externally edited files can affect ordering. Recheck before deciding which source to use.
5. **Preview import** works from any configured destination, including an older one. It rechecks your file, downloads it temporarily, expands and validates it through the exact same validator as local collection restore, then shows the source, cloud file date, item/outfit counts and existing-item conflicts. Keyboard focus moves to the preview; cancelling returns focus to its source button. No closet records/media are changed by previewing.
6. **Confirm merge import** applies that scoped ten-minute preview using the existing restore route. Existing IDs remain unchanged; this is a merge, not rollback/replacement. Cancel abandons the mounted preview; tokens expire after ten minutes. If a token expires, preview again. An edited cloud file after preview does not alter the already validated snapshot being confirmed. Successful imports refresh the workspace inventory.

An import always requests `<current-account-id>.json.gz` at the selected destination. Callers cannot supply a filename, another account ID or an arbitrary remote. Cloud credentials are installation-wide, but wardrobe imports/uploads remain account-scoped. If migrating to a different account/installation with new IDs, retrieve the archive manually and use Settings → Data; there is no remote account-file browser.

## Contents, limits and recovery

Each `.json.gz` contains owned items, outfits, optional measurements, wear records and normalized original photos. Shared collections, accounts, grants, credentials and preferences are excluded; cutouts can be regenerated. Download collection and the existing Data JSON export remain available. Both use portable JSON v0; Settings → Data accepts JSON or gzip for preview/merge.

Original-photo bytes are capped at 24 MiB. Cloud imports check declared file size, bound transfer to 48 MiB, recheck actual downloaded size and bound gzip expansion to 48 MiB. Invalid gzip/JSON, unsupported formats, bad schemas/references/media checksums or oversized content cannot create an applicable preview. Temporary import files are removed on success/failure. An interrupted process can leave a temporary file in the private data folder; operators may remove `.import-*` only while no import is running. These bounded collection archives are not streaming full-installation backups. Larger closets and complete account/permission/security recovery need a stopped-volume backup from [DEPLOYMENT.md](DEPLOYMENT.md).

Each destination keeps one current file per account. A later backup may include accidental deletions, so keep an occasional independent dated copy. Disconnecting or changing destination does not delete remote archives. Account/item deletion also leaves backups until separately removed by the operator. The app never prunes cloud files or changes versioning policies.

## Provider setup in the app

Provider-by-provider instructions, official references, permissions/scope caveats and recommended future adapters: [BACKUP_PROVIDERS.md](BACKUP_PROVIDERS.md). The app exposes expandable guides beside provider fields and existing destination cards.

**Amazon S3:** existing private bucket, region, folder/prefix, access key ID and secret key. Restrict permissions to the intended prefix (list/read/write as needed for checks, uploads and imports). Uses AWS endpoints and Standard storage. Custom endpoints/session credentials are not supported by this form. A listing test alone does not confirm read/write permissions.

**Google Drive:** authorize with `rclone authorize drive` on a trusted computer and paste returned token JSON; optionally set a root folder ID. **OneDrive:** configure with `rclone config`, then copy token JSON, drive_id and drive_type into the form. Tokens require access_token and refresh_token and matching default rclone OAuth clients. See [Drive](https://rclone.org/drive/) and [OneDrive](https://rclone.org/onedrive/). This is an imported OAuth connection, not one-click browser sign-in or custom-client support. Never paste tokens into chat/source.

Secrets clear after saving and never appear in responses. Empty secret inputs retain credentials only while editing the same destination/provider. **Add destination** always requires its own credentials. Edit/disconnect targets the selected destination only. Closing setup clears its mounted secrets. Up to 12 destinations bounds configuration and batch work; operations run sequentially with progress feedback. A configured destination is not assumed reachable: **Test access** lists its folder, **Check date** stats your exact file, upload confirms a copy command, and import validates an actual archive. Missing folders may fail the listing even if upload can create them.

The Docker image includes pinned rclone 1.76.0; native installations need the matching rclone on PATH. One cloud operation runs per instance, with bounded retries/output, one transfer/checker, 30-second network timeout and two-minute command deadline. A batch of many slow providers can take several minutes. Provider diagnostics are suppressed because they may contain secrets. Retry after correcting permissions, credentials, network or installation. Interrupted upload status is not success.

Config and refreshable tokens are mode-0600 files under private `/data/cloud-backups`, with separate rclone config/refresh state per destination. Older singleton config is read as destination `legacy`, preserving credentials and matching refreshed OAuth config. Existing cloud archives keep their filenames; disconnect removes that destination's credential files but retains archives/history status. Full volume backups now contain cloud credentials and must be protected. Files/archives are not encrypted at rest. This in-app form does not support crypt remotes; use an external encryption workflow if required. HTTPS is not archive encryption.

## Docker / Compose / Portainer configuration

All supplied manifests pass optional `BACKUP_CLOUD_JSON`. Empty means app-managed setup. Nonempty JSON overrides the complete destination list and appears as **Managed by Docker** with read-only admin fields. Saved app config remains underneath; removing the override restores it. Both the earlier single-object value and an array are accepted. Arrays need stable unique IDs (letters/numbers/hyphens, at most 40 characters); explicit IDs prevent reordered entries changing their stored state. Missing IDs use `legacy` for the first and position-based `docker-N` for later entries. Maximum 12. Duplicate/invalid IDs/config produce an error, never silent fallback.

Example private Compose env file:

```dotenv
BACKUP_CLOUD_JSON='[{"id":"s3-main","label":"S3 archive","provider":"s3","bucket":"your-private-bucket","region":"us-east-1","folder":"fashionablyquick","accessKey":"REPLACE","secretKey":"REPLACE"},{"id":"drive-main","label":"Google Drive","provider":"drive","folder":"fashionablyquick","token":"{\"access_token\":\"REPLACE\",\"refresh_token\":\"REPLACE\",\"expiry\":\"2026-11-18T00:00:00Z\"}"}]'
```

Use valid provider-issued tokens, not placeholders. Drive optionally uses rootFolderId; OneDrive uses provider `onedrive`, folder, driveId, driveType (personal/business/documentLibrary), and token. Generate nested JSON with a serializer. Compose dollar interpolation and env quoting matter. Portainer's env editor takes the raw JSON without surrounding shell quotes. Docker/Portainer operators can inspect environment secrets. Recreate the app container after env changes; ordinary restart does not reload Compose environment. No extra sidecar/mount is required for in-app manual uploads/imports. Preserve the existing project name and closet volume; Portainer needs the rebuilt prebuilt image on its target endpoint as described in DEPLOYMENT.md.

`GET /api/v1/backups/cloud` returns redacted destinations and per-account cached metadata/attempts. `PUT /backups/cloud` accepts id/config/proof for edits, add:true/config/proof for additions, or id/disconnect:true/proof. POST test/refresh/upload/import take `{ "id": "destination-id" }`. Omitting id remains compatible only with a single configured destination. Cloud import returns the local restore preview token, not the archive or mutations. POST `/backups/apply` confirms that token. All endpoints retain session/CSRF authorization. The OpenAPI file lists these routes.

Optional BACKUP_DIR exposes **Save extra server copy**, independent of app-managed cloud copies. The legacy overlay sets BACKUP_EXTERNAL_REMOTE so the tab identifies its separate uploader; it cannot compare/import arbitrary legacy rclone remotes without configuring an app destination. Avoid unintentionally running two upload paths.

## Optional legacy external uploader

Install rclone on a trusted workstation/host and run `rclone config`. Name the remote `cloud`, choosing [S3](https://rclone.org/s3/), [Google Drive](https://rclone.org/drive/) or [OneDrive](https://rclone.org/onedrive/). Follow rclone's browser/headless authorization instructions for Drive/OneDrive. For S3 choose AWS, your region, restricted credentials and STANDARD storage. Grant only the required bucket-prefix listing/read/write privileges, never public access. Store rclone.conf outside this repository in a private directory; its OAuth refresh tokens/access keys are secrets. The uploader needs that config directory writable to refresh OAuth tokens.

Example host paths (create and adjust ownership for your app UID, normally 1000):

```sh
sudo install -d -m 700 -o 1000 -g 1000 /srv/fashionablyquick-backups
mkdir -m 700 "$HOME/.config/fq-rclone"
# Place your configured rclone.conf in that directory and chmod 600 it.
```

Add these values to the private Compose env file; substitute actual absolute paths:

```dotenv
BACKUP_PATH=/srv/fashionablyquick-backups
RCLONE_CONFIG_DIR=/home/your-user/.config/fq-rclone
BACKUP_REMOTE=cloud:your-private-folder
# S3 example instead: cloud:your-bucket/fashionablyquick
```

Local installation:

```sh
sudo docker compose -f compose.yaml -f deploy/compose.backups.yaml up --build -d
sudo docker compose -f compose.yaml -f deploy/compose.backups.yaml logs --tail 50 backup-upload
```

For server Compose use the same `--env-file deploy/server.env`, project name and `-f deploy/compose.server.yaml` from your deployment commands, then append `-f deploy/compose.backups.yaml` before `up`. Keep that complete combination for subsequent operations. Existing closet volumes are unchanged. The sidecar has its own 128 MB cap, separate from the app's 900 MB target. Docker/cloud execution and memory have not been verified on a live endpoint.

For Portainer Standalone, merge the overlay's app environment/volume and backup-upload service into your existing prebuilt-image stack; keep its external closet/proxy definitions and omit Compose `build`. Set the three variables above in stack environment. Host directories and config must exist on that Docker endpoint. Portainer environment is not a substitute for the OAuth config file. Do not paste credentials into source. Inspect the sidecar logs, then save a collection from the app and verify its remote file after the next interval.

Restore: retrieve/decrypt the `.json.gz` using your provider or rclone, then choose it in Settings → Data, preview and merge. Existing IDs are skipped, not rolled back. For complete disaster recovery retain a stopped-volume archive separately; never upload a live SQLite directory using this sidecar.

## Keeping costs and storage low

- One current compressed file per account; no duplicate derivatives or per-photo cloud requests. Photos already compressed as PNG may shrink little. No image quality reduction.
- Unchanged files are skipped using normal rclone comparisons. Hourly listing/metadata checks still cause requests. Entire changed archives upload again; this is intentionally simple, not block-level incremental/deduplicated backup. For large archives/frequent edits, a chunked backup tool may be cheaper.
- In S3, start with Standard for small, frequently replaced collections. Standard-IA has a 30-day minimum storage duration and minimum billable object size; archival classes introduce additional retention/retrieval tradeoffs. Never promise the cheapest class without the actual size, region and cadence. Storage, requests and download transfer can all cost money: [AWS pricing](https://aws.amazon.com/s3/pricing/).
- Bucket versioning, retention rules and replication can keep old versions and increase cost. Review lifecycle for noncurrent versions; do not silently disable existing protection. Drive trash and OneDrive version history can likewise retain older data beyond the current file. Manage those policies deliberately.
- `rclone copy` leaves destination-only files alone. This prevents local removal from automatically deleting remote backups, but abandoned account files consume space until explicitly cleaned up. See [copy behavior](https://rclone.org/commands/rclone_copy/).

API tests cover configuration source/locking, redaction, authorization, bounded execution and upload state with a stubbed runner. Provider credentials, real uploads, remote restore, and provider billing have not been tested here. Perform a disposable backup/restore drill before depending on this path.
