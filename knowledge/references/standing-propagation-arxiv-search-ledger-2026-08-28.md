---
type: Research Ledger
title: Standing propagation arXiv search ledger, 2026-08-28
description: Reproducible category-wise search, widening, deduplication, metadata, and disposition accounting for standing-propagation selection.
tags:
  - prior-art
  - standing
  - propagation
  - arxiv
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: source_verified
---

# Standing propagation arXiv search ledger, 2026-08-28

This is the durable ledger for the Stage 11 NeuroArxiv brownfield search. It completely accounts for the bounded fetched inventory and the separately identified direct-source additions; it neither claims complete literature coverage nor provides empirical evidence that any method works for RataHQ.

## Search contract

- Client: `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py`.
- Source: arXiv export API; client user agent `Codex-NeuroArxiv/1.0`.
- Courtesy policy: categories were requested sequentially with at least three seconds between calls; the client allows one six-second retry on transient failures and one category-only widening when a category returns fewer than two records.
- Primary window: eight years. Older/foundational follow-ups use no age cutoff.
- Declared categories: `cs.SI`, `cs.CR`, `cs.GT`, `cs.IR`, `cs.LG`.
- Declared phrases: `trust propagation reputation systems`, `personalized PageRank trust`, `sybil-resistant reputation ranking`, `bounded influence reputation`, `flow-based trust networks`, and `collusion attack reputation systems`.
- Dedupe key: unversioned arXiv ID. The client retains the newest returned version metadata and unions categories.
- Replay note: the four commands were replayed once at 2026-08-28T01:01:30Z–01:02:26Z solely to materialize this durable ledger from the already completed in-memory run; arXiv states result sets change on the daily submission cycle. Both executions had no API errors.

## Exact commands and fetch accounting

### Screen 1

```text
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.SI --category cs.CR --category cs.GT --category cs.IR --category cs.LG --term 'trust propagation reputation systems' --term 'personalized PageRank trust' --term 'sybil-resistant reputation ranking' --term 'bounded influence reputation' --term 'flow-based trust networks' --term 'collusion attack reputation systems' --max-results 4 --since-years 8 --delay 3
```

- Started UTC: `2026-08-28T01:01:30.677Z`
- Ended UTC: `2026-08-28T01:01:59.449Z`
- Age window: 8 years
- Unique records after within-screen deduplication: 18
- Errors: none

| Category | Exact query | Widened | Widen query | Returned after age filter |
| --- | --- | --- | --- | ---: |
| `cs.SI` | `cat:cs.SI AND (all:"trust propagation reputation systems" OR all:"personalized PageRank trust" OR all:"sybil-resistant reputation ranking" OR all:"bounded influence reputation" OR all:"flow-based trust networks" OR all:"collusion attack reputation systems")` | `true` | `cat:cs.SI` | 4 |
| `cs.CR` | `cat:cs.CR AND (all:"trust propagation reputation systems" OR all:"personalized PageRank trust" OR all:"sybil-resistant reputation ranking" OR all:"bounded influence reputation" OR all:"flow-based trust networks" OR all:"collusion attack reputation systems")` | `true` | `cat:cs.CR` | 4 |
| `cs.GT` | `cat:cs.GT AND (all:"trust propagation reputation systems" OR all:"personalized PageRank trust" OR all:"sybil-resistant reputation ranking" OR all:"bounded influence reputation" OR all:"flow-based trust networks" OR all:"collusion attack reputation systems")` | `true` | `cat:cs.GT` | 4 |
| `cs.IR` | `cat:cs.IR AND (all:"trust propagation reputation systems" OR all:"personalized PageRank trust" OR all:"sybil-resistant reputation ranking" OR all:"bounded influence reputation" OR all:"flow-based trust networks" OR all:"collusion attack reputation systems")` | `true` | `cat:cs.IR` | 4 |
| `cs.LG` | `cat:cs.LG AND (all:"trust propagation reputation systems" OR all:"personalized PageRank trust" OR all:"sybil-resistant reputation ranking" OR all:"bounded influence reputation" OR all:"flow-based trust networks" OR all:"collusion attack reputation systems")` | `true` | `cat:cs.LG` | 4 |

### Screen 2

```text
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.SI --category cs.CR --category cs.GT --term 'EigenTrust' --term 'MeritRank' --term 'Solidago' --term 'trust transitivity' --term 'SybilRank' --term 'flow-based reputation' --max-results 8 --since-years 0 --delay 3 --no-widen
```

- Started UTC: `2026-08-28T01:01:59.449Z`
- Ended UTC: `2026-08-28T01:02:06.267Z`
- Age window: none
- Unique records after within-screen deduplication: 10
- Errors: none

| Category | Exact query | Widened | Widen query | Returned after age filter |
| --- | --- | --- | --- | ---: |
| `cs.SI` | `cat:cs.SI AND (all:EigenTrust OR all:MeritRank OR all:Solidago OR all:"trust transitivity" OR all:SybilRank OR all:"flow-based reputation")` | `false` | — | 3 |
| `cs.CR` | `cat:cs.CR AND (all:EigenTrust OR all:MeritRank OR all:Solidago OR all:"trust transitivity" OR all:SybilRank OR all:"flow-based reputation")` | `false` | — | 8 |
| `cs.GT` | `cat:cs.GT AND (all:EigenTrust OR all:MeritRank OR all:Solidago OR all:"trust transitivity" OR all:SybilRank OR all:"flow-based reputation")` | `false` | — | 1 |

### Screen 3

```text
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.SI --category cs.CR --category cs.GT --category cs.IR --category cs.LG --term 'MeritRank' --term 'flow-based reputation with uncertainty' --term 'excess reciprocity' --term 'SybilSCAR' --term 'reputation whitewashing' --max-results 4 --since-years 0 --delay 3 --no-widen
```

- Started UTC: `2026-08-28T01:02:06.267Z`
- Ended UTC: `2026-08-28T01:02:19.361Z`
- Age window: none
- Unique records after within-screen deduplication: 3
- Errors: none

| Category | Exact query | Widened | Widen query | Returned after age filter |
| --- | --- | --- | --- | ---: |
| `cs.SI` | `cat:cs.SI AND (all:MeritRank OR all:"flow-based reputation with uncertainty" OR all:"excess reciprocity" OR all:SybilSCAR OR all:"reputation whitewashing")` | `false` | — | 3 |
| `cs.CR` | `cat:cs.CR AND (all:MeritRank OR all:"flow-based reputation with uncertainty" OR all:"excess reciprocity" OR all:SybilSCAR OR all:"reputation whitewashing")` | `false` | — | 1 |
| `cs.GT` | `cat:cs.GT AND (all:MeritRank OR all:"flow-based reputation with uncertainty" OR all:"excess reciprocity" OR all:SybilSCAR OR all:"reputation whitewashing")` | `false` | — | 0 |
| `cs.IR` | `cat:cs.IR AND (all:MeritRank OR all:"flow-based reputation with uncertainty" OR all:"excess reciprocity" OR all:SybilSCAR OR all:"reputation whitewashing")` | `false` | — | 0 |
| `cs.LG` | `cat:cs.LG AND (all:MeritRank OR all:"flow-based reputation with uncertainty" OR all:"excess reciprocity" OR all:SybilSCAR OR all:"reputation whitewashing")` | `false` | — | 0 |

### Screen 4

```text
python3 /Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py --category cs.SI --category cs.GT --category cs.IR --term 'Bayesian reputation system' --term 'direct evidence reputation' --term 'beta reputation' --term 'reputation calibration' --max-results 4 --since-years 0 --delay 3 --no-widen
```

- Started UTC: `2026-08-28T01:02:19.361Z`
- Ended UTC: `2026-08-28T01:02:26.069Z`
- Age window: none
- Unique records after within-screen deduplication: 0
- Errors: none

