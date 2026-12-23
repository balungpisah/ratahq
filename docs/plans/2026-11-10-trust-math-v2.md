# Trust math v2 — evidence-flow trust (specification)

Date: 2026-11-10. Status: specification for implementation in `ratahq-engine::trust` and
`ratahq-engine::beta`. Owner decisions the same day: the calculation is live; both a personal and a
community view; unfavourable evidence counts at the last step only; the lead designs the math and the
older knowledge cards do not bind it. When this lands, it becomes a knowledge card and the older
propagation cards are marked superseded for production.

## 1. The question and the answer shape

Question: *for this area, from this point of view, what does the evidence say about member T, and how
sure are we?*

Answer (never one number for a person; always per area and per view):
favourable evidence `R`, unfavourable evidence `N`, expected trust `E`, a careful lower bound `L`,
uncertainty `U`, a strength band, the referees that contributed most, and — instead of a low value —
a typed abstention when the evidence does not support an answer.

## 2. Why the old shape is replaced

The earlier candidate (`ContextualTypedLipschiTrust-Exp-1`) moves one scalar "standing mass" along
affirmative edges and reports the mass that reaches a person. That conflates two relations and has no
measure of sureness:

- **functional trust** — evidence that T does the thing well in this area;
- **referral trust** — reason to rely on R's judgement about other people in this area.

v2 keeps the chain but gives it one job: **the chain decides whose testimony counts and how much**
(referral). The **last step aggregates evidence** (functional), with unfavourable evidence included
there and nowhere else. The result is a Beta posterior, so weak and strong evidence differ in the
output, and "unknown" is not "bad".

Kept from the earlier work because it is right: per-area scope; governed, signed parameters and
anchors; one person with many accounts has one budget; copies of one upstream fact count once; no
renormalisation that launders lost mass; exact reproducibility; abstention is not a low value.

## 3. Inputs (pure data; the engine does no I/O)

For one area `c` and one evaluation time `now`:

- **Members**: `id`, `budget_key`, `budget_class` ∈ {independent, common-control, provisional,
  unknown}. Members with `unknown` control may be targets but are never sources or referees.
- **Evidence atoms**: `(source, target, area, polarity ∈ {favourable, unfavourable}, class, dependency,
  observed_at)`. `class` is a closed set, strongest first:
  `outcome-verified` (a real activity whose outcome is known), `activity-attested` (first-hand,
  names an activity), `vouch` (first-hand, no activity), `hearsay` (relayed), `interaction` (passive
  contact). `dependency` names the upstream fact (the activity, or the relayed statement).
- **Judgement endorsements**: `(source, referee, area, dependency, observed_at)` — "I rely on this member's
  judgement". They feed referral only.
- **Judgement records**: `(assessor, area, corroborated | contradicted, dependency)` — an earlier
  assessment by this member in this area that a real outcome later confirmed or refuted. The caller is
  responsible for where they come from (the service derives them only from terminal resolutions). A
  dependency recorded both ways for one assessor counts for neither and is counted as excluded.
- **Seeds**: community view: governed anchors `(member, group, raw_weight > 0)`; personal view: the
  viewer alone (one group, weight 1).
