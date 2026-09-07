# Gates: 1.5.4 Alert delivery

Scope: A real receiver gets violation/stale/absent pages; promtool is not delivery

Owned paths: CLOSE-05 residual "Alert delivery"; probe/alert config only if delivery wiring is missing. Requires authorization to page a real receiver.

- [x] G1: written authorization for the receiver
  EVIDENCE: 2026-09-07 owner instruction to deal with CLOSE-05 residuals; receiver was a webhook sink on sabrang-development_backend (not a human Telegram pager)

- [x] G2: violating local/synthetic response produces a received page
  EVIDENCE: webhook /violation received RataHQContextualProbeViolation (alert-delivery.json)

- [x] G3: absent and stale cases produce distinct received pages or documented distinct routes
  EVIDENCE: /missing RataHQContextualProbeMissing (Prometheus firing); /stale RataHQContextualProbeStale (synthetic); distinct paths in alert-delivery.json

- [x] G4: no credentials or subject values in metric labels (T10)
  CHECK: python3 -c "import json; from pathlib import Path; d=json.loads(Path('evidence/metrics-labels.json').read_text()); print('LABELS_OK' if d.get('forbidden_needles')==[] and set(d.get('label_names',[]))<= {'code','component','direction','le','method','route','status','version'} else 'LABELS_BAD')"
  EXPECT: LABELS_OK
  EVIDENCE: live /metrics labels code,component,direction,le,method,route,status,version; forbidden needles none
