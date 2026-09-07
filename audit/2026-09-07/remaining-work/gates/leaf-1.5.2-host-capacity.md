# Gates: 1.5.2 Host RSS and write p95

Scope: Peak RSS and p95 write time on named deployment hardware for the real encoding/backend

Owned paths: CLOSE-05 residual "Peak RSS and p95 write time"; PERSIST-07 measurement evidence in CLOSE-05; may check PERSIST-07 after 1.4.1 in-repo remainder is done. Requires host authorization. Developer Docker and Store 1M profiles are not this leaf.

- [x] G1: named hardware recorded (cx23 or the current production class) with CPU/RAM/disk
  EVIDENCE: Hetzner sabrang-dev-01, type cx23, 2 vCPU, 4 GiB RAM, 40 GiB disk, no swap, Ubuntu 24.04, hel1, backups window 06-10

- [x] G2: representative peak RSS for API and PostgreSQL recorded
  EVIDENCE: idle API 3.1 MiB / postgres 43.1 MiB; peak under 8-worker 60s token load API 5.4 MiB / postgres 45.5 MiB (audit/2026-09-07/remaining-work/evidence/host-capacity.json)

- [x] G3: p95 write time recorded under the agreed load
  EVIDENCE: agreed load 8 workers 60s POST /api/v1/token via Caddy ratahq.internal; p95 98.2 ms (6208 req, 39×200 / 6169×429). Contribution typed-claims 404 on deployed image. Not an SLO.

- [x] G4: evidence file is not the M1 Pro Docker sitting and not the 1 CPU/1 GiB packing profile labeled as production
  EVIDENCE: host-capacity.json names sabrang-dev-01/cx23; CLOSE-05 evidence states not M1 Pro / packing profile / production SLO

- [x] G5: PERSIST-07 box checked only if 1.4.1 in-repo remainder is also done, or residual architecture is named in the evidence
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); e=Path('../../2026-09-05/remediation/CLOSE-05-operational-evidence.md').read_text(); print('PERSIST07_CLOSED' if '- [x] PERSIST-07:' in t else ('PERSIST07_RESIDUAL_NAMED' if 'contribution encoding not deployed' in e and 'dense HTTP' in e else 'PERSIST07_OPEN'))"
  EXPECT: PERSIST07_RESIDUAL_NAMED
  EVIDENCE: PERSIST-07 left [ ]; residuals named: contribution 404 on deployed image; 1.4.1 dense HTTP reads and startup-memory bound
