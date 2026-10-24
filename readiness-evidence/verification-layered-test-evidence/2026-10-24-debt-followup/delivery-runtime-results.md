# Complete comparative results

Medians of per-trial metrics; no pooled p99 or exclusions.

| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |
| --- | ---: | ---: | ---: | ---: |
| read/8 | 14.500 → 14.737 | — | 883.444 → 882.663 | -0.09% |
| read/32 | 33.435 → 30.809 | — | 1372.047 → 1386.221 | +1.03% |
| write/8 | — | 88.873 → 89.858 | 116.742 → 117.547 | +0.69% |
| write/32 | — | 312.108 → 315.042 | 120.237 → 116.995 | -2.70% |
| mix/8 | 62.469 → 62.649 | 65.883 → 67.818 | 194.875 → 194.860 | -0.01% |
| mix/32 | 30.342 → 29.312 | 285.050 → 280.557 | 233.310 → 231.056 | -0.97% |
| slow-body/32 | 30.474 → 31.435 | — | 1127.882 → 1085.889 | -3.72% |

## Every paired repetition

Ratios are candidate/baseline. All maxima are retained in the JSON summary and raw campaign.

### read/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9577, 1.0330, 1.0089, 1.0214 | 856.639–915.623 | 875.000–915.572 |
| read_p99_ms | 1.0477, 1.0011, 1.0123, 0.9795 | 13.878–15.749 | 14.266–15.425 |

### read/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.0629, 0.9869, 0.9951, 1.0220 | 1293.174–1404.754 | 1347.803–1408.747 |
| read_p99_ms | 0.7264, 1.0294, 0.9633, 0.8628 | 31.414–42.725 | 30.261–32.350 |

### write/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.0104, 0.9987, 0.9831, 1.1061 | 115.928–119.762 | 117.136–128.284 |
| write_p99_ms | 0.8457, 1.2309, 0.7959, 1.3401 | 78.430–102.435 | 81.525–106.409 |

Predeclared primary threshold sign test: `{"above": 4, "below": 0, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 0.125}`.

### write/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.8587, 0.9321, 1.1674, 1.0138 | 114.291–135.368 | 115.878–133.423 |
| write_p99_ms | 1.1489, 1.0214, 0.7834, 0.9980 | 274.247–359.602 | 281.723–315.195 |

Predeclared primary threshold sign test: `{"above": 2, "below": 2, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 1.0}`.

### mix/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.0252, 0.8005, 0.9971, 1.0165 | 190.092–243.366 | 194.818–197.507 |
| read_p99_ms | 1.0341, 3.6372, 0.9046, 0.9891 | 16.825–69.002 | 61.194–63.429 |
| write_p99_ms | 1.0829, 0.8894, 0.9463, 0.9757 | 64.605–83.052 | 61.244–73.866 |

Predeclared primary threshold sign test: `{"above": 1, "below": 3, "threshold_ratio": 1.05, "ties": 0, "two_sided_p": 0.625}`.

### mix/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9974, 0.9829, 0.9686, 1.0262 | 230.253–236.331 | 228.832–236.279 |
| read_p99_ms | 0.9739, 0.9583, 0.9328, 0.9819 | 29.668–31.658 | 29.130–29.530 |
| write_p99_ms | 1.0157, 1.3072, 0.9494, 0.9015 | 264.034–310.840 | 278.571–345.140 |

### slow-body/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.1140, 0.9618, 0.8066, 0.9638 | 1063.467–1201.831 | 857.776–1338.821 |
| read_p99_ms | 0.9432, 0.9961, 1.2727, 0.9229 | 29.249–34.319 | 27.587–37.708 |
