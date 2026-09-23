#!/bin/sh
set -eu

# Runs once, as the bootstrap superuser, when the data volume is first initialised.
# deploy/development/compose.yaml bootstraps as `postgres`: the migration role is then created
# here as a non-superuser that owns the deployment database and schema. A harness that still
# bootstraps as ratahq_migration (scripts/development/drill-backup-restore.sh) skips that step.
# The runtime role receives its grants later from deploy/sql/least-privilege.sql.example.
if [ "$POSTGRES_USER" != ratahq_migration ]; then
  psql --set=ON_ERROR_STOP=1 \
    --username "$POSTGRES_USER" \
    --dbname "$POSTGRES_DB" \
    --set=database="$POSTGRES_DB" \
    --set=migration_password="$RATAHQ_MIGRATION_PASSWORD" <<'SQL'
CREATE ROLE ratahq_migration
  LOGIN
  NOSUPERUSER
  NOCREATEDB
  NOCREATEROLE
  NOREPLICATION
  NOBYPASSRLS
  PASSWORD :'migration_password';
ALTER DATABASE :"database" OWNER TO ratahq_migration;
ALTER SCHEMA public OWNER TO ratahq_migration;
-- Neither application role has any business in the maintenance or template databases.
REVOKE CONNECT, TEMPORARY ON DATABASE postgres, template1 FROM PUBLIC;
SQL
fi

psql --set=ON_ERROR_STOP=1 \
  --username "$POSTGRES_USER" \
  --dbname "$POSTGRES_DB" \
  --set=runtime_password="$RATAHQ_RUNTIME_PASSWORD" <<'SQL'
CREATE ROLE ratahq_runtime
  LOGIN
  NOSUPERUSER
  NOCREATEDB
  NOCREATEROLE
  NOINHERIT
  NOREPLICATION
  NOBYPASSRLS
  PASSWORD :'runtime_password';
SQL