| Category | Exact query | Widened | Widen query | Returned after age filter |
| --- | --- | --- | --- | ---: |
| `cs.SI` | `cat:cs.SI AND (all:"Bayesian reputation system" OR all:"direct evidence reputation" OR all:"beta reputation" OR all:"reputation calibration")` | `false` | — | 0 |
| `cs.GT` | `cat:cs.GT AND (all:"Bayesian reputation system" OR all:"direct evidence reputation" OR all:"beta reputation" OR all:"reputation calibration")` | `false` | — | 0 |
| `cs.IR` | `cat:cs.IR AND (all:"Bayesian reputation system" OR all:"direct evidence reputation" OR all:"beta reputation" OR all:"reputation calibration")` | `false` | — | 0 |

## Accounting summary

- Category hits: 20 + 12 + 4 + 0 = 36.
- Unique deterministic-client records after within- and cross-screen deduplication: 31.
- Screen 1 widened all five thin categories exactly once and produced 18 unique records; these arbitrary category-relevance fallbacks are retained rather than hidden.
- Screen 2 produced 10 unique records without widening; Screen 3 produced three; Screen 4 was a preserved zero-result direct/Bayesian/calibration screen.
- Every unique record below has exactly one disposition.

## Candidate records

### 2012.11400v2 — Unifying Homophily and Heterophily Network Transformation via Motifs

- Unversioned ID: `2012.11400`
- Screens: 1
- Authors: Yan Ge; Jun Ma; Li Zhang; Haiping Lu
- Published: `2020-12-21T15:03:18Z`
- Updated: `2020-12-27T15:36:46Z`
- Categories: `cs.LG`, `cs.SI`
- Abstract URL: https://arxiv.org/abs/2012.11400v2
- PDF URL: https://arxiv.org/pdf/2012.11400v2
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Higher-order proximity (HOP) is fundamental for most network embedding methods due to its significant effects on the quality of node embedding and performance on downstream network analysis tasks. Most existing HOP definitions are based on either homophily to place close and highly interconnected nodes tightly in embedding space or heterophily to place distant but structurally similar nodes together after embedding. In real-world networks, both can co-exist, and thus considering only one could limit the prediction performance and interpretability. However, there is no general and universal solution that takes both into consideration. In this paper, we propose such a simple yet powerful framework called homophily and heterophliy preserving network transformation (H2NT) to capture HOP that flexibly unifies homophily and heterophily. Specifically, H2NT utilises motif representations to transform a network into a new network with a hybrid assumption via micro-level and macro-level walk paths. H2NT can be used as an enhancer to be integrated with any existing network embedding methods without requiring any changes to latter methods. Because H2NT can sparsify networks with motif structures, it can also improve the computational efficiency of existing network embedding methods when integrated. We conduct experiments on node classification, structural role classification and motif prediction to show the superior prediction performance and computational efficiency over state-of-the-art methods. In particular, DeepWalk-based H2 NT achieves 24% improvement in terms of precision on motif prediction, while reducing 46% computational time compared to the original DeepWalk.

### 2012.10151v2 — Structural Balance and Interpersonal Appraisals Dynamics: Beyond All-to-All and Two-Faction Networks

- Unversioned ID: `2012.10151`
- Screens: 1
- Authors: Wenjun Mei; Ge Chen; Noah E. Friedkin; Florian Dörfler
- Published: `2020-12-18T10:28:15Z`
- Updated: `2020-12-23T14:54:47Z`
- Categories: `cs.DM`, `cs.SI`, `eess.SY`
- Abstract URL: https://arxiv.org/abs/2012.10151v2
- PDF URL: https://arxiv.org/pdf/2012.10151v2
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Structural balance theory describes stable configurations of topologies of signed interpersonal appraisal networks. Existing models explaining the convergence of appraisal networks to structural balance either diverge in finite time, or could get stuck in jammed states, or converge to only complete graphs. In this paper, we study the open problem how steady non-all-to-all structural balance emerges via local dynamics of interpersonal appraisals. We first compare two well-justified definitions of structural balance for general non-all-to-all graphs, i.e., the triad-wise structural balance and the two-faction structural balance, and thoroughly study their relations. Secondly, based on three widely adopted sociological mechanisms: the symmetry mechanism, the influence mechanism, and the homophily mechanism, we propose two simple models of gossip-like appraisal dynamics, the symmetry-influence-homophily (SIH) dynamics and the symmetry-influence-opinion-homophily (SIOH) dynamics. In these models, the appraisal network starting from any initial condition almost surely achieves non-all-to-all triad-wise and two-faction structural balance in finite time respectively. Moreover, the SIOH dynamics capture the co-evolution of interpersonal appraisals and individuals' opinions. Regarding the theoretical contributions, we show that the equilibrium set of the SIH (SIOH resp.) dynamics corresponds to the set of all the possible triad-wise (two-faction resp.) structural balance configurations of the appraisal networks. Moreover, we prove that, for any initial condition, the appraisal networks in the SIH (SIOH resp.) dynamics almost surely achieve triad-wise (two-faction resp.) structural balance in finite time. Numerical studies of the SIH dynamics also imply some insightful take-home messages on whether multilateral relations reduce or exacerbate conflicts.

### 2012.13296v1 — Characterizing the COVID-19 Transmission in South Korea Using the KCDC Patient Data

- Unversioned ID: `2012.13296`
- Screens: 1
- Authors: Anna Schmedding; Lishan Yang; Riccardo Pinciroli; Evgenia Smirni
- Published: `2020-12-24T15:36:13Z`
- Updated: `2020-12-24T15:36:13Z`
- Categories: `cs.SI`, `physics.soc-ph`, `q-bio.PE`
- Abstract URL: https://arxiv.org/abs/2012.13296v1
- PDF URL: https://arxiv.org/pdf/2012.13296v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): As the COVID-19 outbreak evolves around the world, the World Health Organization (WHO) and its Member States have been heavily relying on staying at home and lock down measures to control the spread of the virus. In the last months, various signs showed that the COVID-19 curve was flattening, but even the partial lifting of some containment measures (e.g., school closures and telecommuting) appear to favor a second wave of the disease. The accurate evaluation of possible countermeasures and their well-timed revocation are therefore crucial to avoid future waves or reduce their duration. In this paper, we analyze patient and route data of infected patients from January 20, 2020, to May 31, 2020, collected by the Korean Center for Disease Control & Prevention (KCDC). This data analysis helps us to characterize patient mobility patterns and then use this characterization to parameterize simulations to evaluate different what-if scenarios. Although this is not a definitive model of how COVID-19 spreads in a population, its usefulness and flexibility are illustrated using real-world data for exploring virus spread under a variety of circumstances.

### 2012.11004v1 — Fake news agenda in the era of COVID-19: Identifying trends through fact-checking content

- Unversioned ID: `2012.11004`
- Screens: 1
- Authors: Wilson Ceron; Mathias-Felipe de-Lima-Santos; Marcos G. Quiles
- Published: `2020-12-20T19:35:25Z`
- Updated: `2020-12-20T19:35:25Z`
- Categories: `cs.CY`, `cs.SI`
- Abstract URL: https://arxiv.org/abs/2012.11004v1
- PDF URL: https://arxiv.org/pdf/2012.11004v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): The rise of social media has ignited an unprecedented circulation of false information in our society. It is even more evident in times of crises, such as the COVID-19 pandemic. Fact-checking efforts have expanded greatly and have been touted as among the most promising solutions to fake news, especially in times like these. Several studies have reported the development of fact-checking organizations in Western societies, albeit little attention has been given to the Global South. Here, to fill this gap, we introduce a novel Markov-inspired computational method for identifying topics in tweets. In contrast to other topic modeling approaches, our method clusters topics and their current evolution in a predefined time window. Through these, we collected data from Twitter accounts of two Brazilian fact-checking outlets and presented the topics debunked by these initiatives in fortnights throughout the pandemic. By comparing these organizations, we could identify similarities and differences in what was shared by them. Our method resulted in an important technique to cluster topics in a wide range of scenarios, including an infodemic -- a period overabundance of the same information. In particular, the data clearly revealed a complex intertwining between politics and the health crisis during this period. We conclude by proposing a generic model which, in our opinion, is suitable for topic modeling and an agenda for future research.

