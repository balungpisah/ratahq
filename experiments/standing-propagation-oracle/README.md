# Standing propagation offline oracle

This crate is an isolated executable oracle for `ContextualTypedLipschiTrust-Exp-1`. It is not a RataHQ service, reusable production library, endpoint, worker, database integration, deployment artifact, or person-facing computation surface.

The executable accepts only visibly synthetic `internal-experiment` manifests. It refuses Common, recipient-relative, lawful-replay, ineligible/adverse, unknown-control, incomplete-path-authority, unpinned, noncontraction, resource-exhausting, or inconsistent inputs. Every successful artifact is marked `quarantined-internal-experiment` and `production_authorized: false`.

Implemented structural semantics:

- arbitrary-precision reduced rational arithmetic and canonical ordered reduction;
- typed semantic coordinates kept distinct from influence principals and budget keys;
- explicit lawful control disposition and one shared budget across a principal/control group;
- anchor copy collapse and exact normalization;
- edge attenuation/time factors, snapshot-wide dependency copy collapse and class discount;
- total principal/control budget allocation before row construction;
- row-substochastic transition without row renormalization;
- hard-depth clipped restart, optional exact epsilon stop, contraction and residual bound;
- exact transition, distance, row and clip sinks;
- atomic anchor/hop lineage through transitions and clipping;
- exact `F_L=A_L+D_L` node/sink partition and per-step conservation;
- canonical artifact SHA-256 and input-order determinism.

The crate does not implement eligibility selection, ontology policy, identity resolution, control-group discovery, representational-equivalence certification, signed release verification, lawful replay, empirical outcomes, calibration, fairness/privacy measurement, production monitoring, incremental execution, or promotion. Those remain refusal or downstream evidence boundaries.

Run the pinned example:

```sh
cargo run --locked --bin standing-oracle -- fixtures/one-hop.synthetic.json
```

Run the 22-scenario accounting harness:

```sh
cargo run --locked --bin standing-simulate
```

The harness currently exercises structural portions of seven scenarios. It deliberately records zero behaviorally complete scenarios and marks all 22 as still requiring prospective manifests, thresholds, matched outcomes, uncertainty/harm ceilings, and independent review.
