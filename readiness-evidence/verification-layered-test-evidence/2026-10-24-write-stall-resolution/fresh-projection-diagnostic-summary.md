# fresh-projection-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 150.830 → 162.108 (+7.48%) | — | 65.178 → 57.907 (-11.16%) |
| mix/8 | 280.906 → 301.458 (+7.32%) | 9.250 → 8.165 (-11.73%) | 48.813 → 47.978 (-1.71%) |
| mix/32 | 280.158 → 304.516 (+8.69%) | 18.293 → 57.350 (+213.52%) | 224.682 → 237.711 (+5.80%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0748689548022625,
    "p99_ratio": {
      "write": 0.8138544594889251
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0746775049655362,
    "p99_ratio": {
      "write": 0.9715024804828097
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
    "wall_seconds": 6.681240865,
    "goodput_successful_per_second": 149.6727958482305,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 52.699817,
        "p95_ms": 58.525242,
        "p99_ms": 68.687501,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 52.699817,
            "p95_ms": 58.525242,
            "p99_ms": 68.687501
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
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.725952,
    "sql_cumulative_exec_ms": 3134.0729320000028,
    "max_statement_exec_ms": 7.804862,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.488632,
        "median_ms": 0.488632,
        "max_ms": 0.488632
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.398712,
        "median_ms": 0.398712,
        "max_ms": 0.398712
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.08886300000000001,
        "median_ms": 0.08886300000000001,
        "max_ms": 0.08886300000000001
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00030199999999999997,
        "median_ms": 0.00030199999999999997,
        "max_ms": 0.00030199999999999997
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.935905552,
        "median_ms": 4.758533,
        "max_ms": 23.586495
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.420898207,
        "median_ms": 0.403953,
        "max_ms": 1.800913
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.017542077,
        "median_ms": 0.986756,
        "max_ms": 2.456916
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.710362534,
        "median_ms": 0.6703239999999999,
        "max_ms": 8.138998999999998
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.95021595,
        "median_ms": 0.910517,
        "max_ms": 4.093051
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.834265536,
        "median_ms": 1.7470075,
        "max_ms": 12.797547
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000941361,
        "median_ms": 0.000734,
        "max_ms": 0.029074
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.354708049,
        "median_ms": 5.166631,
        "max_ms": 24.27568
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.005064822,
        "median_ms": 0.0039145,
        "max_ms": 0.256556
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.144474235,
        "median_ms": 0.133957,
        "max_ms": 1.580402
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.984271673,
        "median_ms": 4.803315,
        "max_ms": 23.629725
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.216870785,
        "median_ms": 0.1894135,
        "max_ms": 5.303112
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002839803,
        "median_ms": 0.002784,
        "max_ms": 0.028414
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.858225404,
        "median_ms": 5.6637845,
        "max_ms": 24.720540999999997
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000977965,
        "median_ms": 0.000773,
        "max_ms": 0.058941
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137987346,
        "median_ms": 0.132354,
        "max_ms": 0.43834100000000004
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028725235000000002,
        "median_ms": 0.0251555,
        "max_ms": 0.11480499999999999
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.242636246,
        "median_ms": 0.22008100000000003,
        "max_ms": 1.7367750000000002
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.433959493,
        "median_ms": 5.2425525,
        "max_ms": 24.354988000000002
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012798594,
        "median_ms": 0.011249,
        "max_ms": 0.160687
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.488917332,
        "median_ms": 6.2765889999999995,
        "max_ms": 25.306704999999997
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038433543,
        "median_ms": 0.035422999999999996,
        "max_ms": 0.331719
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.559574087,
        "median_ms": 0.5247904999999999,
        "max_ms": 4.1359200000000005
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.89048105,
        "median_ms": 5.7026635,
        "max_ms": 24.746011
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.579503922,
    "goodput_successful_per_second": 151.98714247380914,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 52.241991,
        "p95_ms": 56.562363,
        "p99_ms": 61.668841,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 52.241991,
            "p95_ms": 56.562363,
            "p99_ms": 61.668841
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
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.596441,
    "sql_cumulative_exec_ms": 3104.557276,
    "max_statement_exec_ms": 6.591284,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.508081,
        "median_ms": 0.508081,
        "max_ms": 0.508081
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.396497,
        "median_ms": 0.396497,
        "max_ms": 0.396497
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.11026899999999999,
        "median_ms": 0.11026899999999999,
        "max_ms": 0.11026899999999999
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000236,
        "median_ms": 0.000236,
        "max_ms": 0.000236
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.83201819,
        "median_ms": 4.694643,
        "max_ms": 16.224299000000002
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.414234951,
        "median_ms": 0.3912105,
        "max_ms": 2.8435230000000002
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.990706525,
        "median_ms": 0.9617305,
        "max_ms": 3.0740339999999997
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.680198654,
        "median_ms": 0.6545110000000001,
        "max_ms": 2.1393470000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.933481937,
        "median_ms": 0.880438,
        "max_ms": 3.6628390000000004
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.810945214,
        "median_ms": 1.7413315,
        "max_ms": 7.242503
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001148125,
        "median_ms": 0.0006795,
        "max_ms": 0.26491699999999996
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.226417231,
        "median_ms": 5.071542,
        "max_ms": 16.715387000000003
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004801036,
        "median_ms": 0.0038385,
        "max_ms": 0.10888
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.141535099,
        "median_ms": 0.13423200000000002,
        "max_ms": 0.717673
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.879632534,
        "median_ms": 4.739219,
        "max_ms": 16.263269
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.196421013,
        "median_ms": 0.1865375,
        "max_ms": 1.541786
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002920607,
        "median_ms": 0.0026899999999999997,
        "max_ms": 0.088444
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.734840413,
        "median_ms": 5.5787770000000005,
        "max_ms": 17.227918
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000836562,
        "median_ms": 0.0006889999999999999,
        "max_ms": 0.026930000000000003
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137824981,
        "median_ms": 0.130517,
        "max_ms": 0.43470899999999996
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.02934689,
        "median_ms": 0.0248515,
        "max_ms": 0.290702
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.243233254,
        "median_ms": 0.222331,
        "max_ms": 1.998475
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.310357201,
        "median_ms": 5.150777,
        "max_ms": 16.829592
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012141375,
        "median_ms": 0.0109095,
        "max_ms": 0.092985
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.385526815,
        "median_ms": 6.206749,
        "max_ms": 17.99814
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040058807,
        "median_ms": 0.035139500000000004,
        "max_ms": 0.355923
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.573385531,
        "median_ms": 0.541442,
        "max_ms": 4.6186300000000005
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.771673745,
        "median_ms": 5.6095905,
        "max_ms": 17.279102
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
    "wall_seconds": 6.215865511,
    "goodput_successful_per_second": 160.87864163571993,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 49.420479,
        "p95_ms": 53.100918,
        "p99_ms": 55.901629,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 49.420479,
            "p95_ms": 53.100918,
            "p99_ms": 55.901629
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
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.162802,
    "sql_cumulative_exec_ms": 2483.0720640000004,
    "max_statement_exec_ms": 2.641699,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.446677,
        "median_ms": 0.446677,
        "max_ms": 0.446677
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.353619,
        "median_ms": 0.353619,
        "max_ms": 0.353619
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.091766,
        "median_ms": 0.091766,
        "max_ms": 0.091766
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000339,
        "median_ms": 0.000339,
        "max_ms": 0.000339
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.437452476,
        "median_ms": 4.3608695,
        "max_ms": 10.876382
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.446794341,
        "median_ms": 0.428023,
        "max_ms": 3.539351
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.014192199,
        "median_ms": 0.9866345,
        "max_ms": 2.247724
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.730067325,
        "median_ms": 0.7108285000000001,
        "max_ms": 2.6432510000000002
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.971370436,
        "median_ms": 0.9364655,
        "max_ms": 3.817257
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.272719086,
        "median_ms": 1.232057,
        "max_ms": 4.866198000000001
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000947829,
        "median_ms": 0.0007344999999999999,
        "max_ms": 0.023316
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.848509299,
        "median_ms": 4.770263999999999,
        "max_ms": 11.322572
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004388323,
        "median_ms": 0.0038325,
        "max_ms": 0.082618
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.140912075,
        "median_ms": 0.1321445,
        "max_ms": 0.664638
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.488270876,
        "median_ms": 4.41662,
        "max_ms": 10.91596
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.210931166,
        "median_ms": 0.2019775,
        "max_ms": 1.334439
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002830696,
        "median_ms": 0.002672,
        "max_ms": 0.09940199999999999
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.360207606,
        "median_ms": 5.271005,
        "max_ms": 12.628810000000001
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001829119,
        "median_ms": 0.0008055,
        "max_ms": 0.942746
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138781639,
        "median_ms": 0.13303800000000002,
        "max_ms": 0.41313
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029042416,
        "median_ms": 0.024912999999999998,
        "max_ms": 0.120729
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.245469513,
        "median_ms": 0.228364,
        "max_ms": 1.5333320000000001
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.931095055,
        "median_ms": 4.849628000000001,
        "max_ms": 11.419673
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012801909,
        "median_ms": 0.011280499999999999,
        "max_ms": 0.26606399999999997
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.018118817,
        "median_ms": 5.902260999999999,
        "max_ms": 14.564072000000001
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040816551,
        "median_ms": 0.035443,
        "max_ms": 1.219131
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.579534959,
        "median_ms": 0.55052,
        "max_ms": 3.512079
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.39734804,
        "median_ms": 5.3063125,
        "max_ms": 12.648526
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.122305428,
    "goodput_successful_per_second": 163.3371630605947,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 48.68986,
        "p95_ms": 52.800497,
        "p99_ms": 59.911432,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 48.68986,
            "p95_ms": 52.800497,
            "p99_ms": 59.911432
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
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 1256,
      "expected": 1256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.082026,
    "sql_cumulative_exec_ms": 2466.704568999999,
    "max_statement_exec_ms": 2.261377,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.522308,
        "median_ms": 0.522308,
        "max_ms": 0.522308
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.40916800000000003,
        "median_ms": 0.40916800000000003,
        "max_ms": 0.40916800000000003
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.09554900000000001,
        "median_ms": 0.09554900000000001,
        "max_ms": 0.09554900000000001
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.0005239999999999999,
        "median_ms": 0.0005239999999999999,
        "max_ms": 0.0005239999999999999
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.394445796,
        "median_ms": 4.254113,
        "max_ms": 15.88889
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.439251493,
        "median_ms": 0.415642,
        "max_ms": 1.908487
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.011630322,
        "median_ms": 0.9706625,
        "max_ms": 2.6690519999999998
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.738153745,
        "median_ms": 0.6947194999999999,
        "max_ms": 11.419246
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.935889012,
        "median_ms": 0.8919969999999999,
        "max_ms": 2.646029
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.267306111,
        "median_ms": 1.216663,
        "max_ms": 3.796252
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000856691,
        "median_ms": 0.00067,
        "max_ms": 0.012869
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.80176622,
        "median_ms": 4.6432104999999995,
        "max_ms": 16.258116
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004373216,
        "median_ms": 0.003724,
        "max_ms": 0.067423
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.139990261,
        "median_ms": 0.1306865,
        "max_ms": 1.06393
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.441061716,
        "median_ms": 4.2968435,
        "max_ms": 15.917435000000001
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.212440932,
        "median_ms": 0.199855,
        "max_ms": 1.753639
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002695125,
        "median_ms": 0.0026445,
        "max_ms": 0.026964000000000002
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.288229995,
        "median_ms": 5.1358805,
        "max_ms": 16.700027
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000901498,
        "median_ms": 0.0007475,
        "max_ms": 0.07347300000000001
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.135114047,
        "median_ms": 0.127017,
        "max_ms": 0.723539
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028873747,
        "median_ms": 0.024108499999999998,
        "max_ms": 0.21023999999999998
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.230387946,
        "median_ms": 0.2176575,
        "max_ms": 0.795463
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.879215082,
        "median_ms": 4.7214225,
        "max_ms": 16.309531
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012545376,
        "median_ms": 0.011071500000000001,
        "max_ms": 0.146909
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.935309606,
        "median_ms": 5.7732705,
        "max_ms": 17.363246999999998
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039181471,
        "median_ms": 0.0333145,
        "max_ms": 0.352405
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.573702178,
        "median_ms": 0.5385365,
        "max_ms": 2.6738399999999998
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.322029728,
        "median_ms": 5.171253500000001,
        "max_ms": 16.718352999999997
      }
    },
    "profile_dropped": 0
  }
]
```

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0868127970777381,
    "p99_ratio": {
      "read": 0.88559707247293,
      "write": 0.9240563090873121
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0595294148018022,
    "p99_ratio": {
      "read": 0.87991268138694,
      "write": 1.042942127610854
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 4,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.562088027,
    "goodput_successful_per_second": 280.73421892445555,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.026826,
        "p95_ms": 7.717325,
        "p99_ms": 9.089173,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.026826,
            "p95_ms": 7.717325,
            "p99_ms": 9.089173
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 26.529565,
        "p95_ms": 41.15047,
        "p99_ms": 49.308915,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.529565,
            "p95_ms": 41.15047,
            "p99_ms": 49.308915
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.331902,
    "sql_cumulative_exec_ms": 1907.6353839999997,
    "max_statement_exec_ms": 7.756509,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 134,
        "mean_ms": 0.6477299477611941,
        "median_ms": 0.5751915,
        "max_ms": 2.940698
      },
      "passport-compute:decode": {
        "count": 134,
        "mean_ms": 0.528079776119403,
        "median_ms": 0.465899,
        "max_ms": 2.846981
      },
      "passport-compute:serialize": {
        "count": 134,
        "mean_ms": 0.11835463432835822,
        "median_ms": 0.10168050000000001,
        "max_ms": 0.761349
      },
      "passport-compute:finish": {
        "count": 134,
        "mean_ms": 0.0004222089552238806,
        "median_ms": 0.0003965,
        "max_ms": 0.002168
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.205577286,
        "median_ms": 4.842179,
        "max_ms": 18.016254999999997
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.448024054,
        "median_ms": 0.40656000000000003,
        "max_ms": 2.5622309999999997
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.072029658,
        "median_ms": 0.9870920000000001,
        "max_ms": 7.121801
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.745229052,
        "median_ms": 0.6714070000000001,
        "max_ms": 3.5485870000000004
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.03082249,
        "median_ms": 0.931828,
        "max_ms": 4.985294000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.907194008,
        "median_ms": 1.7749484999999998,
        "max_ms": 8.636171999999998
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000982546,
        "median_ms": 0.000809,
        "max_ms": 0.025592
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.655895926,
        "median_ms": 5.2498605000000005,
        "max_ms": 19.053295000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005014982,
        "median_ms": 0.0039429999999999995,
        "max_ms": 0.089991
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.168849832,
        "median_ms": 0.1338905,
        "max_ms": 2.8306389999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.256600202,
        "median_ms": 4.8873865,
        "max_ms": 18.082181
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.220841856,
        "median_ms": 0.19531900000000002,
        "max_ms": 2.131499
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003390966,
        "median_ms": 0.002758,
        "max_ms": 0.21200400000000003
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.221016026,
        "median_ms": 5.771817499999999,
        "max_ms": 20.138194000000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00096644,
        "median_ms": 0.0007155,
        "max_ms": 0.093101
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14466627,
        "median_ms": 0.13424949999999997,
        "max_ms": 0.49474700000000005
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030253112,
        "median_ms": 0.0257005,
        "max_ms": 0.257927
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.294369626,
        "median_ms": 0.2299095,
        "max_ms": 3.375162
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.73672143,
        "median_ms": 5.3348295,
        "max_ms": 19.129306
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012880352,
        "median_ms": 0.010922999999999999,
        "max_ms": 0.073443
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.918995204,
        "median_ms": 6.380075,
        "max_ms": 24.22748
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039377352,
        "median_ms": 0.0348855,
        "max_ms": 0.217882
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.621973694,
        "median_ms": 0.545677,
        "max_ms": 4.572617999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.25721694,
        "median_ms": 5.8071755,
        "max_ms": 20.226492
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.557742314,
    "goodput_successful_per_second": 281.0771303095562,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.071,
        "p95_ms": 7.6656010000000006,
        "p99_ms": 9.41151,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.071,
            "p95_ms": 7.6656010000000006,
            "p99_ms": 9.41151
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 26.57027,
        "p95_ms": 40.776227999999996,
        "p99_ms": 48.317237999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.57027,
            "p95_ms": 40.776227999999996,
            "p99_ms": 48.317237999999996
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.362341,
    "sql_cumulative_exec_ms": 1909.7596940000003,
    "max_statement_exec_ms": 8.242242000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 135,
        "mean_ms": 0.6617027851851852,
        "median_ms": 0.607558,
        "max_ms": 3.6953099999999997
      },
      "passport-compute:decode": {
        "count": 135,
        "mean_ms": 0.5384692148148148,
        "median_ms": 0.499957,
        "max_ms": 3.588331
      },
      "passport-compute:serialize": {
        "count": 135,
        "mean_ms": 0.12197177037037037,
        "median_ms": 0.109336,
        "max_ms": 0.467306
      },
      "passport-compute:finish": {
        "count": 135,
        "mean_ms": 0.00038085185185185184,
        "median_ms": 0.000348,
        "max_ms": 0.002012
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.230129428,
        "median_ms": 4.839352,
        "max_ms": 18.186324
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.440784252,
        "median_ms": 0.40088099999999993,
        "max_ms": 2.443908
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.04647085,
        "median_ms": 0.976402,
        "max_ms": 3.525782
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.752762532,
        "median_ms": 0.6798795,
        "max_ms": 3.813188
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.048789472,
        "median_ms": 0.9246064999999999,
        "max_ms": 4.128909
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.938985124,
        "median_ms": 1.7698705000000001,
        "max_ms": 8.990092
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001086902,
        "median_ms": 0.0008320000000000001,
        "max_ms": 0.021209
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.689072926,
        "median_ms": 5.2247035,
        "max_ms": 19.069025
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005229414,
        "median_ms": 0.004161,
        "max_ms": 0.200024
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.170874136,
        "median_ms": 0.1371245,
        "max_ms": 2.601421
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.284336052,
        "median_ms": 4.8911985,
        "max_ms": 18.225894
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.223903914,
        "median_ms": 0.186311,
        "max_ms": 2.627748
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003487292,
        "median_ms": 0.00271,
        "max_ms": 0.261148
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.227218902,
        "median_ms": 5.753449999999999,
        "max_ms": 20.118517999999998
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000798698,
        "median_ms": 0.0007465,
        "max_ms": 0.015449000000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14107921,
        "median_ms": 0.13230450000000002,
        "max_ms": 0.587446
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02976917,
        "median_ms": 0.0253525,
        "max_ms": 0.46675500000000003
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.265494636,
        "median_ms": 0.2281685,
        "max_ms": 2.024376
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.776945888,
        "median_ms": 5.3098315,
        "max_ms": 19.134956000000003
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01205424,
        "median_ms": 0.010348999999999999,
        "max_ms": 0.152586
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.896796024,
        "median_ms": 6.364844,
        "max_ms": 22.938976
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043900486,
        "median_ms": 0.035727999999999996,
        "max_ms": 1.6176350000000002
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.585775886,
        "median_ms": 0.5433920000000001,
        "max_ms": 3.154835
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.266674714,
        "median_ms": 5.8017395,
        "max_ms": 20.1374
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
    "trial": 5,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.277554365,
    "goodput_successful_per_second": 305.10554170472165,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.73402,
        "p95_ms": 6.684175,
        "p99_ms": 8.049344999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.73402,
            "p95_ms": 6.684175,
            "p99_ms": 8.049344999999999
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 24.338216,
        "p95_ms": 39.994971,
        "p99_ms": 45.564214,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.338216,
            "p95_ms": 39.994971,
            "p99_ms": 45.564214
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.031393,
    "sql_cumulative_exec_ms": 1529.7323329999995,
    "max_statement_exec_ms": 4.500683,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 130,
        "mean_ms": 0.6599831846153846,
        "median_ms": 0.5581879999999999,
        "max_ms": 2.2185230000000002
      },
      "passport-compute:decode": {
        "count": 130,
        "mean_ms": 0.5444713538461539,
        "median_ms": 0.4625165,
        "max_ms": 2.1245130000000003
      },
      "passport-compute:serialize": {
        "count": 130,
        "mean_ms": 0.11435866923076923,
        "median_ms": 0.0869405,
        "max_ms": 1.048639
      },
      "passport-compute:finish": {
        "count": 130,
        "mean_ms": 0.0002798,
        "median_ms": 0.00025949999999999997,
        "max_ms": 0.000545
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.676774638,
        "median_ms": 4.3908615,
        "max_ms": 16.547019
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.474091342,
        "median_ms": 0.4288445,
        "max_ms": 5.108289
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.070193308,
        "median_ms": 0.9921725,
        "max_ms": 5.4930129999999995
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.7649417,
        "median_ms": 0.717974,
        "max_ms": 2.263668
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.032403902,
        "median_ms": 0.9426924999999999,
        "max_ms": 4.793325
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.332721716,
        "median_ms": 1.235227,
        "max_ms": 5.612268
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001028214,
        "median_ms": 0.0007205,
        "max_ms": 0.02722
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.142790658,
        "median_ms": 4.788755500000001,
        "max_ms": 17.658782000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005416176,
        "median_ms": 0.0037745,
        "max_ms": 0.254262
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.153944138,
        "median_ms": 0.13451000000000002,
        "max_ms": 2.010298
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.731164242,
        "median_ms": 4.440125999999999,
        "max_ms": 16.581287
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.248133086,
        "median_ms": 0.2109675,
        "max_ms": 3.0444080000000002
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002852886,
        "median_ms": 0.00268,
        "max_ms": 0.045349999999999994
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.678322904,
        "median_ms": 5.2821295,
        "max_ms": 19.093002000000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00119675,
        "median_ms": 0.0008165,
        "max_ms": 0.091346
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.13897858,
        "median_ms": 0.1320195,
        "max_ms": 0.387842
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029017106,
        "median_ms": 0.024471,
        "max_ms": 0.138494
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.262698946,
        "median_ms": 0.2214865,
        "max_ms": 2.201099
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.232717498,
        "median_ms": 4.873844,
        "max_ms": 17.861060000000002
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012378102,
        "median_ms": 0.010782,
        "max_ms": 0.086913
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.358299618,
        "median_ms": 5.9007375,
        "max_ms": 23.013912
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03842455,
        "median_ms": 0.034403,
        "max_ms": 0.292075
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.602448148,
        "median_ms": 0.535179,
        "max_ms": 4.407063999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.71694894,
        "median_ms": 5.3249344999999995,
        "max_ms": 19.112275
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.357851386,
    "goodput_successful_per_second": 297.80948739105395,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.4283339999999995,
        "p95_ms": 7.427111999999999,
        "p99_ms": 8.281307,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.4283339999999995,
            "p95_ms": 7.427111999999999,
            "p99_ms": 8.281307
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 24.460725,
        "p95_ms": 41.190633999999996,
        "p99_ms": 50.392083,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.460725,
            "p95_ms": 41.190633999999996,
            "p99_ms": 50.392083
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.130902,
    "sql_cumulative_exec_ms": 1573.2258050000005,
    "max_statement_exec_ms": 4.583505,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 131,
        "mean_ms": 0.6648941984732825,
        "median_ms": 0.628282,
        "max_ms": 2.205535
      },
      "passport-compute:decode": {
        "count": 131,
        "mean_ms": 0.537701572519084,
        "median_ms": 0.498104,
        "max_ms": 2.0751630000000003
      },
      "passport-compute:serialize": {
        "count": 131,
        "mean_ms": 0.12592651145038167,
        "median_ms": 0.106127,
        "max_ms": 0.43780600000000003
      },
      "passport-compute:finish": {
        "count": 131,
        "mean_ms": 0.0003558167938931298,
        "median_ms": 0.000329,
        "max_ms": 0.000702
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.761121568,
        "median_ms": 4.306665,
        "max_ms": 19.327886
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.486073764,
        "median_ms": 0.422736,
        "max_ms": 3.007029
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.062651476,
        "median_ms": 0.9787519999999998,
        "max_ms": 4.757379
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.803190304,
        "median_ms": 0.699022,
        "max_ms": 4.302582
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.082721894,
        "median_ms": 0.9311615,
        "max_ms": 6.527196
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.324109448,
        "median_ms": 1.2091775,
        "max_ms": 4.246411
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000884802,
        "median_ms": 0.000722,
        "max_ms": 0.018761
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.2499946,
        "median_ms": 4.7194595,
        "max_ms": 20.065071
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00445592,
        "median_ms": 0.003816,
        "max_ms": 0.113068
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.16280307,
        "median_ms": 0.13624799999999998,
        "max_ms": 1.390161
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.809308442,
        "median_ms": 4.348762000000001,
        "max_ms": 19.383605000000003
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.269080456,
        "median_ms": 0.2035355,
        "max_ms": 3.200428
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003014714,
        "median_ms": 0.0026275,
        "max_ms": 0.06892
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.79218246,
        "median_ms": 5.2021565,
        "max_ms": 21.669575
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000864714,
        "median_ms": 0.00077,
        "max_ms": 0.021773999999999998
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.1393506,
        "median_ms": 0.12995650000000003,
        "max_ms": 0.574772
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028879148,
        "median_ms": 0.02451,
        "max_ms": 0.09854299999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.2767066,
        "median_ms": 0.21938950000000002,
        "max_ms": 2.319869
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.331207376,
        "median_ms": 4.793023,
        "max_ms": 20.140697999999997
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013956002,
        "median_ms": 0.0112035,
        "max_ms": 0.30283099999999996
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.508452718,
        "median_ms": 5.843579999999999,
        "max_ms": 23.172441
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041188262,
        "median_ms": 0.035167000000000004,
        "max_ms": 0.411483
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.638725978,
        "median_ms": 0.5423385,
        "max_ms": 4.079905
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.828133482,
        "median_ms": 5.241007999999999,
        "max_ms": 21.688493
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
    "goodput_ratio": 1.1126324979958018,
    "p99_ratio": {
      "read": 4.030688640875176,
      "write": 1.1303504831118272
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0631837960941375,
    "p99_ratio": {
      "read": 1.194949018722607,
      "write": 0.9673882549785676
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
    "wall_seconds": 3.71413997,
    "goodput_successful_per_second": 269.2413339500503,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.908439999999999,
        "p95_ms": 22.17436,
        "p99_ms": 25.031769999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.908439999999999,
            "p95_ms": 22.17436,
            "p99_ms": 25.031769999999998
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 111.68288,
        "p95_ms": 150.84852700000002,
        "p99_ms": 249.832323,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.68288,
            "p95_ms": 150.84852700000002,
            "p99_ms": 249.832323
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.377339,
    "sql_cumulative_exec_ms": 1822.8476619999992,
    "max_statement_exec_ms": 11.67672,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 40,
        "mean_ms": 0.8227199,
        "median_ms": 0.569812,
        "max_ms": 4.984864
      },
      "passport-compute:decode": {
        "count": 40,
        "mean_ms": 0.6230574249999999,
        "median_ms": 0.4696185,
        "max_ms": 4.4391
      },
      "passport-compute:serialize": {
        "count": 40,
        "mean_ms": 0.1977856,
        "median_ms": 0.102735,
        "max_ms": 2.752671
      },
      "passport-compute:finish": {
        "count": 40,
        "mean_ms": 0.00099225,
        "median_ms": 0.0003725,
        "max_ms": 0.024715
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.413690044,
        "median_ms": 4.9650715000000005,
        "max_ms": 26.099686000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.452843268,
        "median_ms": 0.4023175,
        "max_ms": 2.877753
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.128534738,
        "median_ms": 0.990982,
        "max_ms": 5.627499
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.778749268,
        "median_ms": 0.6841605,
        "max_ms": 4.509787
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.088541062,
        "median_ms": 0.9291484999999999,
        "max_ms": 9.933713000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.961969976,
        "median_ms": 1.7863959999999999,
        "max_ms": 11.643158000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00102758,
        "median_ms": 0.0008335,
        "max_ms": 0.013016999999999999
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.907040366,
        "median_ms": 5.424633,
        "max_ms": 31.014205999999998
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004855966,
        "median_ms": 0.003976,
        "max_ms": 0.106942
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.181153872,
        "median_ms": 0.14087,
        "max_ms": 3.863492
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.467360632,
        "median_ms": 5.0224975,
        "max_ms": 26.584633999999998
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.249187684,
        "median_ms": 0.19938099999999997,
        "max_ms": 5.940443999999999
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003369322,
        "median_ms": 0.002804,
        "max_ms": 0.086284
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.497566786,
        "median_ms": 5.9903345,
        "max_ms": 33.230012
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00117254,
        "median_ms": 0.0007685,
        "max_ms": 0.179925
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.15005973,
        "median_ms": 0.13068000000000002,
        "max_ms": 1.498722
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030628454,
        "median_ms": 0.0260455,
        "max_ms": 0.185113
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.310090348,
        "median_ms": 0.238628,
        "max_ms": 3.46073
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.99065208,
        "median_ms": 5.5111115,
        "max_ms": 31.171801
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013852014,
        "median_ms": 0.010475,
        "max_ms": 0.539973
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.223120872,
        "median_ms": 6.637197499999999,
        "max_ms": 36.150447
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039017858,
        "median_ms": 0.0342355,
        "max_ms": 0.36926
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.653517886,
        "median_ms": 0.5517045,
        "max_ms": 4.1185350000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.530191654,
        "median_ms": 6.0193985,
        "max_ms": 33.257868
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.435548196,
    "goodput_successful_per_second": 291.07436221220746,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.044732,
        "p95_ms": 10.133786,
        "p99_ms": 11.553358999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.044732,
            "p95_ms": 10.133786,
            "p99_ms": 11.553358999999999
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 105.023533,
        "p95_ms": 124.925903,
        "p99_ms": 199.531641,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 105.023533,
            "p95_ms": 124.925903,
            "p99_ms": 199.531641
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.889498,
    "sql_cumulative_exec_ms": 1672.457314999999,
    "max_statement_exec_ms": 10.816768,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 36,
        "mean_ms": 0.6928564444444445,
        "median_ms": 0.6804865,
        "max_ms": 1.1291980000000001
      },
      "passport-compute:decode": {
        "count": 36,
        "mean_ms": 0.5617592777777778,
        "median_ms": 0.5425165000000001,
        "max_ms": 0.992047
      },
      "passport-compute:serialize": {
        "count": 36,
        "mean_ms": 0.12972933333333334,
        "median_ms": 0.1299995,
        "max_ms": 0.26472300000000004
      },
      "passport-compute:finish": {
        "count": 36,
        "mean_ms": 0.0004310277777777778,
        "median_ms": 0.00038750000000000004,
        "max_ms": 0.001275
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.041971854,
        "median_ms": 4.752764,
        "max_ms": 23.832202
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.458020148,
        "median_ms": 0.398052,
        "max_ms": 14.514375
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.030373848,
        "median_ms": 0.9636195,
        "max_ms": 5.256049
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.697743254,
        "median_ms": 0.6558025000000001,
        "max_ms": 2.5280709999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.982544534,
        "median_ms": 0.9114275000000001,
        "max_ms": 4.847424999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.870983078,
        "median_ms": 1.753667,
        "max_ms": 11.449981
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00105001,
        "median_ms": 0.0007410000000000001,
        "max_ms": 0.073625
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.484279332,
        "median_ms": 5.140919,
        "max_ms": 26.594138
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005413742,
        "median_ms": 0.003999,
        "max_ms": 0.24013600000000002
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.15680964,
        "median_ms": 0.135175,
        "max_ms": 1.9726129999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.093498406,
        "median_ms": 4.795154,
        "max_ms": 23.865539000000002
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22443744,
        "median_ms": 0.194032,
        "max_ms": 2.593524
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002976064,
        "median_ms": 0.002829,
        "max_ms": 0.027090999999999997
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.00382049,
        "median_ms": 5.6182145000000006,
        "max_ms": 27.722421
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000978364,
        "median_ms": 0.000729,
        "max_ms": 0.028324
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.138539152,
        "median_ms": 0.1293185,
        "max_ms": 0.508411
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029025454,
        "median_ms": 0.025349499999999997,
        "max_ms": 0.084893
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.251055184,
        "median_ms": 0.21865800000000002,
        "max_ms": 2.0574120000000002
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.570317,
        "median_ms": 5.224745,
        "max_ms": 26.665391
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012565734,
        "median_ms": 0.010646,
        "max_ms": 0.127746
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.672479016,
        "median_ms": 6.2578315,
        "max_ms": 33.166056
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04150131,
        "median_ms": 0.0354655,
        "max_ms": 0.39783599999999997
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.592227242,
        "median_ms": 0.5495030000000001,
        "max_ms": 5.395017999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.038265136,
        "median_ms": 5.653973000000001,
        "max_ms": 27.741771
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
    "wall_seconds": 3.33815521,
    "goodput_successful_per_second": 299.56665795656636,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.034231,
        "p95_ms": 10.222368000000001,
        "p99_ms": 100.895271,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.034231,
            "p95_ms": 10.222368000000001,
            "p99_ms": 100.895271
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 98.01007800000001,
        "p95_ms": 138.88425600000002,
        "p99_ms": 282.39808700000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 98.01007800000001,
            "p95_ms": 138.88425600000002,
            "p99_ms": 282.39808700000003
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.777111,
    "sql_cumulative_exec_ms": 1343.0840810000004,
    "max_statement_exec_ms": 3.8184069999999997,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.7138558947368421,
        "median_ms": 0.5102650000000001,
        "max_ms": 2.885307
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.5583945263157895,
        "median_ms": 0.408254,
        "max_ms": 2.6161130000000004
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.15426181578947368,
        "median_ms": 0.09598599999999999,
        "max_ms": 0.9647129999999999
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.00031726315789473686,
        "median_ms": 0.000301,
        "max_ms": 0.000565
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.779974618,
        "median_ms": 4.326916,
        "max_ms": 99.732058
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.452473676,
        "median_ms": 0.41366,
        "max_ms": 3.185421
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.059345534,
        "median_ms": 0.983831,
        "max_ms": 4.532309
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.757011592,
        "median_ms": 0.698222,
        "max_ms": 4.502919
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.201166546,
        "median_ms": 0.926266,
        "max_ms": 94.760267
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.307656914,
        "median_ms": 1.2138240000000002,
        "max_ms": 7.658474
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000944682,
        "median_ms": 0.0007105,
        "max_ms": 0.022968000000000002
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.230977916,
        "median_ms": 4.727208,
        "max_ms": 100.201484
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004741518,
        "median_ms": 0.003789,
        "max_ms": 0.088445
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.150069856,
        "median_ms": 0.13243899999999997,
        "max_ms": 1.679617
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.825349904,
        "median_ms": 4.366707,
        "max_ms": 99.769258
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.24678381,
        "median_ms": 0.2091715,
        "max_ms": 3.0990219999999997
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00288411,
        "median_ms": 0.0027115,
        "max_ms": 0.024032
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.769204326,
        "median_ms": 5.235284500000001,
        "max_ms": 101.181861
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000918326,
        "median_ms": 0.0008110000000000001,
        "max_ms": 0.045058
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.138537896,
        "median_ms": 0.1286815,
        "max_ms": 0.473721
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029080992,
        "median_ms": 0.024653,
        "max_ms": 0.112106
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.275869238,
        "median_ms": 0.224025,
        "max_ms": 4.02225
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.310584224,
        "median_ms": 4.814119,
        "max_ms": 100.291804
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012876108,
        "median_ms": 0.010614499999999999,
        "max_ms": 0.144627
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.48653413,
        "median_ms": 5.871409,
        "max_ms": 103.738753
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042855974,
        "median_ms": 0.034109,
        "max_ms": 1.816945
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.640847134,
        "median_ms": 0.562187,
        "max_ms": 7.344883
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.802244798,
        "median_ms": 5.2757595,
        "max_ms": 101.206011
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.231377499,
    "goodput_successful_per_second": 309.4655453624547,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.94141,
        "p95_ms": 11.12647,
        "p99_ms": 13.805674999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.94141,
            "p95_ms": 11.12647,
            "p99_ms": 13.805674999999999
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
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 99.067924,
        "p95_ms": 109.338803,
        "p99_ms": 193.02456600000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.067924,
            "p95_ms": 109.338803,
            "p99_ms": 193.02456600000002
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
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.680149,
    "sql_cumulative_exec_ms": 1355.1394669999997,
    "max_statement_exec_ms": 6.068008,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.6735343947368421,
        "median_ms": 0.6066545000000001,
        "max_ms": 1.6000590000000001
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.5460774736842106,
        "median_ms": 0.482433,
        "max_ms": 1.5058859999999998
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.12614023684210526,
        "median_ms": 0.1205745,
        "max_ms": 0.319076
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.00036886842105263157,
        "median_ms": 0.000353,
        "max_ms": 0.000616
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.572356242,
        "median_ms": 4.3601475,
        "max_ms": 19.298906000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.45193518,
        "median_ms": 0.4240925,
        "max_ms": 3.1149400000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.047089098,
        "median_ms": 0.9972179999999999,
        "max_ms": 3.318705
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.746424856,
        "median_ms": 0.7102605,
        "max_ms": 3.670159
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.997906726,
        "median_ms": 0.9372285,
        "max_ms": 5.056
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.32669685,
        "median_ms": 1.232639,
        "max_ms": 7.584865
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000965316,
        "median_ms": 0.000852,
        "max_ms": 0.013339
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.010173284,
        "median_ms": 4.760387,
        "max_ms": 20.146023999999997
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004676494,
        "median_ms": 0.003929,
        "max_ms": 0.16370600000000002
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.146802508,
        "median_ms": 0.13333050000000002,
        "max_ms": 2.3574759999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.628511678,
        "median_ms": 4.407961,
        "max_ms": 19.327645
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.226047158,
        "median_ms": 0.2011995,
        "max_ms": 2.264313
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002868166,
        "median_ms": 0.0027045,
        "max_ms": 0.026931
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.558764324,
        "median_ms": 5.2797455,
        "max_ms": 22.961726
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000998418,
        "median_ms": 0.0007685,
        "max_ms": 0.055215
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.143509726,
        "median_ms": 0.13530499999999998,
        "max_ms": 0.576407
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031344314,
        "median_ms": 0.024685,
        "max_ms": 0.270688
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.271775234,
        "median_ms": 0.2362765,
        "max_ms": 2.673201
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.09823703,
        "median_ms": 4.846808,
        "max_ms": 20.221716
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011703986,
        "median_ms": 0.010401,
        "max_ms": 0.135342
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.244534712,
        "median_ms": 5.966378,
        "max_ms": 26.041124
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042785804,
        "median_ms": 0.036556,
        "max_ms": 0.273161
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.603922336,
        "median_ms": 0.5581715,
        "max_ms": 3.37443
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.597318046,
        "median_ms": 5.3282215,
        "max_ms": 22.982408
      }
    },
    "profile_dropped": 0
  }
]
```
