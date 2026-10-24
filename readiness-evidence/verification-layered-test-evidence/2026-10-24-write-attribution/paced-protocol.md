# Matched arrival-rate comparison — 2026-10-24

The original mixed fixture is two fixed cohorts: even-index workers always read,
odd-index workers always write at even concurrency. In the completed external
diagnostic campaign baseline read cohorts took 11.74–17.53 s, whereas candidate
read cohorts finished in 0.97–0.99 s. This is a valid finite closed-loop experiment,
but its two variants do not experience the same time course of read pressure.
It cannot isolate equal-arrival-rate write latency. Preserve all its results.

Add an explicit fixed arrival-rate mode to the existing harness, leaving default
closed-loop measurements intact. Schedule request `i` at `start + i/rate` on its
original connection/worker, without retries or dropped requests. Record both HTTP
duration and latency from scheduled arrival, including any client scheduling or
queue backlog. A late worker must not silently reduce the offered load.

After builds and diagnostic runs complete, compare the retained ordinary baseline
and ordinary final-delivery binary at **80 total requests/s**, eight alternating
AB/BA pairs each of write/8, write/32, mix/8 and mix/32; 1,000 requests per trial.
Write-only is 80 writes/s; mixed is 40 reads + 40 writes/s, throughout both trials.
This is below the observed local saturation throughput of both versions. Settings,
fixture and correctness checks otherwise match the established harness. No builds
or heavy checks run alongside measurements; no trials/outliers are discarded.

The primary latency outcome is median per-trial write p99 from scheduled arrival,
including backlog; report HTTP p99, scheduling delay and goodput as well. Retain a
5% investigation margin for write p99 and the previous 3% write saturation-goodput
margin (goodput at a fixed offered rate cannot establish saturation equivalence).
Report every paired ratio and sign-test uncertainty. This follow-up is separate
from saturation, subphase and historical campaigns; it is not a retrospective
change to their acceptance criteria or proof of their outlier causes.
