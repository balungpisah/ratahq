# Clean-cut deployment (pre-customer stage)

Owner decision 2026-09-07: **RataHQ has no customers and no data anyone depends on. Until it
does, a version change is a clean cut, not a migration.**

This supersedes the operational half of the upgrade procedure in
`audit/2026-09-05/remediation/RELEASE-DECISION.md` for the current stage only. It does not
change any code, and it does not relax a single refusal the binary performs.

## What did not change, and must not

The binary still refuses durable state it cannot authenticate and interpret. Schema versions
are compared and mismatches are rejected — reliability parameters and snapshots
(`reliability_derivation.rs`), evidence entries, transitions, tombstones and manifests
(`evidence_persistence.rs`), the continuity roster, and the signed authority snapshot.

The rows of the database carry such a version, and so does the removals list. After a change of
the stored form the start is refused with `authority rows refuse start (row-schema)`. If
anything in the database must be kept, stop here and go on with the release that wrote it. Otherwise
make the database **and** the removals list anew in one procedure, as below: `down --volumes`
ends the one and `init` writes the other.

Keep every one of those. They are what makes a clean cut safe: a wipe cannot half-succeed and
leave the service reading bytes it does not understand. The refusal is the guard. What changed
is only what the operator does **when** it refuses.

- Before: restore a verified whole-database backup, keep the old binary, escalate.
- Now: destroy the state and re-initialise.

## Why the old procedure was wrong for this stage

The written procedure told the operator to quiesce writers, take and verify a whole-database
backup, restore it to an isolated target, run the new binary against that copy, and on any
incompatibility abort the deployment and keep the old binary and old database together.

That protects customer data. There is none. The only durable content today is development
onboarding (`client-development`, `client-second-development`) and throwaway load-test rows —
6,208 token requests of which 6,169 were rate-limited. Nothing there is worth a migration path,
and carrying one has a real cost: it is why the development host is still running an image that
predates `/api/v1/contribution/typed-claims` (`51f5de7`, 2026-09-04) and answers 404 to every
contribution write.

## The two stores must be destroyed together

Durable state lives in two places and they are matched:

1. PostgreSQL, in the `postgres-data` volume — the ledger.
2. `deploy/development/runtime/` — `custody.json` (signing material), `genesis-plan.json`,
   `management-bootstrap.json`, `runtime.json`, and the removals list in `removals/`.

Wiping one and keeping the other is the one way to make this go wrong. A fresh ledger under an
old custody key, or an old ledger under a fresh key, produces signature and genesis failures
that look like corruption. Destroy both, re-init both.

`ratahq-api init` writes all four files offline. It never reads the database and never opens a
listener, so it is safe to run before anything is up.

## Procedure

Run on the deployment host, from the deployment directory.

