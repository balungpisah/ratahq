#!/usr/bin/env bash
# Disposable real Caddy → ratahq-api → ratahq-shell journey for T02.
#
# Starts a throwaway Compose project using postgres:18.6-bookworm, caddy:2.10-alpine,
# and a current ratahq runtime/shell image that includes `init` plus current
# migrations. Prefer ratahq:development / ratahq-shell:development when those
# tags already know `init`; otherwise use (and if needed build) ratahq:t02-journey
# from this checkout. The harness does not touch deploy/development/.env or
# runtime/, and does not stop unrelated containers. Every container running when
# the harness starts is verified still running at cleanup; REAL_EDGE_PROTECTED
# may name an explicit space-separated list instead of that snapshot.
#
# Acceptance sentinels (stdout):
#   REAL_EDGE_JOURNEY_OK
#   EDGE_DENIALS_OK
#
# Usage:
#   scripts/development/check-real-edge-journey.sh
#   REAL_EDGE_JOURNEY_KEEP=1 scripts/development/check-real-edge-journey.sh
#   REAL_EDGE_RUNTIME_IMAGE=<current-api> REAL_EDGE_SHELL_IMAGE=<current-shell> scripts/development/check-real-edge-journey.sh
set -Eeuo pipefail
umask 077

repo=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
refuse() { printf 'REAL_EDGE_JOURNEY_REFUSED: %s\n' "$*" >&2; exit 1; }
note() { printf 'real-edge-journey: %s\n' "$*" >&2; }

# Containers unrelated to this disposable project must still be running after
# cleanup. Default: every container running when this script starts, which is
# strictly broader than naming individual workloads. REAL_EDGE_PROTECTED narrows
# or extends that set for callers that know their co-tenant containers.
PROTECTED_NAMES=${REAL_EDGE_PROTECTED:-}
for tool in docker python3 curl; do
    command -v "$tool" >/dev/null || refuse "$tool is required"
done
docker compose version >/dev/null || refuse 'Docker Compose v2 is required'
docker info >/dev/null || refuse 'Docker must be running'
docker image inspect postgres:18.6-bookworm >/dev/null 2>&1 || refuse 'postgres:18.6-bookworm image is not present'
docker image inspect caddy:2.10-alpine >/dev/null 2>&1 || refuse 'caddy:2.10-alpine image is not present'
if [ -z "$PROTECTED_NAMES" ]; then
    PROTECTED_NAMES=$(docker ps --format '{{.Names}}')
fi

image_has_init() {
    local image=$1 usage
    docker image inspect "$image" >/dev/null 2>&1 || return 1
    usage=$(docker run --rm --network none --entrypoint /usr/local/bin/ratahq-api "$image" --help 2>&1 || true)
    grep -Fq 'init --directory' <<<"$usage"
}

ensure_images() {
    # A caller validating a changed checkout can pin freshly built images without
    # replacing the developer's shared tags or accidentally testing an older build.
    if [[ -n ${REAL_EDGE_RUNTIME_IMAGE:-} || -n ${REAL_EDGE_SHELL_IMAGE:-} ]]; then
        [[ -n ${REAL_EDGE_RUNTIME_IMAGE:-} && -n ${REAL_EDGE_SHELL_IMAGE:-} ]] || refuse 'both explicit edge journey images are required'
        image_has_init "$REAL_EDGE_RUNTIME_IMAGE" || refuse 'explicit runtime image is absent or has no init'
        docker image inspect "$REAL_EDGE_SHELL_IMAGE" >/dev/null 2>&1 || refuse 'explicit shell image is absent'
        runtime_image=$REAL_EDGE_RUNTIME_IMAGE
        shell_image=$REAL_EDGE_SHELL_IMAGE
        return
    fi
    if image_has_init ratahq:development && docker image inspect ratahq-shell:development >/dev/null 2>&1; then
        runtime_image=ratahq:development
        shell_image=ratahq-shell:development
        return
    fi
    if image_has_init ratahq:t02-journey && docker image inspect ratahq-shell:t02-journey >/dev/null 2>&1; then
        runtime_image=ratahq:t02-journey
        shell_image=ratahq-shell:t02-journey
        return
    fi
    note 'ratahq:development has no init/current migrations; building ratahq:t02-journey from this checkout'
    docker build --target runtime -t ratahq:t02-journey -f "$repo/Dockerfile" "$repo" >&2
    docker build --target shell -t ratahq-shell:t02-journey -f "$repo/Dockerfile" "$repo" >&2
    image_has_init ratahq:t02-journey || refuse 'built ratahq:t02-journey still has no init'
    runtime_image=ratahq:t02-journey
    shell_image=ratahq-shell:t02-journey
}

