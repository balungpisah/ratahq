# Complete comparative results

Medians of per-trial metrics; no pooled p99 or exclusions.

| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |
| --- | ---: | ---: | ---: | ---: |
| read/8 | 41.456 → 15.512 | — | 394.905 → 868.711 | +119.98% |
| read/32 | 129.725 → 32.195 | — | 380.323 → 1334.485 | +250.88% |
| write/8 | — | 140.366 → 121.481 | 108.710 → 108.067 | -0.59% |
| write/32 | — | 330.021 → 337.148 | 115.818 → 112.166 | -3.15% |
| mix/8 | 149.126 → 68.816 | 66.062 → 67.134 | 107.113 → 188.258 | +75.76% |
| mix/32 | 483.792 → 30.791 | 253.826 → 310.773 | 109.362 → 222.907 | +103.82% |
| slow-body/32 | 167.131 → 32.665 | — | 275.505 → 1008.773 | +266.15% |

## Every paired repetition

Ratios are candidate/baseline. All maxima are retained in the JSON summary and raw campaign.

### read/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 2.2463, 2.1748, 2.4026, 1.4529, 2.1655, 2.2033, 2.6838, 2.1120 | 328.591–404.264 | 578.804–888.629 |
| read_p99_ms | 0.3529, 0.3713, 0.1444, 3.7640, 0.4017, 0.2932, 0.1578, 0.6217 | 38.479–100.460 | 14.506–144.832 |

### read/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 3.4474, 3.6191, 3.4579, 3.6149, 3.5703, 3.5358, 3.5503, 3.6227 | 366.935–386.751 | 1313.123–1380.862 |
| read_p99_ms | 0.2469, 0.2422, 0.2703, 0.2284, 0.2578, 0.2617, 0.2425, 0.2309 | 125.818–147.611 | 30.517–34.675 |

### write/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9419, 0.9556, 1.0820, 0.8642, 1.1294, 0.9472, 0.8209, 1.0167 | 99.229–123.484 | 83.645–125.931 |
| write_p99_ms | 0.7517, 0.7755, 1.1264, 1.5054, 0.5038, 1.0110, 1.2876, 0.9643 | 86.942–242.941 | 79.932–275.516 |

Predeclared primary threshold sign test: `{"above": 3, "below": 5, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 0.7265625}`.

### write/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 0.9214, 0.9237, 0.9805, 1.0246, 0.8731, 1.0122, 0.9614, 0.8848 | 111.087–125.917 | 98.637–116.716 |
| write_p99_ms | 1.0021, 1.0067, 0.9026, 1.0167, 2.4874, 0.9544, 0.5963, 1.1735 | 295.898–606.445 | 316.460–807.482 |

Predeclared primary threshold sign test: `{"above": 3, "below": 5, "threshold_ratio": 0.97, "ties": 0, "two_sided_p": 0.7265625}`.

### mix/8

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 1.5869, 1.8395, 2.0557, 1.1321, 1.7863, 1.9040, 1.1283, 1.7700 | 94.878–167.499 | 181.319–195.039 |
| read_p99_ms | 0.4798, 0.3500, 0.4108, 0.6730, 0.4880, 0.4317, 0.6294, 0.3651 | 111.582–206.118 | 63.351–84.752 |
| write_p99_ms | 1.0658, 0.8169, 1.2103, 1.3728, 1.0421, 0.9863, 0.8893, 0.6287 | 59.363–119.992 | 58.606–98.021 |

Predeclared primary threshold sign test: `{"above": 3, "below": 5, "threshold_ratio": 1.05, "ties": 0, "two_sided_p": 0.7265625}`.

### mix/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 2.0713, 2.0957, 1.7473, 2.0873, 0.7746, 2.0513, 1.4198, 2.2194 | 91.651–156.559 | 70.989–242.809 |
| read_p99_ms | 0.0602, 0.0582, 0.0576, 0.0618, 0.1642, 0.0649, 0.0634, 0.0660 | 456.646–1002.498 | 27.486–164.626 |
| write_p99_ms | 1.2954, 1.2953, 0.6906, 1.1880, 4.7701, 1.1741, 0.8935, 1.0909 | 234.956–465.603 | 271.684–1173.591 |

### slow-body/32

| Metric | Paired ratios in repetition order | Baseline range | Candidate range |
| --- | --- | ---: | ---: |
| goodput | 3.2414, 3.5757, 3.7978, 3.7876, 3.7341, 3.6424, 4.1116, 3.5963 | 269.036–291.115 | 943.626–1106.156 |
| read_p99_ms | 0.1861, 0.2011, 0.2286, 0.1709, 0.2118, 0.2043, 0.1944, 0.2005 | 132.338–198.794 | 29.643–40.606 |