### 2012.11541v1 — Privacy Interpretation of Behavioural-based Anomaly Detection Approaches

- Unversioned ID: `2012.11541`
- Screens: 1
- Authors: Muhammad Imran Khan; Simon Foley; Barry O'Sullivan
- Published: `2020-12-21T18:21:09Z`
- Updated: `2020-12-21T18:21:09Z`
- Categories: `cs.CR`
- Abstract URL: https://arxiv.org/abs/2012.11541v1
- PDF URL: https://arxiv.org/pdf/2012.11541v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): This paper proposes the notion of 'Privacy-Anomaly Detection' and considers the question of whether behavioural-based anomaly detection approaches can have a privacy semantic interpretation and whether the detected anomalies can be related to the conventional (formal) definitions of privacy semantics such as k-anonymity. The idea is to learn the user's past querying behaviour in terms of privacy and then identifying deviations from past behaviour in order to detect privacy violations. Privacy attacks, violations of formal privacy definition, based on a sequence of SQL queries (query correlations) are also considered in the paper and it is shown that interactive querying settings are vulnerable to privacy attacks based on query sequences. Investigation on whether these types of privacy attacks can potentially manifest themselves as anomalies, specifically as privacy-anomalies was carried out. It is shown that in this paper that behavioural-based anomaly detection approaches have the potential to detect privacy attacks based on query sequences (violation of formal privacy definition) as privacy-anomalies.

### 2012.11325v1 — Detecting Botnet Attacks in IoT Environments: An Optimized Machine Learning Approach

- Unversioned ID: `2012.11325`
- Screens: 1
- Authors: MohammadNoor Injadat; Abdallah Moubayed; Abdallah Shami
- Published: `2020-12-16T16:39:55Z`
- Updated: `2020-12-16T16:39:55Z`
- Categories: `cs.CR`, `cs.LG`, `cs.NI`
- Abstract URL: https://arxiv.org/abs/2012.11325v1
- PDF URL: https://arxiv.org/pdf/2012.11325v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): The increased reliance on the Internet and the corresponding surge in connectivity demand has led to a significant growth in Internet-of-Things (IoT) devices. The continued deployment of IoT devices has in turn led to an increase in network attacks due to the larger number of potential attack surfaces as illustrated by the recent reports that IoT malware attacks increased by 215.7% from 10.3 million in 2017 to 32.7 million in 2018. This illustrates the increased vulnerability and susceptibility of IoT devices and networks. Therefore, there is a need for proper effective and efficient attack detection and mitigation techniques in such environments. Machine learning (ML) has emerged as one potential solution due to the abundance of data generated and available for IoT devices and networks. Hence, they have significant potential to be adopted for intrusion detection for IoT environments. To that end, this paper proposes an optimized ML-based framework consisting of a combination of Bayesian optimization Gaussian Process (BO-GP) algorithm and decision tree (DT) classification model to detect attacks on IoT devices in an effective and efficient manner. The performance of the proposed framework is evaluated using the Bot-IoT-2018 dataset. Experimental results show that the proposed optimized framework has a high detection accuracy, precision, recall, and F-score, highlighting its effectiveness and robustness for the detection of botnet attacks in IoT environments.

### 2012.11375v1 — Effectiveness of SCADA System Security Used Within Critical Infrastructure

- Unversioned ID: `2012.11375`
- Screens: 1
- Authors: Joshua Taylor
- Published: `2020-12-18T00:31:01Z`
- Updated: `2020-12-18T00:31:01Z`
- Categories: `cs.CR`
- Abstract URL: https://arxiv.org/abs/2012.11375v1
- PDF URL: https://arxiv.org/pdf/2012.11375v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Since the 1960s Supervisory Control and Data Acquisition (SCADA) systems have been used within industry. Referred to as critical infrastructure (CI), key installations such as power stations, water treatment and energy grids are controlled using SCADA. Existing literature reveals inherent security risks to CI and suggests this stems from the rise of interconnected networks, leading to the hypothesis that the rise of interconnectivity between corporate networks and SCADA system networks pose security risks to CI. The results from studies into previous global attacks involving SCADA and CI, with focus on two highly serious incidents in Iran and Ukraine, reveal that although interconnectivity is a major factor, isolated CIs are still highly vulnerable to attack due to risks within the SCADA controllers and protocols.

### 2012.10049v1 — Privacy Enhanced DigiLocker using Ciphertext-Policy Attribute-Based Encryption

- Unversioned ID: `2012.10049`
- Screens: 1
- Authors: Puneet Bakshi; Sukumar Nandi
- Published: `2020-12-18T04:34:42Z`
- Updated: `2020-12-18T04:34:42Z`
- Categories: `cs.CR`
- Abstract URL: https://arxiv.org/abs/2012.10049v1
- PDF URL: https://arxiv.org/pdf/2012.10049v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Recently, Government of India has taken several initiatives to make India digitally strong such as to provide each resident a unique digital identity, referred to as Aadhaar, and to provide several online e-Governance services based on Aadhaar such as DigiLocker. DigiLocker is an online service which provides a shareable private storage space on public cloud to its subscribers. Although DigiLocker ensures traditional security such as data integrity and secure data access, privacy of e-documents are yet to addressed. Ciphertext-Policy Attribute-Based Encryption (CP-ABE) can improve data privacy but the right implementation of it has always been a challenge. This paper presents a scheme to implement privacy enhanced DigiLocker using CP-ABE.

### 1905.03028v2 — Deep Landscape Forecasting for Real-time Bidding Advertising

- Unversioned ID: `1905.03028`
- Screens: 1
- Authors: Kan Ren; Jiarui Qin; Lei Zheng; Zhengyu Yang; Weinan Zhang; Yong Yu
- Published: `2019-05-07T15:22:02Z`
- Updated: `2019-05-12T16:27:14Z`
- Categories: `cs.GT`, `cs.IR`, `cs.LG`
- Abstract URL: https://arxiv.org/abs/1905.03028v2
- PDF URL: https://arxiv.org/pdf/1905.03028v2
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): The emergence of real-time auction in online advertising has drawn huge attention of modeling the market competition, i.e., bid landscape forecasting. The problem is formulated as to forecast the probability distribution of market price for each ad auction. With the consideration of the censorship issue which is caused by the second-price auction mechanism, many researchers have devoted their efforts on bid landscape forecasting by incorporating survival analysis from medical research field. However, most existing solutions mainly focus on either counting-based statistics of the segmented sample clusters, or learning a parameterized model based on some heuristic assumptions of distribution forms. Moreover, they neither consider the sequential patterns of the feature over the price space. In order to capture more sophisticated yet flexible patterns at fine-grained level of the data, we propose a Deep Landscape Forecasting (DLF) model which combines deep learning for probability distribution forecasting and survival analysis for censorship handling. Specifically, we utilize a recurrent neural network to flexibly model the conditional winning probability w.r.t. each bid price. Then we conduct the bid landscape forecasting through probability chain rule with strict mathematical derivations. And, in an end-to-end manner, we optimize the model by minimizing two negative likelihood losses with comprehensive motivations. Without any specific assumption for the distribution form of bid landscape, our model shows great advantages over previous works on fitting various sophisticated market price distributions. In the experiments over two large-scale real-world datasets, our model significantly outperforms the state-of-the-art solutions under various metrics.

### 1905.02576v1 — Regression Equilibrium

