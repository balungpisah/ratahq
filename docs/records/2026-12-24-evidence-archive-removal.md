# Raw evidence archives removed from the current files

Status: one-time exception to the append-only rule, approved by the repository
owner on 2026-12-24. It covers only the files in the manifest and sets no precedent.

On 2026-12-24, 470 compressed raw archives (184,979,939 bytes: request samples,
logs, coverage data and bundles) were removed from
`readiness-evidence/verification-layered-test-evidence/`. They made every checkout
large, and no check reads them. Every assessment, summary, JSON result and checksum
file stays unchanged.

History was not rewritten. The last commit on `main` that contains all 470 files is
`e2f0662b35ba7ee77d08d5aa561c93f2a830fe45`.

The [manifest](2026-12-24-evidence-archive-removal-manifest.tsv) gives the SHA-256,
size and path of each removed file, computed from that commit.

## Restore one file

Take the path from the manifest, then write the file outside the checkout:

```sh
commit=e2f0662b35ba7ee77d08d5aa561c93f2a830fe45
path=readiness-evidence/verification-layered-test-evidence/2026-10-24-portable-debt-evidence/bundle.tar.gz
git show "$commit:$path" > /tmp/restored-archive
sha256sum /tmp/restored-archive
```

A shallow clone must first fetch the commit: `git fetch origin "$commit"`.

## Check every hash

Run from the repository root:

```sh
tail -n +2 docs/records/2026-12-24-evidence-archive-removal-manifest.tsv |
while IFS="$(printf '\t')" read -r sha256 bytes path; do
    file="e2f0662b35ba7ee77d08d5aa561c93f2a830fe45:$path"
    [ "$(git show "$file" | sha256sum | cut -d' ' -f1)" = "$sha256" ] &&
        [ "$(git cat-file -s "$file")" = "$bytes" ] || echo "MISMATCH $path"
done
```

No output means that every file matches.

## Links in older records

Four dated assessments link to removed archives. Their text is not edited.
`scripts/check_markdown_links.py` accepts a missing target only when the link is in
`readiness-evidence/` and its exact path is in the manifest.
