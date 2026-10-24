# Scheduling prototype placement review — 2026-10-24

The first scheduling prototype was built but has NOT been measured. Source review
shows that catch-up captures an exact in-flight publication generation. Preserve
the current capture/settlement boundary: put the cooperative yield AFTER the
`catch_up_passport_read` select has returned and BEFORE the fresh final-authority
load/time sample. Do not add an await between fetch completion and that capture.

This prospectively replaces the placement in read-yield-protocol.md; all workload,
criteria and verification requirements stand. The first build and its identity
remain retained as build-only evidence. The measured prototype uses the revised
placement, holds the page permit, retains any latched catch-up refusal and reloads
authority/trusted time after yielding.