- **Parameter set** (governed, signed by the platform's governor in the service layer):
  restart `ρ` (0<ρ<1), decay `δ` (0<δ≤1), depth `D` (1..=6), prior weight `W`>0, base rate `β0`
  (0<β0<1), judge prior `q0` (0<q0<1) and its weight `Wq`>0, class weights `w[class]` ∈ [0,1] with
  `w[outcome-verified] ≥ w[activity-attested] ≥ w[vouch] ≥ w[hearsay] ≥ w[interaction]`, endorsement
  weight `w_e` ∈ [0,1] with its own time decay, per-class time decay (disabled, or `retention` ∈ (0,1] per `bucket_seconds`>0),
  area mapping factors `m[c'→c]` ∈ [0,1] (identity 1 for `c`), pair cap `K`>0, budgets
  `B[class]` ∈ (0,1], clip cap `C` ∈ (0,1] with `C ≥ ρ·max seed share`, anchor quorum `q ≥ 1`,
  publication floor `M_min ≥ 0`, band thresholds `0 < M_weak ≤ M_moderate ≤ M_strong`, lower tail
  `τ` ∈ {1/20, 1/10}, decimal places `d` (2..=9), quantile iteration ceiling, resource ceilings
  (members, atoms, edges, seed groups). Admission refuses a set that violates any bound.
  Bounds that keep production arithmetic inside its range: `ρ`, `W`, `Wq` ≥ 2^-16; `K` ≤ 2^20; class and
  endorsement decay exponents are capped (an age beyond the cap counts as the cap); the quantile
  iteration and series-term ceilings have fixed upper limits. A set that passes admission never makes
  the production number system refuse.

## 4. Construction (per area)

All sums are in canonical order (lexicographic by the byte encoding of the keys named).

1. **Atom weight.** `w_i = w[class_i] · m[area_i→c] · decay(class_i, now − observed_at_i)`, with
   `decay = retention^floor(age/bucket)` or 1. Atoms with a future `observed_at`, an unknown member,
   an unmapped area (`m = 0`), a source with unknown control, or `budget_key(source) =
   budget_key(target)` (self-evidence) are excluded and counted by reason. Expiry is not part of the
   calculation: the service leaves expired records out before it builds the input (2026-12-24).
2. **Copies collapse.** For one `(source, target, polarity, dependency)` keep the maximum weight.
3. **Pair cap.** Members of one `budget_key` are one source for capping. For budget key `b` and
   target `t` let `S_bt` be the sum of the retained weights (both polarities) of `b`'s members about
   `t`. Every such weight is multiplied by `κ_bt = min(1, K/S_bt)`. Write `ŵ` for a capped weight.
4. **One fact counts once — decided at the last step, by trust.** A dependency reported by several
   sources is NOT split between them here. (The first draft split it `cap·w_j/Σw` across all sources;
   an independent review showed that members with zero weight could then copy an honest report and
   shrink it to nothing.) The rule is applied in §6, where each source's weight is known: a fact
   counts once, at the weight of its most trusted reporter.
5. **Judge reliability.** For member `u` with `c_u` corroborated and `x_u` contradicted distinct
   dependencies: `q_u = (Wq·q0 + c_u) / (Wq + c_u + x_u)`.
6. **Referral weight.** Reliance on someone's judgement is earned, so it is built only from the
   source's OWN first-hand evidence: `r¹_su`, `n¹_su` = the sums of `s`'s weights about `u` in the
   classes `outcome-verified`, `activity-attested` and `vouch`, by polarity, each polarity capped on
   its own at `K` per budget key (a shared two-polarity cap would let an unfavourable report shrink
   `r¹`, lower `b̂` and so raise the other entries of a binding row — the effect §4.7 forbids). What other members
   say about the same dependency does not enter `s`'s row. `hearsay` and `interaction` never create or
   strengthen a referral edge (they are cheap to farm). `e_su` = sum of `s`'s collapsed endorsement
   weights `w_e·decay` for `u`.
   `b_su = (r¹_su + e_su) / (r¹_su + e_su + n¹_su + W)` and `ω_su = b_su · q_u`. `s`'s own unfavourable
   evidence about `u` lowers `s`'s reliance on `u`; it never travels further. A member with no proven
   judgement has `q_u = q0`; `q_u` rises only with judgements that real outcomes confirmed.
7. **Row budget, monotone.** The scale of a row depends only on favourable first-hand evidence:
   `b̂_su = (r¹_su + e_su) / (r¹_su + e_su + W)` (no unfavourable term, no `q`), and for budget key `b`
   with class budget `B_b`: `Ĥ_b = Σ_{s∈b} Σ_u b̂_su`, `P_su = ω_su · min(1, B_b/Ĥ_b)` (0 when
   `Ĥ_b = 0`). Because `ω_su ≤ b̂_su`, all rows of one budget key together sum to at most
   `min(Ĥ_b, B_b) ≤ B_b ≤ 1`. Because the scale ignores unfavourable evidence and judge reliability,
   lowering one entry never raises another: a report about one member cannot increase anyone's
   weight. (The first draft scaled by the row's actual sum, which redistributed weight to the other
   entries whenever one entry fell.) Nothing is renormalised upward.

## 5. The chain (referee weights)

Seeds normalise to shares `a_k` (`Σ a_k = 1`), grouped by seed group `g` with share `a_g`.

```
x⁰ = clip(ρ·a)
yᵏ = ρ·a + (1−ρ)·δ·Pᵀ·xᵏ⁻¹        k = 1..D
xᵏ = clip(yᵏ),   clip(y)_u = min(C, y_u)
π  = xᴰ
```

No final renormalisation. Sinks are recorded and must reconcile exactly in exact arithmetic:
`Σ xᵏ + distance_sinkᵏ + row_sinkᵏ + clip_sinkᵏ = ρ + (1−ρ)·Σ xᵏ⁻¹` with
`distance = (1−ρ)(1−δ)Σxᵏ⁻¹`, `row = (1−ρ)δ Σ_u xᵏ⁻¹_u (1 − Σ_v P_uv)`, `clip = Σ(yᵏ − xᵏ)`.

**Per-seed-group decomposition.** Clipping multiplies everything at node `u` in step `k` by one factor
`f = x_u/y_u` (`f = 1` when not clipped). So the same iteration, run per group with the stored factors,
gives `π^(g)` with `Σ_g π^(g) = π` exactly. Cost: `O(D · edges · groups)`; no path enumeration.

**Referee weight.** `h_gu = π^(g)_u / (ρ · a_g / n_g)`, where `n_g` is the number of seeds in group
`g`: the mass group `g` delivers to `u`, relative to the restart mass of one mean seed of that group.
With equal seed weights inside a group this is the sum, over the group's seeds, of each seed's own
path weight to `u`, so a member vouched for by one anchor gets the same weight whether that anchor's
group has one seed or fifty, and several anchors of one group add up (capped below). It is unchanged
when an unrelated anchor is revoked. (The first draft divided by `ρ·a_g`; that diluted every member by
the size of the anchor group and made almost every community opinion abstain.)
`g_u = min(1, q-th largest h_gu over groups)`, with `q` capped at the number of groups. A seed has
`g = 1`. With quorum `q`, `q − 1` captured anchor groups alone give a member no weight.

## 6. The last step (evidence, both polarities)

For target `t`, each dependency `d` and each polarity is one fact. Among the sources `j` that
reported it (capped weights `ŵ_jd`), it counts once, at the weight of its most trusted reporter:

`R_t = Σ_{d favourable} max_j (g_j · ŵ_jd)`,   `N_t = Σ_{d unfavourable} max_j (g_j · ŵ_jd)`

(in the personal view the viewer's own evidence has `g = 1`). Copies of a fact by members with less
weight — including any number of members with weight zero — change nothing. The explanation credits a
fact to the reporter that attains the maximum (ties: canonical member id).

Posterior: `α = W·β0 + R_t`, `β = W·(1−β0) + N_t`.
`E = α/(α+β)`; `M = R_t + N_t`; `U = W/(W+M)`; `L` = the `τ`-quantile of Beta(α, β) (§8).
Band from `M`: none `< M_weak ≤` weak `< M_moderate ≤` moderate `< M_strong ≤` strong.

Abstentions (typed; any that applies is reported; an abstention is never rendered as a low value):
`no-evidence` (no member reported anything about `t` in this area), `insufficient-evidence`
(`M < M_min`), `no-reachable-referee` (evidence exists but every reporter has `g_u = 0`),
`target-unknown`, `resource-budget-exceeded`, `arithmetic-unavailable` (the quantile bracket is wider
than one grid step; `E`, `R`, `N` are still published and `L` is withheld).

Disputed evidence is excluded by the caller before it becomes an atom and is shown separately.

An abstention that withholds the values also withholds the explanation's numbers (referee weights
and amounts), so the withheld values cannot be reconstructed.

**Explanation for one target**: the contributing referees ordered by `g_u·(r_ut+n_ut)` (bounded
count), each with `g_u`, its evidence by class, and its strongest path from a seed (backward dynamic
programme over the `D` layers; bounded by depth, never a full path enumeration).

## 7. Arithmetic — one algorithm, two number systems

The algorithm of §4–§6 is written once, generic over a `Scalar` trait, and instantiated twice:

- **`Rational`** (exact). The reference. Used for small inputs, tests and cross-checks.
- **`Interval64`** (production). Each value is a pair `[lo, hi]` of unsigned fixed-point numbers with
  64 fractional bits; every operation rounds `lo` down and `hi` up, using integer arithmetic only, so
  results are bit-identical on every machine and the true value is always inside the pair.

Every operation in §4–§6 is continuous (`min`, order statistics, sums, products, quotients with
positive divisors), so the algorithm has no value-dependent branch that the two systems could take
differently. Categorical outputs (band, abstentions) are decided from the published decimals.

Published decimals (grid `10^-d`): `R` rounded down, `N` rounded up, `E` and `L` rounded down, `U`
rounded up — the direction that claims less trust.

Required test: on generated small inputs the `Interval64` result encloses the `Rational` result for
every published quantity, and the chain in `Rational` mode reproduces the experiment oracle's node
values on an equivalent manifest (independent implementation).

## 8. Certified Beta quantile (also used by the reliability derivation)

For `a, b > 0` rational and `0 < x < 1`:

```
B_x(a,b) = x^a (1−x)^b / a · F(a+b, 1; a+1; x)          (DLMF 8.17.8)
B_x(a,b) + B_{1−x}(b,a) = B(a,b)                        (DLMF 8.17.4)
⇒ I_x(a,b) = A / (A + C),   A = F(a+b,1;a+1;x)/a,   C = F(a+b,1;b+1;1−x)/b
```

The irrational factor `x^a(1−x)^b` cancels. `F(a+b,1;a+1;x) = Σ_n t_n`, `t_0 = 1`,
`t_{n+1} = t_n · (a+b+n)/(a+1+n) · x`: positive rational terms.

Tail bound (elementary): let `r_n = (a+b+n)x/(a+1+n)`. If `b ≤ 1`, `r_n ≤ x` for all `n`, so
`Σ_{m>N} t_m ≤ t_{N+1}/(1−x)`. If `b > 1`, `r_n` decreases to `x`; once `r_{N+1} < 1`,
`Σ_{m>N} t_m ≤ t_{N+1}/(1−r_{N+1})`. Partial sums are lower bounds; partial sum plus tail bound is an
upper bound. Evaluate in outward-rounded binary fixed point (256 fractional bits, big integers).
`I_lo = A_lo/(A_lo + C_hi)`, `I_hi = A_hi/(A_hi + C_lo)`.

Quantile: bisection on dyadic midpoints of `[0,1]`. At each midpoint extend both series until the
interval for `I` excludes `p` (decide) or a term ceiling is reached (undecided → stop and return the
current bracket). At most the configured number of bisection steps. The returned bracket always
contains the true quantile; callers round outward to their decimal grid and treat a bracket wider than
one grid step as `arithmetic-unavailable`.

Exact references for tests: integer shapes (`I_x(a,b)` is a finite binomial sum), `a = 1` or `b = 1`
closed forms, `I_{1/2}(a,a) = 1/2` for any rational `a`, symmetry `I_x(a,b) = 1 − I_{1−x}(b,a)`,
monotonicity in `x`.

## 9. Worked vector (personal view; pin it in a test)

Members A (viewer), R, T; all independent, `B = 1`. `ρ = 1/2`, `δ = 1`, `D = 2`, `W = 2`, `β0 = 1/2`,
`q0 = 1/2`, `Wq = 2`, `C = 1`, `K` large, no decay, `q = 1`.
Capped first-hand weights, each a distinct dependency: A about R two favourable of weight 1
(`r¹_AR = 2`, `n¹_AR = 0`); R about T three favourable and one unfavourable of weight 1. Judgement records for R: 3
corroborated, 1 contradicted.

`q_R = (1+3)/(2+4) = 2/3`. `b_AR = 2/(2+0+2) = 1/2`. `ω_AR = 1/3 = P_AR`.
`x⁰_A = 1/2`; `x¹_R = (1/2)(1)(1/3)(1/2) = 1/12`; `π_R = 1/12`; `h_AR = (1/12)/(1/2) = 1/6 = g_R`;
`g_A = 1`.
`R_T = 3·1/6 = 1/2`, `N_T = 1·1/6 = 1/6`. `α = 3/2`, `β = 7/6`. `E = 9/16`. `M = 2/3`.
`U = 2/(2+2/3) = 3/4`.

## 10. Attack bounds (each is a test obligation, with the inequality stated)

Let the *honest region* be the members reachable from the seeds without passing a member the attacker
controls, and an *attack edge* a referral edge from an honest member to an attacker-controlled member.

1. **Fake accounts cannot create weight, and cannot erase an honest report.** Fake members with no
   attack edge have `π = 0`, `g = 0`: their evidence counts zero, whatever their number and however
   they vouch for each other; and when they copy an honest member's report (same dependency) the
   honest report still counts in full (§6: the most trusted reporter decides). With attack edges of
   total weight `ε = Σ P_su·x_s` into the attacker's region, the total referee mass of the whole
   region satisfies `Σ_{u∈region} π_u ≤ c·ε / (1 − c)` with `c = (1−ρ)δ`, for 1, 10, 100 or 1,000 fake
   members alike. The evidence the region can deliver about one target does grow while the attacker
   spends unused row budget on more accounts, but it is bounded by a constant that does not depend on
   the number of accounts: with one attacker account `X` whose largest anchor-relative weight is
   `h_X` (§5; `g_X = min(1, h_X)`), every account behind `X` gets its weight through `X`'s row, whose
   sum is at most `B`, so `delivered ≤ K · h_X / (1 − c·B)`. Tests: (a) zero attack edges, vary the fakes, the target's
   opinion is identical; (b) fakes copy an honest unfavourable report under its dependency, `N_T` is
   unchanged; (c) fixed attack edge, 1 / 10 / 100 / 1,000 fakes, assert both bounds with parameters
   where they are not vacuous.
2. **One person, one budget.** Splitting one controller into `k` accounts under one `budget_key`
   delivers at most the pair cap `K` to a target and at most `B` outgoing referral in total. Test with
   `k` = 1, 10, 100.
3. **Praise rings are bounded by what enters them.** Mutual favourable evidence inside a ring lets
   mass recirculate, but only the mass that honest members send in: with inbound weight `ε` as in (1),
   the ring's total referee weight stays `≤ (1−ρ)δ·ε / (1 − (1−ρ)δ)` however much the ring praises
   itself, and it is 0 when `ε = 0`. Test: add internal praise without bound, assert the inequality.
4. **Copies and hearsay do not multiply or divide.** `n` relays of one dependency deliver exactly
   what its most trusted reporter delivers alone. Test with relays of higher, equal, lower and zero
   weight.
5. **A captured anchor below quorum gives nothing.** With quorum `q`, members reached only by `q − 1`
   anchor groups have `g = 0`. Test.
6. **An unfavourable report raises nobody.** A report about `T` by `R` adds at most `g_R·K` to `N_T`.
   It lowers `P_RT` and no other entry of any row moves (§4.7), so no member's referee weight
   increases; where `R` was a path to `T`, `T`'s own weight as a referee falls and what `T` speaks to
   can only lose weight. It never creates unfavourable evidence about anyone but `T`. Tests: with a
   binding row budget and a small `K`, assert `ΔN_T ≤ g_R·K`, assert every other entry of `R`'s row is
   unchanged, and assert no other member's `g` increased.
7. **New judges start small.** A member with no judgement record relays at most `q0` of the reliance
   placed in them; contradicted judgements lower it. Test monotonicity of `g` downstream in `q_u`.

## 11. Known limits (stated, not hidden)

- An anchor's own testimony counts in full (`g = 1`) whatever the quorum; the quorum protects only
  members reached through anchors. Unequal seed weights inside a group let a heavy anchor's vouch
  count for more than a light one's. Anchors are governance.
- Stability of `h` under revocation of an unrelated anchor holds while no clip is shared with the
  revoked group.
- An attacker whom honest members genuinely trust can deliver up to about `1/(1 − (1−ρ)δB)` times
  what its one account could, by spending its own referral budget on further accounts (bound 1).

- A patient attacker who earns real first-hand trust from honest members, then misuses it, is not
  stopped by structure; time decay and outcome-verified unfavourable evidence limit the damage.
- A new account starts at "not sure", not at its owner's old record, unless person continuity links
  the accounts. Person continuity is the identity layer's job, not this arithmetic's.

- Summing evidence across referees assumes their observations are independent once shared
  dependencies are collapsed. Colluding referees are bounded by budgets, the quorum and the chain, not
  eliminated.
- With no judgement records every judge has `q0`; referral then rests on favourable experience alone.
- A platform's anchors and parameters are governance. Captured anchors give captured results; the
  quorum only raises the cost.
- Area mapping factors are declared, not learned.
- The numbers are a decision aid for the member who asks. They do not decide for that member.
