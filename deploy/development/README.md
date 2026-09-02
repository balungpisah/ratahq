# Development deployment

This Compose stack runs RataHQ, PostgreSQL, and an HTTPS health/readiness edge on one development
host. It is a trial environment, not production-admission evidence. PostgreSQL traffic remains on
an internal Docker network, and the public edge deliberately exposes only `/healthz` and `/readyz`
until independently generated client authority is available.

Required untracked inputs beside `compose.yaml`:

- `.env` containing random `RATAHQ_MIGRATION_PASSWORD`, `RATAHQ_RUNTIME_PASSWORD`, and the
  `DEVELOPMENT_DOMAIN`;
- `runtime/` containing `runtime.json`, `genesis-plan.json`, `custody.json`, and
  `management-bootstrap.json` with matching digests.

Start or update the stack with:

```sh
docker compose build migrate
docker compose up -d
docker compose ps
curl --fail --silent --show-error "https://${DEVELOPMENT_DOMAIN}/readyz"
```

The first PostgreSQL initialization creates separate migration and runtime roles. The migration
container applies embedded migrations, and the one-shot grant container removes schema creation
rights and grants only the runtime table contract before RataHQ starts.
