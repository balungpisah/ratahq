# Deployment CI follow-up: PostgreSQL initialization race

Verification run `36399753433` passed the harness helper checks, then failed the
preflight test's first `CREATE TABLE` with psql exit 2 (connection failure).
The disposable database helper waited on a Unix-socket `pg_isready` probe.

The pinned PostgreSQL image entrypoint starts a temporary initialization server
with `listen_addresses=''`, stops it, and starts the final server. Unix-socket
readiness can accept that temporary server and race its subsequent shutdown.
The helper now probes TCP at `127.0.0.1` inside the container, which the temporary
server cannot satisfy. The first SQL command runs only after the final server
accepts connections. No application or migration behavior changed.

The full disposable-PostgreSQL preflight boundary test passes with this change.
This is a harness correction discovered during deployment validation after
`766fffb`; the earlier benchmark reports retain their original harness hashes.
