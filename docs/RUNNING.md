# Running locally and developing

For a **server**, start with [DEPLOYMENT.md](DEPLOYMENT.md): it covers Docker, Compose and Portainer with HTTPS, stable volumes and upgrades. This document covers local use and native development.

## Local Docker Compose

Install Docker Engine and Compose v2. On Kubuntu/Ubuntu using Ubuntu's packages:

```bash
sudo apt update
sudo apt install docker.io docker-compose-v2 docker-buildx
sudo systemctl enable --now docker
```

Other distributions or Docker's official repository use their own package names; follow [Docker's installation guide](https://docs.docker.com/engine/install/). Do not mix the two package families. Running with sudo avoids changing Docker-group membership.

From the repository root, optionally copy `.env.example` to `.env` and choose initial admin credentials, then:

```bash
sudo docker compose config --quiet
sudo docker compose up --build -d
sudo docker compose ps
sudo docker compose logs --tail=100 app
```

Open `http://localhost:3000`. Fresh local credentials are `admin` / `fashion` unless overridden at first boot. Local mode accepts loopback Host names only. It is not the server/LAN mode. The root Compose file publishes `127.0.0.1:3000`; the persistent volume is Compose-managed `closet`. Keep the same project directory/name when upgrading, or explicitly identify the existing volume before changing deployment paths.

```bash
sudo docker compose up --build -d
sudo docker compose stop
sudo docker compose start
sudo docker compose down
```

`down` removes containers/networks; do not add `-v` or delete/prune the data volume during upgrades. Before major changes, export the collection and take a stopped-volume backup as described in DEPLOYMENT.md.

The Docker build bundles the pinned CPU image model. Originals/cutouts are separate; removal is on by default and may be disabled per item. Failure remains visible and does not prevent manual inventory. The app container is capped at 900,000,000 bytes with no extra swap allowance; this cap is not a verified peak-memory result.

## Native development

Node 24 is required for built-in SQLite support. From the repository root:

```bash
npm ci
npm run build
npm start
```

Visit `http://127.0.0.1:3000`. `npm run dev` starts Vite in a second terminal and proxies `/api` and `/health` to the API on port 3000. The API must remain running. `.env.example` is a configuration reference; the native Node server does not automatically load `.env`. Export environment variables in your shell or use `node --env-file=.env apps/api/server.js` after building. Changing DATA_DIR points at a different installation.

Optional native image processing:

```bash
python3 -m venv .venv
.venv/bin/pip install -r workers/images/requirements.txt
python3 scripts/download-model.py
```

Set `IMAGE_PYTHON` to the virtualenv Python executable and `IMAGE_MODEL` to the downloaded `u2netp.onnx` path printed by the model helper, then restart the API. Read the model helper's checksum/license notices in [workers/images/NOTICE.md](../workers/images/NOTICE.md). Do not commit model weights, data or private photos. Without the worker/model, manual inventory and generation remain available; background removal reports its unavailable/pending state.

## Configuration reference

| Variable | Meaning |
| --- | --- |
| `DATA_DIR` | Native default `data`; Docker `/data`; contains SQLite, media and recovery state |
| `HOST`, `PORT` | Native defaults 127.0.0.1:3000; image listens on 0.0.0.0:3000 inside the container |
| `DEPLOYMENT_MODE` | `local` or `private-web`; server mode needs HTTPS origin |
| `APP_ORIGIN` | Exact public HTTPS origin in server mode; no trailing slash/path |
| `ADMIN_USERNAME`, `ADMIN_PASSWORD` | First-boot admin only; local defaults admin/fashion; fresh server requires a password ≥12 characters |
| `IMAGE_PYTHON`, `IMAGE_MODEL` | Native worker/model paths; image supplies bundled paths |
| `NODE_OPTIONS` | Compose limits V8 old-space to 160 MB, separate from the complete container cap |

Docker Compose `.env` values configure only variables referenced by its manifest. Host `HOST`/`PORT` examples do not automatically change published ports. See the server env example for explicit image/volume/proxy values. No OpenAI key, remote inference service or provider key is required. Inspiration sends only user-submitted search text to the chosen provider after Explore, and browser thumbnails contact it.

## Accounts, appearance and data

Sign in with username/password and an authenticator/recovery code if enabled. Settings → Account changes your own username/password and manages authenticator/device sessions. Management is visible only to admins and delegated managers. Appearance, including admin login/default appearance, lives only in Settings → Appearance.

Each account owns its closet/outfits/profile/preferences. Admins see all clothing/outfits with owner tags. Read-only sharing and delegated management are different permissions. Password resets use authorized single-use tokens; host recovery is documented in DEPLOYMENT.md. Environment changes never overwrite an existing account.

Settings → Data provides bounded JSON v0 export, merge-restore preview and selected/all item deletion with preview/revision/typed confirmation. Collection export is not an installation backup and does not preserve credentials, grants or global configuration. Large collections need stopped-volume backup.

## Troubleshooting

For the reported `registry-1.docker.io` name-resolution failure, check:

```bash
resolvectl query registry-1.docker.io
curl --max-time 15 -I https://registry-1.docker.io/v2/
sudo docker pull node:24-bookworm-slim
```

HTTP 401 from that unauthenticated probe is expected; it establishes endpoint reachability. Retry the build if DNS works now. A runtime Compose `dns:` setting does not fix the daemon's initial image-metadata lookup. Do not overwrite systemd-managed resolv.conf or unrelated daemon settings. The Bake/buildx and missing Git provenance warnings are separate. See [Docker troubleshooting](https://docs.docker.com/engine/daemon/troubleshoot/).

If a host port is busy, inspect the existing app/container before starting a duplicate. A fresh empty closet often means a different volume or user account. Background-removal/color issues should first be checked against item preferences and worker/job status, not by deleting originals. Run tests with disposable data only.
