# Gates: 1.5.1 T08 Hetzner verification engine, isolated from app network and signing

Scope: Untrusted PR execution cannot persist into signing or access the application network — Hetzner `sabrang-ci` for verification, GitHub-hosted `ubuntu-24.04` for signing

Owned paths: T08 block in `REMEDIATION-GATES.md`; `operations/ci-runner-isolation.md`; `.github/workflows/verification.yml`; `.github/workflows/release-image.yml`; `deploy/hetzner/main.tf`; `deploy/hetzner/README.md`; `scripts/development/check-ci-app-network-isolation.py`; T08 residual in `CLOSE-05-operational-evidence.md`; T08 paragraph in `RELEASE-DECISION.md`.

- [x] G1: verification.yml selects the Hetzner runner, not GitHub-hosted ubuntu-24.04
  CHECK: python3 -c "from pathlib import Path; t=Path('../../../.github/workflows/verification.yml').read_text(); print('HETZNER_VERIFICATION' if 'runs-on: [self-hosted, Linux, X64, sabrang-ci]' in t and 'runs-on: ubuntu-24.04' not in t else 'NOT_HETZNER')"
  EXPECT: HETZNER_VERIFICATION
  EVIDENCE: HETZNER_VERIFICATION

- [x] G2: release-image.yml remains GitHub-hosted ubuntu-24.04 (signing not on sabrang-ci)
  CHECK: python3 -c "from pathlib import Path; t=Path('../../../.github/workflows/release-image.yml').read_text(); print('SIGNING_HOSTED' if 'runs-on: ubuntu-24.04' in t and 'sabrang-ci' in t and 'runs-on: [self-hosted' not in t else 'SIGNING_ON_CI_HOST')"
  EXPECT: SIGNING_HOSTED
  EVIDENCE: SIGNING_HOSTED

- [x] G3: OpenTofu does not attach the CI server to 10.42.1.0/24
  CHECK: python3 -c "from pathlib import Path; t=Path('../../../deploy/hetzner/main.tf').read_text(); print('CI_NET_ATTACHED' if 'hcloud_server_network' in t and 'server_id  = hcloud_server.ci.id' in t else 'CI_OFF_APP_NET')"
  EXPECT: CI_OFF_APP_NET
  EVIDENCE: CI_OFF_APP_NET

- [x] G4: isolation check exists and self-test passes; verification runs it from the PR base SHA
  CHECK: python3 ../../../scripts/development/check-ci-app-network-isolation.py --self-test && python3 -c "from pathlib import Path; t=Path('../../../.github/workflows/verification.yml').read_text(); print('BASE_SHA_ISOLATION' if 'pull_request.base.sha' in t and 'check-ci-app-network-isolation.py' in t else 'MISSING_ISOLATION_JOB')"
  EXPECT: BASE_SHA_ISOLATION
  EVIDENCE: SELF_TEST_OK and BASE_SHA_ISOLATION; live host also printed APPLICATION_NETWORK_UNREACHABLE

- [x] G5: T08 ticket box is checked for runner isolation; unused release workflow is not a leftover gate
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('T08_CLOSED' if '- [x] T08:' in t else 'T08_OPEN')"
  EXPECT: T08_CLOSED
  EVIDENCE: T08_CLOSED — isolation; image publication is out of scope

- [x] G6: operations/ci-runner-isolation.md states Hetzner verification, hosted signing, and no CI on the app subnet
  CHECK: python3 -c "from pathlib import Path; t=Path('../../../operations/ci-runner-isolation.md').read_text(); print('DOC_HETZNER' if 'RataHQ verification engine' in t and 'ubuntu-24.04' in t and 'must not attach' in t else 'DOC_STALE')"
  EXPECT: DOC_HETZNER
  EVIDENCE: DOC_HETZNER
