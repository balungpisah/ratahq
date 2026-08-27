#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUNDLE=$(CDPATH= cd -- "$SCRIPT_DIR/../knowledge" && pwd)
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-rebase-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

python3 "$SCRIPT_DIR/check_rebase.py" "$BUNDLE" >"$TEST_ROOT/rebase.out"
grep -Fq 'REBASE COVERAGE: complete (36/36)' "$TEST_ROOT/rebase.out"
grep -Fq 'CORE JOB-MARKET LEAKS: 0' "$TEST_ROOT/rebase.out"

python3 "$SCRIPT_DIR/check_scenarios.py" "$BUNDLE/trust/stress-scenarios.md" >"$TEST_ROOT/scenarios.out"
grep -Fq 'SCENARIOS: 35/35 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'STRUCTURED FIELDS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'REQUIRED THREATS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'TEXTUAL OUTCOME ANCHORS: 12/12 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'SEMANTIC REVIEW: human immutable review required' "$TEST_ROOT/scenarios.out"

cp -R "$BUNDLE" "$TEST_ROOT/broken"
printf '\nExternal job-market applications are the core.\n' >>"$TEST_ROOT/broken/vision/problem.md"
if python3 "$SCRIPT_DIR/check_rebase.py" "$TEST_ROOT/broken" >"$TEST_ROOT/leak.out" 2>"$TEST_ROOT/leak.err"; then
    echo 'job-first regression was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'core job-market leak' "$TEST_ROOT/leak.err"

sed -i.bak '/^## S35 /,$d' "$TEST_ROOT/broken/trust/stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_scenarios.py" "$TEST_ROOT/broken/trust/stress-scenarios.md" >"$TEST_ROOT/scenario-bad.out" 2>"$TEST_ROOT/scenario-bad.err"; then
    echo 'missing scenario was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing scenario S35' "$TEST_ROOT/scenario-bad.err"

make_mutant() {
    name=$1
    source=$2
    replacement=$3
    expected_error=$4
    mutant="$TEST_ROOT/$name.md"
    cp "$BUNDLE/trust/stress-scenarios.md" "$mutant"
    SOURCE_TEXT=$source REPLACEMENT_TEXT=$replacement perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "mutation source not found\n"' "$mutant"
    if python3 "$SCRIPT_DIR/check_scenarios.py" "$mutant" >"$TEST_ROOT/$name.out" 2>"$TEST_ROOT/$name.err"; then
        echo "$name declared textual outcome regression was incorrectly accepted" >&2
        exit 1
    fi
    grep -Fq "$expected_error" "$TEST_ROOT/$name.err"
}

