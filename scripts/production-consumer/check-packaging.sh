#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_PACKAGING_REFUSED
DOCKERFILE="$REPO_ROOT/Dockerfile"
COMPOSE="$REPO_ROOT/deploy/development/compose.yaml"
SHELL_CREDENTIAL_FIXTURE="$REPO_ROOT/deploy/development/fixtures/shell-credential.compose-config.json"
ALERTMANAGER_FIXTURE="$REPO_ROOT/deploy/observability/alertmanager.yaml"
RUNTIME_BASE_REF='debian:bookworm-slim@sha256:88200866dfff7ea7f5cbcb6ec7c8a701889efe6fe859fe64d6990e4b07ea4171'
OWNER_LABEL_KEY='io.ratahq.packaging-run'

command -v docker >/dev/null 2>&1 || fail 'docker is required'
command -v python3 >/dev/null 2>&1 || fail 'python3 is required'
docker info >/dev/null 2>&1 || fail 'docker daemon is unavailable'
docker compose version >/dev/null 2>&1 || fail 'docker compose is unavailable'
[ -f "$DOCKERFILE" ] || fail 'Dockerfile missing'
[ -f "$COMPOSE" ] || fail 'development Compose file missing'
[ -f "$SHELL_CREDENTIAL_FIXTURE" ] || fail 'nonsecret shell Compose fixture missing'
[ -f "$ALERTMANAGER_FIXTURE" ] || fail 'nonsecret Alertmanager fixture missing'

tmp_dir=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-packaging.XXXXXX")
suffix=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
[ -n "$suffix" ] || fail 'could not allocate an ownership suffix'
owner_label="$OWNER_LABEL_KEY=$suffix"
runtime_image="ratahq-packaging-runtime:$suffix"
shell_image="ratahq-packaging-shell:$suffix"
consumer_image="ratahq-packaging-consumer:$suffix"
owned_images=("$runtime_image" "$shell_image" "$consumer_image")
owned_containers=()

