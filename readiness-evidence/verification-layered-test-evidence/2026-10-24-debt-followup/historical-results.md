# Complete comparative results

Medians of per-trial metrics; no pooled p99 or exclusions.

| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |
| --- | ---: | ---: | ---: | ---: |
| read/8 | 32.989 → 21.307 | — | 477.536 → 692.203 | +44.95% |
| read/32 | 93.580 → 23.607 | — | 513.057 → 1751.509 | +241.39% |
| write/8 | — | 195.036 → 192.479 | 62.828 → 62.553 | -0.44% |
| write/32 | — | 623.458 → 606.857 | 62.790 → 61.438 | -2.15% |
| mix/8 | 168.265 → 17.539 | 91.253 → 97.035 | 105.266 → 123.687 | +17.50% |
| mix/32 | 607.157 → 15.151 | 316.031 → 296.312 | 102.855 → 128.443 | +24.88% |
| slow-body/32 | 88.593 → 32.102 | — | 389.676 → 970.476 | +149.05% |

## Every paired repetition

Ratios are candidate/baseline. All maxima are retained in the JSON summary and raw campaign.

### read/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.4361, 1.3452, 1.4929, 1.4132 | 465.778–515.397 | 669.601–695.345 |
| read_p99_ms | 0.4895, 0.7945, 0.5730, 0.7244 | 29.010–37.451 | 18.330–23.048 |

### read/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 3.3109, 3.6617, 3.4688, 3.2291 | 481.882–547.757 | 1737.975–1768.764 |
| read_p99_ms | 0.1715, 0.2402, 0.2600, 0.2871 | 80.473–140.581 | 21.959–24.895 |

### write/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9785, 0.8320, 1.0051, 0.9997 | 61.799–65.209 | 52.120–63.808 |
| write_p99_ms | 1.0739, 3.0707, 0.9228, 0.6069 | 183.108–274.262 | 166.461–571.192 |

Predeclared primary threshold sign test: `{"above": 3, "below": 1, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 0.625}`.

### write/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9876, 0.9862, 1.0089, 0.9696 | 58.613–63.677 | 59.135–62.800 |
| write_p99_ms | 1.0162, 1.0345, 0.9319, 0.9416 | 564.089–669.909 | 583.578–630.957 |

Predeclared primary threshold sign test: `{"above": 3, "below": 1, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 0.625}`.

### mix/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.2851, 1.2597, 1.0435, 1.0435 | 97.123–117.448 | 116.093–125.055 |
| read_p99_ms | 0.0830, 0.1054, 0.1115, 0.1271 | 143.057–182.634 | 15.160–19.699 |
| write_p99_ms | 0.8509, 0.9282, 1.2914, 2.1637 | 79.006–99.160 | 81.023–188.862 |

Predeclared primary threshold sign test: `{"above": 2, "below": 2, "threshold_ratio": 1.05, "ties": 0, "two_sided_p": 1.0}`.

### mix/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.3446, 1.3635, 1.0659, 1.1584 | 98.611–115.956 | 123.464–134.454 |
| read_p99_ms | 0.0248, 0.0251, 0.0256, 0.0239 | 542.368–653.983 | 13.885–15.607 |
| write_p99_ms | 0.9186, 0.8830, 1.0820, 0.8634 | 285.503–352.245 | 280.473–308.920 |

### slow-body/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 2.4546, 2.5261, 2.3928, 2.5101 | 378.516–399.630 | 905.724–1003.130 |
| read_p99_ms | 0.3319, 0.3753, 0.4554, 0.3348 | 84.489–93.260 | 28.287–40.623 |
