# Operator/workbench visual handoff

The operator leaf adds `#clients`, `#history`, and `#diagnostics` surfaces and uses
the existing panel/form/table vocabulary. The new scrollable regions are
`.table-scroll`, `.feed-region`, `.history-filters`, `.history-pagination`, and
`.output-actions`; keep them contained at 320/390px and at 200% zoom.

`#activity-feed-region` owns the live-log role and keyboard scroll focus. The nested
`#activity-feed` remains a real ordered list. The history and client tables should
scroll inside their panels rather than widening `documentElement`.

Workbench now exposes local result regions beside Capture and Lifecycle submits,
copy/download controls for both raw Exchange panes, and keeps the current editor
when a successful mutation hands a claim ID to another workflow. Shared focus
styles and reduced-motion behavior should apply to the new controls.

The existing stylesheet has `inline-result.is-error`; add the matching
`inline-result.is-degraded` treatment used for unknown network outcomes and
preserved draft notices so those states are visibly distinct from admitted results.