- Unversioned ID: `1905.02576`
- Screens: 1
- Authors: Omer Ben-Porat; Moshe Tennenholtz
- Published: `2019-05-04T13:00:42Z`
- Updated: `2019-05-04T13:00:42Z`
- Categories: `cs.GT`, `cs.LG`
- Abstract URL: https://arxiv.org/abs/1905.02576v1
- PDF URL: https://arxiv.org/pdf/1905.02576v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Prediction is a well-studied machine learning task, and prediction algorithms are core ingredients in online products and services. Despite their centrality in the competition between online companies who offer prediction-based products, the \textit{strategic} use of prediction algorithms remains unexplored. The goal of this paper is to examine strategic use of prediction algorithms. We introduce a novel game-theoretic setting that is based on the PAC learning framework, where each player (aka a prediction algorithm aimed at competition) seeks to maximize the sum of points for which it produces an accurate prediction and the others do not. We show that algorithms aiming at generalization may wittingly mispredict some points to perform better than others on expectation. We analyze the empirical game, i.e., the game induced on a given sample, prove that it always possesses a pure Nash equilibrium, and show that every better-response learning process converges. Moreover, our learning-theoretic analysis suggests that players can, with high probability, learn an approximate pure Nash equilibrium for the whole population using a small number of samples.

### 2006.00581v1 — Shared value economics: an axiomatic approach

- Unversioned ID: `2006.00581`
- Screens: 1
- Authors: Francisco Salas-Molina; Juan Antonio Rodríguez Aguilar; Filippo Bistaffa
- Published: `2020-05-31T18:25:31Z`
- Updated: `2020-05-31T18:25:31Z`
- Categories: `cs.GT`, `econ.TH`
- Abstract URL: https://arxiv.org/abs/2006.00581v1
- PDF URL: https://arxiv.org/pdf/2006.00581v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): The concept of shared value was introduced by Porter and Kramer as a new conception of capitalism. Shared value describes the strategy of organizations that simultaneously enhance their competitiveness and the social conditions of related stakeholders such as employees, suppliers and the natural environment. The idea has generated strong interest, but also some controversy due to a lack of a precise definition, measurement techniques and difficulties to connect theory to practice. We overcome these drawbacks by proposing an economic framework based on three key aspects: coalition formation, sustainability and consistency, meaning that conclusions can be tested by means of logical deductions and empirical applications. The presence of multiple agents to create shared value and the optimization of both social and economic criteria in decision making represent the core of our quantitative definition of shared value. We also show how economic models can be characterized as shared value models by means of logical deductions. Summarizing, our proposal builds on the foundations of shared value to improve its understanding and to facilitate the suggestion of economic hypotheses, hence accommodating the concept of shared value within modern economic theory.

### 2006.04280v1 — On forward invariance in Lyapunov stability theorem for local stability

- Unversioned ID: `2006.04280`
- Screens: 1
- Authors: Dai Zusai
- Published: `2020-06-07T22:08:33Z`
- Updated: `2020-06-07T22:08:33Z`
- Categories: `cs.GT`, `econ.TH`, `eess.SY`, `math.DS`, `math.OC`
- Abstract URL: https://arxiv.org/abs/2006.04280v1
- PDF URL: https://arxiv.org/pdf/2006.04280v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Forward invariance of a basin of attraction is often overlooked when using a Lyapunov stability theorem to prove local stability; even if the Lyapunov function decreases monotonically in a neighborhood of an equilibrium, the dynamic may escape from this neighborhood. In this note, we fix this gap by finding a smaller neighborhood that is forward invariant. This helps us to prove local stability more naturally without tracking each solution path. Similarly, we prove a transitivity theorem about basins of attractions without requiring forward invariance. Keywords: Lyapunov function, local stability, forward invariance, evolutionary dynamics.

### 2012.11327v1 — Collaborative residual learners for automatic icd10 prediction using prescribed medications

- Unversioned ID: `2012.11327`
- Screens: 1
- Authors: Yassien Shaalan; Alexander Dokumentov; Piyapong Khumrin; Krit Khwanngern; Anawat Wisetborisu; Thanakom Hatsadeang; Nattapat Karaket; Witthawin Achariyaviriya; Sansanee Auephanwiriyakul; Nipon Theera-Umpon; Terence Siganakis
- Published: `2020-12-16T07:07:27Z`
- Updated: `2020-12-16T07:07:27Z`
- Categories: `cs.IR`, `cs.LG`
- Abstract URL: https://arxiv.org/abs/2012.11327v1
- PDF URL: https://arxiv.org/pdf/2012.11327v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Clinical coding is an administrative process that involves the translation of diagnostic data from episodes of care into a standard code format such as ICD10. It has many critical applications such as billing and aetiology research. The automation of clinical coding is very challenging due to data sparsity, low interoperability of digital health systems, complexity of real-life diagnosis coupled with the huge size of ICD10 code space. Related work suffer from low applicability due to reliance on many data sources, inefficient modelling and less generalizable solutions. We propose a novel collaborative residual learning based model to automatically predict ICD10 codes employing only prescriptions data. Extensive experiments were performed on two real-world clinical datasets (outpatient & inpatient) from Maharaj Nakorn Chiang Mai Hospital with real case-mix distributions. We obtain multi-label classification accuracy of 0.71 and 0.57 of average precision, 0.57 and 0.38 of F1-score and 0.73 and 0.44 of accuracy in predicting principal diagnosis for inpatient and outpatient datasets respectively.

### 2012.11333v1 — Ensemble model for pre-discharge icd10 coding prediction

- Unversioned ID: `2012.11333`
- Screens: 1
- Authors: Yassien Shaalan; Alexander Dokumentov; Piyapong Khumrin; Krit Khwanngern; Anawat Wisetborisu; Thanakom Hatsadeang; Nattapat Karaket; Witthawin Achariyaviriya; Sansanee Auephanwiriyakul; Nipon Theera-Umpon; Terence Siganakis
- Published: `2020-12-16T07:02:56Z`
- Updated: `2020-12-16T07:02:56Z`
- Categories: `cs.IR`, `cs.LG`
- Abstract URL: https://arxiv.org/abs/2012.11333v1
- PDF URL: https://arxiv.org/pdf/2012.11333v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): The translation of medical diagnosis to clinical coding has wide range of applications in billing, aetiology analysis, and auditing. Currently, coding is a manual effort while the automation of such task is not straight forward. Among the challenges are the messy and noisy clinical records, case complexities, along with the huge ICD10 code space. Previous work mainly relied on discharge notes for prediction and was applied to a very limited data scale. We propose an ensemble model incorporating multiple clinical data sources for accurate code predictions. We further propose an assessment mechanism to provide confidence rates in predicted outcomes. Extensive experiments were performed on two new real-world clinical datasets (inpatient & outpatient) with unaltered case-mix distributions from Maharaj Nakorn Chiang Mai Hospital. We obtain multi-label classification accuracies of 0.73 and 0.58 for average precision, 0.56 and 0.35 for F1-scores and 0.71 and 0.4 accuracy in predicting principal diagnosis for inpatient and outpatient datasets respectively.

### 2012.10226v1 — Should I visit this place? Inclusion and Exclusion Phrase Mining from Reviews

- Unversioned ID: `2012.10226`
- Screens: 1
- Authors: Omkar Gurjar; Manish Gupta
- Published: `2020-12-18T13:43:13Z`
- Updated: `2020-12-18T13:43:13Z`
- Categories: `cs.CL`, `cs.IR`
- Abstract URL: https://arxiv.org/abs/2012.10226v1
- PDF URL: https://arxiv.org/pdf/2012.10226v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Although several automatic itinerary generation services have made travel planning easy, often times travellers find themselves in unique situations where they cannot make the best out of their trip. Visitors differ in terms of many factors such as suffering from a disability, being of a particular dietary preference, travelling with a toddler, etc. While most tourist spots are universal, others may not be inclusive for all. In this paper, we focus on the problem of mining inclusion and exclusion phrases associated with 11 such factors, from reviews related to a tourist spot. While existing work on tourism data mining mainly focuses on structured extraction of trip related information, personalized sentiment analysis, and automatic itinerary generation, to the best of our knowledge this is the first work on inclusion/exclusion phrase mining from tourism reviews. Using a dataset of 2000 reviews related to 1000 tourist spots, our broad level classifier provides a binary overlap F1 of $\sim$80 and $\sim$82 to classify a phrase as inclusion or exclusion respectively. Further, our inclusion/exclusion classifier provides an F1 of $\sim$98 and $\sim$97 for 11-class inclusion and exclusion classification respectively. We believe that our work can significantly improve the quality of an automatic itinerary generation service.

