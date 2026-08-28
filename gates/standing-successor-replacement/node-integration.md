# Standing successor replacement integration gates

- [x] I1: Research, analysis, world and runner leaves agree on one typed contract and pass parent replay.
  EVIDENCE: all five component ledgers report `ALL MET (25 met)`. The final parent replay passes 76 Rust tests, formatting, clippy with warnings denied and diff hygiene against implementation baseline `58a5bc0b02d2374a42f08061c4dd51cdbe015e84` and preregistration freeze `ec289b7fe082b2b0951083683e5a2427776bd190`.

- [x] I2: Every SCR-BLK/MAJ/MIN repair has executable evidence or remains an explicit execution blocker.
  EVIDENCE: `standing-successor-replacement-freeze.md` maps SCR-BLK-01..06, SCR-MAJ-01..06 and SCR-MIN-01 to typed code/tests and marks every repair pending fresh review. Public held-out execution and analysis refuse; no authorization artifact exists.

- [x] I3: Replacement preregistration/fixture bind exact schemas, formulas, populations, seed commitment, runner/report identities and descriptive decision before reveal.
  EVIDENCE: `replacement_preregistration.rs` plus `falsification-pilot-v3.preregistration.json` bind exact repaired runner baseline `58a5bc0b02d2374a42f08061c4dd51cdbe015e84` before any seed reveal or result generation. Fixture bytes SHA-256 `09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1`; canonical document SHA-256 `f33674dd16cad89e8fbc40c3ed01263abfd81f8d2c47b46a5027e2b1256f742c`. Focused/full replay is re-established by I5 after this final identity patch.

- [x] I4: Exact pre-reveal commit/digests are recorded with no tracked seed, no successor report and no held-out execution.
  EVIDENCE: implementation `58a5bc0b02d2374a42f08061c4dd51cdbe015e84`; preregistration freeze `ec289b7fe082b2b0951083683e5a2427776bd190`; fixture bytes `09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1`; canonical document `f33674dd16cad89e8fbc40c3ed01263abfd81f8d2c47b46a5027e2b1256f742c`. Fixture/contract scans contain no seed field/path/value or result artifact, and runner tests contain no held-out coordinate.

- [x] I5: Focused, mutation, OKF and historical regressions pass from a clean tree.
  EVIDENCE: integrated Rust aggregate passes 76/76 including the exact 20+20 census; focused preregistration 4/4 and runner 3/3 pass; fmt, clippy `-D warnings`, diff hygiene, OKF/index, OKF mutations, rebase mutations, the preserved successor-review verifier and ten destructive mutations all pass.

- [x] I6: A new exact-commit independent review controls whether seed reveal and one held-out run may proceed.
  EVIDENCE: three fresh isolated reviews of exact clean target `ae3bf0ca9a9f2b7a60446cf5d5b486b0a09c5a4d` independently return `Not ready for held-out execution`. Consolidated strongest severity is 6 Blocker, 4 Major, 1 Minor and 4 Note. The v3 fixture expires before reveal, no authorization artifact exists and the seed remains concealed.