```sh
# 1. Stop everything and destroy the ledger volume.
docker compose --profile observability down --timeout 15 --volumes --remove-orphans

# 2. Destroy the matched runtime material.
rm -rf runtime/

# 3. Rebuild the images from this checkout FIRST. The `ratahq:development` and
#    `ratahq-shell:development` tags are rebuilt in place from ../.., so whatever was
#    there before is replaced by the current revision.
docker compose build

# 4. Confirm the freshly built image is actually current. A build that silently reused a
#    cached stale layer fails here instead of at step 6.
docker run --rm --network none --entrypoint /usr/local/bin/ratahq-api ratahq:development --help \
    | grep -q 'init --directory' || { echo 'ratahq:development is stale; build did not take'; exit 1; }

# 5. Recreate runtime material for this origin, using that verified image.
#    `init` refuses a directory that already exists, and a bind mount always creates its
#    target, so mount the PARENT and let init create `runtime` itself.
#    Do not add --user: the image runs as uid 65532, which is the uid the API container
#    also runs as, so the 0600 files it writes stay readable by exactly that service.
#    The image runs as uid 65532, which cannot create directories in an operator-owned
#    deployment directory ("bootstrap directory could not be created", seen 2026-09-24), so
#    give init a parent that uid owns and move the result into place.
sudo install -d -o 65532 -g 65532 -m 0700 ../../ratahq-init-tmp
docker run --rm --network none -v "$(realpath ../../ratahq-init-tmp):/out" \
    --entrypoint /usr/local/bin/ratahq-api ratahq:development \
    init --directory /out/runtime --public-origin https://ratahq.internal --container-paths
sudo mv ../../ratahq-init-tmp/runtime ./runtime && sudo rmdir ../../ratahq-init-tmp

# 6. Verify runtime.json points at the CONTAINER paths and binds to all interfaces.
#    `--container-paths` sets:
#         custody_bundle.path       = /run/secrets/ratahq/custody.json
#         genesis_plan.path         = /run/config/ratahq/genesis-plan.json
#         management_bootstrap.path = /run/secrets/ratahq/management-bootstrap.json
#         removals_file             = /var/lib/ratahq/removals/removals.jsonl
#         listen_address            = 0.0.0.0:8791
# 7. Ownership: the service user is 65532 and reads the two secrets; the operator owns
#    the rest; `removals/` keeps the owner (65532) and mode (0700) that init gave it.
#    The directory must stay traversable so `compose cp` can publish the cert.
sudo chown "$(id -u):$(id -g)" runtime && sudo chmod 0755 runtime
sudo chown 65532:65532 runtime/custody.json runtime/management-bootstrap.json
sudo chmod 0400          runtime/custody.json runtime/management-bootstrap.json
sudo chmod 0600          runtime/demo-credential.json runtime/manager-credential.json runtime/bootstrap-summary.json
sudo chmod 0444          runtime/genesis-plan.json runtime/runtime.json

# 8. Reissue the shell credential from THIS genesis. The old one names a tenant and
#    client that no longer exist, and `.env` points at it outside the tree.
sudo cp runtime/demo-credential.json ../../secrets/ratahq-shell-credential.json
sudo chown 65532:65532 ../../secrets/ratahq-shell-credential.json
sudo chmod 0400        ../../secrets/ratahq-shell-credential.json

# 9. Core first, publish the edge root, then the rest. The shell mounts
#    runtime/edge-root.crt, which does not exist until Caddy has run once; starting
#    everything at once makes Docker create a directory at that path.
#    Pass -p explicitly: the project is sabrang-development, not the directory name.
docker compose -p sabrang-development up -d postgres ratahq caddy
docker compose -p sabrang-development cp \
    caddy:/data/caddy/pki/authorities/local/root.crt runtime/edge-root.crt
sudo chmod 0644 runtime/edge-root.crt
docker compose -p sabrang-development --profile observability up -d

# 10. Editing runtime.json does not restart a running container. Force it, or the
#     service keeps the configuration it booted with.
docker compose -p sabrang-development restart ratahq caddy
```

Step 4 is not ceremony. On 2026-09-07 the local `ratahq:development` tag was itself stale and
had no `init` subcommand at all, the same failure as the deployed host. Ordering the build
before `init`, and checking the built image, is what keeps a clean cut from re-creating the
problem it exists to fix.

`RATAHQ_MIGRATION_PASSWORD`, `RATAHQ_RUNTIME_PASSWORD` and `DEVELOPMENT_DOMAIN` must be present
in `.env` before step 1: Compose parses the whole file on every command, not only on `up`.
`.env` is not in the repository and does not survive a host rebuild.

## Record what you deployed

The host had no revision marker at all before 2026-09-07: the deployed tree was a
hand-copied tree, so nothing could say what was running, and it silently drifted five days
behind the tested revision. Ship the tree from a known commit and leave the marker behind:

```sh
# From the repository, on your workstation. git archive ships exactly the committed tree,
# so local scratch files and build output never reach the host.
git rev-parse HEAD
git archive --format=tar HEAD | ssh <host> 'tar x -C <new-checkout>'

# On the host, from the deployment directory, once the stack is up. The tree has no .git, so pass
# the commit you archived. It writes <checkout>/DEPLOYED-REVISION: the commit and time
# (first two lines, as before), the sha256 of every tracked deployment file, and every service's
# resolved and running image. It refuses, writing nothing, if a container runs anything else.
../../scripts/development/record-deployment.sh --revision <commit>

# Back on the workstation: the host's files must equal the files at that commit.
ssh <host> cat <checkout>/DEPLOYED-REVISION > deployed-revision.txt
scripts/development/verify-deployment-record.sh deployed-revision.txt   # DEPLOYMENT_RECORD_MATCHES
```

