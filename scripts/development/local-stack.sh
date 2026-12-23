#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

repo=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
refuse() { printf 'LOCAL_STACK_REFUSED: %s\n' "$*" >&2; exit 1; }
for tool in docker python3 curl; do
    command -v "$tool" >/dev/null || refuse "$tool is required"
done
docker compose version >/dev/null || refuse 'Docker Compose v2 is required'
# !override requires Compose 2.24.4 or newer; config below fails closed on older versions.
docker info >/dev/null || refuse 'Docker must be running'
DOMAIN=${DOMAIN:-ratahq.local.test}
[[ $DOMAIN =~ ^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$ && $DOMAIN == *.* && $DOMAIN != *..* ]] || refuse 'DOMAIN must be a lowercase DNS name'
[[ ${LOCAL_STACK_KEEP:-0} == 0 || ${LOCAL_STACK_KEEP:-0} == 1 ]] || refuse 'LOCAL_STACK_KEEP must be 0 or 1'

# Never inherit Compose inputs that could select an existing project, credential, or receiver.
unset RATAHQ_MIGRATION_PASSWORD RATAHQ_RUNTIME_PASSWORD DEVELOPMENT_DOMAIN RATAHQ_SHELL_CREDENTIAL
unset ALERTMANAGER_CONFIG COMPOSE_FILE COMPOSE_PROJECT_NAME COMPOSE_PROFILES COMPOSE_ENV_FILES
unset LOCAL_SOURCE_ROOT LOCAL_RUNTIME_IMAGE LOCAL_SHELL_IMAGE LOCAL_CONSUMER_IMAGE
project="ratahq-local-$(date -u +%Y%m%d%H%M%S)-$$"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-local.XXXXXXXX")
compose_dir="$scratch/development"
runtime_image="$project-runtime:local"
shell_image="$project-shell:local"
consumer_image="$project-consumer:local"
built=0
compose_ready=0
success=0

# Bound Docker cleanup calls even if the daemon stops answering. Never prune global resources.
bounded() {
    python3 - "$@" <<'PY'
import subprocess, sys
try:
    sys.exit(subprocess.run(sys.argv[2:], timeout=int(sys.argv[1])).returncode)
except subprocess.TimeoutExpired:
    print("LOCAL_STACK_REFUSED: cleanup command timed out", file=sys.stderr)
    sys.exit(1)
PY
}
compose() {
    docker compose --project-directory "$compose_dir" --env-file "$compose_dir/.env" \
        -f "$compose_dir/compose.yaml" -f "$compose_dir/compose.local.yaml" -p "$project" "$@"
}
cleanup() {
    local status=$?
    trap - EXIT INT TERM
    if [[ $success == 1 && ${LOCAL_STACK_KEEP:-0} == 1 ]]; then
        exit "$status"
    fi
    local clean=1 helper_id image_id
    if helper_id=$(bounded 15 docker container ls --all --quiet --filter "name=^/${project}-helper$"); then
        if [[ -n $helper_id ]]; then
            bounded 30 docker container rm --force "$project-helper" >&2 || clean=0
        fi
    else
        clean=0
    fi
    # init may have failed with private files still owned by the container UID.
    if [[ $built == 1 && -d $scratch/bootstrap ]]; then
        bounded 30 docker run --rm --name "$project-helper" --network none --user 0:0 --entrypoint /bin/sh \
            -v "$scratch/bootstrap:/bootstrap" "$runtime_image" -ec \
            'chown -R "$1:$2" /bootstrap; chmod -R u+rwX /bootstrap' sh "$(id -u)" "$(id -g)" >&2 || clean=0
    fi
    if [[ $compose_ready == 1 ]]; then
        # All profiles: an operator may have added the observability or tools services by hand.
        bounded 120 docker compose --project-directory "$compose_dir" --env-file "$compose_dir/.env" \
            -f "$compose_dir/compose.yaml" -f "$compose_dir/compose.local.yaml" -p "$project" \
            --profile observability --profile tools \
            down --timeout 15 --volumes --remove-orphans --rmi local >&2 || clean=0
    fi
    if [[ $clean == 1 ]]; then
        # `down --rmi local` removes the project-built images; this loop only catches leftovers.
        for image in "$runtime_image" "$shell_image" "$consumer_image"; do
            if ! image_id=$(bounded 15 docker image ls --quiet --filter "reference=$image"); then
                clean=0
                continue
            fi
            if [[ -n $image_id ]]; then
                bounded 60 docker image rm "$image" >&2 || clean=0
            fi
        done
    fi
    if [[ $clean == 1 ]]; then
        rm -rf -- "$scratch"
    else
        printf 'LOCAL_STACK_REFUSED: cleanup incomplete; retained project %s and scratch %s\n' "$project" "$scratch" >&2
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
    raise SystemExit("LOCAL_STACK_REFUSED: LOCAL_EDGE_PORT must be in 1024..65535")
with socket.socket() as edge, socket.socket() as shell:
    edge.bind(("127.0.0.1", int(requested) if requested else 0))
    shell.bind(("127.0.0.1", 0))
    print(edge.getsockname()[1], shell.getsockname()[1])
PY
)
read -r edge_port shell_port <<<"$ports"

