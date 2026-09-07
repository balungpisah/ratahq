# Gates: semantic objects, routing, propagation, and validation

Scope: Resolve M1–M7 and MIN5 at the conceptual mechanism boundary while leaving formulas and protocols open.

- [x] SP1: A semantic object model distinguishes event, observation, claim, artifact, credential, assessment, trust assertion, policy event, mapping, and derivation with dependency identity and lifecycle effects.
  CHECK: rg -n 'Event|Observation|Claim|Artifact|Credential|Assessment|Trust assertion|Policy event|Mapping|Derivation|dependency|lifecycle' knowledge/trust/semantic-object-and-dependency-model.md && printf '%s\n' 'All object classes and dependency behavior appear.'
  EXPECT: All object classes and dependency behavior appear.
  EVIDENCE: The ten object classes remain distinct. A design-selection lineage is explicitly a provenance facet of a Derivation and governing Policy events, not an eleventh evidence class or subject claim. It records causal design dependencies and follows suspension, notice, contest and new-version lifecycle when later exposed.

- [x] SP2: Bounded substantive assessment is a fourth derived output with question, interpreter, method, evidence, conclusion, uncertainty, lifecycle, contest, and separation from rating presentation.
  CHECK: rg -n 'Bounded substantive assessment|Question|Interpreter|Method|Evidence|Conclusion|Uncertainty|Lifecycle|Contest|Rating' knowledge/trust/bounded-substantive-assessment.md && printf '%s\n' 'The fourth output and its boundary are explicit.'
  EXPECT: The fourth output and its boundary are explicit.
  EVIDENCE: 47:This contract chooses no assessment formula, scoring scale, threshold, protocol, implementation language, or visual Rating form. | The fourth output and its boundary are explicit.

- [x] SP3: Negative, cautionary, contradicted, disputed, missing, and resolved-unfavorable material have determinate nonnumeric roles including exclusion, blocking, narrowing, separate channel, uncertainty, and review.
  CHECK: rg -n 'Negative|Cautionary|Contradicted|Disputed|Missing|Resolved-unfavorable|exclude|block|narrow|separate channel|uncertainty|review' knowledge/trust/negative-and-conflicting-signals.md && printf '%s\n' 'Every signal state maps to permitted roles.'
  EXPECT: Every signal state maps to permitted roles.
  EVIDENCE: 54:An output manifest records the applicable role by reason class: excluded, blocked, narrowed, separate-channel, uncertainty-changed, or review-required. The recipient receives only the explanation a

- [x] SP4: Semantic path composition defines composable relations, terminal discovery edges, direction, purpose intersection, incompatibility precedence, cycles, hop limits, and path approval.
  CHECK: rg -n 'composable|terminal|discovery|direction|purpose intersection|incompatib|cycle|hop|path.*approval' knowledge/ontology/semantic-path-composition.md && printf '%s\n' 'Conservative path algebra is explicit.'
  EXPECT: Conservative path algebra is explicit.
  EVIDENCE: The relation algebra and path contract make terminal discovery the least-permissive barrier, intersect authority and purpose, reject incompatible/cyclic/over-limit/unapproved routes, and require composed-path approval. S02 now permits evidence discovery only and the related-prior mutant is rejected.

- [x] SP5: Direct experience separates local updating from independent validation and controls exposure, observation opportunity, treatment confounding, coercion, censoring, and external assessment.
  CHECK: rg -n 'local update|independent validation|exposure|observation opportunity|confounding|coercion|censor|external assessor' knowledge/trust/direct-experience-transition.md && printf '%s\n' 'Update and validation contracts are distinct.'
  EXPECT: Update and validation contracts are distinct.
  EVIDENCE: 65:Evaluation follows the [propagation falsification protocol](../../knowledge/trust/propagation-falsification-protocol.md): it compares preregistered independent outcomes against zero-start, no-propagation, direct-only, a

- [x] SP6: Research attribution uses three evidence labels and falsification preregisters outcomes, baselines, graph families, attacker budgets, benefit and rejection thresholds, fairness, leakage, and no-propagation.
  CHECK: rg -n 'Source-supported|RataHQ synthesis|Untested intuition|outcome|baseline|graph famil|attacker budget|minimum useful|rejection|fairness|leakage|no propagation' knowledge/prior-art/trust-propagation-research.md knowledge/trust/propagation-falsification-protocol.md && printf '%s\n' 'Evidence and falsification are precommitted.'
  EXPECT: Evidence and falsification are precommitted.
  EVIDENCE: The protocol preregisters independent outcomes and safe baselines plus a complete material-harm inventory before results. For every applicable effect and 1/10/100/1,000-identity budget it requires matched control, measure/unit, scope, estimate, uncertainty/ceiling and like-unit tolerance. Missing, omitted, incomparable, stale, out-of-envelope, over-tolerance or unbounded material effects reject the class; strictest-effect precedence and no-propagation remain explicit without selecting formulas or thresholds.

- [x] SP7: A paired positive/negative cross-domain example demonstrates useful discovery and semantic refusal without claiming competence equivalence.
  CHECK: rg -n 'Prohibited transfer|Permitted transfer|surgeon|software|discovery|not competence' knowledge/ontology/semantic-path-composition.md && printf '%s\n' 'Both containment and useful portability appear.'
  EXPECT: Both containment and useful portability appear.
  EVIDENCE: The surgeon/software pair refuses competence transfer while allowing independently reviewed incident-documentation evidence to be discovered and separately assessed. Neither the example nor S02 carries standing, a substantive conclusion, or a prior through the related edge.

- [x] SP8: Four-pass reread finds no copied-evidence multiplication, fourth-output ambiguity, permissive composition, endogenous validation, or overstated paper support.
  EVIDENCE: Pass 1 checked objects, four outputs, routes, runtime and design dependencies, and evaluation interfaces. Pass 2 replayed copied-wrapper, mapping, direct-experience, CR2-B1 selection causality and CR2-B2 multi-measure failure. Pass 3 traced independently public facts versus relevant Common information and every material harm dimension. Pass 4 checked public-method, aggregate, post-result and status language. The two new contracts remain architecture-neutral and textual alarms do not claim semantic proof.
