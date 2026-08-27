#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_authentication_crypto_decision.py"
source_bundle="$repo_dir/knowledge"

expect_failure() {
  local label="$1"
  local pattern="$2"
  local replacement="$3"
  local relative="$4"
  local fixture
  fixture="$(mktemp -d)"
  cp -R "$source_bundle" "$fixture/knowledge"
  perl -0pi -e "s/\Q$pattern\E/$replacement/g" "$fixture/knowledge/$relative"
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
}

python3 "$checker" "$source_bundle" --check all >/dev/null

expect_failure "OIDC flow weakened" \
  'OpenID Connect Core 1.0 Authorization Code Flow with PKCE `S256`' \
  'OpenID Connect implicit flow without PKCE' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "passkey verification weakened" \
  'WebAuthn Level 3 passkeys with user verification' \
  'WebAuthn passkeys with optional presence only' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "browser JWT authority introduced" \
  'high-entropy opaque cookie handle' \
  'self-contained browser JWT' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "workload methods erased" \
  'mutual TLS or `private_key_jwt`' \
  'shared permanent API keys' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "TLS provider swapped silently" \
  'rustls 0.23.x with its AWS-LC provider' \
  'the system TLS defaults' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "custom crypto allowed" \
  'No custom random generator, hash, AEAD, signature' \
  'Custom random generators and hashes are allowed' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "identity boundary removed" \
  'No authentication success treated as personhood' \
  'Authentication may establish one human identity' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "recovery weakened" \
  'preferred availability mechanism is multiple pre-enrolled passkeys' \
  'preferred recovery is email alone' \
  "architecture/authentication-and-cryptographic-stack-decision.md"
expect_failure "research accounting changed" \
  '27 unique verified arXiv records' \
  'many verified arXiv records' \
  "prior-art/authentication-and-cryptography-research.md"
expect_failure "ledger candidate removed" \
  '`2606.16223`' \
  '`missing-candidate`' \
  "references/authentication-arxiv-search-ledger-2026-08-28.md"
expect_failure "crate limitation hidden" \
  'Own source contains a FIXME' \
  'Official documentation claims complete support' \
  "references/rust-authentication-crypto-ecosystem-snapshot-2026-08-28.md"
expect_failure "policy integration removed" \
  'The fourth selects bounded OIDC and WebAuthn profiles' \
  'The fourth mentions possible authentication options' \
  "architecture/technology-selection-and-polyglot-policy.md"

echo AUTHENTICATION_CRYPTO_CHECK_TESTS_OK
