-- The person's self-view reads one scope's current claims newest first
-- (docs/plans/end-person-authentication.md, Self-view): by activity time, then by the latest
-- version's sequence. This index serves that order as a bounded index scan.
CREATE INDEX contribution_projection_current_scope_recency
    ON contribution_projection_current
    (operator_principal, scope_key, projection_activity_at DESC, sequence DESC);