runtime_image=
shell_image=
ensure_images
note "using runtime image $runtime_image and shell image $shell_image"

DOMAIN=${DOMAIN:-ratahq.t02.test}
[[ $DOMAIN =~ ^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$ && $DOMAIN == *.* && $DOMAIN != *..* ]] || refuse 'DOMAIN must be a lowercase DNS name'
[[ ${REAL_EDGE_JOURNEY_KEEP:-0} == 0 || ${REAL_EDGE_JOURNEY_KEEP:-0} == 1 ]] || refuse 'REAL_EDGE_JOURNEY_KEEP must be 0 or 1'

# Never inherit Compose inputs that could select an existing project or credential.
unset RATAHQ_MIGRATION_PASSWORD RATAHQ_RUNTIME_PASSWORD DEVELOPMENT_DOMAIN RATAHQ_SHELL_CREDENTIAL
unset ALERTMANAGER_CONFIG COMPOSE_FILE COMPOSE_PROJECT_NAME COMPOSE_PROFILES COMPOSE_ENV_FILES
unset LOCAL_SOURCE_ROOT LOCAL_RUNTIME_IMAGE LOCAL_SHELL_IMAGE LOCAL_CONSUMER_IMAGE

suffix=$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')
project="ratahq-t02-${suffix}"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-t02.XXXXXXXX")
scratch=$(cd "$scratch" && pwd -P)
compose_dir="$scratch/development"
compose_ready=0
success=0

assert_owned_project() {
    [[ $project == ratahq-t02-* ]] || refuse "refusing to manage project name $project"
}

bounded() {
    python3 - "$@" <<'PY'
import subprocess, sys
try:
    sys.exit(subprocess.run(sys.argv[2:], timeout=int(sys.argv[1])).returncode)
except subprocess.TimeoutExpired:
    print("REAL_EDGE_JOURNEY_REFUSED: cleanup command timed out", file=sys.stderr)
    sys.exit(1)
PY
}

compose() {
    assert_owned_project
    docker compose --project-directory "$compose_dir" --env-file "$compose_dir/.env" \
        -f "$compose_dir/compose.yaml" -f "$compose_dir/compose.journey.yaml" -p "$project" "$@"
}