### 2012.11876v1 — Intelligent Vector-based Customer Segmentation in the Banking Industry

- Unversioned ID: `2012.11876`
- Screens: 1
- Authors: Salman Mousaeirad
- Published: `2020-12-22T08:27:42Z`
- Updated: `2020-12-22T08:27:42Z`
- Categories: `cs.IR`
- Abstract URL: https://arxiv.org/abs/2012.11876v1
- PDF URL: https://arxiv.org/pdf/2012.11876v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Customer Segmentation is the process of dividing customers into groups based on common characteristics. An intelligent Customer Segmentation will not only enable an organization to effectively allocate marketing resources (e.g., Recommender Systems in the Banking sector) but also it will enable identifying the customer cohorts that are most likely to benefit from a specific policy (e.g., to discover diverse patient groups in the Health sector). While there has been a significant improvement in approaches to Customer Segmentation, the main challenge remains to be the understanding of the reasons behind the segmentation need. This task is challenging as it is subjective and depends on the goal of segmentation as well as the analyst's perspective. To address this challenge, in this paper, we present an intelligent vector-based customer segmentation approach. The proposed approach will leverage feature engineering to enable analysts to identify important features (from a pool of features such as demographics, geography, psychographics, behavioral, and more) and feed them into a neural embedding framework named Customer2Vec. The Customer2Vec combines the neural network classification and clustering methods as supervised and unsupervised learning techniques to embed the customer vector. We adopt a typical scenario in the Banking Sector to highlight how Customer2Vec significantly improves the quality of the segmentation and detecting customer similarities.

### 2012.11510v1 — Design Rule Checking with a CNN Based Feature Extractor

- Unversioned ID: `2012.11510`
- Screens: 1
- Authors: Luis Francisco; Tanmay Lagare; Arpit Jain; Somal Chaudhary; Madhura Kulkarni; Divya Sardana; W. Rhett Davis; Paul Franzon
- Published: `2020-12-21T17:26:31Z`
- Updated: `2020-12-21T17:26:31Z`
- Categories: `cs.LG`
- Abstract URL: https://arxiv.org/abs/2012.11510v1
- PDF URL: https://arxiv.org/pdf/2012.11510v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Design rule checking (DRC) is getting increasingly complex in advanced nodes technologies. It would be highly desirable to have a fast interactive DRC engine that could be used during layout. In this work, we establish the proof of feasibility for such an engine. The proposed model consists of a convolutional neural network (CNN) trained to detect DRC violations. The model was trained with artificial data that was derived from a set of $50$ SRAM designs. The focus in this demonstration was metal 1 rules. Using this solution, we can detect multiple DRC violations 32x faster than Boolean checkers with an accuracy of up to 92. The proposed solution can be easily expanded to a complete rule set.

### 2012.11638v1 — Unsupervised in-distribution anomaly detection of new physics through conditional density estimation

- Unversioned ID: `2012.11638`
- Screens: 1
- Authors: George Stein; Uros Seljak; Biwei Dai
- Published: `2020-12-21T19:05:22Z`
- Updated: `2020-12-21T19:05:22Z`
- Categories: `cs.LG`, `hep-ex`, `physics.data-an`
- Abstract URL: https://arxiv.org/abs/2012.11638v1
- PDF URL: https://arxiv.org/pdf/2012.11638v1
- Disposition: **rejected after screening — thin-category widening returned an unrelated mechanism; retained for bounded fetched-inventory accounting**.
- Abstract (verbatim API metadata): Anomaly detection is a key application of machine learning, but is generally focused on the detection of outlying samples in the low probability density regions of data. Here we instead present and motivate a method for unsupervised in-distribution anomaly detection using a conditional density estimator, designed to find unique, yet completely unknown, sets of samples residing in high probability density regions. We apply this method towards the detection of new physics in simulated Large Hadron Collider (LHC) particle collisions as part of the 2020 LHC Olympics blind challenge, and show how we detected a new particle appearing in only 0.08% of 1 million collision events. The results we present are our original blind submission to the 2020 LHC Olympics, where it achieved the state-of-the-art performance.

### 1012.1358v3 — Trust transitivity in social networks

- Unversioned ID: `1012.1358`
- Screens: 2
- Authors: Oliver Richters; Tiago P. Peixoto
- Published: `2010-12-06T22:25:27Z`
- Updated: `2010-12-10T19:20:36Z`
- Categories: `cond-mat.stat-mech`, `cs.SI`, `physics.soc-ph`
- Abstract URL: https://arxiv.org/abs/1012.1358v3
- PDF URL: https://arxiv.org/pdf/1012.1358v3
- Disposition: **finalist — isolated abstract read; path-transitivity/anchor-distribution evidence**.
- Abstract (verbatim API metadata): Non-centralized recommendation-based decision making is a central feature of several social and technological processes, such as market dynamics, peer-to-peer file-sharing and the web of trust of digital certification. We investigate the properties of trust propagation on networks, based on a simple metric of trust transitivity. We investigate analytically the percolation properties of trust transitivity in random networks with arbitrary degree distribution, and compare with numerical realizations. We find that the existence of a non-zero fraction of absolute trust (i.e. entirely confident trust) is a requirement for the viability of global trust propagation in large systems: The average pair-wise trust is marked by a discontinuous transition at a specific fraction of absolute trust, below which it vanishes. Furthermore, we perform an extensive analysis of the Pretty Good Privacy (PGP) web of trust, in view of the concepts introduced. We compare different scenarios of trust distribution: community- and authority-centered. We find that these scenarios lead to sharply different patterns of trust propagation, due to the segregation of authority hubs and densely-connected communities. While the authority-centered scenario is more efficient, and leads to higher average trust values, it favours weakly-connected "fringe" nodes, which are directly trusted by authorities. The community-centered scheme, on the other hand, favours nodes with intermediate degrees, in detriment of the authorities and its "fringe" peers.

### 2211.01179v3 — Solidago: A Modular Collaborative Scoring Pipeline

- Unversioned ID: `2211.01179`
- Screens: 2
- Authors: Lê Nguyên Hoang; Romain Beylerian; Bérangère Colbois; Julien Fageot; Louis Faucon; Aidan Jungo; Alain Le Noac'h; Adrien Matissart; Oscar Villemaud
- Published: `2022-10-30T09:27:16Z`
- Updated: `2024-09-25T20:19:42Z`
- Categories: `cs.CR`, `cs.GT`, `cs.SI`
- Abstract URL: https://arxiv.org/abs/2211.01179v3
- PDF URL: https://arxiv.org/pdf/2211.01179v3
- Disposition: **finalist — isolated full-text read; modular LipschiTrust and bounded-influence evidence**.
- Abstract (verbatim API metadata): This paper presents Solidago, an end-to-end modular pipeline to allow any community of users to collaboratively score any number of entities. Solidago proposes a six-module decomposition. First, it uses pretrust and peer-to-peer vouches to assign trust scores to users. Second, based on participation, trust scores are turned into voting rights per user per entity. Third, for each user, a preference model is learned from the user's evaluation data. Fourth, users' models are put on a similar scale. Fifth, these models are securely aggregated. Sixth, models are post-processed to yield human-readable global scores. We also propose default implementations of the six modules, including a novel trust propagation algorithm, and adaptations of state-of-the-art scaling and aggregation solutions. Our pipeline has been successfully deployed on the open-source platform tournesol.app. We thereby lay an appealing foundation for the collaborative, effective, scalable, fair, interpretable and secure scoring of any set of entities.