# Mirror deploy/development's relative mounts, but build from the real checkout.
# !override replaces the entire port list: no host 80, 443, or UDP listener survives.
# The shell also joins `edge`: Docker cannot publish a port from an internal-only network, and
# the browser leg is a loopback HTTP listener that exists only in this disposable stack.
cat >"$compose_dir/compose.local.yaml" <<'YAML'
services:
  migrate:
    image: ${LOCAL_RUNTIME_IMAGE:?}
    build:
      context: ${LOCAL_SOURCE_ROOT:?}
      target: runtime
  ratahq:
    image: ${LOCAL_RUNTIME_IMAGE:?}
  shell:
    image: ${LOCAL_SHELL_IMAGE:?}
    build:
      context: ${LOCAL_SOURCE_ROOT:?}
    ports: !override
      - "127.0.0.1:${LOCAL_SHELL_PORT:?}:8890"
    networks:
      - backend
      - edge
  consumer:
    image: ${LOCAL_CONSUMER_IMAGE:?}
    build:
      context: ${LOCAL_SOURCE_ROOT:?}
      dockerfile: Dockerfile
      target: consumer
    profiles: [tools]
  caddy:
    ports: !override
      - "127.0.0.1:${LOCAL_EDGE_PORT:?}:443"
  prometheus:
    profiles: [observability]
  alertmanager:
    profiles: [observability]
YAML
python3 - "$compose_dir" "$repo" "$DOMAIN" "$edge_port" "$shell_port" "$runtime_image" "$shell_image" "$consumer_image" <<'PY'
import json, pathlib, secrets, sys
folder, repo, domain, edge, shell, runtime_image, shell_image, consumer_image = sys.argv[1:]
values = {
    "RATAHQ_MIGRATION_PASSWORD": secrets.token_hex(24),
    "RATAHQ_RUNTIME_PASSWORD": secrets.token_hex(24),
    "DEVELOPMENT_DOMAIN": domain,
    "RATAHQ_SHELL_CREDENTIAL": f"{folder}/runtime/demo-credential.json",
    "LOCAL_SOURCE_ROOT": repo,
    "LOCAL_RUNTIME_IMAGE": runtime_image,
    "LOCAL_SHELL_IMAGE": shell_image,
    "LOCAL_CONSUMER_IMAGE": consumer_image,
    "LOCAL_EDGE_PORT": edge,
    "LOCAL_SHELL_PORT": shell,
}
if any("$" in value or "\n" in value or "\r" in value for value in values.values()):
    raise SystemExit("LOCAL_STACK_REFUSED: interpolation characters in local paths or inputs")
pathlib.Path(folder, ".env").write_text("".join(f"{key}={json.dumps(value)}\n" for key, value in values.items()))
PY
# Avoid an inherited LOCAL_EDGE_PORT overriding the selected default; all interpolation uses .env.
unset LOCAL_EDGE_PORT LOCAL_SHELL_PORT
compose config --quiet
compose_ready=1
compose build migrate shell consumer >&2
built=1

docker run --rm --name "$project-helper" --network none --user 0:0 --entrypoint /bin/sh \
    -v "$scratch/bootstrap:/bootstrap" "$runtime_image" -ec 'chown 65532:65532 /bootstrap; chmod 700 /bootstrap' >&2
# init requires a nonexistent directory, so mount its parent rather than the output itself.
docker run --rm --name "$project-helper" --network none --user 65532:65532 \
    -v "$scratch/bootstrap:/bootstrap" "$runtime_image" init \
    --directory /bootstrap/runtime --public-origin "https://$DOMAIN" --listen 0.0.0.0:8791 >&2
# Keep credentials private to the consuming UID; make config mounts readable as in the drill.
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
# init embeds absolute paths. Relocate the references and the removals list, never a pinned digest.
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
compose up -d --wait --wait-timeout 180 postgres migrate grant-runtime ratahq caddy >&2

# The approved package is not an active client until a manager onboards it. Management stays
# off the edge: share only the API network namespace, using the CLI's loopback HTTP exception.
api_container=$(compose ps -q ratahq)
[[ -n $api_container ]] || refuse 'API container is missing'
docker run --rm --name "$project-helper" --network "container:$api_container" --user 65532:65532 \
    --tmpfs /work:rw,nosuid,nodev,uid=65532,gid=65532,mode=0700 \
    -v "$compose_dir/runtime/manager-credential.json:/run/secrets/manager.json:ro" \
    "$consumer_image" onboard --base-url http://127.0.0.1:8791 \
    --token-audience "https://$DOMAIN/api/v1/token" --credential /run/secrets/manager.json \
    --application-id application-local-demo --prepared-request /work/onboarding.json \
    >"$compose_dir/onboarding.json"
