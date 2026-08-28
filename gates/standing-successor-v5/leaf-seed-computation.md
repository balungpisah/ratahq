# Standing successor v5 seed/computation gates

- [x] S1: Verified seed capability carries the exact commitment and held-out derivation requires equality with the signed/frozen session commitment.
  EVIDENCE: `VerifiedRuntimeSeed` retains the verified commitment; the owning transaction checks signed/frozen equality before bounded seed opening and authorized world derivation checks it again. Eleven world contracts pass without real seed access.

- [x] S2: Held-out world provenance is opaque and cannot be forged from public/deserialized specs plus caller-selected match seeds.
  EVIDENCE: private serde-skipped runtime provenance binds authorization digest, seed commitment, exact cell digest and match seed. Forged/deserialized held-out artifacts fail validation while nonheldout serialization remains compatible.

- [x] S3: Every public candidate/comparator/runner computation boundary refuses held-out input without the exact owning session.
  EVIDENCE: public match-seed/world/dense constructors, both candidate adapter entry points, public bundle and public runner refuse held-out labels; crate-private computation is reachable only after session checks. Six adapter and capability-typing runner contracts pass.

- [x] S4: Mutation tests prove alternate commitments, seeds, worlds, cell sets and lower adapters refuse without instantiating a real held-out coordinate.
  EVIDENCE: authority identity substitutions, public held-out constructor refusal, opaque-provenance forgery/deserialization, adapter refusal and the owning invalid-signature-before-seed test pass. No real held-out coordinate or external secret was instantiated.
