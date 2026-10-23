# Portable debt evidence — 2026-10-24

This immutable bundle makes the raw evidence behind [the readiness assessment](../2026-10-23-readiness-assessment.md) available on another machine through Git. Runtime candidate source is commit `f2ebef5`; the commit adding this bundle changes no runtime code. Historical absolute paths inside the evidence identify the original host, not required destination paths.

## Fetch and verify

From a clean checkout on `main` (do not discard local work):

```sh
git pull --ff-only origin main
cd readiness-evidence/verification-layered-test-evidence/2026-10-24-portable-debt-evidence
shasum -a 256 -c bundle.sha256
DEST=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-debt-evidence.XXXXXX")
tar -xzf bundle.tar.gz -C "$DEST"
(cd "$DEST" && shasum -a 256 -c SHA256SUMS)
printf 'Evidence extracted to: %s\n' "$DEST"
```

On Linux, `sha256sum -c` can replace `shasum -a 256 -c`. Keep the extracted directory for the investigation, or extract into a new durable directory instead. The archive uses relative regular-file paths only. Its 264 payload files are covered by the internal checksum manifest; the external checksum covers the complete compressed archive.

## Contents

- `evidence/`: unchanged `debt-ab-acceptance.json`, `candidate-smoke.json`, `step14-layered.log`, `verification.log`, and `debt-integration.log`.
- `baseline-source/`: 256 engine/API files selected by their tracked paths at `f2ebef5`, with bytes from the preserved reconstructed baseline source. No targets, local state, session transcripts, credential files or untracked tooling directories are included.
- `provenance/ledger.md`: original reconstruction qualifications and build settings.
- `provenance/original-before-production.sha256`: the 13 reconstructed production-file identities.
- `bin/before-ratahq-api-macos-arm64`: exact preserved baseline executable, usable only on a compatible host.
- `SHA256SUMS`: checksums for every payload file.

The baseline source is qualified for rebuilding its production binary graph, **not** as a byte-exact historical repository or a baseline test suite. Read the reconstruction ledger before making provenance claims. The selected engine/API files and the named evidence were inspected for credential material; private session directories were not packaged.

## Continue on the destination

Use `$DEST/evidence/debt-ab-acceptance.json` instead of the old `/Users/laptopdp/.omp/...` path. It retains all 56 trials and per-request samples, including outliers. The same replacement applies to the other evidence filenames.

Verify the reconstruction manifest:

```sh
(cd "$DEST/baseline-source" && shasum -a 256 -c ../provenance/original-before-production.sha256)
```

For a new campaign, export candidate source from the repository separately:

```sh
CANDIDATE=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-candidate.XXXXXX")
git archive f2ebef5 | tar -x -C "$CANDIDATE"
```

Run that command from inside the repository. Build the baseline under `$DEST/baseline-source/engine` and the candidate under `$CANDIDATE/engine`, using the same destination toolchain and settings. The original command was:

```sh
env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_TARGET_DIR \
  CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none \
  cargo build --release --locked -p ratahq-api
```

Rust/Cargo 1.97.1 was used originally. If that toolchain is unavailable, report the prerequisite or explicitly document a matched alternative for both builds. Never overwrite a candidate executable with a baseline build by sharing output paths. Use the candidate checkout's `scripts/production-consumer/benchmark-concurrency.py`; the baseline source subset intentionally does not include a historical harness.

A destination-platform rebuild will generally have a different executable hash. Record both new hashes and build provenance. Do not compare timings across machines as if they were one controlled A/B campaign. Preserve this bundle and write new results separately. Compiling the baseline tests is not part of its reconstructed-binary qualification.

## Transfer verification performed

The bundle was extracted into a new temporary directory. Every payload checksum matched; all 13 baseline production hashes matched the reconstruction manifest; the extracted campaign parsed with 56 complete, healthy trials and `ok: true`; `cargo metadata --locked --no-deps` resolved all 11 baseline workspace members. No destination-platform build or new performance campaign is claimed by this transfer check.

The earlier local-only boundary changed when the user authorized pushing `f2ebef5` and subsequently publishing this portable evidence. Remote CI success, merging other changes, and deployment are not implied by either push. Consult the latest user authorization before further publication or deployment.