### 1203.1820v1 — Flow-based reputation: more than just ranking

- Unversioned ID: `1203.1820`
- Screens: 2
- Authors: Antonino Simone; Boris Skoric; Nicola Zannone
- Published: `2012-01-25T15:38:26Z`
- Updated: `2012-01-25T15:38:26Z`
- Categories: `cs.CY`, `cs.SI`, `physics.soc-ph`
- Abstract URL: https://arxiv.org/abs/1203.1820v1
- PDF URL: https://arxiv.org/pdf/1203.1820v1
- Disposition: **screened runner-up — flow metric is relevant, but abstract-only absolute scalar reputation is less compatible than uncertainty-preserving evidence flow**.
- Abstract (verbatim API metadata): The last years have seen a growing interest in collaborative systems like electronic marketplaces and P2P file sharing systems where people are intended to interact with other people. Those systems, however, are subject to security and operational risks because of their open and distributed nature. Reputation systems provide a mechanism to reduce such risks by building trust relationships among entities and identifying malicious entities. A popular reputation model is the so called flow-based model. Most existing reputation systems based on such a model provide only a ranking, without absolute reputation values; this makes it difficult to determine whether entities are actually trustworthy or untrustworthy. In addition, those systems ignore a significant part of the available information; as a consequence, reputation values may not be accurate. In this paper, we present a flow-based reputation metric that gives absolute values instead of merely a ranking. Our metric makes use of all the available information. We study, both analytically and numerically, the properties of the proposed metric and the effect of attacks on reputation values.

### 2408.16885v1 — A Prototype Model of Zero-Trust Architecture Blockchain with EigenTrust-Based Practical Byzantine Fault Tolerance Protocol to Manage Decentralized Clinical Trials

- Unversioned ID: `2408.16885`
- Screens: 2
- Authors: Ashok Kumar Peepliwall; Hari Mohan Pandey; Surya Prakash; Anand A Mahajan; Sudhinder Singh Chowhan; Vinesh Kumar; Rahul Sharma
- Published: `2024-08-29T20:18:00Z`
- Updated: `2024-08-29T20:18:00Z`
- Categories: `cs.CR`, `cs.ET`, `cs.IR`
- Abstract URL: https://arxiv.org/abs/2408.16885v1
- PDF URL: https://arxiv.org/pdf/2408.16885v1
- Disposition: **rejected — blockchain/zero-trust access or consensus setting does not answer contextual human standing**.
- Abstract (verbatim API metadata): The COVID-19 pandemic necessitated the emergence of decentralized Clinical Trials (DCTs) due to patient retention, accelerate trials, improve data accessibility, enable virtual care, and facilitate seamless communication through integrated systems. However, integrating systems in DCTs exposes clinical data to potential security threats, making them susceptible to theft at any stage, a high risk of protocol deviations, and monitoring issues. To mitigate these challenges, blockchain technology serves as a secure framework, acting as a decentralized ledger, creating an immutable environment by establishing a zero-trust architecture, where data are deemed untrusted until verified. In combination with Internet of Things (IoT)-enabled wearable devices, blockchain secures the transfer of clinical trial data on private blockchains during DCT automation and operations. This paper proposes a prototype model of the Zero-Trust Architecture Blockchain (z-TAB) to integrate patient-generated clinical trial data during DCT operation management. The EigenTrust-based Practical Byzantine Fault Tolerance (T-PBFT) algorithm has been incorporated as a consensus protocol, leveraging Hyperledger Fabric. Furthermore, the Internet of Things (IoT) has been integrated to streamline data processing among stakeholders within the blockchain platforms. Rigorous evaluation has been done to evaluate the quality of the system.

### 2303.13919v1 — Applicability of Trust Management Algorithm in C2C services

