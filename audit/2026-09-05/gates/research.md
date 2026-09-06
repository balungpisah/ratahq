# Gates: research audit

Scope: Read-only audit of research computation source/tests after parent partition; successor/replacement/two-channel custody work is separately owned. No held-out or protected-state execution.

- [x] G1: Assigned source/test coverage and research-only boundaries are recorded.
  CHECK: node -e 'const fs=require("fs"); const s=fs.readFileSync("audit/2026-09-05/coverage-research.txt","utf8"); const rows=s.split("\n").filter(x=>x.startsWith("FULL-OWNED ")); let total=0; for(const row of rows){const [,p,r]=row.split(" "); const n=fs.readFileSync(p,"utf8").split("\n").length-1;if(r!=="1-"+n)throw Error(p);total+=n;}if(rows.length!==29||total!==13539)throw Error("census");console.log("29 complete owned source ranges; 13539 lines");'
  EXPECT: 29 complete owned source ranges; 13539 lines
  EVIDENCE: coverage-research.txt inventories 54 Rust source files and 35 integration-test files: 29 owned sources fully read, two supporting extras, 23 transferred; 13 tests fully read, eight targeted with exact ranges, 14 transferred. Owned source count and line ranges remeasured from disk.
- [x] G2: Arithmetic, algorithms, resource limits, experimental validity and file/control boundaries are reviewed with source evidence.
  EVIDENCE: research.md RESEARCH-01 through RESEARCH-08 and mathematical challenge notes trace exact arithmetic/serialization, group budgets, fallible validation, allocations, matched generation, discarded executions and assurance boundaries. Custody source-only ownership is explicitly transferred; no protected execution or production action occurred.
- [x] G3: Findings include minimally scoped remediation and regression criteria and have been challenged against contracts/tests.
  EVIDENCE: Four confirmed research-only defects each have source references, reachable trigger, impact, challenge, minimal remediation and regression acceptance. Three risks and one assurance gap are separately labeled. Upstream canonical control protection and generated-world constraints are explicitly recorded.
- [x] G4: Final report-quality improvement pass is complete and limitations are explicit.
  EVIDENCE: Final pass corrected exact source anchors, separated debug overflow from all-build panics, reclassified dense-family matching as methodological risk, rejected unsupported production exposure and unbounded-DFS claims, and remeasured 29 files/13539 lines. No new runtime reproduction is claimed; eight historical spike test bodies are only targeted.
