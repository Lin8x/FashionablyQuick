# Server deployment: Docker, Compose and Portainer

These instructions describe the current app. Run one app instance against one persistent `/data` volume. SQLite/media are not designed for replicas or Swarm scheduling. Examples use `closet.example.com`; replace it with your actual hostname. There is no official published FashionablyQuick image assumed by this repository: build it yourself, or push your build to a registry you control.

## Choose a deployment path

| Environment | Use |
| --- | --- |
| Local computer | Root [compose.yaml](../compose.yaml), localhost HTTP; see [RUNNING.md](RUNNING.md) |
| Server with a TLS proxy installed on the host | [deploy/compose.server.yaml](../deploy/compose.server.yaml) |
| Docker CLI without Compose | Docker run instructions below, with a host TLS proxy |
| Portainer Docker Standalone with a containerized TLS proxy | [deploy/portainer.stack.yaml](../deploy/portainer.stack.yaml) |

The server files are **complete alternatives**, not overrides of root `compose.yaml`. Do not combine them with `-f compose.yaml -f ...`: merged port/network/volume entries can change exposure or storage. Keep the existing local deployment unchanged until you have identified its data volume and made a backup.

## Easiest GitHub → Portainer path

Yes: Portainer can read this Compose file directly from a GitHub repository. Source code and a runnable image are two separate things. The repository holds the Dockerfile/app/stack YAML; GHCR (GitHub Container Registry) holds the built image that `image:` pulls. Portainer can load a stack from Git without compiling the application on your server. See [Portainer Git repository stacks](https://docs.portainer.io/user/docker/stacks/add#option-3-git-repository).

This repository now includes [publish-image.yml](../.github/workflows/publish-image.yml), a **manual** GitHub Actions workflow:

1. Upload/push the complete source repository to GitHub, excluding real env files, credentials, databases, photos, models and backups. Uploading source alone does not publish an image.
2. Enable Actions. From the default branch's Actions page choose **Build and publish container → Run workflow**, selecting reviewed source. This builds the Dockerfile on a GitHub-hosted Linux runner, then publishes `ghcr.io/<lowercase-owner>/<lowercase-repository>:sha-<full-commit-sha>`. The run summary prints the exact `APP_IMAGE` value. The workflow uses GitHub's built-in GITHUB_TOKEN with contents:read/packages:write; organization policy can restrict it. It is manual-only and does not publish on every push or pull request.
3. Decide package visibility. A public source repository does not guarantee a public GHCR package. For anonymous pulls, explicitly make the package public in GitHub's package settings. For private packages, configure GHCR registry credentials in Portainer with read:packages and appropriate repository/organization access. [GitHub Container Registry guide](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).
4. In Portainer Docker Standalone choose **Stacks → Add stack → Git repository**. Set your repository/source and branch/reference. Set **Compose path** to `deploy/portainer.stack.yaml`. Older versions may label this Repository URL / Repository reference / Compose path. For a private Git repository configure read-only Git access separately from registry access.
5. Fill `APP_IMAGE` with the workflow's exact image tag, plus APP_ORIGIN, initial admin credentials, CLOSET_VOLUME and PROXY_NETWORK as in the Portainer instructions below. BACKUP_CLOUD_JSON is optional; leave empty for in-app cloud setup. The named volume and shared proxy network must already exist on the target endpoint. Configure the TLS proxy once, then deploy with image pulling enabled.
6. For upgrades, build a new reviewed source version, back up data, update APP_IMAGE to its new immutable commit tag and redeploy the same stack/volume. Pulling an old commit tag cannot update its code. Git updates and image updates are separate; merely editing source on GitHub does not rebuild/redeploy this manual workflow.

The supplied workflow builds **linux/amd64 only**, not Raspberry Pi/ARM. ARM deployments need a native build or a separately tested multi-platform pipeline. Actions/registry usage and private storage may have billing limits; see [GitHub's publishing guide](https://docs.github.com/en/actions/tutorials/publish-packages/publish-docker-images). Workflow execution, a published package and Portainer rollout have not been performed here.

A registry is the portable/repeatable route. If you prefer no registry, Portainer also documents [building an image from a Git URL](https://docs.portainer.io/user/docker/images/build); that requires source/build support and enough resources on the target Docker endpoint. A build is much heavier than runtime and is outside the 900 MB app cap. A plain Web editor Compose stack with only `build: .` has no repository context to copy from. This limitation is specific to that workflow, not a claim that Portainer cannot use GitHub.

## Prerequisites and boundaries

- Docker Engine and Compose v2 on the application server, enough disk for images/model/media, and a domain that resolves to the HTTPS proxy. Internet is needed during builds for the Node base image, Debian packages, Python wheels and checksum-pinned image model.
- A TLS reverse proxy. Public deployments normally expose only 80/443. The application is reached through `https://closet.example.com`, not directly through port 3000.
- `DEPLOYMENT_MODE=private-web` and `APP_ORIGIN=https://closet.example.com`. Use the exact origin: no trailing slash, path, query or embedded credentials. A non-default HTTPS port is supported when included in the browser's origin.
- The app sets Secure cookies in server mode. Plain HTTP to a LAN IP will not work as a normal signed-in server session. For private LAN use, provide a trusted HTTPS certificate or use an SSH tunnel with local mode. Do not bypass browser certificate warnings.
- Fresh server bootstrap requires `ADMIN_PASSWORD` with 12–200 characters. Local development defaults remain admin/fashion. Changing environment variables later never changes an existing account's credentials; use Settings → Account or documented recovery.
- The app container has a 900,000,000-byte memory/swap cap. This is an engineering limit, not a measured peak-memory guarantee. Reverse proxy, Docker daemon, browser, build and backup helper memory are additional. CPU model inference, Docker/Portainer runtime and peak container RAM must be checked on your host.

## Identify existing data before moving an installation

On the old deployment, from its project directory:

```bash
sudo docker compose ps
sudo docker inspect "$(sudo docker compose ps -q app)" --format '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Name}}{{end}}{{end}}'
```

Record the exact volume name. For a bind mount inspect `.Source` instead. Make a stopped-volume backup using the backup section below. Set the new deployment's `CLOSET_VOLUME` to that existing named volume. Stop the old app before starting the new one; do not run two instances on the same SQLite/media directory. A different volume starts a different, empty installation. Existing local volume names depend on the original Compose project name; do not guess them or rename the project during an ordinary local upgrade.

## Docker Compose with a host reverse proxy

Run commands from the repository root on the server:

```bash
cp deploy/server.env.example deploy/server.env
chmod 600 deploy/server.env
openssl rand -hex 24
```

Edit `deploy/server.env`: paste a new generated password into `ADMIN_PASSWORD`, set your real `APP_ORIGIN`, and set `CLOSET_VOLUME`. A generated hex password avoids different quoting/interpolation rules between Compose and Docker env files. Do not commit the real file. `APP_IMAGE=fashionablyquick:local` refers to the image this build will create.

For a **fresh** installation only, create the named volume matching `CLOSET_VOLUME`:

```bash
sudo docker volume create fashionablyquick-data
```

For an existing installation, use its recorded volume instead. The manifests declare it external so deleting a stack does not own its lifecycle.

Validate and start:

```bash
sudo docker compose --env-file deploy/server.env -p fashionablyquick-server -f deploy/compose.server.yaml config --quiet
sudo docker compose --env-file deploy/server.env -p fashionablyquick-server -f deploy/compose.server.yaml up --build -d
sudo docker compose --env-file deploy/server.env -p fashionablyquick-server -f deploy/compose.server.yaml ps
sudo docker compose --env-file deploy/server.env -p fashionablyquick-server -f deploy/compose.server.yaml logs --tail=100 app
```

The app listens on host loopback `127.0.0.1:3000` (`APP_PORT` changes the host port). No external app port is published by default. The external volume must exist and be writable by the image's `node` user (UID/GID 1000); Docker-created empty named volumes inherit the image target directory's ownership. Bind mounts need deliberate ownership/ACL setup; do not use world-writable permissions as a fix.

### Host-installed Caddy example

Add this site to the host Caddy configuration, using your actual domain:

```caddyfile
closet.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

Use the same domain as `APP_ORIGIN`; use your configured `APP_PORT` if different. Validate/reload Caddy through your host's normal service workflow. Domain DNS and certificate-validation traffic must reach the proxy. Caddy's normal domain configuration manages HTTPS; see its [automatic HTTPS documentation](https://caddyserver.com/docs/automatic-https). Caddy preserves the external Host for an HTTP upstream; do not rewrite it to localhost. The [example file](../deploy/Caddyfile.example) also shows the container-proxy target.

Another proxy may be used: terminate trusted HTTPS, preserve the external Host and request Origin, allow request bodies up to 64 MiB to leave multipart/JSON envelope headroom (the app still caps individual photos at 12 MiB and the restore endpoint at 48 MiB), and allow time for uploads/restore. Do not add an Origin header to requests that did not have one. Standard request/forwarded headers are sufficient; no WebSocket endpoint is required. The app currently rate-limits by connection IP and may see the proxy's IP for multiple clients; large/shared installations need further tuning.

### Verify before normal use

```bash
curl -I https://closet.example.com
curl https://closet.example.com/health/ready
sudo docker compose --env-file deploy/server.env -p fashionablyquick-server -f deploy/compose.server.yaml exec app node -e "fetch('http://127.0.0.1:3000/health/ready').then(r=>console.log(r.status))"
sudo docker stats --no-stream
```

Open the HTTPS site, sign in with the configured first-boot administrator, add a disposable named item, and confirm it remains after an app restart. Check background removal using a disposable photo and monitor peak RAM while processing. Delete only your deliberate test records through the normal confirmation flow. Enroll an authenticator and save its recovery codes privately. Administrative defaults for login appearance are in Settings → Appearance.

## Docker CLI without Compose

Build from the repository root and prepare the same edited `deploy/server.env` and named volume described above. This env file includes `DEPLOYMENT_MODE=private-web`; leave it set. The server startup guard rejects an unset/short bootstrap password on a fresh volume.

```bash
sudo docker build -t fashionablyquick:local .
sudo docker volume create fashionablyquick-data
sudo docker run -d --name fashionablyquick --init \
  --restart unless-stopped \
  --env-file ./deploy/server.env \
  --publish 127.0.0.1:3000:3000 \
  --mount type=volume,source=fashionablyquick-data,target=/data \
  --memory=900000000 --memory-swap=900000000 \
  --cpus=2 --pids-limit=64 \
  --cap-drop=ALL --security-opt=no-new-privileges:true \
  fashionablyquick:local
sudo docker logs --tail=100 fashionablyquick
```

Use the correct image, port and volume if you changed the examples. In this path, `CLOSET_VOLUME` and `APP_PORT` inside the env file do not configure Docker mounts/ports: the `--mount` and `--publish` arguments do. Configure the host TLS proxy as above. Check `/health/ready` and container health. To upgrade, back up, rebuild with a new tag, stop/remove **only the old app container**, then recreate it with the same volume and environment. Removing the container does not require deleting the named volume.

## Portainer: Docker Standalone stack

This path assumes an existing containerized TLS reverse proxy such as Caddy, Nginx Proxy Manager or Traefik. If the proxy is installed directly on the host, use the server Compose file after building its image and remove its `build:` block in the Portainer editor; preserve the loopback mapping. Do not paste a `build: .` file into the Web editor and expect repository files to be present there.

1. **Prepare the image on the target Docker endpoint.** Build `sudo docker build -t fashionablyquick:local .` on that server. For a remote Portainer Agent endpoint, an image on the Portainer management host is insufficient. Either build/import it on the agent's endpoint, or push your own versioned registry image and configure Portainer registry credentials. No public FashionablyQuick image is provided by these docs.
2. **Prepare storage.** In that endpoint's Volumes page, create `fashionablyquick-data`, or use the exact volume of an existing installation. Stop the previous app before reusing it. Bind mounts require different configuration and UID/GID 1000 write access.
3. **Prepare networking.** Identify the proxy container's user-defined Docker network (for example `proxy`). Create/connect that network to the proxy if necessary. Set `PROXY_NETWORK` to this exact existing network name. An external network is not created by the app stack.
4. **Create the stack.** Select the Docker Standalone endpoint → Stacks → Add stack → Web editor (or Upload). Name it `fashionablyquick`. Paste/upload [portainer.stack.yaml](../deploy/portainer.stack.yaml), which uses a prebuilt image and no host app ports.
5. **Set stack variables.** Enter `APP_IMAGE`, `APP_ORIGIN`, `ADMIN_USERNAME`, `ADMIN_PASSWORD`, `CLOSET_VOLUME`, and `PROXY_NETWORK` using the table below. Portainer supports loading variables from a `.env` file or entering them individually. The file uses `${...}` interpolation explicitly; a variable entered in Portainer is not automatically a container variable unless referenced by the manifest. Do not assume a local shell `.env` file exists in Portainer's stack directory.
6. **Deploy.** Do not force a pull for a locally built `fashionablyquick:local` image. For your registry image, enable pulling/authentication as appropriate. Inspect stack/container logs and health before routing traffic.
7. **Configure the proxy.** Route `https://closet.example.com` to HTTP **`fashionablyquick:3000`** on the shared proxy network. `fashionablyquick` is the network alias in the stack file; use it instead of ambiguous `app` service names shared by other stacks. Preserve Host/Origin and set the exact same public origin in the environment. Enable trusted TLS. There is no published port 3000 in this stack.
8. **Verify.** Use the same HTTPS login, persistence, processing and memory checks as the Compose path. A healthy app container alone does not prove proxy/certificate/login correctness.

| Stack variable | Example / meaning |
| --- | --- |
| `APP_IMAGE` | `fashionablyquick:local`, built on this endpoint, or your own registry/tag |
| `APP_ORIGIN` | `https://closet.example.com`; exact browser origin, no slash/path |
| `ADMIN_USERNAME` | `admin` or another valid initial username |
| `ADMIN_PASSWORD` | Strong initial secret, 12–200 characters; existing passwords are preserved |
| `CLOSET_VOLUME` | Existing or newly created external volume, e.g. `fashionablyquick-data` |
| `PROXY_NETWORK` | Existing user-defined network shared with your TLS proxy |

Portainer version/edition labels can vary. This is a **Docker Standalone** workflow, not a Swarm stack guide. Keep replicas at one. Two installations need separate volumes and network aliases to avoid collisions. Only the intended proxy should join the shared network. Portainer operators and Docker administrators can inspect container environment secrets and mounted data; limit that access.

Portainer's [stack documentation](https://docs.portainer.io/user/docker/stacks/add) describes Web editor/upload and environment-variable interpolation. Docker's [environment precedence](https://docs.docker.com/compose/how-tos/environment-variables/envvars-precedence/) explains CLI/Compose behavior. These examples do not rely on Swarm-only secrets or local build contexts in Portainer's editor.

### Optional image distribution to a remote endpoint

If you build on a different machine from the Portainer/Docker endpoint, use a registry you control (these are placeholder names):

```bash
sudo docker tag fashionablyquick:local registry.example.com/you/fashionablyquick:0.1.0
sudo docker login registry.example.com
sudo docker push registry.example.com/you/fashionablyquick:0.1.0
```

Then set APP_IMAGE to that full registry/tag and configure the matching registry credentials in Portainer. Alternatively transfer your own image with Docker save/load on the destination. Do not assume images or volumes on two Docker endpoints are shared. Use a new versioned tag for upgrades so rollback has a concrete image reference.

## Backups, upgrade and recovery

### Portable collection export

Settings → Data exports visible collection data as JSON v0 with at most 24 MiB of original photo bytes. It includes visible clothing/outfits plus the current user's profile/history; administrators/managers may see/export more inventory according to their permissions. It excludes account credentials, MFA secrets, grants, installation settings and sessions. Merge restore previews the archive and skips existing record IDs; it is not a full installation replacement. For an installation backup use the entire stopped volume.

### Full installation backup

Stop the app with the appropriate Compose/Docker/Portainer operation and wait until stopped. Do not copy live SQLite files independently from their WAL/media. Substitute your actual volume/image below; the backup helper uses the existing application image's Debian `tar`, requires no additional image and does not start the app.

```bash
mkdir -p backups
chmod 700 backups
sudo docker run --rm --network none --user 0 \
  --mount type=volume,source=fashionablyquick-data,target=/source,readonly \
  --mount type=bind,source="$PWD/backups",target=/backup \
  --entrypoint /bin/sh fashionablyquick:local \
  -c 'umask 077; tar -czf /backup/fashionablyquick-volume.tar.gz -C /source .'
sudo sha256sum backups/fashionablyquick-volume.tar.gz
```

Restart the app after backup. This archive contains private photos, credentials and MFA state; protect it and transfer it securely. The example filename is fixed for clarity: rename an existing backup or choose a new timestamped filename before running again, so you do not overwrite your only recovery copy. Keep a separate private copy of deployment configuration and custom proxy configuration; do not publish them with source. Maintenance-helper memory is separate from the running app's cap.

### Restore without destroying the previous volume

Use only your own trusted, verified backup. Stop the app and create a **new, empty** named volume:

```bash
sudo docker volume create fashionablyquick-restored
sudo docker run --rm --network none --user 0 \
  --mount type=volume,source=fashionablyquick-restored,target=/restore \
  --mount type=bind,source="$PWD/backups",target=/backup,readonly \
  --entrypoint /bin/tar fashionablyquick:local \
  -xzf /backup/fashionablyquick-volume.tar.gz -C /restore
```

Set `CLOSET_VOLUME=fashionablyquick-restored` in the server/Portainer configuration, then recreate the app and verify login, item counts, photos and processing. Preserve the original volume until verification succeeds. File ownership from the backup must permit UID/GID 1000 access. Do not extract untrusted tar files with these operator commands; application JSON restore has separate validation. Never use `docker compose down -v`, volume prune or Portainer's delete-volume actions as an upgrade procedure.

### Upgrade and rollback

Back up first. Build a versioned new image from reviewed source, keep the prior image tag, stop the app and recreate using the same volume/configuration. In Compose use the same project name and file flags for every operation; in Portainer update the stack image/tag and redeploy. Replacing `.env` credentials does not reset existing accounts. Verify health, HTTPS login and media after upgrade. A prior image is not guaranteed to understand a newer database schema: rollback may require both the prior image and its matching stopped-volume backup restored to a new volume.

### Administrator recovery

Self-service password change is in Settings → Account. An administrator/delegated manager issues a single-use, 15-minute reset token for another authorized account after verifying their own credentials. The user enters it under Reset password on the login screen. Resetting a password preserves MFA.

Host recovery requires privileged volume access. Use the included `scripts/reset-admin.js`, `FQ_RESET_USER` (default admin) and `FQ_NEW_PASSWORD` in a controlled operator session. Example from a **local Compose** deployment:

```bash
read -rsp 'New administrator password: ' FQ_NEW_PASSWORD
export FQ_NEW_PASSWORD
sudo --preserve-env=FQ_NEW_PASSWORD docker compose exec -e FQ_NEW_PASSWORD -e FQ_RESET_USER=admin app node scripts/reset-admin.js
unset FQ_NEW_PASSWORD
```

For server Compose, add its full env/project/file flags before `exec`; for Docker CLI use `docker exec`, and for Portainer use a controlled container console environment. Do not paste recovery secrets into chat/logs or retain them in stack variables. This changes the chosen administrator password and revokes its sessions; TOTP remains enabled. Retain recovery codes for a lost authenticator. A host administrator controlling the data volume is trusted with the entire installation.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| `lookup registry-1.docker.io` / metadata download failure | Host DNS/network first: `resolvectl query registry-1.docker.io`, `curl --max-time 15 -I https://registry-1.docker.io/v2/`, then retry `sudo docker pull node:24-bookworm-slim`. HTTP 401 from the unauthenticated `/v2/` probe is expected. Runtime Compose `dns:` does not fix this initial daemon lookup. |
| Bake warning / missing buildx | On Ubuntu `docker.io` installations, install the matching optional `docker-buildx` package. Do not mix Docker CE/Ubuntu package families. Missing Git provenance is separate from DNS/build failures. |
| `APP_ORIGIN` startup error | Exact HTTPS origin, no trailing slash, path, query or credentials. |
| Fresh server refuses bootstrap | Set a strong `ADMIN_PASSWORD` before starting; default local credentials are rejected in fresh server mode. |
| Login repeatedly returns signed out | Browser must use HTTPS in private-web mode. Check cookie storage, proxy Host/Origin and exact external origin. |
| External volume/network not found | Create it on the same Docker endpoint or select the real existing name; stack-prefixed names and local CLI endpoints can differ. |
| Empty closet after move | Wrong/new volume or different signed-in account. Stop and inspect mounts; do not delete the previous volume. |
| Image cannot be pulled in Portainer | Verify exact tag and Docker endpoint, registry credentials, and whether forced pull was enabled for a local-only build. |
| Photo upload fails through proxy | Check body size/timeouts; the app accepts JPEG/PNG/WebP up to 12 MiB each and at most eight photos/item. |
| Background still visible | Check per-item opt-out, job status, bundled model/worker and memory/storage errors. Toggle off intentionally restores the retained original. |
| `EACCES` / SQLite cannot open | Mounted directory ownership and UID/GID 1000 write access. Avoid `chmod 777`. |
| Exit 137 / OOMKilled | Inspect container state and peak memory during inference; the 900 MB cap is not a measured guarantee. Do not claim sub-1-GB operation without testing. |
| Inspiration unavailable | Provider network/rate limits; online search is optional and closet/Today still work locally. |

See [Docker daemon troubleshooting](https://docs.docker.com/engine/daemon/troubleshoot/) and [registry authentication](https://docs.docker.com/reference/api/registry/auth/) for upstream networking/authentication behavior.

## Validation status

Both manifests are checked with `docker compose config` without contacting the daemon. Local Node/API/model tests and browser UX checks are separate. An actual server image build, Caddy deployment, Portainer rollout, volume recovery drill and container peak-RAM test have not been executed here because Docker access requires interactive sudo authentication. Follow the verification steps on your host before treating the deployment as operational.

See [collection backups and cloud copies](BACKUPS.md) for the Backups tab, single-file compression and administrator in-app S3/Drive/OneDrive setup, Docker configuration overrides and optional external uploader.
