# Gates: Grid, Raya, and consumer lineage

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Preserve the first-consumer report and classify prior decisions as evidence, hypotheses, mechanisms, or reopened questions.

- [x] G1: Four lineage concepts and the verbatim source report exist.
  CHECK: test -f knowledge/prior-art/grid-lineage.md && test -f knowledge/prior-art/raya-lineage.md && test -f knowledge/prior-art/first-consumer-lessons.md && test -f knowledge/prior-art/inheritance-register.md && test -f knowledge/references/grid-first-consumer.txt && echo LINEAGE_FILES_OK
  EXPECT: LINEAGE_FILES_OK
  EVIDENCE: LINEAGE_FILES_OK; all 105 attachment lines are retained and `git diff --no-index --ignore-space-at-eol` reports no content difference (the patch tool normalized only the attachment's missing terminal newline).

- [x] G2: The source report retains all eight fix groups and five keep groups.
  CHECK: test "$(rg -c '^1\.|^2\.|^3\.|^4\.|^5\.|^6\.|^7\.|^8\.' knowledge/references/grid-first-consumer.txt)" -ge 13 && echo REPORT_COMPLETE
  EXPECT: REPORT_COMPLETE
  EVIDENCE: REPORT_COMPLETE; scoped counts confirm 5 numbered keep groups and 8 numbered fix groups in knowledge/references/grid-first-consumer.txt.

- [x] G3: Lineage distinguishes observations, interpretations, proposals, inherited laws, and reopened mechanisms.
  CHECK: rg -i 'observation|interpretation|proposal|inherit|reopen' knowledge/prior-art/*.md
  EXPECT: /reopen/
  EVIDENCE: knowledge/prior-art/grid-lineage.md separates reported observations, verifier interpretations, and proposed remedies; knowledge/prior-art/first-consumer-lessons.md maps testimony to dispositions; knowledge/prior-art/inheritance-register.md defines inherit, reopen, defer, and reject.

- [x] G4: Language choice, two-language complexity, and concept-before-architecture are preserved without selecting a stack.
  CHECK: rg -i 'Rust|Clojure|two.language|concept.*architecture|language.*defer' knowledge/prior-art/inheritance-register.md
  EXPECT: /Clojure/
  EVIDENCE: knowledge/prior-art/inheritance-register.md:32-36 states no language is selected, Rust is the strongest production candidate, Clojure may express the model more clearly, two languages add complexity, and concept and architecture come before the stack.

- [x] G5: Expert reread confirms every consumer collision is retained either as conceptual law or explicitly deferred implementation lesson.
  EVIDENCE: Four-pass reread verified knowledge/prior-art/first-consumer-lessons.md:21-28 maps fix groups 1-8 individually; line 30 classifies groups 1,2,3,5,7,8 as conceptual laws and groups 4,6 as deferred implementation lessons, with proposed mechanism details deferred throughout.
