# FashionablyQuick

A private wardrobe and cosmetics tool: catalogue what you own, remove photo backgrounds locally, compose outfits and choose what to wear. Black is the default theme; other themes and accent colors are personal to each account.

This is a working early release, not completion of the full product roadmap. The static React client is served by a single Fastify/Node 24 application with SQLite, persistent media and a bounded local Python image worker. No external AI service is required.

## Run locally with Docker Compose

From this source directory:

```bash
sudo docker compose up --build -d
```

Open [localhost:3000](http://localhost:3000). A fresh local installation uses **admin / fashion**, or the first-boot `ADMIN_USERNAME`/`ADMIN_PASSWORD` you set in `.env`. Existing accounts are never overwritten by environment changes. Storage is the existing Compose `closet` named volume; stop with `sudo docker compose down` without removing volumes.

The Docker image downloads the checksum-pinned background-removal model during build. Photo removal is automatic by default, with a per-item opt-out that restores the retained original. A manual model-download command is not needed for Docker builds.

## Run on a server

Use [DEPLOYMENT.md](docs/DEPLOYMENT.md) for complete **Docker CLI, Docker Compose and Portainer Docker Standalone** instructions, HTTPS reverse proxies, environment variables, existing-volume migration, backups and upgrades.

Ready-to-use files:

- [Server Compose](deploy/compose.server.yaml): host-installed HTTPS proxy, app bound to host loopback.
- [Portainer stack](deploy/portainer.stack.yaml): prebuilt image, external volume and shared proxy network.
- [Server environment example](deploy/server.env.example) and [Caddy example](deploy/Caddyfile.example).

Server mode requires the exact HTTPS `APP_ORIGIN`. Fresh server bootstrap requires a password of at least 12 characters. These files are alternatives to local Compose, not overlays. Build the image yourself; no published FashionablyQuick registry image is assumed.

## Workspaces

| Workspace | Purpose |
| --- | --- |
| Closet | Search clothing/cosmetics, add photos, edit tags/colors/availability |
| Today | Generate from available inventory with explicit layers, cohesion and color direction |
| Outfits | Search and save your combinations with an approximate silhouette |
| Inspiration | Explicit online image search, visible optional tags, source/license credits |
| Settings | Personal appearance, account/authenticator/devices, data and measurements |
| Management | Authorized users, sharing, delegation and account administration |

Users own their records. Administrators see all clothing/outfits with owner labels; explicit grants provide read-only sharing. Delegated managers can manage only assigned non-admin accounts. Themes are per account; the installation/login default is configured in Settings → Appearance.

## Develop and verify

Requires Node 24:

```bash
npm ci
npm run build
npm start
```

For frontend live reload, run `npm run dev` in a second terminal. Python/model setup for non-Docker development is in [RUNNING.md](docs/RUNNING.md).

```bash
npm test
npm run build
npm run api:spec
```

Set `IMAGE_MODEL` and `IMAGE_PYTHON` to enable the real-model integration test. The test suite does not require real user data. Docker has a **900 MB decimal app-container cap**; aggregate peak RAM, server operation and Portainer rollout still need host verification. Browser/proxy/build/Docker-daemon memory are separate.

## Documentation

Start at the [documentation index](docs/README.md). [User guide](docs/USER_GUIDE.md), [current status](docs/STATUS.md), [UX review](docs/UX_REVIEW.md), [implemented API](docs/openapi.json) and [agent contract](AGENTS.md) describe current work.

Current limitations include approximate composition rather than virtual try-on, heuristic style/color matching, bounded JSON v0 collection exports (24 MiB original photo data), merge-only restore, and no scoped API tokens/direct cloud backup. Whole-installation recovery uses a stopped-volume backup. See [STATUS.md](docs/STATUS.md) before assuming a planned feature exists.

See [collection backups and cloud copies](docs/BACKUPS.md) for the Backups tab, single-file compression and administrator in-app S3/Drive/OneDrive setup, Docker configuration overrides and optional external uploader.

For GitHub → GHCR → Portainer deployment, use the manual [image-publishing workflow](.github/workflows/publish-image.yml) and [deployment instructions](docs/DEPLOYMENT.md#easiest-github--portainer-path). Provider-specific backup guides are in [BACKUP_PROVIDERS.md](docs/BACKUP_PROVIDERS.md). No image is published until you run the workflow in your GitHub repository.
# FashionablyQuick