To run a released image instead of a local build, set `RATAHQ_IMAGE` (and `RATAHQ_SHELL_IMAGE`)
in `.env` to the signed digest reference and never `docker compose build` with it set. Do not
edit `compose.yaml` on the host: a hand-edited file is exactly the drift the record exists to
catch.

`.env` is gitignored and host-only, so copy it across before bringing anything up. Building
needs BuildKit, which needs the `docker-buildx` package; the Dockerfile uses cache mounts and
the legacy builder refuses them.

## Activate the demo client — it is not usable until you do

`init` creates the demo application and writes `demo-credential.json`, but an approved package
is **not an active client**. Until a manager onboards it, token exchange answers
`401 invalid-client` and nothing can drive the API. This is the step whose absence made the
2026-09-08 PERSIST-07 measurement impossible until it was found.

Building the consumer is a separate stage that a normal deploy never produces, so it is absent
on a fresh host:

```sh
# From the deployment directory. BuildKit again; the consumer is its own Dockerfile stage.
DOCKER_BUILDKIT=1 docker build --target consumer -t ratahq-consumer:development -f ../../Dockerfile ../..
```

Onboard over the API container's own loopback, so management never touches the edge. The
container runs as uid 65532 and cannot read the operator-owned credential, so stage a copy it
can read and delete it immediately afterwards:

```sh
api=$(docker compose -p sabrang-development ps -q ratahq)

sudo install -d -o 65532 -g 65532 -m 0700 /tmp/onboard
sudo install -o 65532 -g 65532 -m 0400 runtime/manager-credential.json /tmp/onboard/manager.json

docker run --rm --network "container:$api" --user 65532:65532 \
    --tmpfs /work:rw,nosuid,nodev,uid=65532,gid=65532,mode=0700 \
    -v /tmp/onboard/manager.json:/run/secrets/manager.json:ro \
    ratahq-consumer:development onboard --base-url http://127.0.0.1:8791 \
    --token-audience "https://ratahq.internal/api/v1/token" \
    --credential /run/secrets/manager.json \
    --application-id application-local-demo --prepared-request /work/onboarding.json

sudo rm -rf /tmp/onboard        # do not leave credential copies in /tmp
```

A successful onboarding echoes the `application_id`, `client_id`, `tenant_id`, `workload_id`
and a 64-hex `operation_id`. After it, `demo-credential.json` exchanges for a bearer token and
the write path is usable.

Use `manager-credential.json` the same way to onboard any further client. Every id changes on
a clean cut, so anyone holding an old credential must be re-onboarded.

**Never leave credential copies behind.** The staging directory above exists only for the
duration of one command. The same applies to any summary or report you write while testing:
`bootstrap-summary.json` carries every generated id, and the credential files carry seeds.

## Verify before calling it done

```sh
DEVELOPMENT_EDGE_CA=runtime/edge-root.crt \
    scripts/development/check-deployed-contract.sh https://ratahq.internal
```

Check the firewall in the same pass. On 2026-09-07 the edge was open to the internet for five
days while four documents said it was not; the check exists so the documents and the host agree.
Since 2026-09-24 the development edge is open to the internet by owner
decision (host edge policy `open`; authentication is the boundary, management routes stay 404 at
the edge, and the demo shell workbench `shell.ratahq.internal` is reachable too, behind its
per-client rate limit only):

```sh
sudo python3 scripts/development/check-firewall-posture.py --host                     # on the host: EDGE_FIREWALL_POSTURE_OK policy=open
python3 scripts/development/check-firewall-posture.py --expect-open <public-ipv4> <public-ipv6>  # from any machine: EDGE_OPEN_OK
```

Under the `allowlist` policy the probes are instead:

```sh
python3 scripts/development/check-firewall-posture.py --firewall <firewall-id>         # cloud firewall, needs hcloud
sudo python3 scripts/development/check-firewall-posture.py --host                     # on the host: allowlist chain, policy=allowlist
python3 scripts/development/check-firewall-posture.py --expect-closed <public-ipv4> <public-ipv6>  # from an unlisted machine
```

The host layer is `apply-edge-firewall.sh` with `ratahq-edge-firewall.service`, and the policy is
`RATAHQ_EDGE_POLICY` in `/etc/ratahq/edge-firewall.env` (`deploy/development/README.md`, "Host
edge firewall", which also gives how to switch policies and the rollback order).

On the deployment host, `EDGE_FIREWALL_POSTURE_OK policy=open` and `EDGE_OPEN_OK` (or, under the
allowlist policy, `EDGE_FIREWALL_POSTURE_OK policy=allowlist`, `EDGE_CLOSED_OK` and, with a cloud firewall,
`FIREWALL_POSTURE_OK`) and `DEPLOYED_CONTRACT_OK` together mean the deployed image really
serves the current public contract, management stays unreachable, and the edge exposure matches the
selected policy. Anything else names which layer is wrong: `API_STALE` is a stale
image, `EDGE_BLIND` is a drifted Caddyfile. Run this after **every** deployment. The 404 above
survived precisely because no gate ever asked a live host what it served.

## What `init` gives you back

`init` does more than write config. It bootstraps a management authority and a demo
application, so a clean cut does not leave you locked out:

| File | What it is |
| --- | --- |
| `runtime.json` | Service configuration for this origin |
| `genesis-plan.json` | The approved genesis the service completes at startup |
| `custody.json` | Signing material. Secret |
| `management-bootstrap.json` | The management authority installed durably at startup |
| `manager-credential.json` | `client_id` / `key_id` / `seed` for the management client. Secret |
| `demo-credential.json` | Same shape, for the pre-created demo application. Secret |
| `bootstrap-summary.json` | Every generated id: tenant, application, client, key, demo subject, participation epoch |

`init --adjudicators 1` also provisions the separately accountable identity adjudicator
(development and pilot only; see `docs/plans/identity-adjudication-api.md`). It writes one more
secret, `adjudicator-credential.json` (`client-local-adjudicator` / `key-local-adjudicator`), adds
an entry to `adjudicators` in `management-bootstrap.json`, and lists the client under
`adjudicator_client_ids` in the summary. That client holds only the `identity-adjudication` scope and is installed at startup
right after the management authority. It is the only principal that may call
`/api/v1/management/identity/persons/{subject}…`. The manager cannot grant, rotate or disable
it, and no onboarding package or registration approval can carry the scope. Client ids whose
`-`/`_`/`.` tokens include `adjudicator` are reserved for it: registrations and packages using
them are refused. Without the flag there is no adjudicator, and those routes refuse every caller.
Like the other management routes, they are tunnel-only.

The adjudicator's whole lifecycle is its `adjudicators` entry in `management-bootstrap.json`,
applied at the next startup. After any edit, repin that file's `sha256` in `runtime.json`.

- **Revoke:** delete its entry and restart. The installed adjudicator is
  disabled: its tokens stop working and it cannot obtain new ones.
- **Renew only** (same key): keep `key_id`, `verifying_key` and `key_epoch`, and set a strictly
  later `grant.expires_at`. Restart. The expiry is extended, and existing tokens keep working,
  because the key did not change and so no epoch needs to advance. This does not re-enable a
  revoked adjudicator.
- **Rotate** (also re-enables a revoked adjudicator): generate a new Ed25519 key, then set
  `registration.key_id`, `registration.verifying_key` and a `registration.key_epoch` strictly
  higher than the installed one, optionally with a new `grant.expires_at`. Restart. The old key
  and all its tokens are refused. Hand over the new seed as a 0600 credential file.
- **Unchanged entry, or an already-revoked adjudicator with no entry:** startup changes nothing
  and publishes no new durable revision.
- **Refused (startup fails closed):** a different key at an equal or lower `key_epoch`, the same
  key at a higher epoch, the same key with an earlier `grant.expires_at` (to cut access short,
  revoke instead), re-adding a revoked adjudicator's old key, changed coordinates
  (workload, application, tenant, audience, purpose, scope), or reusing the management or a
  package client's key or id.

Adjudication writes are recorded in business history with the caller's `reason_class` and the
adjudicator client id. Tenant management reads that history, so it never contains the canonical
person id: the target is the operation id plus the adjudicator-chosen case id. Choose case ids
that are opaque (for example random). Opening a case whose id carries the subject id as whole
`-`/`_`/`.`/`:`-separated tokens is refused.

`POST …/persons/{subject}/compromise` is the adjudicator's emergency fence. It moves control to
`compromised`, suspends every membership and quarantines every binding, and it is journalled
with the caller's `reason_class`. Nothing reverses it through this API. The subject can begin the
P4 recovery ceremony (`POST /api/v1/subject/recovery/attempts` with an enrolled recovery code),
which an adjudicator completes after the 72-hour quarantine and which can be contested via
`POST /api/v1/subject/recovery/contest`. It restores control of the person; a
recovery code gives no sign-in. A person without a usable sign-in gets one only through the
[return of an account](production-consumer-v1.md#return-of-an-account). Until control is restored
the person stays fenced.

### The operator console's identity section

The `/operator` console gains an identity section when the operator shell is given an adjudicator
credential:

```sh
sudo install -o 65532 -g 65532 -m 0600 runtime/adjudicator-credential.json /secure/adjudicator.json
# in the operator shell's environment
RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE=/secure/adjudicator.json
```

The file must be 0600 and must be a different credential from the management credential the
shell already holds (`RATAHQ_SHELL_CREDENTIAL`), or startup refuses. Without the variable the
section and all `/operator/identity/*` routes are 404. The routes are reachable only over the
management tunnel; no edge, including the operator site, forwards them.

One console instance holds exactly one adjudicator credential. Dual control therefore needs two
operators on two consoles, each holding a different adjudicator credential: one files a merge or
split proposal, and the other reads it and approves it, with the digest the console prefills. A
single person running both consoles defeats dual control without any check failing (see below).

### Two or more adjudicators (merge and split)

Merge and split are dual control: one adjudicator proposes, a **different** one approves.

**What the service can and cannot check.** It enforces distinct adjudicator *clients* and *keys*:
client ids and keys must be pairwise distinct and distinct from every other client. No client,
adjudicator or ordinary, may register or be rotated onto a key that an adjudicator currently
holds (enabled or not), or a key that was rotated away or revoked. Retired keys are remembered.
The remembered set is bounded at 1024 keys and fails closed: once it is full, any further
adjudicator rotation or revocation that would retire a new key refuses startup. Re-retiring an
already remembered key is a no-op. The
service **cannot** verify that two adjudicators are different *humans*: two credentials held by
one person defeat dual control without any check failing. `init --adjudicators N` is
**development-only**. It writes every adjudicator seed into the same runtime directory, next to
the management credential. In production, generate or hand over each adjudicator credential so
that each is held by a different, separately accountable person, and never leave several
adjudicator seeds in one place.

**One person with two clients does not count as two adjudicators.** This holds for every decision
that needs two people: merge, split, and the return of an account. Somebody who recorded a compromise, or proposed, with one client may not approve with
another. The service compares clients and cannot see this, so agree on it, and check from time to
time who holds which credential.

For development, provision at least two with `ratahq-api init --adjudicators 2` (1 to 5). The first
is `client-local-adjudicator` with `adjudicator-credential.json`; each further one is
`client-local-adjudicator-N` with `adjudicator-N-credential.json`. All are listed under
`adjudicators` in `management-bootstrap.json`. Give each credential to a different, separately accountable
person. Every entry has its own key, epoch and lifecycle as above: remove one entry to revoke that
adjudicator alone; rotate or renew each independently. Client ids and keys must be pairwise
distinct and distinct from every other client, or startup refuses.

Revoking an adjudicator also voids its pending proposals: they stay pending but can no longer be
approved, even after a later rotation re-enables that adjudicator. They end when the proposer
(once re-enabled) withdraws them, when another enabled adjudicator refuses them, or when they
expire after seven days. With a single
adjudicator, proposals can be filed but never approved. Each adjudicator may hold at most 16 open proposals (64
in total), so one cannot lock the others out. When approving or refusing, pass the
`payload_digest` you reviewed as `expected_payload_digest`: a mismatch is refused with 409 and
changes nothing.

A split leaves each person it separates again without any sign-in. Afterwards only the
[return of the account](production-consumer-v1.md#return-of-an-account) can give one back, and **no
deployment can finish a return yet**: it needs a sign-in to RataHQ itself, which does not exist yet.
The proposal names them in `left_without_sign_in` before it is approved, and the console
says so above the decision. Check with the second adjudicator that this is meant.

A split that marks everything of the merged person `ambiguous` gives them no account back at all, and
a merge can be split only once. The proposal names that person in `not_restored`. Assign what is
known to be theirs to them instead. Only where a restored database cannot tell who left does
`ambiguous` separate the two people; the proposal then names that person in `left_without_sign_in`.

A split gives back each sign-in that its merge closed only because the other person had linked an
account in that application: whoever linked nothing signs in there as before. The proposal names
them in `sign_ins_given_back`. A sign-in that something else ended since, such as a return, a
recorded compromise or an adjudicator's decision, stays ended. A linked account stays closed to the
application's own sign-in, whoever the split leaves it with; `kept_closed_by_link` names those
memberships. Marked `ambiguous`, both people's accounts there stay closed for good, also for whoever
used one before it was linked. Assign what is known to be theirs instead.

A split cancels an unfinished leave started through access the split ends or
whose starter cannot be established. The membership returns to its earlier
state, including any restriction. Independent holds still apply. The owner's
own leave stands, also when you repeat a split after a restore and only the
removals list shows whose leave it is. A finished departure cannot be undone.
Cancelling a leave brings back the passkeys that this leave ended. It does not
bring back one that was added through access the split ends, one whose removal
had taken effect before, or any after a recovery completed in between. A removal
that was waiting waits 72 hours again. The application's own sign-in on a linked
account stays ended.

Check the identity journal for `leave-cancelled` alongside the original leave.
Where the application received the leave, its tenant management history also
records `subject-leave-cancelled` against the original handle. The person sees
a notice when they can sign in to the assigned membership. An ambiguous
assignment keeps the notice on the suspended membership. If the person cannot
receive it there, wait until ownership is settled and contact only the verified
owner privately. Say that a request to leave this application was cancelled
because an account merge was undone. To leave, they can choose **Leave this
membership** and confirm their identity. Never identify another person or account.

A compromised or recovery-held person cannot be merged or split. The identity register refuses
it, and proposing it is refused up front, so a compromise (above) also freezes any pending merge
or split that names the person until recovery is settled.

One exception: after a restore, a split that the removals list already names can be proposed and
decided again while a person in it is compromised. The person stays compromised. A person whose
return is under way (`recovery-held`) still has to wait.

The credential files hold seeds. They are secrets. `deploy/development/runtime/` is
gitignored; keep it that way and copy credentials out over a private channel.

Redistribute credentials and the `edge-root.crt` per
`deploy/development/consumer-host-setup.md`. Activation is covered below: none of these
credentials work until a manager onboards their application.

`client-development` / `client-second-development` do not survive the wipe. That is intended:
matched state or none.

## When this document expires

**The moment RataHQ holds data that anyone other than us would miss, this procedure is void.**
That means the first real tenant, the first external user, or any claim someone might dispute.

At that point the `RELEASE-DECISION.md` procedure becomes mandatory again, unmodified: quiesce
writers, take and verify a whole-database backup, restore it to an isolated target, run the new
binary against that copy, and abort the deployment if it refuses. The backup and restore drill
already exists and passes (`scripts/development/drill-backup-restore.sh`, T03/T04/T05), so
re-arming is a decision, not a build.

Whoever onboards that first real tenant is responsible for making that switch in the same
change. Write the date here when it happens.