cleanup() {
    local resource actual
    # Bash 3 treats an empty array as unset under nounset, including in EXIT traps.
    set +eu
    for resource in "${owned_containers[@]}"; do
        actual=$(docker container inspect --format "{{ index .Config.Labels \"$OWNER_LABEL_KEY\" }}" "$resource" 2>/dev/null)
        if [ "$actual" = "$suffix" ]; then
            docker container rm --force --volumes "$resource" >/dev/null 2>&1
        fi
    done
    for resource in "${owned_images[@]}"; do
        actual=$(docker image inspect --format "{{ index .Config.Labels \"$OWNER_LABEL_KEY\" }}" "$resource" 2>/dev/null)
        if [ "$actual" = "$suffix" ]; then
            docker image rm "$resource" >/dev/null 2>&1
        fi
    done
    rm -rf -- "$tmp_dir"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM

for image in "${owned_images[@]}"; do
    if docker image inspect "$image" >/dev/null 2>&1; then
        fail "refusing to overwrite preexisting image tag $image"
    fi
done

docker pull "$RUNTIME_BASE_REF" >/dev/null || fail 'digest-pinned runtime base could not be pulled'
docker image inspect "$RUNTIME_BASE_REF" >"$tmp_dir/runtime-base.inspect.json" \
    || fail 'digest-pinned runtime base could not be inspected'

build_image() {
    local image=$1 target=${2:-}
    local -a target_args=()
    if [ -n "$target" ]; then
        target_args=(--target "$target")
    fi
    DOCKER_BUILDKIT=1 docker build \
        --pull \
        --file "$DOCKERFILE" \
        "${target_args[@]}" \
        --label "$owner_label" \
        --tag "$image" \
        "$REPO_ROOT"
}

# The production runtime target builds the complete locked binary graph. The two remaining target
# builds then reuse those builder and runtime-base layers from BuildKit's local cache.
build_image "$runtime_image" runtime || fail 'runtime image build failed'
build_image "$shell_image" shell || fail 'shell image build failed'
build_image "$consumer_image" consumer || fail 'consumer image build failed'

for target in runtime shell consumer; do
    image_variable="${target}_image"
    image=${!image_variable}
    docker image inspect "$image" >"$tmp_dir/$target.inspect.json" \
        || fail "$target image could not be inspected"
done

python3 - "$tmp_dir" "$suffix" <<'PY' || fail 'built OCI image contract is invalid'
import json
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
owner = sys.argv[2]


def load(name):
    value = json.loads((root / name).read_text(encoding="utf-8"))
    if not isinstance(value, list) or len(value) != 1:
        raise SystemExit(f"{name}: expected exactly one inspected image")
    return value[0]


def refuse(target, message):
    raise SystemExit(f"{target}: {message}")


base = load("runtime-base.inspect.json")
images = {name: load(f"{name}.inspect.json") for name in ("runtime", "shell", "consumer")}
base_layers = base.get("RootFS", {}).get("Layers") or []
if not base_layers:
    refuse("runtime-base", "has no inspectable filesystem layers")

expected = {
    "runtime": {
        "entrypoint": ["/usr/local/bin/ratahq-api"],
        "workdir": "/nonexistent",
        "ports": {"8791/tcp"},
        "health": ["CMD", "curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8791/healthz"],
    },
    "shell": {
        "entrypoint": ["/usr/local/bin/ratahq-shell"],
        "workdir": "/nonexistent",
        "ports": {"8890/tcp"},
        "health": ["CMD", "curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8890/healthz"],
    },
    "consumer": {
        "entrypoint": ["/usr/local/bin/ratahq-consumer"],
        "workdir": "/work",
        "ports": set(),
        "health": None,
    },
}

layer_sets = []
for target, image in images.items():
    config = image.get("Config") or {}
    contract = expected[target]
    if config.get("User") != "65532:65532":
        refuse(target, f"configured user is {config.get('User')!r}, not 65532:65532")
    if config.get("Entrypoint") != contract["entrypoint"]:
        refuse(target, f"entrypoint is {config.get('Entrypoint')!r}")
    if config.get("Cmd") not in (None, []):
        refuse(target, f"unexpected default command {config.get('Cmd')!r}")
    if config.get("WorkingDir") != contract["workdir"]:
        refuse(target, f"working directory is {config.get('WorkingDir')!r}")
    if config.get("StopSignal") != "SIGTERM":
        refuse(target, f"stop signal is {config.get('StopSignal')!r}")
    labels = config.get("Labels") or {}
    if labels.get("io.ratahq.packaging-run") != owner:
        refuse(target, "does not carry this gate's ownership label")
    ports = set((config.get("ExposedPorts") or {}).keys())
    if ports != contract["ports"]:
        refuse(target, f"exposed ports are {sorted(ports)!r}")
    health = config.get("Healthcheck")
    if contract["health"] is None:
        if health not in (None, {}):
            refuse(target, f"unexpected healthcheck {health!r}")
    else:
        if not isinstance(health, dict) or health.get("Test") != contract["health"]:
            refuse(target, f"healthcheck command is {(health or {}).get('Test')!r}")
        expected_health_metadata = {
            "Interval": 15_000_000_000,
            "Timeout": 3_000_000_000,
            "StartPeriod": 10_000_000_000,
            "Retries": 4,
        }
        for key, value in expected_health_metadata.items():
            if health.get(key) != value:
                refuse(target, f"healthcheck {key} is {health.get(key)!r}")
    layers = image.get("RootFS", {}).get("Layers") or []
    if layers[: len(base_layers)] != base_layers:
        refuse(target, "does not descend from the required digest-pinned runtime base")
    if len(layers) <= len(base_layers):
        refuse(target, "does not contain runtime-base and executable layers")
    layer_sets.append(layers)

common = []
for values in zip(*layer_sets):
    if len(set(values)) != 1:
        break
    common.append(values[0])
if len(common) <= len(base_layers):
    refuse("images", "do not share a materialized runtime-base layer above the pinned distribution")
if any(len(layers) <= len(common) for layers in layer_sets):
    refuse("images", "one target has no target-specific executable layer")
PY

rendered_compose="$tmp_dir/development-compose.json"
env -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE \
    -u RATAHQ_SHELL_MANAGEMENT_BASE_URL \
    -u RATAHQ_SHELL_OPERATOR_TOKEN \
    RATAHQ_MIGRATION_PASSWORD=packaging-fixture-migration \
    RATAHQ_RUNTIME_PASSWORD=packaging-fixture-runtime \
    DEVELOPMENT_DOMAIN=packaging.invalid \
    RATAHQ_SHELL_CREDENTIAL="$SHELL_CREDENTIAL_FIXTURE" \
    ALERTMANAGER_CONFIG="$ALERTMANAGER_FIXTURE" \
    docker compose --env-file /dev/null --file "$COMPOSE" config --format json \
    >"$rendered_compose" || fail 'development Compose cannot render without ambient configuration'

python3 - "$rendered_compose" <<'PY' || fail 'rendered development Compose contract is invalid'
import json
import math
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    document = json.load(stream)
services = document.get("services") or {}


def refuse(message):
    raise SystemExit(message)


def service(name):
    value = services.get(name)
    if not isinstance(value, dict):
        refuse(f"service {name!r} is absent")
    return value


def bytes_value(value):
    if isinstance(value, int):
        return value
    text = str(value).strip().lower()
    if text.isdigit():
        return int(text)
    suffixes = {
        "k": 1024,
        "kb": 1024,
        "kib": 1024,
        "m": 1024**2,
        "mb": 1024**2,
        "mib": 1024**2,
        "g": 1024**3,
        "gb": 1024**3,
        "gib": 1024**3,
    }
    for suffix, multiplier in suffixes.items():
        if text.endswith(suffix):
            return int(float(text[: -len(suffix)]) * multiplier)
    refuse(f"unrecognized byte quantity {value!r}")


def environment(value):
    if isinstance(value, dict):
        return value
    if isinstance(value, list):
        return dict(item.split("=", 1) for item in value if "=" in item)
    refuse(f"unrecognized environment representation {value!r}")


def assert_bounded(name, memory, pids):
    value = service(name)
    if bytes_value(value.get("mem_limit")) != memory:
        refuse(f"{name}: memory limit is {value.get('mem_limit')!r}")
    if int(value.get("pids_limit")) != pids:
        refuse(f"{name}: PID limit is {value.get('pids_limit')!r}")


def assert_locked_down(name, memory, pids, kept_capabilities=()):
    value = service(name)
    assert_bounded(name, memory, pids)
    if value.get("read_only") is not True:
        refuse(f"{name}: root filesystem is not read-only")
    if {str(item).upper() for item in value.get("cap_drop", [])} != {"ALL"}:
        refuse(f"{name}: capabilities are not dropped exactly to ALL")
    if {str(item).upper() for item in value.get("cap_add", [])} != set(kept_capabilities):
        refuse(f"{name}: kept capabilities are {value.get('cap_add')!r}")
    security = {str(item).lower().replace("=", ":") for item in value.get("security_opt", [])}
    if "no-new-privileges:true" not in security:
        refuse(f"{name}: no-new-privileges is absent")


def assert_hardened(name, memory, cpus, pids, health_url):
    value = service(name)
    assert_locked_down(name, memory, pids)
    if not math.isclose(float(value.get("cpus")), cpus):
        refuse(f"{name}: CPU limit is {value.get('cpus')!r}")
    health = value.get("healthcheck") or {}
    test = health.get("test") or []
    if test != ["CMD", "curl", "--fail", "--silent", "--show-error", health_url]:
        refuse(f"{name}: healthcheck is {test!r}")


# Ceilings for a 4 GB host without swap; every service is bounded so a runaway tenant is
# contained in its own cgroup. The sum (~3.1 GB) must stay below physical memory.
assert_hardened("ratahq", 1024**3, 2.0, 256, "http://127.0.0.1:8791/readyz")
assert_hardened("shell", 256 * 1024**2, 1.0, 128, "http://127.0.0.1:8890/healthz")
# PostgreSQL's entrypoint hands the data directory from root to the postgres user; these five
# capabilities are exactly what init and restart of an existing volume need.
assert_locked_down(
    "postgres",
    1024**3,
    256,
    kept_capabilities=("CHOWN", "DAC_READ_SEARCH", "FOWNER", "SETGID", "SETUID"),
)
assert_locked_down("prometheus", 512 * 1024**2, 128)
assert_locked_down("alertmanager", 128 * 1024**2, 64)
# NET_BIND_SERVICE only because the image binary carries it as a file capability; the process
# runs as a non-root uid and binds 80/443 through the per-container sysctl.
assert_locked_down("caddy", 256 * 1024**2, 128, kept_capabilities=("NET_BIND_SERVICE",))
caddy_user = str(service("caddy").get("user") or "")
if not caddy_user or caddy_user.split(":")[0] in {"0", "root"}:
    refuse(f"caddy: runs as {caddy_user or 'the image default (root)'}")
if str((service("caddy").get("sysctls") or {}).get("net.ipv4.ip_unprivileged_port_start")) != "0":
    refuse("caddy: non-root edge cannot bind 80/443 without ip_unprivileged_port_start=0")
for name in ("migrate", "grant-runtime", "caddy-volumes"):
    value = service(name)
    if value.get("read_only") is not True:
        refuse(f"{name}: root filesystem is not read-only")
    if {str(item).upper() for item in value.get("cap_drop", [])} != {"ALL"}:
        refuse(f"{name}: capabilities are not dropped exactly to ALL")
    security = {str(item).lower().replace("=", ":") for item in value.get("security_opt", [])}
    if "no-new-privileges:true" not in security:
        refuse(f"{name}: no-new-privileges is absent")
for name in ("migrate", "grant-runtime"):
    if service(name).get("cap_add"):
        refuse(f"{name}: one-shot job keeps capabilities {service(name).get('cap_add')!r}")
if {str(item).upper() for item in service("caddy-volumes").get("cap_add", [])} != {"CHOWN", "DAC_READ_SEARCH"}:
    refuse("caddy-volumes: ownership handoff keeps more than CHOWN and DAC_READ_SEARCH")
if service("caddy-volumes").get("network_mode") != "none":
    refuse("caddy-volumes: ownership handoff has a network")

# Third-party images are pinned by digest; only the locally built images may be tags.
for name, value in services.items():
    image = str(value.get("image") or "")
    if name in {"migrate", "ratahq", "shell"}:
        continue
    if "@sha256:" not in image:
        refuse(f"{name}: image {image!r} is not pinned by digest")

# Prometheus lifecycle endpoints (/-/quit, /-/reload) must stay off, and Alertmanager's
# unauthenticated API must be reachable only from Prometheus.
if any("enable-lifecycle" in str(item) for item in service("prometheus").get("command") or []):
    refuse("prometheus: --web.enable-lifecycle exposes /-/quit and /-/reload to backend peers")
alertmanager_networks = set(service("alertmanager").get("networks") or {})
if alertmanager_networks != {"observability", "alert-egress"}:
    refuse(f"alertmanager: networks are {sorted(alertmanager_networks)!r}")
for name, value in services.items():
    if name in {"prometheus", "alertmanager"}:
        continue
    if "observability" in set(value.get("networks") or {}) or "alert-egress" in set(value.get("networks") or {}):
        refuse(f"{name}: shares a network with Alertmanager")
networks = document.get("networks") or {}
if (networks.get("observability") or {}).get("internal") is not True:
    refuse("observability network is not internal")
ceiling_total = sum(
    bytes_value(service(name).get("mem_limit"))
    for name in ("ratahq", "shell", "postgres", "prometheus", "alertmanager", "caddy")
)
if ceiling_total > 3_500 * 1024**2:
    refuse(f"declared memory ceilings total {ceiling_total} bytes, above the 4 GB host budget")

api = service("ratahq")
shell = service("shell")
migrate = service("migrate")
grant = service("grant-runtime")
api_env = environment(api.get("environment"))
migrate_env = environment(migrate.get("environment"))
shell_env = environment(shell.get("environment"))
if "postgresql://ratahq_runtime:" not in api_env.get("RATAHQ_DATABASE_URL", ""):
    refuse("ratahq: rendered database URL does not use the runtime role")
if "postgresql://ratahq_migration:" not in migrate_env.get("RATAHQ_DATABASE_URL", ""):
    refuse("migrate: rendered database URL does not use the migration role")
if any(key.startswith("RATAHQ_CONFIG_PATH") for key in migrate_env):
    refuse("migrate: service configuration leaked into the migration role")
if migrate.get("volumes"):
    refuse("migrate: runtime configuration or secrets are mounted")
if (api.get("depends_on") or {}).get("grant-runtime", {}).get("condition") != "service_completed_successfully":
    refuse("ratahq: runtime does not wait for the privilege grant")
if (grant.get("depends_on") or {}).get("migrate", {}).get("condition") != "service_completed_successfully":
    refuse("grant-runtime: privilege grant does not wait for migration")
if api.get("image") != "ratahq:development" or migrate.get("image") != "ratahq:development":
    refuse("default development runtime image name changed")
if shell.get("image") != "ratahq-shell:development":
    refuse("default development shell image name changed")
build = shell.get("build") or {}
if build.get("target") != "shell":
    refuse("shell: rendered build does not select the shell target")
if shell_env.get("RATAHQ_SHELL_LISTEN") != "0.0.0.0:8890":
    refuse("shell: internal listen port changed")
if api_env.get("RATAHQ_CONFIG_PATH") != "/run/config/ratahq/runtime.json":
    refuse("ratahq: runtime configuration mount target changed")
PY

secure_run() {
    local name=$1 image=$2
    shift 2
    owned_containers+=("$name")
    if docker container inspect "$name" >/dev/null 2>&1; then
        fail "refusing to overwrite preexisting container $name"
    fi
    docker run --rm \
        --name "$name" \
        --label "$owner_label" \
        --network none \
        --read-only \
        --cap-drop ALL \
        --security-opt no-new-privileges=true \
        --memory 128m \
        --cpus 0.5 \
        --pids-limit 64 \
        "$image" "$@"
}

run_help() {
    local target=$1 image=$2 name="ratahq-packaging-$target-help-$suffix"
    if ! secure_run "$name" "$image" --help \
        >"$tmp_dir/$target.help.stdout" 2>"$tmp_dir/$target.help.stderr"; then
        cat "$tmp_dir/$target.help.stderr" >&2
        fail "$target --help did not exit successfully in the restricted container"
    fi
    [ -s "$tmp_dir/$target.help.stdout" ] \
        || fail "$target --help returned no usage document"
    if docker container inspect "$name" >/dev/null 2>&1; then
        fail "$target --help left a container behind"
    fi
}

run_invalid() {
    local target=$1 image=$2 expected_status=$3 name="ratahq-packaging-$target-invalid-$suffix" status
    set +e
    secure_run "$name" "$image" --packaging-invalid \
        >"$tmp_dir/$target.invalid.stdout" 2>"$tmp_dir/$target.invalid.stderr"
    status=$?
    set -e
    if [ "$status" -ne "$expected_status" ]; then
        cat "$tmp_dir/$target.invalid.stdout" >&2
        cat "$tmp_dir/$target.invalid.stderr" >&2
        fail "$target invalid argument exited $status, expected typed refusal $expected_status"
    fi
    [ -s "$tmp_dir/$target.invalid.stderr" ] \
        || fail "$target invalid argument produced no refusal diagnostic"
    if docker container inspect "$name" >/dev/null 2>&1; then
        fail "$target invalid argument left a container behind"
    fi
}

run_help runtime "$runtime_image"
run_invalid runtime "$runtime_image" 1
run_help shell "$shell_image"
run_invalid shell "$shell_image" 2
run_help consumer "$consumer_image"
run_invalid consumer "$consumer_image" 2

printf 'PRODUCTION_CONSUMER_PACKAGING_OK\n'