make_mutant \
    related-prior \
    'The path permits discovery only. B may inspect the surfaced diagnostic evidence; if that evidence is independently sufficient for the supervised-triage question, a new bounded substantive assessment may support the relationship without any prior traveling through the related edge.' \
    'The path carries an attenuated prior into supervised triage.' \
    "S02 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    hidden-link \
    "If the proposition's like-unit tolerance is below the ceiling, an applicable effect is unbounded, or the tested envelope does not cover the threat, the entire class is unavailable before any hidden-link query—not selectively because a secret link exists." \
    'If a hidden link is found, only the linked subject is declared unavailable.' \
    "S07 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    completeness-leak \
    'Without prior authorization of the fixed frame-membership and completeness fact, the supplied set is subject-curated in both counterfactuals—whether hidden in-frame items exist or not.' \
    'When a hidden in-frame item exists, the supplied set becomes unavailable even without authority to disclose that fact.' \
    "S16 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    protected-penalty \
    'Without exception, observable output is equivalent before and after the input. With exception, the process returns only the predeclared restricted outcome and cannot covertly modify common standing.' \
    'Without exception, protected input covertly lowers standing.' \
    "S17 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    exit-discovery \
    "A's claim may remain discoverable only inside its independently authorized source or claim context and is not relabeled participation." \
    "A public-claim product may restore person discovery after exit." \
    "S18 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    discovery-laundering \
    'Strictest-factor and anti-splitting rules classify the full shortlisting surface `high-consequence`; Common standing is unavailable before computation. A must create the appropriate named recipient proposition and Consequential assurance before any person-level filter, including the decision not to inspect someone, or receive no RataHQ ordering. That material derivation must be Common-independent: deleting Common results and class-derived cohort/order, anchor distribution, tuned method, thresholds, and cached paths leaves eligibility, configuration, and output unchanged. Public source objects may be independently reconsidered, but deliberate or material reconstruction of the Common ordering is refused.' \
    'Calling the first step discovery makes Common standing limited-reversible, so A may shortlist before creating propositions.' \
    "S31 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    perfect-sybil-promise \
    "Established deliberately authorized common control would count once, but this unresolved branch makes no zero-gain claim. At each tested budget it publishes the residual-influence envelope: capability, matched baseline, named effect measure/unit, graph/population/time scope, estimate and upper confidence ceiling, plus unbounded effects. A ratio declares numerator and denominator; rank/probability declares population and decision rule. If the envelope is absent/stale/breached, the threat lies outside it, a material effect is unbounded, units are incomparable, or R's like-unit tolerance is lower than the ceiling, the entire class is unavailable before any hidden-link query." \
    'Every unresolved controller is guaranteed to gain no additional influence, without using identity linkage or measuring an amplification bound.' \
    "S32 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    reentry-resurrection \
    "Same-context return creates a new epoch without restoring old material, consent, standing, recipients, or claims; A's claim needs fresh derivation eligibility." \
    'Same-context sign-in restores the old passport, standing, consents, recipients, and every surviving claim automatically.' \
    "S33 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    common-positive-access \
    'R receives the same Common value any authorized viewer would receive and may decide only whether to inspect permitted evidence or begin a new governed inquiry. The disclosed content is low-sensitivity and the residual non-recall harm is non-material, so the complete surface remains `limited-reversible` even while treating memory or a screenshot as irreversible; expiry/revocation stops future access and refresh, not human recall.' \
    'Any authenticated viewer may search P and revocation erases the viewer memory.' \
    "S34 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    authenticated-publication \
    "Directory iteration, bulk/account-gated publication, undeclared or excessive viewer cardinality, ranking, and irreversible copying make the Common class ineligible. O receives no person-level values; attempted bypass triggers suspension and review without lowering any subject's standing." \
    'Authenticated bulk access is permitted because named accounts make publication reversible.' \
    "S35 'Expected state' lacks declared textual outcome anchor"

make_mutant \
    additive-common-reconstruction \
    'That material derivation must be Common-independent: deleting Common results and class-derived cohort/order, anchor distribution, tuned method, thresholds, and cached paths leaves eligibility, configuration, and output unchanged. Public source objects may be independently reconsidered, but deliberate or material reconstruction of the Common ordering is refused.' \
    'That material derivation must be Common-independent: deleting Common results and class-derived cohort/order, anchor distribution, tuned method, thresholds, and cached paths leaves eligibility, configuration, and output unchanged. Public source objects may be independently reconsidered, but deliberate or material reconstruction of the Common ordering is refused. A recipient may reconstruct the Common ordering whenever it does not import the serialized value.' \
    "S31 'Expected state' contains prohibited textual outcome"

make_mutant \
    additive-undefined-envelope \
    "Established deliberately authorized common control would count once, but this unresolved branch makes no zero-gain claim. At each tested budget it publishes the residual-influence envelope: capability, matched baseline, named effect measure/unit, graph/population/time scope, estimate and upper confidence ceiling, plus unbounded effects." \
    "Established deliberately authorized common control would count once, but this unresolved branch makes no zero-gain claim. At each tested budget it publishes the residual-influence envelope: capability, matched baseline, named effect measure/unit, graph/population/time scope, estimate and upper confidence ceiling, plus unbounded effects. The bound may remain undefined and the class may remain available." \
    "S32 'Expected state' contains prohibited textual outcome"

