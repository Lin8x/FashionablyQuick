# Documentation map

Current implementation and operating instructions are the source of truth. Product/architecture target documents include future requirements; they are not feature-completion claims. Documentation was consolidated on 2026-11-18 to remove contradictory single-user, theme, tag and manual-Docker-model instructions.

## Use and deploy

| Document | Contents |
| --- | --- |
| [BACKUP_PROVIDERS.md](BACKUP_PROVIDERS.md) | Verified provider setup, official guides and future provider recommendations |
| [USER_GUIDE.md](USER_GUIDE.md) | Current workspace workflows, account/security, backups and recovery |
| [RUNNING.md](RUNNING.md) | Local Docker, native development, configuration and troubleshooting |
| [DEPLOYMENT.md](DEPLOYMENT.md) | Server Docker/Compose/Portainer, TLS, image distribution, storage, upgrades and recovery |
| [OPERATIONS.md](OPERATIONS.md) | Operational boundaries, security, resource budgets and incident checks |
| [STATUS.md](STATUS.md) | Current features, actual verification and remaining limits |

## Develop and review

| Document | Contents |
| --- | --- |
| [AGENTS.md](../AGENTS.md) | Consolidated requirements and mandatory implementation guardrails |
| [UX.md](UX.md) | Current design/interaction contract |
| [UX_REVIEW.md](UX_REVIEW.md) | Whole-app review findings, fixes and explicit UX limits |
| [IDEAS.md](IDEAS.md) | Inspiration discovery and provider/privacy semantics; legacy API naming retained |
| [RECOMMENDATIONS.md](RECOMMENDATIONS.md) | Generation/cohesion algorithms and boundaries |
| [MULTI_USER.md](MULTI_USER.md) | Ownership, sharing, delegation and isolation security contract |
| [REVIEW.md](REVIEW.md) | Security review and known gaps |
| [openapi.json](openapi.json) | Generated implemented `/api/v1` routes |
| [TESTING.md](TESTING.md) | Acceptance/edge-case checks and validation expectations |

## Target specifications and history

[PRODUCT.md](PRODUCT.md), [TAXONOMY.md](TAXONOMY.md), [ARCHITECTURE.md](ARCHITECTURE.md), [DATA_MODEL.md](DATA_MODEL.md), [API.md](API.md) and [ROADMAP.md](ROADMAP.md) describe both current contracts and broader goals. Their current-state notes take precedence over historic target examples. Use OpenAPI/source for implemented request schemas and STATUS for coverage. [HISTORY.md](HISTORY.md) retains earlier dated implementation notes solely as history; do not copy its superseded run instructions.

Key decisions: multi-user local-first data on the application host; Black default with five theme options; automatic bundled-model removal; visible optional tags; strict generation with explicit closest-match; 50% default cohesion; no network request for Inspiration until Explore; HTTPS-only server mode; one application replica per data volume. Full installation backups and portable collection exports have different scopes.

See [collection backups and cloud copies](BACKUPS.md) for the Backups tab, single-file compression and administrator in-app S3/Drive/OneDrive setup, Docker configuration overrides and optional external uploader.