python3 - "$compose_dir/onboarding.json" <<'PY'
import json, re, sys
result = json.load(open(sys.argv[1]))["result"]
if (not re.fullmatch(r"[0-9a-f]{64}", result.get("operation_id", ""))
        or result.get("application_id") != "application-local-demo"
        or result.get("client_id") != "client-local-demo"):
    raise SystemExit("LOCAL_STACK_REFUSED: onboarding did not accept the generated demo client")
PY

# Caddy has no healthcheck; wait for its generated CA before making a pinned TLS probe.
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
compose up -d --wait --wait-timeout 180 shell >&2

# Browser access is loopback HTTP; the BFF's requests to Caddy/API remain pinned-root TLS.
NO_PROXY='*' no_proxy='*' DEVELOPMENT_EDGE_CA="$compose_dir/runtime/edge-root.crt" \
    DEVELOPMENT_RESOLVE="$DOMAIN:$edge_port:127.0.0.1" \
    bash "$repo/scripts/development/check-edge-policy.sh" "https://$DOMAIN:$edge_port" >&2
NO_PROXY='*' no_proxy='*' DEVELOPMENT_EDGE_CA="$compose_dir/runtime/edge-root.crt" \
    DEVELOPMENT_RESOLVE="shell.$DOMAIN:$edge_port:127.0.0.1" \
    bash "$repo/scripts/development/check-shell-edge-policy.sh" "https://shell.$DOMAIN:$edge_port" >&2
# The browser leg must actually be published: shell readiness over loopback proves the port
# binding and, through the shell's upstream probe, the shell -> Caddy -> API path.
command curl --noproxy '*' --fail --silent --show-error --max-time 10 \
    "http://127.0.0.1:$shell_port/readyz" >"$compose_dir/shell-readyz.json"
python3 - "$compose_dir/shell-readyz.json" <<'PY'
import json, sys
body = json.loads(open(sys.argv[1], encoding="utf-8").read())
if body.get("status") != "ready" or body.get("upstream") != "ready":
    raise SystemExit(f"LOCAL_STACK_REFUSED: shell readiness over the browser port is {body!r}")
PY

python3 - "$project" "$scratch" "$compose_dir" "$edge_port" "$shell_port" "$DOMAIN" \
    "${LOCAL_STACK_KEEP:-0}" "$runtime_image" "$shell_image" "$consumer_image" <<'PY'
import json, pathlib, shlex, sys
project, scratch, folder, edge, shell, domain, keep, *images = sys.argv[1:]
runtime = pathlib.Path(folder, "runtime")
bootstrap = json.loads((runtime / "bootstrap-summary.json").read_text())
onboarding = json.loads(pathlib.Path(folder, "onboarding.json").read_text())
compose = ["docker", "compose", "--project-directory", folder, "--env-file", f"{folder}/.env",
           "-f", f"{folder}/compose.yaml", "-f", f"{folder}/compose.local.yaml", "-p", project]
# `down --rmi local` removes the project-built images; remove only leftovers, never fail on absence.
image_sweep = " ".join(
    f'[ -z "$(docker image ls --quiet --filter reference={shlex.quote(image)})" ] || docker image rm {shlex.quote(image)};'
    for image in images
)
teardown = " && ".join([
    shlex.join(compose + ["--profile", "observability", "--profile", "tools", "down", "--timeout", "15", "--volumes", "--remove-orphans", "--rmi", "local"]),
    f"{{ {image_sweep} }}",
    shlex.join(["rm", "-rf", "--", scratch]),
])
summary = {
    "project_name": project, "scratch_dir": scratch, "compose_dir": folder,
    "edge_port": int(edge), "shell_port": int(shell), "domain": domain,
    "api_edge_url": f"https://{domain}:{edge}",
    "shell_edge_url": f"https://shell.{domain}:{edge}",
    "browser_url": f"http://127.0.0.1:{shell}",
    "edge_root_path": str(runtime / "edge-root.crt"),
    "demo_credential_path": str(runtime / "demo-credential.json"),
    "bootstrap_summary": bootstrap,
    "onboarding_operation_id": onboarding["result"]["operation_id"],
    "kept": keep == "1", "teardown_command": teardown,
}
pathlib.Path(folder, "local-stack-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
print(json.dumps(summary))
if keep == "1":
    print("LOCAL_STACK_TEARDOWN: " + teardown, file=sys.stderr)
PY
success=1
