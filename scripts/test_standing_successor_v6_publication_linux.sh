#!/bin/sh
set -eu

# Digest exercised on 2026-08-29. The platform flag prevents Docker from silently selecting a
# different architecture-specific image while preserving the exact image identity.
image='rust@sha256:2775a09d208ff0d7c1f50490c45b62db929e87ba1dcbc3f2132ac71a704bcdd3'
repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

docker run --rm --platform linux/arm64 \
  --mount "type=bind,src=${repository_root},dst=/src,readonly" \
  "$image" \
  sh -ceu '
    checkout=$(mktemp -d)
    trap '\''rm -rf -- "$checkout"'\'' EXIT HUP INT TERM
    tar --exclude=.git --exclude=.qoder --exclude=target -C /src -cf - . |
      tar -C "$checkout" -xf -
    cd "$checkout/experiments/standing-propagation-oracle"
    cargo test --lib successor_v6_publication -- --nocapture
  '