- Unversioned ID: `2303.13919`
- Screens: 2
- Authors: Ryohei Suzuki; Iifan Tyou; Shigenori Ohashi; Kazutoshi Sasahara
- Published: `2023-03-24T11:13:47Z`
- Updated: `2023-03-24T11:13:47Z`
- Categories: `cs.CR`, `cs.CY`
- Abstract URL: https://arxiv.org/abs/2303.13919v1
- PDF URL: https://arxiv.org/pdf/2303.13919v1
- Disposition: **finalist — isolated abstract read; EigenTrust transfer and advanced-fraud oscillation evidence**.
- Abstract (verbatim API metadata): The emergence of Consumer-to-Consumer (C2C) platforms has allowed consumers to buy and sell goods directly, but it has also created problems, such as commodity fraud and fake reviews. Trust Management Algorithms (TMAs) are expected to be a countermeasure to detect fraudulent users. However, it is unknown whether TMAs are as effective as reported as they are designed for Peer-to-Peer (P2P) communications between devices on a network. Here we examine the applicability of `EigenTrust', a representative TMA, for the use case of C2C services using an agent-based model. First, we defined the transaction process in C2C services, assumed six types of fraudulent transactions, and then analysed the dynamics of EigenTrust in C2C systems through simulations. We found that EigenTrust could correctly estimate low trust scores for two types of simple frauds. Furthermore, we found the oscillation of trust scores for two types of advanced frauds, which previous research did not address. This suggests that by detecting such oscillations, EigenTrust may be able to detect some (but not all) advanced frauds. Our study helps increase the trustworthiness of transactions in C2C services and provides insights into further technological development for consumer services.

### 1704.02426v1 — Towards Attack-Tolerant Networks: Concurrent Multipath Routing and the Butterfly Network

- Unversioned ID: `1704.02426`
- Screens: 2
- Authors: Edward L. Platt; Daniel M. Romero
- Published: `2017-04-08T02:34:16Z`
- Updated: `2017-04-08T02:34:16Z`
- Categories: `cs.CR`, `cs.NI`
- Abstract URL: https://arxiv.org/abs/1704.02426v1
- PDF URL: https://arxiv.org/pdf/1704.02426v1
- Disposition: **rejected — attack-tolerant routing topology, not reputation derivation**.
- Abstract (verbatim API metadata): Targeted attacks against network infrastructure are notoriously difficult to guard against. In the case of communication networks, such attacks can leave users vulnerable to censorship and surveillance, even when cryptography is used. Much of the existing work on network fault-tolerance focuses on random faults and does not apply to adversarial faults (attacks). Centralized networks have single points of failure by definition, leading to a growing popularity in decentralized architectures and protocols for greater fault-tolerance. However, centralized network structure can arise even when protocols are decentralized. Despite their decentralized protocols, the Internet and World-Wide Web have been shown both theoretically and historically to be highly susceptible to attack, in part due to emergent structural centralization. When single points of failure exist, they are potentially vulnerable to non-technological (i.e., coercive) attacks, suggesting the importance of a structural approach to attack-tolerance. We show how the assumption of partial trust transitivity, while more realistic than the assumption underlying webs of trust, can be used to quantify the effective redundancy of a network as a function of trust transitivity. We also prove that the effective redundancy of the wrap-around butterfly topology increases exponentially with trust transitivity and describe a novel concurrent multipath routing algorithm for constructing paths to utilize that redundancy. When portions of network structure can be dictated our results can be used to create scalable, attack-tolerant infrastructures. More generally, our results provide a theoretical formalism for evaluating the effects of network structure on adversarial fault-tolerance.

### 2011.10017v1 — TrustSense: An energy efficient trust scheme for clustered wireless sensor networks

- Unversioned ID: `2011.10017`
- Screens: 2
- Authors: Adedayo Odesile; Brent Lagesse
- Published: `2020-11-19T18:34:31Z`
- Updated: `2020-11-19T18:34:31Z`
- Categories: `cs.CR`, `cs.NI`
- Abstract URL: https://arxiv.org/abs/2011.10017v1
- PDF URL: https://arxiv.org/pdf/2011.10017v1
- Disposition: **rejected — clustered sensor-network security and energy objective mismatch**.
- Abstract (verbatim API metadata): Designing security systems for wireless sensor networks presents a challenge due to their relatively low computational resources. This has rendered many traditional defense mechanisms based on cryptography infeasible for deployment on such networks. Reputation and anomaly detection systems have been implemented as viable alternatives, but existing implementations still struggle with providing efficient security without a significant impact on energy consumption. To address this trade-off between resource consumption and resiliency, we designed TrustSense, a reputation management protocol for clustered WSNs. It is a semi-centralized family of algorithms that combine periodic trust updates, spatial correlation, and packet sequence validation at the cluster-heads' hierarchy to relieve the sensor nodes of unnecessary opinion queries and trust evaluation computation. We compared the efficiency of TrustSense with legacy reputation systems such as EigenTrust and the results of simulations show a significant improvement in reliability and energy usage while maintaining an acceptable path length with varying numbers of malicious nodes. We believe the approach of combining different techniques from various classes of intrusion detection systems unlocks several possibilities of achieving better results by more complex and versatile composition of these techniques.

### 2512.12568v1 — Intelligent Adaptive Federated Byzantine Agreement for Robust Blockchain Consensus

- Unversioned ID: `2512.12568`
- Screens: 2
- Authors: Erdhi Widyarto Nugroho; R. Rizal Isnanto; Luhur Bayuaji
- Published: `2025-12-14T06:25:52Z`
- Updated: `2025-12-14T06:25:52Z`
- Categories: `cs.CR`
- Abstract URL: https://arxiv.org/abs/2512.12568v1
- PDF URL: https://arxiv.org/pdf/2512.12568v1
- Disposition: **rejected — blockchain/zero-trust access or consensus setting does not answer contextual human standing**.
- Abstract (verbatim API metadata): The Federated Byzantine Agreement (FBA) achieves rapid consensus by relying on overlapping quorum slices. But this architecture leads to a high dependence on the availability of validators when about one fourth of validators go down, the classical FBA can lose liveness or fail to reach agreement. We thus come up with an Adaptive FBA architecture that can reconfigure quorum slices intelligently based on real time validator reputation to overcome this drawback. Our model includes trust scores computed from EigenTrust and a sliding window behavioral assessment to determine the reliability of validators. We have built the intelligent adaptive FBA model and conducted tests in a Stellar based setting. Results of real life experiments reveal that the system is stable enough to keep consensus when more than half of the validators (up to 62 percent) are disconnected, which is a great extension of the failure threshold of a classical FBA. A fallback mode allows the network to be functional with as few as three validators, thus showing a significant robustness enhancement. Besides, a comparative study with the existing consensus protocols shows that Adaptive FBA can be an excellent choice for the next generation of blockchain systems, especially for constructing a resilient blockchain infrastructure.

### 2203.09325v1 — Application of Data Collected by Endpoint Detection and Response Systems for Implementation of a Network Security System based on Zero Trust Principles and the EigenTrust Algorithm

- Unversioned ID: `2203.09325`
- Screens: 2
- Authors: Nitesh Kumar; Gaurav S. Kasbekar; D. Manjunath
- Published: `2022-03-17T13:53:37Z`
- Updated: `2022-03-17T13:53:37Z`
- Categories: `cs.CR`, `cs.NI`
- Abstract URL: https://arxiv.org/abs/2203.09325v1
- PDF URL: https://arxiv.org/pdf/2203.09325v1
- Disposition: **rejected — blockchain/zero-trust access or consensus setting does not answer contextual human standing**.
- Abstract (verbatim API metadata): Traditionally, security systems for enterprises have implicit access based on strong cryptography, authentication and key sharing, wherein access control is based on Role Based Access Control (RBAC), in which roles such as manager, accountant and so on provide a way of deciding a subject's authority. However, years of post-attack analysis on enterprise networks has shown that a majority of times, security breaches occur intentionally or accidently due to implicitly trusted people of an enterprise itself. Zero Trust Architecture works on the principle of never granting trust implicitly, but rather continuously evaluating the trust parameters for each resource access request and has a strict, but not rigid, set of protocols for access control of a subject to resources. Endpoint Detection and Response (EDR) systems are tools that collect a large number of attributes in and around machines within an enterprise network to have close visibility into sophisticated intrusion. In our work, we seek to deploy EDR systems and build trust algorithms using tactical provenance analysis, threshold cryptography and reputation management to continuously record data, evaluate trust of a subject, and simultaneously analyze them against a database of known threat vectors to provide conditional access control. However, EDR tools generate a high volume of data that leads to false alarms, misdetections and correspondingly a high backlog of tasks that makes it infeasible, which is addressed using tactical provenance analysis and information theory.

### 2507.22077v1 — From Cloud-Native to Trust-Native: A Protocol for Verifiable Multi-Agent Systems

- Unversioned ID: `2507.22077`
- Screens: 2
- Authors: Muyang Li
- Published: `2025-07-25T04:38:38Z`
- Updated: `2025-07-25T04:38:38Z`
- Categories: `cs.AI`, `cs.CR`, `cs.MA`
- Abstract URL: https://arxiv.org/abs/2507.22077v1
- PDF URL: https://arxiv.org/pdf/2507.22077v1
- Disposition: **rejected — multi-agent audit protocol, not standing propagation**.
- Abstract (verbatim API metadata): As autonomous agents powered by large language models (LLMs) proliferate in high-stakes domains -- from pharmaceuticals to legal workflows -- the challenge is no longer just intelligence, but verifiability. We introduce TrustTrack, a protocol that embeds structural guarantees -- verifiable identity, policy commitments, and tamper-resistant behavioral logs -- directly into agent infrastructure. This enables a new systems paradigm: trust-native autonomy. By treating compliance as a design constraint rather than post-hoc oversight, TrustTrack reframes how intelligent agents operate across organizations and jurisdictions. We present the protocol design, system requirements, and use cases in regulated domains such as pharmaceutical R&D, legal automation, and AI-native collaboration. We argue that the Cloud -> AI -> Agent -> Trust transition represents the next architectural layer for autonomous systems.

### 1803.04321v2 — Structure-based Sybil Detection in Social Networks via Local Rule-based Propagation

- Unversioned ID: `1803.04321`
- Screens: 3
- Authors: Binghui Wang; Jinyuan Jia; Le Zhang; Neil Zhenqiang Gong
- Published: `2018-03-12T15:46:54Z`
- Updated: `2020-05-27T01:26:29Z`
- Categories: `cs.CR`, `cs.SI`
- Abstract URL: https://arxiv.org/abs/1803.04321v2
- PDF URL: https://arxiv.org/pdf/1803.04321v2
- Disposition: **finalist — isolated abstract read; structure-based Sybil propagation comparator**.
- Abstract (verbatim API metadata): Sybil detection in social networks is a basic security research problem. Structure-based methods have been shown to be promising at detecting Sybils. Existing structure-based methods can be classified into Random Walk (RW)-based methods and Loop Belief Propagation (LBP)-based methods. RW-based methods cannot leverage labeled Sybils and labeled benign users simultaneously, which limits their detection accuracy, and/or they are not robust to noisy labels. LBP-based methods are not scalable and cannot guarantee convergence. In this work, we propose SybilSCAR, a novel structure-based method to detect Sybils in social networks. SybilSCAR is Scalable, Convergent, Accurate, and Robust to label noise. We first propose a framework to unify RW-based and LBP-based methods. Under our framework, these methods can be viewed as iteratively applying a (different) local rule to every user, which propagates label information among a social graph. Second, we design a new local rule, which SybilSCAR iteratively applies to every user to detect Sybils. We compare SybilSCAR with state-of-the-art RW-based and LBP-based methods theoretically and empirically. Theoretically, we show that, with proper parameter settings, SybilSCAR has a tighter asymptotical bound on the number of Sybils that are falsely accepted into a social network than existing structure-based methods. Empirically, we perform evaluation using both social networks with synthesized Sybils and a large-scale Twitter dataset (41.7M nodes and 1.2B edges) with real Sybils. Our results show that 1) SybilSCAR is substantially more accurate and more robust to label noise than state-of-the-art RW-based methods; 2) SybilSCAR is more accurate and one order of magnitude more scalable than state-of-the-art LBP-based methods.

### 1101.0272v2 — Social Norms for Online Communities

- Unversioned ID: `1101.0272`
- Screens: 3
- Authors: Yu Zhang; Jaeok Park; Mihaela van der Schaar
- Published: `2010-12-31T16:35:17Z`
- Updated: `2011-03-05T22:09:35Z`
- Categories: `cs.NI`, `cs.SI`, `physics.soc-ph`
- Abstract URL: https://arxiv.org/abs/1101.0272v2
- PDF URL: https://arxiv.org/pdf/1101.0272v2
- Disposition: **supporting attack source — whitewashing and incentive dynamics, not a propagation algorithm for RataHQ**.
- Abstract (verbatim API metadata): Sustaining cooperation among self-interested agents is critical for the proliferation of emerging online social communities, such as online communities formed through social networking services. Providing incentives for cooperation in social communities is particularly challenging because of their unique features: a large population of anonymous agents interacting infrequently, having asymmetric interests, and dynamically joining and leaving the community; operation errors; and low-cost reputation whitewashing. In this paper, taking these features into consideration, we propose a framework for the design and analysis of a class of incentive schemes based on a social norm, which consists of a reputation scheme and a social strategy. We first define the concept of a sustainable social norm under which every agent has an incentive to follow the social strategy given the reputation scheme. We then formulate the problem of designing an optimal social norm, which selects a social norm that maximizes overall social welfare among all sustainable social norms. Using the proposed framework, we study the structure of optimal social norms and the impacts of punishment lengths and whitewashing on optimal social norms. Our results show that optimal social norms are capable of sustaining cooperation, with the amount of cooperation varying depending on the community characteristics.

### 1606.02597v2 — Excess reciprocity distorts reputation in online social networks

- Unversioned ID: `1606.02597`
- Screens: 3
- Authors: Giacomo Livan; Fabio Caccioli; Tomaso Aste
- Published: `2016-06-08T15:18:23Z`
- Updated: `2017-05-02T16:08:53Z`
- Categories: `cs.SI`, `physics.soc-ph`
- Abstract URL: https://arxiv.org/abs/1606.02597v2
- PDF URL: https://arxiv.org/pdf/1606.02597v2
- Disposition: **finalist — isolated abstract read; reciprocal-ring/popularity distortion evidence**.
- Abstract (verbatim API metadata): The peer-to-peer (P2P) economy relies on establishing trust in distributed networked systems, where the reliability of a user is assessed through digital peer-review processes that aggregate ratings into reputation scores. Here we present evidence of a network effect which biases digital reputation, revealing that P2P networks display exceedingly high levels of reciprocity. In fact, these are much higher than those compatible with a null assumption that preserves the empirically observed level of agreement between all pairs of nodes, and rather close to the highest levels structurally compatible with the networks' reputation landscape. This indicates that the crowdsourcing process underpinning digital reputation can be significantly distorted by the attempt of users to mutually boost reputation, or to retaliate, through the exchange of ratings. We uncover that the least active users are predominantly responsible for such reciprocity-induced bias, and that this fact can be exploited to obtain more reliable reputation estimates. Our findings are robust across different P2P platforms, including both cases where ratings are used to vote on the content produced by users and to vote on user profiles.

## Direct primary-source verification accounting

Six known, load-bearing records were resolved directly after the category screens. They are not silently added to the deterministic-client count; with them the verified source inventory is 37 unique records. Search-engine result pages were used only as locators, never as evidence.

| Record | Verified metadata and source | Evidence level | Disposition |
| --- | --- | --- | --- |
| arXiv `2207.09950v2` | Bulat Nasrulin, Georgy Ishmaev, Johan Pouwelse, “MeritRank: Sybil Tolerant Reputation for Merit-based Tokenomics”; submitted `2022-07-20`, revised `2025-04-21`; `cs.DC`; [abstract](https://arxiv.org/abs/2207.09950v2), [HTML](https://arxiv.org/html/2207.09950v2), [PDF](https://arxiv.org/pdf/2207.09950v2) | Isolated read remained abstract-only after one unusable full-text retrieval; a separate curator inspection verified the current HTML but is not substituted for the isolated JSON | Finalist; bounded-benefit/decay comparator |
| arXiv `1402.3319v2` | Boris Skoric, Sebastiaan J. A. de Hoogh, Nicola Zannone, “Flow-based reputation with uncertainty: Evidence-Based Subjective Logic”; submitted `2014-02-13`, revised `2015-02-24`; `cs.DC`; [abstract](https://arxiv.org/abs/1402.3319v2), [HTML](https://arxiv.org/html/1402.3319v2), [PDF](https://arxiv.org/pdf/1402.3319v2) | Isolated full-text read | Finalist; evidence-flow/uncertainty runner-up |
| WWW 2003 EigenTrust | Sepandar D. Kamvar, Mario T. Schlosser, Hector Garcia-Molina, “The EigenTrust Algorithm for Reputation Management in P2P Networks,” WWW 2003, Budapest, `2003-05-20`–`2003-05-24`; [Stanford-hosted paper](https://nlp.stanford.edu/pubs/eigentrust.pdf) | Curator full-text inspection | Foundational PPR/EigenTrust mechanism source; not a finalist because the newer transfer study received the isolated read |
| Stanford PageRank report | Lawrence Page, Sergey Brin, Rajeev Motwani, Terry Winograd, “The PageRank Citation Ranking: Bringing Order to the Web,” Stanford Digital Libraries working paper / technical report `1999-66`; [Stanford course locator](https://web.stanford.edu/class/cs106m/meetings/03-pagerank/) and [Stanford IR explanation](https://nlp.stanford.edu/IR-book/html/htmledition/pagerank-1.html) | Primary institutional metadata plus technical explanation; direct report retrieval failed once | Foundational random-walk lineage only; not evidence that web importance equals trust |
| USENIX 1998 flow metric | Raph Levien, Alexander Aiken, “Attack-Resistant Trust Metrics for Public Key Certification,” 7th USENIX Security Symposium, 1998; [USENIX abstract](https://www.usenix.org/legacy/publications/library/proceedings/sec98/levien.html), [paper](https://www.usenix.org/legacy/publications/library/proceedings/sec98/full_papers/levien/levien.pdf) | Curator full-text inspection | Foundational path/flow comparator; its public-key graph and acceptance assumptions do not transfer automatically |
| arXiv `1607.02232v1` | Alessandro Aldini, “A Formal Framework for Modeling Trust and Reputation in Collective Adaptive Systems”; submitted `2016-07-08`; `cs.LO`, `cs.MA`; EPTCS 217 (2016), 19–30; [abstract](https://arxiv.org/abs/1607.02232v1), [PDF](https://arxiv.org/pdf/1607.02232v1) | Curator full-text inspection | Supporting attack/state-model source; it specifies analysis machinery rather than selecting a propagation method |

The direct records' abstracts or source claims are retained in the companion [selection research](../prior-art/standing-propagation-selection-research.md). Direct verification added no silent candidate: each record above has one disposition.

## Limits

Search relevance was thin under exact multiword phrases, and the single widening rule intentionally returned unrelated category records. The screen therefore supports complete accounting of the bounded fetched inventory and the separately identified direct-source additions, never complete literature coverage. arXiv is preprint infrastructure, not peer-review status; external primary sources are identified as such, and no citation upgrades a paper result into RataHQ validation.
