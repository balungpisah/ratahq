# write-stable-pool-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 126.475 → 126.422 (-0.04%) | — | 288.926 → 298.635 (+3.36%) |
| mix/32 | 244.533 → 243.336 (-0.49%) | 21.654 → 22.590 (+4.32%) | 407.082 → 412.267 (+1.27%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2132876547154894,
    "p99_ratio": {
      "write": 0.3391998122151123
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0743549555575662,
    "p99_ratio": {
      "write": 0.9117171702815379
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9302565928369764,
    "p99_ratio": {
      "write": 1.1723615251611512
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9146232108415554,
    "p99_ratio": {
      "write": 1.276304588527652
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 0,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 18.485560088000057,
    "goodput_successful_per_second": 108.19255626981541,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 267.2171669983072,
        "p95_ms": 482.8633170000103,
        "p99_ms": 790.8008240010531,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 267.2171669983072,
            "p95_ms": 482.8633170000103,
            "p99_ms": 790.8008240010531
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 23.100584,
    "sql_cumulative_exec_ms": 9649.038206000008,
    "max_statement_exec_ms": 78.02411099999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.8395088885,
        "median_ms": 6.965218999999999,
        "max_ms": 185.175662
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.001002135,
        "median_ms": 0.0008125000000000001,
        "max_ms": 0.115634
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.152325645,
        "median_ms": 0.134991,
        "max_ms": 2.092431
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0378785395,
        "median_ms": 0.032091,
        "max_ms": 0.437328
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.3753976305,
        "median_ms": 0.3314515,
        "max_ms": 9.554789
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.2551263975,
        "median_ms": 6.4356215,
        "max_ms": 184.345324
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0162257395,
        "median_ms": 0.011626,
        "max_ms": 0.382072
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.1097474895,
        "median_ms": 8.127826500000001,
        "max_ms": 186.285108
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.054397936,
        "median_ms": 0.038947499999999996,
        "max_ms": 2.4200150000000002
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.170306005,
        "median_ms": 1.0460829999999999,
        "max_ms": 18.616864
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.884413074,
        "median_ms": 7.0073205000000005,
        "max_ms": 185.266908
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.43599829899904,
    "goodput_successful_per_second": 121.68412064886871,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 263.89563900011126,
        "p95_ms": 297.249389001081,
        "p99_ms": 307.62639900058275,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 263.89563900011126,
            "p95_ms": 297.249389001081,
            "p99_ms": 307.62639900058275
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 20.196168,
    "sql_cumulative_exec_ms": 8700.041965000002,
    "max_statement_exec_ms": 7.235669,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.0140652465,
        "median_ms": 6.9023864999999995,
        "max_ms": 23.345095
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000961207,
        "median_ms": 0.000775,
        "max_ms": 0.07370199999999999
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1397220015,
        "median_ms": 0.130791,
        "max_ms": 2.117515
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0377242025,
        "median_ms": 0.0322085,
        "max_ms": 1.396551
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.34386181849999997,
        "median_ms": 0.324392,
        "max_ms": 2.46896
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.4781495615,
        "median_ms": 6.3597675,
        "max_ms": 21.923327
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0123346775,
        "median_ms": 0.011192500000000001,
        "max_ms": 0.186534
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.101449812,
        "median_ms": 7.990047000000001,
        "max_ms": 25.712705
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.045948654,
        "median_ms": 0.038309499999999996,
        "max_ms": 0.551932
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.997437715,
        "median_ms": 0.9624604999999999,
        "max_ms": 4.4841560000000005
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.0574984625,
        "median_ms": 6.946289,
        "max_ms": 23.378194
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.23622590299783,
    "goodput_successful_per_second": 131.2661030843922,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 242.81211599736707,
        "p95_ms": 259.87505499870167,
        "p99_ms": 270.22556199881365,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 242.81211599736707,
            "p95_ms": 259.87505499870167,
            "p99_ms": 270.22556199881365
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 18.827966,
    "sql_cumulative_exec_ms": 7340.395371,
    "max_statement_exec_ms": 7.400475999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.5905078755,
        "median_ms": 6.438995,
        "max_ms": 17.011958
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000866862,
        "median_ms": 0.000782,
        "max_ms": 0.035529
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1464466085,
        "median_ms": 0.136247,
        "max_ms": 1.206269
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0381062005,
        "median_ms": 0.032468,
        "max_ms": 0.7765110000000001
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.338268428,
        "median_ms": 0.31663149999999995,
        "max_ms": 2.482962
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.052474229,
        "median_ms": 5.921571500000001,
        "max_ms": 15.656298
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0129503835,
        "median_ms": 0.011751000000000001,
        "max_ms": 0.147649
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.494112625,
        "median_ms": 7.3404445,
        "max_ms": 21.395148
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0445526705,
        "median_ms": 0.038610000000000005,
        "max_ms": 0.641423
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.816092921,
        "median_ms": 0.7907390000000001,
        "max_ms": 4.247242
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.6328762655,
        "median_ms": 6.4787479999999995,
        "max_ms": 17.089869
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 14.984991022000031,
    "goodput_successful_per_second": 133.4668800978075,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 239.46927300130483,
        "p95_ms": 257.40323699938017,
        "p99_ms": 261.3866110004892,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 239.46927300130483,
            "p95_ms": 257.40323699938017,
            "p99_ms": 261.3866110004892
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 18.408845,
    "sql_cumulative_exec_ms": 7235.4970290000065,
    "max_statement_exec_ms": 7.7235890000000005,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.476173772,
        "median_ms": 6.3601715,
        "max_ms": 18.596890000000002
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0009781955,
        "median_ms": 0.000824,
        "max_ms": 0.07788600000000001
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1423397755,
        "median_ms": 0.134403,
        "max_ms": 0.665459
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0376816125,
        "median_ms": 0.0324145,
        "max_ms": 0.6443450000000001
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.3282997445,
        "median_ms": 0.310343,
        "max_ms": 1.549621
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 5.953129516,
        "median_ms": 5.8408425,
        "max_ms": 17.259908
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0124911695,
        "median_ms": 0.01142,
        "max_ms": 0.24679500000000001
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.37389031,
        "median_ms": 7.250011499999999,
        "max_ms": 22.541127
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.044217351,
        "median_ms": 0.03835,
        "max_ms": 0.7779189999999999
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.809983733,
        "median_ms": 0.7763095,
        "max_ms": 4.908144
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.5191432175,
        "median_ms": 6.4024765,
        "max_ms": 18.628504
      }
    },
    "profile_dropped": 0
  }
]
```

after — every trial, extremes and correctness:

```json
[
  {
    "trial": 1,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.235925310997118,
    "goodput_successful_per_second": 131.26869285427796,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 242.9423700014013,
        "p95_ms": 259.6681000031822,
        "p99_ms": 268.2394910007133,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 242.9423700014013,
            "p95_ms": 259.6681000031822,
            "p99_ms": 268.2394910007133
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 18.864637,
    "sql_cumulative_exec_ms": 7289.320806999997,
    "max_statement_exec_ms": 7.952285999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.6059373365,
        "median_ms": 6.467074500000001,
        "max_ms": 17.963362
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000918138,
        "median_ms": 0.000794,
        "max_ms": 0.043084000000000004
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.151144554,
        "median_ms": 0.14038299999999998,
        "max_ms": 1.493828
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.038958377,
        "median_ms": 0.032463,
        "max_ms": 0.645964
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.3677331925,
        "median_ms": 0.3424165,
        "max_ms": 4.372485
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.033124801,
        "median_ms": 5.8826155,
        "max_ms": 17.241669
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0127132765,
        "median_ms": 0.011804499999999999,
        "max_ms": 0.13977099999999998
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.495393807,
        "median_ms": 7.330621,
        "max_ms": 22.903366000000002
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0466982295,
        "median_ms": 0.0387,
        "max_ms": 0.5463129999999999
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.7985938635000001,
        "median_ms": 0.757069,
        "max_ms": 5.7713790000000005
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.649466307,
        "median_ms": 6.5073235,
        "max_ms": 18.002729
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.298480464000022,
    "goodput_successful_per_second": 130.73193803177688,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 242.78682500153081,
        "p95_ms": 261.02708100006566,
        "p99_ms": 280.4682700007106,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 242.78682500153081,
            "p95_ms": 261.02708100006566,
            "p99_ms": 280.4682700007106
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 18.973363,
    "sql_cumulative_exec_ms": 7351.078480999999,
    "max_statement_exec_ms": 6.899067,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.648757916,
        "median_ms": 6.4928025,
        "max_ms": 28.842033
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0009132715,
        "median_ms": 0.000772,
        "max_ms": 0.074323
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.153529457,
        "median_ms": 0.141429,
        "max_ms": 2.326806
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0381942815,
        "median_ms": 0.032670000000000005,
        "max_ms": 0.279537
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.368546211,
        "median_ms": 0.3461075,
        "max_ms": 3.262038
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.072978275,
        "median_ms": 5.9204075000000005,
        "max_ms": 26.310937
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0131644005,
        "median_ms": 0.0117905,
        "max_ms": 0.305403
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.527039399,
        "median_ms": 7.362696,
        "max_ms": 31.20136
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.046285227,
        "median_ms": 0.0387495,
        "max_ms": 0.575527
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.7872604095,
        "median_ms": 0.7485139999999999,
        "max_ms": 6.402967
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.692850672,
        "median_ms": 6.536528000000001,
        "max_ms": 28.876662
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.378519669000525,
    "goodput_successful_per_second": 122.11115781027401,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 259.015580999403,
        "p95_ms": 291.56506700019236,
        "p99_ms": 316.80205200245837,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 259.015580999403,
            "p95_ms": 291.56506700019236,
            "p99_ms": 316.80205200245837
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 20.091211,
    "sql_cumulative_exec_ms": 8450.558923999995,
    "max_statement_exec_ms": 7.667603000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.0361597375,
        "median_ms": 6.8751394999999995,
        "max_ms": 33.406429
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000900859,
        "median_ms": 0.000833,
        "max_ms": 0.048663
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1531224795,
        "median_ms": 0.13867549999999998,
        "max_ms": 6.587406
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.037330282,
        "median_ms": 0.032252,
        "max_ms": 0.5488
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.366798334,
        "median_ms": 0.346204,
        "max_ms": 1.841618
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.463734083,
        "median_ms": 6.299309,
        "max_ms": 31.185171
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0128418415,
        "median_ms": 0.0118385,
        "max_ms": 0.178231
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.0644906595,
        "median_ms": 7.888505,
        "max_ms": 36.573572999999996
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0490179045,
        "median_ms": 0.03949,
        "max_ms": 0.6656770000000001
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.9351054995,
        "median_ms": 0.880523,
        "max_ms": 5.110906
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.0797190455,
        "median_ms": 6.9201245,
        "max_ms": 33.492964
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.38378607100094,
    "goodput_successful_per_second": 122.07190641606158,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 259.147180000582,
        "p95_ms": 295.9543120014132,
        "p99_ms": 333.60893099961686,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 259.147180000582,
            "p95_ms": 295.9543120014132,
            "p99_ms": 333.60893099961686
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 2064,
      "expected": 2064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 20.258925,
    "sql_cumulative_exec_ms": 8770.350430999999,
    "max_statement_exec_ms": 7.245833,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.9461900085,
        "median_ms": 6.8042145000000005,
        "max_ms": 20.941222
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0009420725,
        "median_ms": 0.0007695,
        "max_ms": 0.091719
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1439403965,
        "median_ms": 0.1352895,
        "max_ms": 1.211546
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.036913912,
        "median_ms": 0.0321325,
        "max_ms": 0.28256499999999996
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.363781443,
        "median_ms": 0.33942700000000003,
        "max_ms": 3.48244
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.3861840685,
        "median_ms": 6.2389795,
        "max_ms": 17.864084
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012990844999999999,
        "median_ms": 0.011589,
        "max_ms": 0.37627299999999997
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.069516735,
        "median_ms": 7.9462855,
        "max_ms": 23.814111999999998
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0463854455,
        "median_ms": 0.038924,
        "max_ms": 0.519992
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.032829347,
        "median_ms": 1.0023529999999998,
        "max_ms": 5.914699
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.9896633235,
        "median_ms": 6.847671500000001,
        "max_ms": 20.978757
      }
    },
    "profile_dropped": 0
  }
]
```

## mix/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9381129957313216,
    "p99_ratio": {
      "read": 0.916005022253883,
      "write": 1.109423400678883
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0345958627888776,
    "p99_ratio": {
      "read": 1.1070836375549522,
      "write": 0.953642419696686
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0106161455117353,
    "p99_ratio": {
      "read": 1.1161598095470475,
      "write": 0.9841654068656036
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9896924223326452,
    "p99_ratio": {
      "read": 0.9589565724016238,
      "write": 0.9788818488859511
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 8,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.9667912860022625,
    "goodput_successful_per_second": 251.04209815487715,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.575629999948433,
        "p95_ms": 18.151126998418476,
        "p99_ms": 22.476950998679968,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.575629999948433,
            "p95_ms": 18.151126998418476,
            "p99_ms": 22.476950998679968
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 119.15477699949406,
        "p95_ms": 131.12026000089827,
        "p99_ms": 399.3732759990962,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 119.15477699949406,
            "p95_ms": 131.12026000089827,
            "p99_ms": 399.3732759990962
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 11.425594,
    "sql_cumulative_exec_ms": 3772.8006750000004,
    "max_statement_exec_ms": 14.693232,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.884542665,
        "median_ms": 6.2961785,
        "max_ms": 58.170043
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000910147,
        "median_ms": 0.0008139999999999999,
        "max_ms": 0.024447
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.147311468,
        "median_ms": 0.135403,
        "max_ms": 2.259114
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038221959,
        "median_ms": 0.0328225,
        "max_ms": 0.43601
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.379278519,
        "median_ms": 0.3209885,
        "max_ms": 6.667871
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.305175597,
        "median_ms": 5.7752935,
        "max_ms": 56.703700000000005
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012424353,
        "median_ms": 0.0111455,
        "max_ms": 0.206073
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.843801928,
        "median_ms": 7.220181,
        "max_ms": 59.691988
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.047506063,
        "median_ms": 0.038511000000000004,
        "max_ms": 0.491902
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.866573746,
        "median_ms": 0.7995909999999999,
        "max_ms": 10.491963
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.929083884,
        "median_ms": 6.342767,
        "max_ms": 58.197092
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.253326816000481,
    "goodput_successful_per_second": 242.3265241505594,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.456351999891922,
        "p95_ms": 17.901025999890408,
        "p99_ms": 20.830427998589585,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.456351999891922,
            "p95_ms": 17.901025999890408,
            "p99_ms": 20.830427998589585
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 122.49122700086446,
        "p95_ms": 138.2529379989137,
        "p99_ms": 436.5486909991887,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 122.49122700086446,
            "p95_ms": 138.2529379989137,
            "p99_ms": 436.5486909991887
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 12.045868,
    "sql_cumulative_exec_ms": 4180.505981000003,
    "max_statement_exec_ms": 12.357320999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.062761601,
        "median_ms": 6.5210115,
        "max_ms": 44.518694999999994
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001139862,
        "median_ms": 0.000736,
        "max_ms": 0.12452900000000001
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.149218696,
        "median_ms": 0.134469,
        "max_ms": 2.587116
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.041169384,
        "median_ms": 0.032494999999999996,
        "max_ms": 2.380017
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.367512313,
        "median_ms": 0.315828,
        "max_ms": 5.462613
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.489171844,
        "median_ms": 5.988246500000001,
        "max_ms": 43.575559
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013187286,
        "median_ms": 0.0110695,
        "max_ms": 0.20018999999999998
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.131076476,
        "median_ms": 7.501379,
        "max_ms": 51.311259
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046457594,
        "median_ms": 0.0387395,
        "max_ms": 0.49196000000000006
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.979067189,
        "median_ms": 0.895444,
        "max_ms": 7.8416749999999995
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.104951559,
        "median_ms": 6.5568694999999995,
        "max_ms": 44.558171
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.335813269000937,
    "goodput_successful_per_second": 239.92859910112932,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.653117999027018,
        "p95_ms": 17.53208200170775,
        "p99_ms": 20.73365999967791,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.653117999027018,
            "p95_ms": 17.53208200170775,
            "p99_ms": 20.73365999967791
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 124.25875599728897,
        "p95_ms": 143.42928099722485,
        "p99_ms": 414.7899439994944,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 124.25875599728897,
            "p95_ms": 143.42928099722485,
            "p99_ms": 414.7899439994944
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 11.9751,
    "sql_cumulative_exec_ms": 4215.714560000002,
    "max_statement_exec_ms": 12.243257999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.115553178,
        "median_ms": 6.5896495,
        "max_ms": 59.382447
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001382933,
        "median_ms": 0.000834,
        "max_ms": 0.279559
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.146849562,
        "median_ms": 0.132567,
        "max_ms": 2.858083
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038524971,
        "median_ms": 0.0322005,
        "max_ms": 1.3585159999999998
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.39104182,
        "median_ms": 0.32726,
        "max_ms": 7.407139
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.524021901,
        "median_ms": 6.050974,
        "max_ms": 57.756341000000006
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012499063,
        "median_ms": 0.011101999999999999,
        "max_ms": 0.445092
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.21198588,
        "median_ms": 7.6222025,
        "max_ms": 65.31743700000001
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.045153102,
        "median_ms": 0.0387615,
        "max_ms": 0.574512
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.00770836,
        "median_ms": 0.9183490000000001,
        "max_ms": 9.697687
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.158517027,
        "median_ms": 6.6255105,
        "max_ms": 59.402167
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.105702677999943,
    "goodput_successful_per_second": 246.73986691225315,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.876386000745697,
        "p95_ms": 18.847516999812797,
        "p99_ms": 23.06551999936346,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.876386000745697,
            "p95_ms": 18.847516999812797,
            "p99_ms": 23.06551999936346
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 120.80844199954299,
        "p95_ms": 135.1403010012291,
        "p99_ms": 385.1261390009313,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 120.80844199954299,
            "p95_ms": 135.1403010012291,
            "p99_ms": 385.1261390009313
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 11.693662,
    "sql_cumulative_exec_ms": 4144.245843,
    "max_statement_exec_ms": 12.132709,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.928117135,
        "median_ms": 6.3806205,
        "max_ms": 41.964121999999996
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001039332,
        "median_ms": 0.0008565000000000001,
        "max_ms": 0.106906
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.143344087,
        "median_ms": 0.1309455,
        "max_ms": 3.4707980000000003
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037856329,
        "median_ms": 0.032506,
        "max_ms": 0.454984
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.37111104500000003,
        "median_ms": 0.319002,
        "max_ms": 4.899591
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.360350515,
        "median_ms": 5.861549500000001,
        "max_ms": 39.333564
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013113273,
        "median_ms": 0.011053,
        "max_ms": 0.621899
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.985135722,
        "median_ms": 7.4256150000000005,
        "max_ms": 43.324594
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.0449117,
        "median_ms": 0.038037,
        "max_ms": 0.43939100000000003
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.968925457,
        "median_ms": 0.904447,
        "max_ms": 6.436794
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.97066383,
        "median_ms": 6.427478499999999,
        "max_ms": 42.012798
      }
    },
    "profile_dropped": 0
  }
]
```