cleanup() {
    local status=$?
    trap - EXIT INT TERM
    if [[ $success == 1 && ${REAL_EDGE_JOURNEY_KEEP:-0} == 1 ]]; then
        exit "$status"
    fi
    local clean=1 helper_id
    assert_owned_project
    if helper_id=$(bounded 15 docker container ls --all --quiet --filter "name=^/${project}-helper$"); then
        if [[ -n $helper_id ]]; then
            bounded 30 docker container rm --force "$project-helper" >&2 || clean=0
        fi
    else
        clean=0
    fi
    if [[ $compose_ready == 1 ]]; then
        bounded 120 docker compose --project-directory "$compose_dir" --env-file "$compose_dir/.env" \
            -f "$compose_dir/compose.yaml" -f "$compose_dir/compose.journey.yaml" -p "$project" \
            --profile observability \
            down --timeout 15 --volumes --remove-orphans >&2 || clean=0
    fi
    for name in $PROTECTED_NAMES; do
        if ! docker inspect --format '{{.State.Running}}' "$name" 2>/dev/null | grep -qx true; then
            printf 'REAL_EDGE_JOURNEY_REFUSED: protected container %s is no longer running\n' "$name" >&2
            status=1
        fi
    done
    if [[ $clean == 1 ]]; then
        rm -rf -- "$scratch"
    else
        printf 'REAL_EDGE_JOURNEY_REFUSED: cleanup incomplete; retained project %s and scratch %s\n' "$project" "$scratch" >&2
        status=1
    fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

mkdir -p "$compose_dir" "$scratch/sql" "$scratch/observability" "$scratch/bootstrap"
cp "$repo/deploy/development/compose.yaml" "$repo/deploy/development/Caddyfile" \
    "$repo/deploy/development/create-runtime-role.sh" "$compose_dir/"
cp -R "$repo/deploy/development/fixtures" "$compose_dir/fixtures"
cp "$repo/deploy/sql/least-privilege.sql.example" "$scratch/sql/"
for file in prometheus.yaml alerts.yaml alertmanager.yaml; do
    cp "$repo/deploy/observability/$file" "$scratch/observability/"
done
chmod 755 "$scratch" "$compose_dir" "$scratch/sql" "$scratch/observability" "$compose_dir/create-runtime-role.sh"
chmod 644 "$compose_dir/compose.yaml" "$compose_dir/Caddyfile" "$scratch/sql/least-privilege.sql.example" "$scratch/observability/"*.yaml

ports=$(python3 - "${LOCAL_EDGE_PORT:-}" <<'PY'
import socket, sys
requested = sys.argv[1]
if requested and (not requested.isdecimal() or not 1024 <= int(requested) <= 65535):
    raise SystemExit("REAL_EDGE_JOURNEY_REFUSED: LOCAL_EDGE_PORT must be in 1024..65535")
with socket.socket() as edge:
    edge.bind(("127.0.0.1", int(requested) if requested else 0))
    print(edge.getsockname()[1])
PY
)
edge_port=$ports

cat >"$compose_dir/compose.journey.yaml" <<'YAML'
services:
  postgres:
    restart: "no"
  migrate:
    image: ${T02_RUNTIME_IMAGE:?}
    pull_policy: never
    restart: "no"
  grant-runtime:
    restart: "no"
  ratahq:
    image: ${T02_RUNTIME_IMAGE:?}
    pull_policy: never
    restart: "no"
  shell:
    image: ${T02_SHELL_IMAGE:?}
    pull_policy: never
    restart: "no"
  caddy:
    restart: "no"
    ports: !override
      - "127.0.0.1:${LOCAL_EDGE_PORT:?}:443"
  prometheus:
    profiles: [observability]
  alertmanager:
    profiles: [observability]
YAML

python3 - "$compose_dir" "$DOMAIN" "$edge_port" "$runtime_image" "$shell_image" <<'PY'
import json, pathlib, secrets, sys
folder, domain, edge, runtime_image, shell_image = sys.argv[1:]
values = {
    "RATAHQ_MIGRATION_PASSWORD": secrets.token_hex(24),
    "RATAHQ_RUNTIME_PASSWORD": secrets.token_hex(24),
    "DEVELOPMENT_DOMAIN": domain,
    "RATAHQ_SHELL_CREDENTIAL": f"{folder}/runtime/demo-credential.json",
    "LOCAL_EDGE_PORT": edge,
    "T02_RUNTIME_IMAGE": runtime_image,
    "T02_SHELL_IMAGE": shell_image,
}
if any("$" in value or "\n" in value or "\r" in value for value in values.values()):
    raise SystemExit("REAL_EDGE_JOURNEY_REFUSED: interpolation characters in local paths or inputs")
pathlib.Path(folder, ".env").write_text("".join(f"{key}={json.dumps(value)}\n" for key, value in values.items()))
PY
unset LOCAL_EDGE_PORT
compose config --quiet
compose_ready=1

docker run --rm --name "$project-helper" --network none --user 0:0 --entrypoint /bin/sh \
    -v "$scratch/bootstrap:/bootstrap" "$runtime_image" -ec 'chown 65532:65532 /bootstrap; chmod 700 /bootstrap' >&2
docker run --rm --name "$project-helper" --network none --user 65532:65532 \
    -v "$scratch/bootstrap:/bootstrap" "$runtime_image" init \
    --directory /bootstrap/runtime --public-origin "https://$DOMAIN" --listen 0.0.0.0:8791 >&2
docker run --rm --name "$project-helper" --network none --user 0:0 --entrypoint /bin/sh \
    -v "$scratch/bootstrap:/bootstrap" "$runtime_image" -ec '
    chown "$1:$2" /bootstrap /bootstrap/runtime
    chmod 755 /bootstrap /bootstrap/runtime
    for file in runtime.json genesis-plan.json custody.json management-bootstrap.json bootstrap-summary.json; do
        chown "$1:$2" "/bootstrap/runtime/$file"
        chmod 644 "/bootstrap/runtime/$file"
    done
    chmod 600 /bootstrap/runtime/manager-credential.json /bootstrap/runtime/demo-credential.json
    # The service writes its removals list here; the user who removes this stack can delete it.
    chmod 777 /bootstrap/runtime/removals
    ' sh "$(id -u)" "$(id -g)" >&2
mv "$scratch/bootstrap/runtime" "$compose_dir/runtime"
rmdir "$scratch/bootstrap"
python3 - "$compose_dir/runtime/runtime.json" <<'PY'
import json, pathlib, sys
path = pathlib.Path(sys.argv[1])
config = json.loads(path.read_text())
for field, target in {
    "custody_bundle": "/run/secrets/ratahq/custody.json",
    "genesis_plan": "/run/config/ratahq/genesis-plan.json",
    "management_bootstrap": "/run/secrets/ratahq/management-bootstrap.json",
}.items():
    config[field]["path"] = target
config["removals_file"] = "/var/lib/ratahq/removals/removals.jsonl"
path.write_text(json.dumps(config, indent=2) + "\n")
PY

# Provision through the trusted offline command before the API writer starts.
python3 - "$compose_dir/runtime" <<'PY'
import json, pathlib, sys
folder = pathlib.Path(sys.argv[1])
summary = json.loads((folder / "bootstrap-summary.json").read_text())
bootstrap = json.loads((folder / "management-bootstrap.json").read_text())
package = next(
    package for package in bootstrap["approved_packages"]
    if package["application_template"]["application"] == summary["demo_application_id"]
)
(folder / "identity-seed.json").write_text(json.dumps({"memberships": [{
    "application": summary["demo_application_id"],
    "tenant": package["tenant_template"]["tenant"],
    "subject": summary["demo_subject"],
    "participation_epoch": "epoch-real-edge-demo",
    "account_user": "user-real-edge-demo",
}]}))
PY
chmod 644 "$compose_dir/runtime/identity-seed.json"
compose up -d postgres migrate grant-runtime >&2
compose wait grant-runtime >&2
compose run --rm --no-deps -T \
    -v "$compose_dir/runtime/identity-seed.json:/run/config/ratahq/identity-seed.json:ro" \
    ratahq seed --file /run/config/ratahq/identity-seed.json \
    >"$compose_dir/runtime/identity-receipt.json"
python3 - "$compose_dir/runtime" <<'PY'
import json, pathlib, sys
folder = pathlib.Path(sys.argv[1])
path = folder / "bootstrap-summary.json"
summary = json.loads(path.read_text())
receipt = json.loads((folder / "identity-receipt.json").read_text())
summary["demo_subject"] = receipt["memberships"][0]["handle"]
path.write_text(json.dumps(summary, indent=2) + "\n")
PY

note "starting disposable postgres/api/caddy project $project"
compose up -d --wait --wait-timeout 180 postgres migrate grant-runtime ratahq caddy >&2

api_container=$(compose ps -q ratahq)
[[ -n $api_container ]] || refuse 'API container is missing'

compose exec -T caddy sh -ec '
    for attempt in $(seq 1 60); do
        if test -s /data/caddy/pki/authorities/local/root.crt; then exit 0; fi
        sleep 1
    done
    exit 1
' >&2
compose cp caddy:/data/caddy/pki/authorities/local/root.crt "$compose_dir/runtime/edge-root.crt" >&2
chmod 644 "$compose_dir/runtime/edge-root.crt"
command curl --noproxy '*' --cacert "$compose_dir/runtime/edge-root.crt" \
    --resolve "$DOMAIN:$edge_port:127.0.0.1" --fail --silent --show-error \
    --retry 30 --retry-delay 1 --retry-connrefused --retry-max-time 60 --max-time 5 \
    "https://$DOMAIN:$edge_port/readyz" >/dev/null
note "API edge is ready on https://$DOMAIN:$edge_port/readyz"

compose up -d --wait --wait-timeout 180 shell >&2
command curl --noproxy '*' --cacert "$compose_dir/runtime/edge-root.crt" \
    --resolve "shell.$DOMAIN:$edge_port:127.0.0.1" --fail --silent --show-error \
    --retry 30 --retry-delay 1 --retry-connrefused --retry-max-time 60 --max-time 5 \
    "https://shell.$DOMAIN:$edge_port/readyz" >/dev/null
note "shell edge is ready on https://shell.$DOMAIN:$edge_port/readyz"

api_origin="https://$DOMAIN:$edge_port"
shell_origin="https://shell.$DOMAIN:$edge_port"

NO_PROXY='*' no_proxy='*' DEVELOPMENT_EDGE_CA="$compose_dir/runtime/edge-root.crt" \
    DEVELOPMENT_RESOLVE="$DOMAIN:$edge_port:127.0.0.1" \
    bash "$repo/scripts/development/check-edge-policy.sh" "$api_origin" >&2
NO_PROXY='*' no_proxy='*' DEVELOPMENT_EDGE_CA="$compose_dir/runtime/edge-root.crt" \
    DEVELOPMENT_RESOLVE="shell.$DOMAIN:$edge_port:127.0.0.1" \
    bash "$repo/scripts/development/check-shell-edge-policy.sh" "$shell_origin" >&2

python3 "$repo/scripts/development/check-real-edge-journey.py" \
    --api-origin "$api_origin" \
    --shell-origin "$shell_origin" \
    --ca "$compose_dir/runtime/edge-root.crt" \
    --demo-credential "$compose_dir/runtime/demo-credential.json" \
    --manager-credential "$compose_dir/runtime/manager-credential.json" \
    --bootstrap "$compose_dir/runtime/bootstrap-summary.json" \
    --api-container "$api_container" \
    --token-audience "https://$DOMAIN/api/v1/token"

printf 'EDGE_DENIALS_OK\n'
success=1
if [[ ${REAL_EDGE_JOURNEY_KEEP:-0} == 1 ]]; then
    python3 - "$project" "$scratch" "$compose_dir" "$edge_port" "$DOMAIN" <<'PY'
import json, pathlib, shlex, sys
project, scratch, folder, edge, domain = sys.argv[1:]
teardown = " && ".join([
    shlex.join(["docker", "compose", "--project-directory", folder, "--env-file", f"{folder}/.env",
                "-f", f"{folder}/compose.yaml", "-f", f"{folder}/compose.journey.yaml", "-p", project,
                "--profile", "observability", "down", "--timeout", "15", "--volumes", "--remove-orphans"]),
    shlex.join(["rm", "-rf", "--", scratch]),
])
print("REAL_EDGE_JOURNEY_TEARDOWN: " + teardown, file=sys.stderr)
pathlib.Path(folder, "journey-summary.json").write_text(json.dumps({
    "project_name": project,
    "api_edge_url": f"https://{domain}:{edge}",
    "shell_edge_url": f"https://shell.{domain}:{edge}",
    "teardown_command": teardown,
}, indent=2) + "\n")
PY
fi
