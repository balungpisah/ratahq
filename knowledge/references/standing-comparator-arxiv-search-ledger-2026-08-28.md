---
type: Research Ledger
title: Standing comparator bounded arXiv search ledger
description: Reproducible bounded inventory for exact synthetic standing comparators and honest-world construction.
tags:
  - trust
  - standing
  - research
  - arxiv
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: source_verified
---

# Standing comparator bounded arXiv search ledger — 2026-08-28

This is a bounded, non-exhaustive inventory, not a claim about the complete literature. All searches used the deterministic NeuroArxiv client against the arXiv export API, all years (`--since-years 0`), the API's category order, at most the stated results per category, and `--no-widen`. There were no fetch errors. Category hits are counted before unversioned-ID deduplication; Search A returned 15 category records and 12 unique papers because three records matched two screened categories.

## Exact searches

| Search | Categories and exact terms | Cap | Widening | Category counts | Result accounting |
| --- | --- | --- | --- | --- | --- |
| A | `cs.SI`, `cs.CR`, `cs.AI`; `trust propagation`, `path based trust`, `Bayesian trust model`, `reputation aggregation` | 5/category | none | `5 / 5 / 5` | 15 category records; 12 unique IDs |
| B | `cs.AI`, `cs.SI`; `Bayesian reputation`, `subjective logic trust`, `evidence based subjective logic` | 4/category | none | `1 / 0` | 1 paper |
| C | `cs.DC`; exact term `Evidence-Based Subjective Logic` | 2 | none | `1` | 1 paper |

Reproduction commands:

```text
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.SI --category cs.CR --category cs.AI --term "trust propagation" --term "path based trust" --term "Bayesian trust model" --term "reputation aggregation" --max-results 5 --since-years 0 --no-widen
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.AI --category cs.SI --term "Bayesian reputation" --term "subjective logic trust" --term "evidence based subjective logic" --max-results 4 --since-years 0 --no-widen
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.DC --term "Evidence-Based Subjective Logic" --max-results 2 --since-years 0 --no-widen
```

## Fetched inventory and disposition

Metadata below is the verified API result. Each unique fetched record has one disposition; a screen-out means only that it did not merit a full-text read for this narrow decision.