after — every trial, extremes and correctness:

```json
[
  {
    "trial": 9,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.492357874001755,
    "goodput_successful_per_second": 235.50585475474827,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.555419998127036,
        "p95_ms": 17.37354100259836,
        "p99_ms": 20.588999999745283,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.555419998127036,
            "p95_ms": 17.37354100259836,
            "p99_ms": 20.588999999745283
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 125.9845860004134,
        "p95_ms": 188.25633699816535,
        "p99_ms": 443.0740579991834,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 125.9845860004134,
            "p95_ms": 188.25633699816535,
            "p99_ms": 443.0740579991834
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 12.26124,
    "sql_cumulative_exec_ms": 4236.431890999998,
    "max_statement_exec_ms": 14.629952999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.312291156,
        "median_ms": 6.639844999999999,
        "max_ms": 59.505945
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00090355,
        "median_ms": 0.000798,
        "max_ms": 0.037779
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.147171289,
        "median_ms": 0.13748,
        "max_ms": 0.922926
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038033549,
        "median_ms": 0.032181,
        "max_ms": 0.227161
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.452881407,
        "median_ms": 0.346395,
        "max_ms": 49.426759000000004
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.658470709,
        "median_ms": 6.066594,
        "max_ms": 39.750779
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013420247,
        "median_ms": 0.01139,
        "max_ms": 0.30266800000000005
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.36279927,
        "median_ms": 7.623027500000001,
        "max_ms": 60.999894999999995
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.047085802,
        "median_ms": 0.0385775,
        "max_ms": 0.56726
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.960406572,
        "median_ms": 0.8862855000000001,
        "max_ms": 10.1861
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.354722902,
        "median_ms": 6.675517,
        "max_ms": 59.548466000000005
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.977343727001426,
    "goodput_successful_per_second": 250.7100193301778,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.828221998963272,
        "p95_ms": 18.213530001958134,
        "p99_ms": 23.06102600050508,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.828221998963272,
            "p95_ms": 18.213530001958134,
            "p99_ms": 23.06102600050508
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 118.58458899951074,
        "p95_ms": 133.65145699935965,
        "p99_ms": 416.31134999988717,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 118.58458899951074,
            "p95_ms": 133.65145699935965,
            "p99_ms": 416.31134999988717
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 11.600489,
    "sql_cumulative_exec_ms": 3768.470341999999,
    "max_statement_exec_ms": 10.338372999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.925167103,
        "median_ms": 6.3328085000000005,
        "max_ms": 51.970002
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001157671,
        "median_ms": 0.000859,
        "max_ms": 0.200615
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.155751855,
        "median_ms": 0.142418,
        "max_ms": 1.709912
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038803453,
        "median_ms": 0.0325655,
        "max_ms": 0.252749
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.421920528,
        "median_ms": 0.34756200000000004,
        "max_ms": 8.306863
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.289030635,
        "median_ms": 5.7740065000000005,
        "max_ms": 46.578617
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.016796617,
        "median_ms": 0.011511500000000001,
        "max_ms": 2.107192
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.848696687,
        "median_ms": 7.2244405,
        "max_ms": 55.058974
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.049248702,
        "median_ms": 0.0391855,
        "max_ms": 0.566435
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.830115188,
        "median_ms": 0.760305,
        "max_ms": 8.659640999999999
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.96867625,
        "median_ms": 6.3737205,
        "max_ms": 51.998228
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.248248660998797,
    "goodput_successful_per_second": 242.47571602161372,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.991464998369338,
        "p95_ms": 18.656541000382276,
        "p99_ms": 23.142077996453736,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.991464998369338,
            "p95_ms": 18.656541000382276,
            "p99_ms": 23.142077996453736
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 122.76832499992452,
        "p95_ms": 136.7816040001344,
        "p99_ms": 408.2219140000234,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 122.76832499992452,
            "p95_ms": 136.7816040001344,
            "p99_ms": 408.2219140000234
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 11.927117,
    "sql_cumulative_exec_ms": 4137.716521000002,
    "max_statement_exec_ms": 13.403236000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.051531785,
        "median_ms": 6.5196425,
        "max_ms": 45.177896000000004
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000959675,
        "median_ms": 0.0008269999999999999,
        "max_ms": 0.063247
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.150795033,
        "median_ms": 0.13879950000000002,
        "max_ms": 1.075037
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038556948,
        "median_ms": 0.0326115,
        "max_ms": 0.587194
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.400892439,
        "median_ms": 0.3499685,
        "max_ms": 4.215967999999999
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.444956277,
        "median_ms": 5.9730045,
        "max_ms": 42.880789
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013979137,
        "median_ms": 0.0114815,
        "max_ms": 0.847716
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.122845195,
        "median_ms": 7.534827,
        "max_ms": 48.91923
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.047223092,
        "median_ms": 0.038803000000000004,
        "max_ms": 0.442478
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.981142536,
        "median_ms": 0.8857455,
        "max_ms": 9.466181
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.093883838,
        "median_ms": 6.5635645,
        "max_ms": 45.210195
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.190123006999784,
    "goodput_successful_per_second": 244.1965765704223,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.615945000812644,
        "p95_ms": 18.70683699962683,
        "p99_ms": 22.118831999250688,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.615945000812644,
            "p95_ms": 18.70683699962683,
            "p99_ms": 22.118831999250688
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 122.69318099788507,
        "p95_ms": 137.30643300004886,
        "p99_ms": 376.9929869995394,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 122.69318099788507,
            "p95_ms": 137.30643300004886,
            "p99_ms": 376.9929869995394
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1064,
      "expected": 1064,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27784,
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 12.200746,
    "sql_cumulative_exec_ms": 4155.7872400000015,
    "max_statement_exec_ms": 11.319545999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.024291035,
        "median_ms": 6.4900885,
        "max_ms": 47.479965
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001073074,
        "median_ms": 0.000774,
        "max_ms": 0.08759600000000001
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.147222324,
        "median_ms": 0.136685,
        "max_ms": 0.753967
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038572677,
        "median_ms": 0.032546000000000005,
        "max_ms": 0.35573
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.405840351,
        "median_ms": 0.345764,
        "max_ms": 9.038751
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.41608553,
        "median_ms": 5.921137999999999,
        "max_ms": 42.565014
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.014116773,
        "median_ms": 0.0114725,
        "max_ms": 0.582644
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.058934418,
        "median_ms": 7.454271,
        "max_ms": 52.350036
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046196432,
        "median_ms": 0.03852850000000001,
        "max_ms": 0.48803399999999997
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.944382325,
        "median_ms": 0.8539159999999999,
        "max_ms": 8.455019
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.067524453,
        "median_ms": 6.5298324999999995,
        "max_ms": 47.507129
      }
    },
    "profile_dropped": 0
  }
]
```
