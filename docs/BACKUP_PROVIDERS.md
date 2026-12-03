# Provider setup and verification

Reviewed against official documentation on 2026-11-18. The app supports Amazon S3, Google Drive and OneDrive. No live provider credentials or remote transfers were used for this review. Command-generation tests and official-guide comparison are narrower than an end-to-end provider test. See [BACKUPS.md](BACKUPS.md) for multiple destinations, import, scope and limits.

## Common setup

In Settings → Backups, Add destination → give it a recognizable name → choose provider → expand its setup guide. Provider-specific help is also available on existing destination cards, including Docker-managed destinations. Enter credentials privately, save with administrator proof, then test listing, upload a small disposable collection and preview import. Test access alone does not prove upload/download permission. Verify a complete disposable restore before relying on it. Normal users use only their own account file; provider credentials are installation-wide and must be restricted independently.

Docker now copies the static rclone **1.76.0** binary from its official versioned image instead of relying on Debian's potentially older package. Use the same version on the trusted computer authorizing OAuth and on native app installs. Rebuild the app image to receive this change. Custom OAuth client IDs/secrets, service accounts, AWS temporary session credentials, sovereign clouds and custom S3 endpoints are not supported by the current form. Do not assume importing a token from a differently configured remote will work.

## Amazon S3

1. [Create a private S3 bucket](https://docs.aws.amazon.com/AmazonS3/latest/userguide/creating-bucket.html) and note its exact name/region. Keep public access blocked.
2. Create a dedicated key restricted to the bucket/prefix. The app uses `copyto`, exact-file `lsjson --stat` and folder `lsf`, not a deleting sync operation. Configure `s3:ListBucket` on the bucket with the intended prefix conditions, and `s3:GetObject` / `s3:PutObject` on its object prefix. Do not copy a broad sync policy granting deletion or bucket creation unnecessarily. SSE-KMS may need separate KMS permissions. See [AWS required permissions](https://docs.aws.amazon.com/AmazonS3/latest/userguide/using-with-s3-policy-actions.html) and [rclone S3](https://rclone.org/s3/).
3. Enter name, bucket, AWS region, folder/prefix, key ID and secret key. The app uses Standard and `no_check_bucket=true`: the bucket must already exist; this skips bucket checks/creation attempts and associated requests. It does not bypass object authorization. We do not set an object ACL.
4. Save, test access, upload, check cloud date, preview import. Prefix-restricted listing must include the configured folder and its descendants. AccessDenied can mean prefix/region/KMS permissions as well as a wrong key.

[S3 pricing](https://aws.amazon.com/s3/pricing/) includes storage, requests and transfer. Existing versioning/lifecycle can retain old files and add costs; the app never changes those policies.

## Google Drive

1. Install matching rclone on a trusted computer. Run `rclone config`, select `drive`, leave custom client ID and secret empty, and select the default read/write `drive` scope. Authorize the intended Google account using the browser. [Official configuration and scopes](https://rclone.org/drive/).
2. Copy only the entire `token = {...}` JSON value from private rclone.conf, retaining access_token, refresh_token, token_type and expiry. Paste it into OAuth token JSON. Never copy another provider's token or the whole config file. The app cannot inspect the granted scope from an opaque token.
3. Optionally copy `root_folder_id` into Root folder ID. This chooses the root for file paths; it is not an OAuth permission boundary. Team/shared-drive-specific configuration is not exposed in the form.
4. Save, test, upload and preview import. `drive.readonly` cannot upload; metadata-only scopes cannot restore content. `drive.file` sees only files/folders created through that OAuth app and may hide archives uploaded via the web/other applications. The current form writes default `scope=drive`; it does not offer narrow-scope/custom-client enrollment. An existing token's actual grant is not expanded by setting this config value.

For headless servers, authorize on a trusted computer using [rclone remote setup](https://rclone.org/remote_setup/). Raw `rclone authorize drive` is valid for default-client/default-scope setup, but `rclone config` makes account and scope selection clearer. Tokens are refreshable credentials, not one-use verification codes. The app preserves refreshed tokens per destination. Provider trash/revisions can retain additional storage beyond the current visible file.

## Microsoft OneDrive

1. Run matching `rclone config`, select `onedrive`, leave custom client ID/secret empty, authorize the intended account and choose its drive. Use ordinary Microsoft consumer/business authorization, not special SharePoint token/cookie or sovereign-cloud flows. [Official guide](https://rclone.org/onedrive/).
2. Copy the complete token JSON (including expiry), `drive_id`, and `drive_type` from the private config. Match Personal (`personal`), Business (`business`) or Document library (`documentLibrary`) exactly. A token alone does not identify the drive.
3. Save, test, upload and preview import. Organization policy may require tenant administrator consent or block the shared rclone application. The current form cannot fix a tenant restriction or supply custom application/tenant settings; do not claim all SharePoint/enterprise setups work.

[Headless setup](https://rclone.org/remote_setup/) applies here too. Default rclone OneDrive authorization includes file write and offline refresh access; read-only tokens cannot upload. OneDrive versions/recycle bins can retain old data even when the app uses one current file.

## Providers worth adding next (not implemented)

| Priority | Provider | Reason and implementation boundary |
| --- | --- | --- |
| 1 | Cloudflare R2 | S3-compatible, Standard free-tier allowance and no direct R2 egress fee make it worth evaluating for small archives. Storage/operations still have limits and charges. Needs a constrained R2-specific endpoint/account/token form and tests; the AWS-only form cannot use it today. [Pricing](https://developers.cloudflare.com/r2/pricing/), [rclone S3/R2](https://rclone.org/s3/#cloudflare-r2) |
| 2 | Backblaze B2 | Backup-oriented usage with no minimum file-size/storage-duration fees, a free storage allowance and provider-specific egress terms. Needs its own backend or constrained S3-compatible adapter, scoped application keys and tests. [Pricing](https://www.backblaze.com/cloud-storage/pricing), [rclone B2](https://rclone.org/b2/) |
| 3 | Nextcloud via WebDAV | Useful when the operator already owns cloud storage; needs HTTPS endpoint validation, an app password and protection against unintended host-network access. [rclone WebDAV](https://rclone.org/webdav/) |
| 4 | SFTP / NAS | Useful for operator-owned remote storage; requires host-key verification, restricted paths/keys and explicit network policy. [rclone SFTP](https://rclone.org/sftp/) |

Dropbox is a reasonable convenience addition after these, especially for existing subscribers; it needs a separate OAuth adapter. Supporting a backend in rclone does not automatically make the app's forms, authorization, import limits and date comparison compatible. Avoid a generic unrestricted remote/endpoint field. These are recommendations, not new supported providers or a guarantee of zero cost. Current prices/quotas can change; check the linked provider pages before choosing.
