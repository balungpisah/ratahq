#!/usr/bin/env bash
# Writes DEPLOYED-REVISION on the development host: which commit the deployed tree came from and
# exactly which image every Compose service is running.
#
# The host tree is shipped with `git archive` (or rsync), not cloned, so the commit cannot be read
# from it; pass it explicitly. The record keeps the historical first two lines (revision, UTC time)
# and adds key=value lines: the sha256 of every tracked deployment file the stack reads, the image
# each service resolves to under this .env (RATAHQ_IMAGE / RATAHQ_SHELL_IMAGE included), and each
# container's image reference, image id and repository digests. No secret is read or written: the
# rendered configuration is used only for service image names.
#
# Refuses (and writes nothing) when a container runs something other than what the current
# compose files and .env resolve to, because such a record would describe a deployment that does
# not exist. Recreate or roll back first.
#
# Usage, on the host from the deployment directory:
#   ../../scripts/development/record-deployment.sh --revision <40-hex commit> \
#       [--compose-dir .] [--project sabrang-development] [--output ../../DEPLOYED-REVISION]
# Verify on a workstation with: scripts/development/verify-deployment-record.sh DEPLOYED-REVISION
# Markers: DEPLOYMENT_RECORDED, DEPLOYMENT_RECORD_REFUSED.
set -Eeuo pipefail
umask 022

compose_dir=.
project=sabrang-development
revision=
output=
while [[ $# -gt 0 ]]; do
    case $1 in
        --revision) revision=${2:-}; shift 2 ;;
        --compose-dir) compose_dir=${2:?}; shift 2 ;;
        --project) project=${2:?}; shift 2 ;;
        --output) output=${2:?}; shift 2 ;;
        *) printf 'DEPLOYMENT_RECORD_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done
refuse() { printf 'DEPLOYMENT_RECORD_REFUSED: %s\n' "$*" >&2; exit 1; }

[[ $revision =~ ^[0-9a-f]{40}$ ]] || refuse "--revision must be the full 40-hex commit the tree was shipped from"
for tool in docker python3 sha256sum; do command -v "$tool" >/dev/null || refuse "missing $tool"; done
compose_dir=$(cd "$compose_dir" && pwd -P)
[[ -f $compose_dir/compose.yaml ]] || refuse "no compose.yaml in $compose_dir"
tree=$(cd "$compose_dir/../.." && pwd -P)
output=${output:-$tree/DEPLOYED-REVISION}

files=(-f "$compose_dir/compose.yaml")
if [[ -n $(docker ps -aq --filter "label=com.docker.compose.project=$project" --filter "label=com.docker.compose.service=shell-operator") ]]; then
    files+=(-f "$compose_dir/compose.operator.yaml")
fi
rendered=$(docker compose --project-directory "$compose_dir" -p "$project" "${files[@]}" config --format json) \
    || refuse "docker compose config failed; is .env present?"
containers=$(docker ps -aq --filter "label=com.docker.compose.project=$project")
[[ -n $containers ]] || refuse "project $project has no containers"
mapfile -t container_ids <<<"$containers"
inspected=$(docker inspect "${container_ids[@]}")
mapfile -t image_ids < <(docker inspect --format '{{.Image}}' "${container_ids[@]}" | sort -u)
images=$(docker image inspect "${image_ids[@]}")

record=$(python3 - "$revision" "$tree" "$project" "$(id -un)@$(hostname)" "${files[*]}" \
    3<<<"$rendered" 4<<<"$inspected" 5<<<"$images" <<'PY'
import datetime, hashlib, json, os, sys

revision, tree, project, who, compose_files = sys.argv[1:]
rendered = json.load(os.fdopen(3))
containers = json.load(os.fdopen(4))
images = {image["Id"]: image for image in json.load(os.fdopen(5))}
problems = []

tracked = [
    "deploy/development/compose.yaml",
    "deploy/development/compose.operator.yaml",
    "deploy/development/Caddyfile",
    "deploy/development/create-runtime-role.sh",
    "deploy/observability/prometheus.yaml",
    "deploy/observability/alerts.yaml",
    "deploy/sql/least-privilege.sql.example",
]
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
lines = [revision, now, f"revision={revision}", f"recorded_at={now}", f"recorded_by={who}",
         f"compose_project={project}",
         "compose_files=" + " ".join(os.path.relpath(p, tree) for p in compose_files.split() if p != "-f")]
for path in tracked:
    full = os.path.join(tree, path)
    if os.path.isfile(full):
        digest = hashlib.sha256(open(full, "rb").read()).hexdigest()
        lines.append(f"file.{path}.sha256={digest}")
    else:
        lines.append(f"file.{path}.sha256=absent")

services = rendered.get("services") or {}
for service in sorted(services):
    lines.append(f"service.{service}.resolved_image={services[service].get('image', '')}")

seen = set()
for container in sorted(containers, key=lambda c: c["Name"]):
    labels = container["Config"].get("Labels") or {}
    service = labels.get("com.docker.compose.service", "?")
    seen.add(service)
    image_id = container["Image"]
    image = images.get(image_id, {})
    digests = sorted(image.get("RepoDigests") or [])
    reference = container["Config"]["Image"]
    state = container["State"]["Status"]
    lines += [
        f"container.{service}.name={container['Name'].lstrip('/')}",
        f"container.{service}.state={state}",
        f"container.{service}.image_ref={reference}",
        f"container.{service}.image_id={image_id}",
        f"container.{service}.repo_digests={','.join(digests)}",
    ]
    resolved = (services.get(service) or {}).get("image")
    if resolved is None:
        problems.append(f"{service}: container exists but the current compose files define no such service")
        continue
    if "@sha256:" in resolved:
        wanted = "sha256:" + resolved.rsplit("@sha256:", 1)[1]
        if image_id != wanted and not any(d.endswith("@" + wanted) for d in digests):
            problems.append(f"{service}: runs {image_id}, but compose resolves the pinned {resolved}")
    elif reference != resolved:
        problems.append(f"{service}: container was created from {reference}, compose now resolves {resolved}")
    else:
        try:
            import subprocess
            current = subprocess.check_output(
                ["docker", "image", "inspect", "--format", "{{.Id}}", resolved], text=True).strip()
        except subprocess.CalledProcessError:
            current = ""
        if current != image_id:
            problems.append(f"{service}: runs {image_id}, but tag {resolved} now points at {current or 'nothing'}")
for service in sorted(set(services) - seen):
    lines.append(f"service.{service}.container=absent")

if problems:
    for problem in problems:
        print(problem, file=sys.stderr)
    sys.exit(3)
print("\n".join(lines))
PY
) || refuse "running containers do not match the compose files and .env (see above); nothing written"

tmp=$(mktemp "$output.XXXXXX")
printf '%s\n' "$record" >"$tmp"
chmod 0644 "$tmp"
mv -f -- "$tmp" "$output"
printf 'DEPLOYMENT_RECORDED: %s revision=%s services=%s\n' "$output" "$revision" \
    "$(grep -c '^container\..*\.name=' "$output")"
