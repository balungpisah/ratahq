---
type: Evidence
title: Standing successor v6 publication platform evidence
description: Reproducible native macOS and digest-pinned Linux arm64 evidence for the local replica publication contract.
tags:
  - standing
  - publication
  - reproducibility
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: simulated
---

# Standing successor v6 publication platform evidence

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

This evidence concerns only descriptor-relative local replica publication. It does not approve a
campaign, grant seed access, demonstrate an external custodian, or establish a scientific result.

## Supported matrix

| Platform | Rust | Contract | Result |
|---|---|---|---|
| macOS arm64 (native) | repository toolchain | `successor_v6_publication` unit contract | 4/4 passed on 2026-08-29 |
| Linux arm64 (Debian bookworm container) | Rust 1.97.1 | same source and contract | 4/4 passed on 2026-08-29 |

The Linux run used image digest
`sha256:2775a09d208ff0d7c1f50490c45b62db929e87ba1dcbc3f2132ac71a704bcdd3`.
The tracked replay command is:

```sh
scripts/test_standing_successor_v6_publication_linux.sh
```

The script pins both `linux/arm64` and the image digest, copies the repository without `.git`,
`.qoder`, or prior Cargo targets into a disposable directory, and runs only the publication unit
contract. The contract includes a same-byte stage-path replacement mutation and refuses it when the
linked device/inode differs from the staged file descriptor retained by the publisher. A successful
rerun is necessary evidence for the declared matrix; it is not evidence for platforms absent from
the table.
