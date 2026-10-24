# Subphase diagnostic extension — 2026-10-24

The first external diagnostic campaign has begun. Completed write/32 pairs so far
show zero cgroup CPU-quota throttling, and SQL execution is a substantial part of
elapsed time. This is not a causal explanation of historical long mutation windows.

Before subphase measurement, add identical opt-in timing marks to both source
trees: claim preparation, concurrent pre-reads, capacity check, staging,
serialization/preflight, history lookup, store commit, and install/publication
(the final phase). These builds explicitly enable `ratahq_write_path_profile`;
ordinary builds compile all marks out. Preserve all original binary identities.

Run four AB/BA pairs each of write/32 and mix/32, 2,000 requests, same disposable
database, stats and 50 ms sampling settings. Capture only fixed phase names and
numeric timings, not SQL/command/authority contents. Aggregate scheduler counters
over worker threads: the Tokio main thread normally sleeps and its own
`schedstat` does not describe executor scheduling. Record missing kernel pressure
counters as unsupported, not zero. This exploratory experiment is separate from
the external-only campaign and any later ordinary acceptance campaign.