| Search | Version | Title; authors; dates; categories | Direct source | Disposition |
| --- | --- | --- | --- | --- |
| A | `1210.4301v4` | *Reputation Aggregation in Peer-to-Peer Network Using Differential Gossip Algorithm*; Ruchir Gupta, Y. N. Singh; 2012-10-16 / 2014-01-28; `cs.NI`, `cs.SI` | [abstract](https://arxiv.org/abs/1210.4301v4), [PDF](https://arxiv.org/pdf/1210.4301v4) | screen-out: gossip/resource mechanism is broader than the exact comparator seam |
| A | `1809.03758v1` | *Threshold-Based Heuristics for Trust Inference in a Social Network*; Bithika Pal, Suman Banerjee, Mamata Jenamani; 2018-09-11; `cs.SI` | [abstract](https://arxiv.org/abs/1809.03758v1), [PDF](https://arxiv.org/pdf/1809.03758v1) | **finalist; full text** |
| A | `1012.1358v3` | *Trust transitivity in social networks*; Oliver Richters, Tiago P. Peixoto; 2010-12-06 / 2010-12-10; `cond-mat.stat-mech`, `cs.SI`, `physics.soc-ph` | [abstract](https://arxiv.org/abs/1012.1358v3), [PDF](https://arxiv.org/pdf/1012.1358v3) | **finalist; full text** |
| A | `2211.01179v3` | *Solidago: A Modular Collaborative Scoring Pipeline*; Lê Nguyên Hoang, Romain Beylerian, Bérangère Colbois, Julien Fageot, Louis Faucon, Aidan Jungo, Alain Le Noac'h, Adrien Matissart, Oscar Villemaud; 2022-10-30 / 2024-09-25; `cs.CR`, `cs.GT`, `cs.SI` | [abstract](https://arxiv.org/abs/2211.01179v3), [PDF](https://arxiv.org/pdf/2211.01179v3) | screen-out: broader learned/scoring pipeline is outside the fixed baseline task |
| A | `2606.08851v1` | *Enforcing Trust Accountability with Backward Propagation*; Wenbo Wu, George Konstantinidis; 2026-06-07; `cs.CY`, `cs.SI` | [abstract](https://arxiv.org/abs/2606.08851v1), [PDF](https://arxiv.org/pdf/2606.08851v1) | screen-out: backward incentives are outside the frozen baseline set |
| A | `2308.01539v1` | *VCTP: A Verifiable Credential-based Trust Propagation Protocol for Personal Issuers in Self-Sovereign Identity Platforms*; Rahma Mukta, Rue C. Teh, Hye-young Paik, Qinghua Lu, Salil S. Kanhere; 2023-08-03; `cs.CR` | [abstract](https://arxiv.org/abs/2308.01539v1), [PDF](https://arxiv.org/pdf/2308.01539v1) | screen-out: protocol and voting mechanism do not define the required comparator |
| A | `2509.18044v1` | *Hybrid Reputation Aggregation: A Robust Defense Mechanism for Adversarial Federated Learning in 5G and Edge Network Environments*; Saeid Sheikhi, Panos Kostakos, Lauri Loven; 2025-09-22; `cs.AI`, `cs.CR` | [abstract](https://arxiv.org/abs/2509.18044v1), [PDF](https://arxiv.org/pdf/2509.18044v1) | screen-out: learned anomaly/reputation hybrid violates the no-learning constraint |
| A | `1102.4602v2` | *Privacy-Enhanced Reputation-Feedback Methods to Reduce Feedback Extortion in Online Auctions*; Michael T. Goodrich, Florian Kerschbaum; 2011-02-22 / 2011-07-25; `cs.CR`, `cs.GT` | [abstract](https://arxiv.org/abs/1102.4602v2), [PDF](https://arxiv.org/pdf/1102.4602v2) | screen-out: privacy escrow is relevant governance context, not a comparator formula |
| A | `2604.24657v1` | *AgentWard: A Lifecycle Security Architecture for Autonomous AI Agents*; Yixiang Zhang, Xinhao Deng, Jiaqing Wu, Yue Xiao, Ke Xu, Qi Li; 2026-04-27; `cs.AI`, `cs.CR` | [abstract](https://arxiv.org/abs/2604.24657v1), [PDF](https://arxiv.org/pdf/2604.24657v1) | screen-out: lifecycle containment is outside person-independent graph comparison |
| A | `2511.20586v4` | *PaTAS: A Framework for Trust Propagation in Neural Networks Using Subjective Logic*; Koffi Ismael Ouattara, Ioannis Krontiris, Theo Dimitrakos, Dennis Eisermann, Houda Labiod, Frank Kargl; 2025-11-25 / 2026-05-26; `cs.AI`, `cs.LG` | [abstract](https://arxiv.org/abs/2511.20586v4), [PDF](https://arxiv.org/pdf/2511.20586v4) | screen-out: neural trust training violates the fixed exact baseline boundary |
| A | `2601.17549v1` | *Breaking the Protocol: Security Analysis of the Model Context Protocol Specification and Prompt Injection Vulnerabilities in Tool-Integrated LLM Agents*; Narek Maloyan, Dmitry Namiot; 2026-01-24; `cs.AI`, `cs.CR` | [abstract](https://arxiv.org/abs/2601.17549v1), [PDF](https://arxiv.org/pdf/2601.17549v1) | screen-out: protocol security use of “trust propagation” is not this mechanism |
| A | `2501.12123v2` | *FL-CLEANER: byzantine and backdoor defense by CLustering Errors of Activation maps in Non-iid fedErated leaRning*; Mehdi Ben Ghali, Gouenou Coatrieux, Reda Bellafqira; 2025-01-21 / 2025-09-01; `cs.AI`, `cs.CR` | [abstract](https://arxiv.org/abs/2501.12123v2), [PDF](https://arxiv.org/pdf/2501.12123v2) | screen-out: learned clustering/trust propagation violates the contract |
| B | `2602.08009v1` | *Towards Adaptive, Scalable, and Robust Coordination of LLM Agents: A Dynamic Ad-Hoc Networking Perspective*; Rui Li, Zeyu Zhang, Xiaohe Bo, Quanyu Dai, Chaozhuo Li, Feng Wen, Xu Chen; 2026-02-08; `cs.AI`, `cs.CL` | [abstract](https://arxiv.org/abs/2602.08009v1), [PDF](https://arxiv.org/pdf/2602.08009v1) | screen-out: agent coordination watchdog is outside the synthetic standing seam |
| C | `1402.3319v2` | *Flow-based reputation with uncertainty: Evidence-Based Subjective Logic*; Boris Skoric, Sebastiaan J. A. de Hoogh, Nicola Zannone; 2014-02-13 / 2015-02-24; `cs.DC` | [abstract](https://arxiv.org/abs/1402.3319v2), [PDF](https://arxiv.org/pdf/1402.3319v2) | **finalist; full text** |

## Isolation and evidence level

Three isolated readers each received the brownfield decision packet, exactly one finalist's verified source, and the same six-field read contract (`mechanism`, `borrow`, `limitation`, `evidence`, `fit`, `compatibility`). No reader received another paper or an emerging synthesis. All three reads reached full text. Their validated conclusions and source-specific traps are retained in [standing comparator execution research](../prior-art/standing-comparator-execution-research.md).

The fetch inventory is useful for reproducibility and screening accountability only. arXiv status is not production validation, and no result authorizes inference about real people.
