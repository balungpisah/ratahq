# Version-compatibility clean-provenance rehearsal

Date: 2026-09-05

## Hypothesis and controls

The canonical Dockerfile mounts a shared BuildKit cache at `/build/engine/target`. The detached
old checkout's `engine/ratahq-authz/src/snapshot.rs` had mtime `1788593720` while the current
workspace file had mtime `1788587861`: the old file was 5,859 seconds newer. This makes stale
Cargo reuse across source switches plausible even though Docker invalidates the `COPY` layer.

Two disposable Dockerfiles were generated directly from each source Dockerfile by removing only
the `/build/engine/target` cache-mount line. The registry cache remained enabled. Therefore each
release target directory began empty while dependency downloads could still be reused. Neither
canonical Dockerfile nor any engine/API source was edited. The old source was detached commit
`294c4724462ac0d54a7b25e5b5a1e112a37dc86b`; its already documented absent `ratahq-shell`
workspace member was removed from the disposable checkout's workspace manifest. Current source
was the workspace state already captured for the concurrently running full gate.

Source and disposable Dockerfile SHA-256 values:

| Artifact | SHA-256 |
|---|---|
| old `snapshot.rs` | `39db69db113a807d644b0c3f28c63c0a20caa0ff6673306bacda475bdc6d5377` |
| current `snapshot.rs` | `5bebe712f4cfc8cea1866a2d2d7897d19f9eab1395f5eba1911a3ad400b09591` |
| old disposable Dockerfile | `3e987440382617e9b383998b4b5f62d19b1705622bebbd53f1ee9547ea464bc8` |
| current disposable Dockerfile | `165dd1bad5c86ff950bc688a4cc6e497b40a4974f4bf2944dfc6e4b03b890e0e` |

## Binary format evidence before restore

The binaries were copied from named diagnostic containers before the live rehearsal and inspected
with `strings`; hashes are supporting identity only, not schema proof.

| Image source | Binary SHA-256 | PDP signing-domain string | Decode/schema string |
|---|---|---|---|
| old clean build | `9415c7747d26ce589e5b27ea03f0f5d4de7b08c4153ee53176f986327bd6c07f` | `ratahq:authz:pdp-snapshot:v1` | no `unsupported schema version` string |
| current clean build | `98c11c33dde2a9f4954040e3379fe07b4273f1aed6d073db8e1544739a1d68bd` | `ratahq:authz:pdp-snapshot:v2` | contains `unsupported schema version` |

## Actual persisted decision payloads before cross-version restore

After each version seeded its own fresh database, PostgreSQL `service_snapshots.snapshot_bytes`
was read as bytes. The outer service JSON was decoded, then the byte array at
`decisions.snapshot` was decoded as its own JSON object:

| Seeder | Decision wire keys | `schema_version` |
|---|---|---|
| old binary | `delegations,policies,registry` | absent |
| current binary | `delegations,policies,registry,schema_version` | `2` |

Both outer snapshots contained
`binding_signature_hex,client_authority,decisions,directory,format_version,identity,registry,revision,sessions`.

## Live result

The clean-built images were supplied to a disposable copy of the canonical compatibility
rehearsal. The copy retained its generated names and cleanup inventory; the formerly unnamed
custody-hash diagnostic invocation was changed to the tracked name
`ratahq-version-diagnostic-$tag`. It reported:

```text
VERSION_COMPATIBILITY_PHASE_OK old_to_new
VERSION_COMPATIBILITY_PHASE_OK new_to_old
VERSION_COMPATIBILITY_PHASE_OK backup_restore
VERSION_COMPATIBILITY_OK head=294c4724462ac0d54a7b25e5b5a1e112a37dc86b old_to_new=refused new_to_old=refused backup_restore=ready cleanup=verified
```

The clean result confirms strict refusal in both directions and successful old-backup recovery.
It confirms the hypothesis's measured preconditions (a shared target cache and newer old-source
mtime), but the discarded ambiguous images are unavailable, so actual stale reuse in that earlier
run is not directly provable. The isolated clean builds carry and persist the expected
v1/absent-schema and v2/schema-2 formats respectively. No compatibility gate is closed by the
earlier ambiguous run; this clean rehearsal is the replacement evidence.
