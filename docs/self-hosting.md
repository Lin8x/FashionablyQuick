# Self-hosting the server

FashionablyQuick works without a server: the web app keeps your closet in the browser, encrypted.
A server adds three things:

- **Sync** between your devices, through an end-to-end encrypted relay. It stores only what
  devices encrypted and never holds a key that could open it.
- **The web app**, served to your browsers (installable as an app, works offline after the first
  visit).
- **The operator page** at `/admin`, where you manage invite codes, storage quotas and devices.
  It shows sizes and devices, never anyone's closet.

If the server still has a 0.1.0 closet, it also offers each old account a one-time download at
`/migrate` (see [Moving from 0.1.0](#moving-from-010)).

> **No published image yet.** `ghcr.io/lin8x/fashionablyquick` is published from the first release
> (0.2.0). Until then, build the image from this source: `docker build -t fashionablyquick .` and
> use `fashionablyquick` wherever the examples say `ghcr.io/lin8x/fashionablyquick:latest`, or use
> `docker compose up -d --build`.

## Quick start (this computer)

```sh
docker compose up -d --build
```

Open <http://localhost:3000>. The operator page is <http://localhost:3000/admin>, signing in with
`admin` / `fashion` unless you set `ADMIN_USERNAME` / `ADMIN_PASSWORD` before the first start.
Data lives in the `closet` volume (the same name 0.1.0 used). Stop with `docker compose down`
(don't add `-v`, which deletes the volume).

### Docker CLI

```sh
docker volume create closet
docker run -d --name fashionablyquick --init --restart unless-stopped \
  -p 127.0.0.1:3000:3000 -v closet:/data \
  --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true --memory 900m \
  -e ADMIN_PASSWORD='choose-a-long-password' \
  ghcr.io/lin8x/fashionablyquick:latest
```

## On a server, behind HTTPS

Run the app on `127.0.0.1` and put an HTTPS reverse proxy in front of it. Never publish port 3000
to the internet: browsers need HTTPS for the camera, the service worker and the app's crypto, and
the relay expects a proxy to terminate TLS.

```sh
cp deploy/server.env.example deploy/server.env   # set APP_ORIGIN and ADMIN_PASSWORD
docker volume create closet                       # or use the existing 0.1.0 volume
docker compose --env-file deploy/server.env -f deploy/compose.server.yaml up -d
```

Proxy examples (all TLS 1.3 only):

- [Caddy](../deploy/Caddyfile.example): automatic certificates.
- [nginx](../deploy/nginx.conf.example): certificates from certbot or similar.
- [Traefik](../deploy/traefik.compose.example.yaml): labels for a Traefik container.

Set `TRUSTED_PROXIES` to your proxy's address so rate limiting sees real client addresses.

### Portainer

Create a stack from [deploy/portainer.stack.yaml](../deploy/portainer.stack.yaml) (Git repository
or Web editor), with `APP_IMAGE`, `APP_ORIGIN`, `ADMIN_PASSWORD`, `CLOSET_VOLUME` and
`PROXY_NETWORK` as environment variables. It joins your proxy's network as `fashionablyquick:3000`
and publishes no ports. The volume and the proxy network must already exist.

### NAS

| System | File |
| --- | --- |
| Unraid | [deploy/unraid/fashionablyquick.xml](../deploy/unraid/fashionablyquick.xml) (Docker → Add Container → Template) |
| TrueNAS SCALE 24.10+ | [deploy/truenas/docker-compose.yaml](../deploy/truenas/docker-compose.yaml) (Apps → Install via YAML) |
| CasaOS | [deploy/casaos/docker-compose.yaml](../deploy/casaos/docker-compose.yaml) (Custom Install → Import) |

The container runs as uid 1000 (Unraid's template runs it as 99:100). The data folder must belong
to that user.

## Settings

| Variable | Default | What it does |
| --- | --- | --- |
| `DEPLOYMENT_MODE` | `local` | `local` (this computer) or `private-web` (behind HTTPS at `APP_ORIGIN`) |
| `APP_ORIGIN` | | Exact public origin, `https://your-domain` with no slash or path. Required for `private-web` |
| `ADMIN_USERNAME` | `admin` | Operator username, used on first start only |
| `ADMIN_PASSWORD` | `fashion` (local only) | Operator password, used on first start only. `private-web` requires 12 to 200 characters |
| `DATA_DIR` | `/data` | Where the relay keeps its database and encrypted photos |
| `HOST`, `PORT` | `0.0.0.0`, `3000` in the image | Listening address |
| `TRUSTED_PROXIES` | | Comma-separated proxy IPs whose `X-Forwarded-For` is trusted |
| `DEFAULT_QUOTA_MB` | `2048` | Storage per closet unless its invite says otherwise |
| `MAX_UPLOAD_MB` | `32` | Largest single upload |
| `METRICS` | `off` | `on` serves Prometheus counters at `/metrics` (counts only) |
| `SELF_UPDATE` | `off` | `on` adds Update now to the operator page (needs the Docker socket; see [Updating](#updating-from-the-operator-page-opt-in)) |
| `DOCKER_SOCKET` | `/var/run/docker.sock` | Where the Docker socket is mounted |
| `PUSH` | `on` | `off` stops notifications: no Web Push wake-ups are sent |
| `PUSH_HOSTS` | | Extra push hosts allowed besides the browsers' own services, comma-separated (a leading dot allows subdomains), e.g. a self-hosted ntfy for UnifiedPush |
| `WEB_DIR` | `/app/web` | The built web app (set in the image) |

Changing `ADMIN_USERNAME` or `ADMIN_PASSWORD` later doesn't change an existing operator account;
change the password on the operator page instead.

**From 0.1.0:** `DATA_DIR`, `HOST`, `PORT`, `ADMIN_USERNAME`, `ADMIN_PASSWORD`, `APP_ORIGIN` and
`DEPLOYMENT_MODE` keep their meaning, except that the admin is now the *server operator*, who
can't open closets. `BACKUP_CLOUD_JSON`, `NODE_OPTIONS`, `IMAGE_PYTHON`, `IMAGE_MODEL` and the
`deploy/compose.backups.yaml` overlay are gone: backups are made by each person's app (encrypted),
and background removal runs on each device.

## The operator page

At `/admin`:

- **Invites.** Nobody can put a closet on your server without an invite code. Codes are shown
  once, work once, expire, and carry a storage quota.
- **Closets.** Each closet's storage use and device count; change its quota or remove its data
  from the server (its devices keep their own copies).
- **Devices.** Revoke a device; it can't sign in again. (The closet's own devices also rotate its
  key when they remove one.)
- **Authenticator.** Turn on a TOTP code for signing in; each code works once.
- **Password.** Changing it signs out every operator session.

## Moving from 0.1.0

0.1.0 kept everyone's closet on the server in readable form. 0.2.0 keeps each closet on its
owner's devices, encrypted, so each person moves their own closet once:

1. Back up the old volume first (see [Backing up the server](#backing-up-the-server)).
2. Stop the 0.1.0 container and start this image **on the same volume** (`closet`, or the name in
   your `CLOSET_VOLUME`). The image runs as uid 1000, like 0.1.0's, so it can read the old files.
3. Each person opens `https://your-server/migrate`, signs in with their **old** username and
   password (and authenticator or recovery code, if they used one), chooses a passphrase, and
   downloads their closet as an encrypted `.fqbackup` file: items, photos, outfits, wear history,
   measurements and generation preferences.
4. They open the app and choose **Start from a backup or 0.1.0 export** (or, in an existing closet,
   **Settings → Backups → Restore**), with the passphrase from step 3.

The old `closet.sqlite` and `media/` are only read (SQLite may create its empty `-wal`/`-shm` lock
files next to the database). Sessions, sharing grants, delegated managers and cloud-backup
settings aren't carried over: friends share again from the app. JSON v0 exports
(`fashionablyquick-backup.json`, `fashionablyquick-collection.json.gz`) can also be restored
directly in the app. Once everyone has moved, you can delete `closet.sqlite*` and `media/` from
the volume.

## Updating

```sh
docker compose pull && docker compose up -d
```

(With the server file: add `--env-file deploy/server.env -f deploy/compose.server.yaml`.) The
database is migrated automatically; a newer database is never opened by an older server. Browsers
pick up the new web app on their next visit and offer **Update ready** without interrupting
anyone. The operator page shows these commands to copy.

### Updating from the operator page (opt-in)

With [deploy/compose.self-update.yaml](../deploy/compose.self-update.yaml) on top of your compose
file, the operator page gets **Check for updates** and **Update now**:

```sh
DOCKER_GID=$(stat -c %g /var/run/docker.sock) \
  docker compose -f compose.yaml -f deploy/compose.self-update.yaml up -d
```

It sets `SELF_UPDATE=on` and mounts the Docker socket. **That gives the container control of
Docker on the host** (as much as root), which is why it's off by default. Update now:

1. pulls the image the container runs (for example `ghcr.io/lin8x/fashionablyquick:latest`);
2. if it changed, copies the relay database to `relay.sqlite.pre-update` and pauses sync writes
   (apps retry a minute later);
3. starts a short-lived helper from the new image, with no network, which renames the running
   container to `<name>-previous`, creates `<name>` with the same settings on the new image and
   waits up to two minutes for its health check;
4. removes the previous container, or, if the new one isn't healthy, removes the new one, puts the
   database copy back and starts the previous container again.

The outcome shows on the operator page. A container started with `--rm` can't be updated this way
(there'd be nothing to roll back to). Docker only; other installs use their own update command.

## Backing up the server

The relay holds only ciphertext, so a server backup protects sync history, not readable closets;
each person's real backups are made by their app (Settings → Backups). To back up the volume:

```sh
docker compose stop
docker run --rm -v closet:/data:ro -v "$PWD":/backup debian:12 tar czf /backup/fashionablyquick-server.tgz -C /data .
docker compose start
```

## Notifications

People can turn on **Settings → Sync & devices → Notify me when something arrives**. The server
then sends their browser an *empty* Web Push message when another of their devices changes
something or a friend shares with them, at most once a minute per device. The push carries no
content, so the browser's push service (Google, Mozilla, Apple or Microsoft) learns only that
something arrived. The server makes its own push key (VAPID) on first start and keeps it in its
database. It only sends to the browsers' push services and the hosts in `PUSH_HOSTS`, over HTTPS,
so it needs outgoing HTTPS for this. Set `PUSH=off` to turn it off.

## Health and monitoring

- `/healthz`: the process is running. `/readyz`: the database answers (the image's health check
  uses it).
- `/metrics` with `METRICS=on`: request and sync-message counters, closets, devices and stored
  bytes. Nothing about closet contents.
- Logs go to standard output (`docker logs fashionablyquick`). They never include closet data,
  passwords or tokens.

## Resources

Measured on an x86-64 Linux host with the image built from this source: the image is 86.5 MB,
and the idle container uses about 3.5 MiB of memory. Compose limits the container to 900 MB with
no extra swap. Memory under heavy sync or very large uploads hasn't been measured yet. Background
removal and photo processing run in each person's browser, not on the server.

## Verifying the image

Released images are signed with Sigstore cosign (keyless) by the release workflow, with an SBOM
and build provenance attached:

```sh
./scripts/verify.sh --image ghcr.io/lin8x/fashionablyquick:0.2.0
```