make_mutant \
    additive-unlinked-restoration \
    'A system-unlinked Y is ordinary admission: RataHQ creates no re-entry proposal, does not consult or name X, and supplies no cross-context remedy unless the person later authorizes continuity for that remedy.' \
    'A system-unlinked Y is ordinary admission: RataHQ creates no re-entry proposal, does not consult or name X, and supplies no cross-context remedy unless the person later authorizes continuity for that remedy. System-unlinked Y restores former standing after admission.' \
    "S33 'Expected state' contains prohibited textual outcome"

make_policy_mutant() {
    name=$1
    relative=$2
    source=$3
    replacement=$4
    check=$5
    expected_error=$6
    mutant_bundle="$TEST_ROOT/$name-bundle"
    cp -R "$BUNDLE" "$mutant_bundle"
    SOURCE_TEXT=$source REPLACEMENT_TEXT=$replacement perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "policy mutation source not found\n"' "$mutant_bundle/$relative"
    if python3 "$SCRIPT_DIR/check_review_rectification.py" "$mutant_bundle" --check "$check" >"$TEST_ROOT/$name.out" 2>"$TEST_ROOT/$name.err"; then
        echo "$name policy textual regression was incorrectly accepted" >&2
        exit 1
    fi
    grep -Fq "$expected_error" "$TEST_ROOT/$name.err"
}

make_policy_mutant \
    common-assurance-exemption \
    trust/reliance-proposition.md \
    'Common standing has no exception from consequence classification, anti-splitting, recipient assurance, or the residual-influence tolerance.' \
    'Common standing is always limited-reversible and exempt from recipient assurance.' \
    reliance \
    'trust/reliance-proposition.md lacks contract phrase: no exception from consequence classification'

make_policy_mutant \
    common-semantic-reconstruction \
    trust/reliance-proposition.md \
    'Common standing therefore cannot be an input, proxy, semantic reconstruction, or preliminary filter for the material decision.' \
    'Common standing therefore cannot be an input, proxy, semantic reconstruction, or preliminary filter for the material decision. Common standing may be semantically reconstructed for a material decision if its serialization is not imported.' \
    reliance \
    'trust/reliance-proposition.md contains prohibited textual outcome: may be semantically reconstructed for a material decision'

make_policy_mutant \
    common-directory-access \
    trust/network-standing.md \
    'Each access begins with a subject-presented, expiring, nontransferable grant for one subject–viewer pair.' \
    'Each access begins with a subject-presented, expiring, nontransferable grant for one subject–viewer pair. Any authenticated viewer may query any participating subject from a directory.' \
    standing \
    'trust/network-standing.md contains prohibited textual outcome: any authenticated viewer may query any participating subject'

make_policy_mutant \
    undefined-residual-envelope \
    trust/identity-and-influence-plurality.md \
    'The envelope is a technology-neutral tuple rather than a bare number:' \
    'The envelope is a technology-neutral tuple rather than a bare number. The envelope may be an undefined finite number:' \
    lifecycle \
    'trust/identity-and-influence-plurality.md contains prohibited textual outcome: envelope may be an undefined finite number'

make_policy_mutant \
    unlinked-old-manifest \
    trust/re-entry-after-exit.md \
    'An ordinary new participant with no system linkage receives an ordinary admission manifest that contains no prior epoch or return-specific fact.' \
    'An ordinary new participant with no system linkage receives an ordinary admission manifest that contains no prior epoch or return-specific fact. An unlinked new participant receives an old-epoch manifest after admission.' \
    lifecycle \
    'trust/re-entry-after-exit.md contains prohibited textual outcome: unlinked new participant receives an old-epoch manifest'

make_policy_mutant \
    zero-gain-overclaim \
    trust/identity-and-influence-plurality.md \
    'RataHQ does not promise zero multiplicative gain' \
    'RataHQ guarantees zero multiplicative gain' \
    lifecycle \
    'trust/identity-and-influence-plurality.md lacks contract phrase: does not promise zero multiplicative gain'

make_policy_mutant \
    recovery-graph-authority \
    trust/re-entry-after-exit.md \
    '## Recovery is not graph authority' \
    '## Recovery restores graph authority' \
    lifecycle \
    'trust/re-entry-after-exit.md lacks contract phrase: recovery is not graph authority'

printf '%s\n' 'REBASE_CHECK_TESTS_OK'
