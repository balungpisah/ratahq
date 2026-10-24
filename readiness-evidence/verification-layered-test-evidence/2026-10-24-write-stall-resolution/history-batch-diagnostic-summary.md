# history-batch-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 148.446 → 170.068 (+14.57%) | — | 60.843 → 55.532 (-8.73%) |
| mix/8 | 278.071 → 307.180 (+10.47%) | 8.782 → 8.971 (+2.15%) | 58.082 → 46.552 (-19.85%) |
| mix/32 | 287.471 → 326.163 (+13.46%) | 11.350 → 61.399 (+440.96%) | 207.093 → 230.383 (+11.25%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1342130951864293,
    "p99_ratio": {
      "write": 0.8802834672860287
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1573183235335744,
    "p99_ratio": {
      "write": 0.9454632008712938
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
    "wall_seconds": 6.673591058,
    "goodput_successful_per_second": 149.84436284888105,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.238476,
        "p95_ms": 57.769466,
        "p99_ms": 61.148079,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.238476,
            "p95_ms": 57.769466,
            "p99_ms": 61.148079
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.640057,
    "sql_cumulative_exec_ms": 3130.2108309999985,
    "max_statement_exec_ms": 6.299207,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.460563,
        "median_ms": 0.460563,
        "max_ms": 0.460563
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.36785799999999996,
        "median_ms": 0.36785799999999996,
        "max_ms": 0.36785799999999996
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.09126000000000001,
        "median_ms": 0.09126000000000001,
        "max_ms": 0.09126000000000001
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00066,
        "median_ms": 0.00066,
        "max_ms": 0.00066
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.884094625,
        "median_ms": 4.736499499999999,
        "max_ms": 13.869918
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.424829657,
        "median_ms": 0.402358,
        "max_ms": 2.115363
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.005173398,
        "median_ms": 0.9682580000000001,
        "max_ms": 2.7047220000000003
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.694379393,
        "median_ms": 0.6609935,
        "max_ms": 2.3289429999999998
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.9330399,
        "median_ms": 0.8909085000000001,
        "max_ms": 5.502665
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.824334833,
        "median_ms": 1.7589380000000001,
        "max_ms": 7.0052509999999995
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000994947,
        "median_ms": 0.000744,
        "max_ms": 0.067773
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.305713237,
        "median_ms": 5.150036999999999,
        "max_ms": 14.407808
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004825332,
        "median_ms": 0.003958,
        "max_ms": 0.102314
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.144780212,
        "median_ms": 0.1314195,
        "max_ms": 1.465447
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.934192332,
        "median_ms": 4.7860445,
        "max_ms": 13.969342
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.217442967,
        "median_ms": 0.194017,
        "max_ms": 5.492253
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.003298971,
        "median_ms": 0.0027855,
        "max_ms": 0.40374
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.817459677,
        "median_ms": 5.643335,
        "max_ms": 15.397457
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00101339,
        "median_ms": 0.000802,
        "max_ms": 0.044499000000000004
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139737598,
        "median_ms": 0.131318,
        "max_ms": 0.90559
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029835175,
        "median_ms": 0.024773,
        "max_ms": 0.304421
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.245395233,
        "median_ms": 0.223785,
        "max_ms": 3.232565
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.387527261,
        "median_ms": 5.240368500000001,
        "max_ms": 14.470352
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012863733,
        "median_ms": 0.0114965,
        "max_ms": 0.12793400000000002
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.473841258,
        "median_ms": 6.29884,
        "max_ms": 16.861422
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.04155665,
        "median_ms": 0.0363465,
        "max_ms": 0.268254
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.576367614,
        "median_ms": 0.5554545,
        "max_ms": 1.84649
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.855509773,
        "median_ms": 5.680121,
        "max_ms": 15.417572
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.800530818,
    "goodput_successful_per_second": 147.04734479743078,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.141973,
        "p95_ms": 58.014254,
        "p99_ms": 60.538023,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.141973,
            "p95_ms": 58.014254,
            "p99_ms": 60.538023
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.797419,
    "sql_cumulative_exec_ms": 3182.115107999999,
    "max_statement_exec_ms": 6.495321,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.614739,
        "median_ms": 0.614739,
        "max_ms": 0.614739
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.503487,
        "median_ms": 0.503487,
        "max_ms": 0.503487
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.110055,
        "median_ms": 0.110055,
        "max_ms": 0.110055
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000382,
        "median_ms": 0.000382,
        "max_ms": 0.000382
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.013994941,
        "median_ms": 4.928625,
        "max_ms": 13.957356
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.432044634,
        "median_ms": 0.4169265,
        "max_ms": 1.810253
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.030874619,
        "median_ms": 0.9923865000000001,
        "max_ms": 2.7458299999999998
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.721728628,
        "median_ms": 0.69315,
        "max_ms": 2.119038
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.970099542,
        "median_ms": 0.9475279999999999,
        "max_ms": 3.5151660000000002
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.855664886,
        "median_ms": 1.792165,
        "max_ms": 7.3796740000000005
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.0023244990000000003,
        "median_ms": 0.0007195,
        "max_ms": 1.232053
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.42576742,
        "median_ms": 5.3192305,
        "max_ms": 14.35148
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.005040024,
        "median_ms": 0.003926,
        "max_ms": 0.226213
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.146536496,
        "median_ms": 0.1367375,
        "max_ms": 1.102656
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.063262548,
        "median_ms": 4.9737005,
        "max_ms": 14.005848
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.206827739,
        "median_ms": 0.194708,
        "max_ms": 3.0342189999999998
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002894086,
        "median_ms": 0.0027429999999999998,
        "max_ms": 0.07041
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.942144793,
        "median_ms": 5.838979,
        "max_ms": 14.969766
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001016222,
        "median_ms": 0.0008185,
        "max_ms": 0.13839500000000002
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.142662672,
        "median_ms": 0.1327365,
        "max_ms": 0.489382
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029064708,
        "median_ms": 0.0248265,
        "max_ms": 0.276192
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.248341375,
        "median_ms": 0.22905999999999999,
        "max_ms": 1.3874980000000001
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.507363233,
        "median_ms": 5.410383,
        "max_ms": 14.422984
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012610667,
        "median_ms": 0.011301,
        "max_ms": 0.073643
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.606073695,
        "median_ms": 6.495936,
        "max_ms": 17.18039
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042425264,
        "median_ms": 0.0362565,
        "max_ms": 1.3492039999999998
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.582918428,
        "median_ms": 0.544257,
        "max_ms": 3.9480440000000003
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.980311038,
        "median_ms": 5.880919499999999,
        "max_ms": 14.998334999999999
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
    "wall_seconds": 5.883895263,
    "goodput_successful_per_second": 169.95543858306777,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 46.709571999999994,
        "p95_ms": 50.522569000000004,
        "p99_ms": 53.827643,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 46.709571999999994,
            "p95_ms": 50.522569000000004,
            "p99_ms": 53.827643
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 7.782424,
    "sql_cumulative_exec_ms": 2484.142698000001,
    "max_statement_exec_ms": 2.278934,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.546564,
        "median_ms": 0.546564,
        "max_ms": 0.546564
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.443707,
        "median_ms": 0.443707,
        "max_ms": 0.443707
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.101604,
        "median_ms": 0.101604,
        "max_ms": 0.101604
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000225,
        "median_ms": 0.000225,
        "max_ms": 0.000225
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.100723332,
        "median_ms": 3.9827005,
        "max_ms": 10.627808
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.435894283,
        "median_ms": 0.4144595,
        "max_ms": 2.890342
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.014850964,
        "median_ms": 0.9746005,
        "max_ms": 2.376637
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.705056534,
        "median_ms": 0.6774290000000001,
        "max_ms": 2.7078520000000004
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.631615785,
        "median_ms": 0.605003,
        "max_ms": 2.153856
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.310993742,
        "median_ms": 1.2595545000000001,
        "max_ms": 4.278118
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000981002,
        "median_ms": 0.0007665,
        "max_ms": 0.024627999999999997
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.515351628,
        "median_ms": 4.3759935,
        "max_ms": 11.217395999999999
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004752885,
        "median_ms": 0.003658,
        "max_ms": 0.166962
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.144108344,
        "median_ms": 0.134244,
        "max_ms": 1.401807
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.150293236,
        "median_ms": 4.026284,
        "max_ms": 10.682236
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.212208311,
        "median_ms": 0.1975305,
        "max_ms": 1.736528
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002806386,
        "median_ms": 0.0026255,
        "max_ms": 0.07245700000000001
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.027433329,
        "median_ms": 4.892784,
        "max_ms": 12.252320000000001
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000933126,
        "median_ms": 0.0008045000000000001,
        "max_ms": 0.027487
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.140093378,
        "median_ms": 0.1323025,
        "max_ms": 0.463452
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029614823,
        "median_ms": 0.02454,
        "max_ms": 0.21722000000000002
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.243072643,
        "median_ms": 0.22232449999999998,
        "max_ms": 2.847279
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.598738808,
        "median_ms": 4.460982,
        "max_ms": 11.294025
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013787389,
        "median_ms": 0.0118505,
        "max_ms": 0.29752799999999996
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.691917195,
        "median_ms": 5.5244990000000005,
        "max_ms": 14.594790999999999
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040257017,
        "median_ms": 0.035649,
        "max_ms": 0.29741799999999996
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.586259215,
        "median_ms": 0.555656,
        "max_ms": 2.258828
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.064998756,
        "median_ms": 4.9286095,
        "max_ms": 12.278806
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.876110902,
    "goodput_successful_per_second": 170.18058656102608,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 46.301614,
        "p95_ms": 52.524718,
        "p99_ms": 57.236473000000004,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 46.301614,
            "p95_ms": 52.524718,
            "p99_ms": 57.236473000000004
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 7.798164,
    "sql_cumulative_exec_ms": 2502.9828119999984,
    "max_statement_exec_ms": 3.144545,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.546929,
        "median_ms": 0.546929,
        "max_ms": 0.546929
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.438239,
        "median_ms": 0.438239,
        "max_ms": 0.438239
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.107355,
        "median_ms": 0.107355,
        "max_ms": 0.107355
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000404,
        "median_ms": 0.000404,
        "max_ms": 0.000404
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.114009105,
        "median_ms": 3.988627,
        "max_ms": 10.497302999999999
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.437667473,
        "median_ms": 0.4131905,
        "max_ms": 2.237798
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.01839751,
        "median_ms": 0.9819099999999998,
        "max_ms": 3.5332850000000002
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.703814078,
        "median_ms": 0.673409,
        "max_ms": 2.6097949999999996
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.638828295,
        "median_ms": 0.609835,
        "max_ms": 2.927036
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.313111815,
        "median_ms": 1.2612649999999999,
        "max_ms": 4.524825
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000945801,
        "median_ms": 0.000694,
        "max_ms": 0.089057
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.532287798,
        "median_ms": 4.3918515,
        "max_ms": 10.862943999999999
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004612882,
        "median_ms": 0.0036395,
        "max_ms": 0.11838299999999999
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.149485446,
        "median_ms": 0.1347285,
        "max_ms": 3.992259
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.162380509,
        "median_ms": 4.039103000000001,
        "max_ms": 10.539199
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.212012691,
        "median_ms": 0.19784849999999998,
        "max_ms": 3.039644
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002735866,
        "median_ms": 0.0026235,
        "max_ms": 0.039425
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.033437227,
        "median_ms": 4.884707000000001,
        "max_ms": 12.043740000000001
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000982009,
        "median_ms": 0.000803,
        "max_ms": 0.06551
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137669039,
        "median_ms": 0.129053,
        "max_ms": 2.677528
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028585992,
        "median_ms": 0.02383,
        "max_ms": 0.31759699999999996
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.238532156,
        "median_ms": 0.2211255,
        "max_ms": 3.097719
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.613538684,
        "median_ms": 4.4664885,
        "max_ms": 10.943382999999999
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013063861,
        "median_ms": 0.0113275,
        "max_ms": 0.183692
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.684583808,
        "median_ms": 5.516441,
        "max_ms": 13.990992
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038298118,
        "median_ms": 0.0351415,
        "max_ms": 0.219037
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.576568528,
        "median_ms": 0.5366845,
        "max_ms": 3.604969
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.069341211,
        "median_ms": 4.917394999999999,
        "max_ms": 12.090649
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
    "goodput_ratio": 1.0958844991968377,
    "p99_ratio": {
      "read": 0.8946200251788353,
      "write": 0.897801202412794
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.113388036599967,
    "p99_ratio": {
      "read": 1.1658243739743053,
      "write": 0.7226074369927481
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
    "wall_seconds": 3.614947332,
    "goodput_successful_per_second": 276.6292031830908,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.967949999999999,
        "p95_ms": 7.974475999999999,
        "p99_ms": 9.344356,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.967949999999999,
            "p95_ms": 7.974475999999999,
            "p99_ms": 9.344356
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
        "p50_ms": 26.778695000000003,
        "p95_ms": 41.589102000000004,
        "p99_ms": 52.305997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.778695000000003,
            "p95_ms": 41.589102000000004,
            "p99_ms": 52.305997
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.394417,
    "sql_cumulative_exec_ms": 1895.1729060000016,
    "max_statement_exec_ms": 8.874612,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 129,
        "mean_ms": 0.6221866976744186,
        "median_ms": 0.5497839999999999,
        "max_ms": 3.184803
      },
      "passport-compute:decode": {
        "count": 129,
        "mean_ms": 0.5171833178294574,
        "median_ms": 0.446931,
        "max_ms": 3.090442
      },
      "passport-compute:serialize": {
        "count": 129,
        "mean_ms": 0.10376928682170543,
        "median_ms": 0.08899499999999999,
        "max_ms": 0.26863499999999996
      },
      "passport-compute:finish": {
        "count": 129,
        "mean_ms": 0.00036668992248062017,
        "median_ms": 0.00033999999999999997,
        "max_ms": 0.000788
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.284815436,
        "median_ms": 4.853866,
        "max_ms": 21.375954999999998
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.45311526,
        "median_ms": 0.4082285,
        "max_ms": 2.676119
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.100765152,
        "median_ms": 0.989126,
        "max_ms": 6.9153210000000005
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.7658997319999999,
        "median_ms": 0.6777029999999999,
        "max_ms": 2.951626
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.033326186,
        "median_ms": 0.913179,
        "max_ms": 4.077896
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.929421782,
        "median_ms": 1.7903745,
        "max_ms": 9.524555000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000966322,
        "median_ms": 0.0008275,
        "max_ms": 0.006802
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.761498686,
        "median_ms": 5.281125,
        "max_ms": 24.715134
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004897676,
        "median_ms": 0.0039355,
        "max_ms": 0.162449
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.183114072,
        "median_ms": 0.14340400000000003,
        "max_ms": 3.132662
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.338892116,
        "median_ms": 4.907154,
        "max_ms": 21.424277
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.230302704,
        "median_ms": 0.192333,
        "max_ms": 2.496183
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002969396,
        "median_ms": 0.0028710000000000003,
        "max_ms": 0.015726
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.32178284,
        "median_ms": 5.7934035,
        "max_ms": 25.903118
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000808186,
        "median_ms": 0.000757,
        "max_ms": 0.022716
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.152091788,
        "median_ms": 0.1354915,
        "max_ms": 2.6698429999999997
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031894664,
        "median_ms": 0.0261675,
        "max_ms": 0.607727
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.274145762,
        "median_ms": 0.225833,
        "max_ms": 2.537598
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.848718252,
        "median_ms": 5.3691984999999995,
        "max_ms": 24.776172
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012993436,
        "median_ms": 0.010939,
        "max_ms": 0.277306
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.026837984,
        "median_ms": 6.435435,
        "max_ms": 31.318503999999997
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040361008,
        "median_ms": 0.0364265,
        "max_ms": 0.280234
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.628218332,
        "median_ms": 0.5518704999999999,
        "max_ms": 5.367257
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.35783332,
        "median_ms": 5.828682499999999,
        "max_ms": 25.921844
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.577652763,
    "goodput_successful_per_second": 279.5128723340555,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.763494,
        "p95_ms": 7.029582,
        "p99_ms": 8.219431,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.763494,
            "p95_ms": 7.029582,
            "p99_ms": 8.219431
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
        "p50_ms": 26.340218,
        "p95_ms": 47.082743,
        "p99_ms": 63.857451,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.340218,
            "p95_ms": 47.082743,
            "p99_ms": 63.857451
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.32787,
    "sql_cumulative_exec_ms": 1868.7543620000008,
    "max_statement_exec_ms": 7.655826,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 134,
        "mean_ms": 0.6215367462686567,
        "median_ms": 0.6098705,
        "max_ms": 1.30741
      },
      "passport-compute:decode": {
        "count": 134,
        "mean_ms": 0.5010591940298508,
        "median_ms": 0.49375800000000003,
        "max_ms": 1.1712960000000001
      },
      "passport-compute:serialize": {
        "count": 134,
        "mean_ms": 0.11900225373134328,
        "median_ms": 0.111712,
        "max_ms": 0.5337999999999999
      },
      "passport-compute:finish": {
        "count": 134,
        "mean_ms": 0.0005806865671641791,
        "median_ms": 0.00039200000000000004,
        "max_ms": 0.023428
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.207139876,
        "median_ms": 4.8409885,
        "max_ms": 18.104905000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.439611766,
        "median_ms": 0.4036165,
        "max_ms": 2.441043
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.067633254,
        "median_ms": 0.9796689999999999,
        "max_ms": 4.117074
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.752617344,
        "median_ms": 0.6769745,
        "max_ms": 3.02986
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.031721806,
        "median_ms": 0.9242870000000001,
        "max_ms": 3.73196
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.913263844,
        "median_ms": 1.7590865,
        "max_ms": 8.30208
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001001064,
        "median_ms": 0.00088,
        "max_ms": 0.009971
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.651173698,
        "median_ms": 5.231116999999999,
        "max_ms": 22.377734999999998
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00498416,
        "median_ms": 0.003994,
        "max_ms": 0.068632
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.163927224,
        "median_ms": 0.130299,
        "max_ms": 2.2484900000000003
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.257011104,
        "median_ms": 4.8866455,
        "max_ms": 18.148148
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22040106,
        "median_ms": 0.1855955,
        "max_ms": 2.789499
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003410016,
        "median_ms": 0.0027965,
        "max_ms": 0.07255700000000001
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.218496046,
        "median_ms": 5.753502,
        "max_ms": 24.625721
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001070112,
        "median_ms": 0.0007715,
        "max_ms": 0.071935
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146128542,
        "median_ms": 0.13280599999999998,
        "max_ms": 2.568432
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02952442,
        "median_ms": 0.024350999999999998,
        "max_ms": 0.13134099999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.28846624,
        "median_ms": 0.225702,
        "max_ms": 4.145656
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.739570906,
        "median_ms": 5.320493,
        "max_ms": 22.560599
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012715746,
        "median_ms": 0.011190499999999999,
        "max_ms": 0.06218100000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.956950232,
        "median_ms": 6.390829500000001,
        "max_ms": 29.327766
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04873975,
        "median_ms": 0.0354455,
        "max_ms": 3.078773
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.655696664,
        "median_ms": 0.547599,
        "max_ms": 4.833105
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.25204764,
        "median_ms": 5.7834715,
        "max_ms": 24.645227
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
    "wall_seconds": 3.298657235,
    "goodput_successful_per_second": 303.1536557935217,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.94815,
        "p95_ms": 7.245693,
        "p99_ms": 8.359648,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.94815,
            "p95_ms": 7.245693,
            "p99_ms": 8.359648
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
        "p50_ms": 24.377162000000002,
        "p95_ms": 39.110945,
        "p99_ms": 46.960387,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.377162000000002,
            "p95_ms": 39.110945,
            "p99_ms": 46.960387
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.083931,
    "sql_cumulative_exec_ms": 1598.434133,
    "max_statement_exec_ms": 5.521611,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 134,
        "mean_ms": 0.6382320298507462,
        "median_ms": 0.5873895,
        "max_ms": 2.033189
      },
      "passport-compute:decode": {
        "count": 134,
        "mean_ms": 0.5172318507462687,
        "median_ms": 0.4842405000000001,
        "max_ms": 1.936584
      },
      "passport-compute:serialize": {
        "count": 134,
        "mean_ms": 0.11966115671641792,
        "median_ms": 0.09379749999999999,
        "max_ms": 1.114604
      },
      "passport-compute:finish": {
        "count": 134,
        "mean_ms": 0.0003240149253731343,
        "median_ms": 0.00030199999999999997,
        "max_ms": 0.000669
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.58557332,
        "median_ms": 4.1573845,
        "max_ms": 15.560419000000001
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.481085476,
        "median_ms": 0.43158,
        "max_ms": 2.867169
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.117309016,
        "median_ms": 1.0056245000000001,
        "max_ms": 5.165503
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.80022942,
        "median_ms": 0.7069645,
        "max_ms": 5.524462
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.73072368,
        "median_ms": 0.6450625,
        "max_ms": 4.25592
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.453807624,
        "median_ms": 1.3004030000000002,
        "max_ms": 6.8979360000000005
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001114824,
        "median_ms": 0.0009685,
        "max_ms": 0.044406
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.087988824,
        "median_ms": 4.6146875000000005,
        "max_ms": 16.074676
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004749828,
        "median_ms": 0.0036535,
        "max_ms": 0.101195
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.1809535,
        "median_ms": 0.14115899999999998,
        "max_ms": 2.023358
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.641235914,
        "median_ms": 4.2043125,
        "max_ms": 15.615069
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.25684699,
        "median_ms": 0.205172,
        "max_ms": 4.06351
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002996208,
        "median_ms": 0.002728,
        "max_ms": 0.029217
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.654883364,
        "median_ms": 5.1459275,
        "max_ms": 16.92177
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000798274,
        "median_ms": 0.000707,
        "max_ms": 0.019700000000000002
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.145740502,
        "median_ms": 0.134001,
        "max_ms": 1.1337190000000001
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029627406,
        "median_ms": 0.0241875,
        "max_ms": 0.513713
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.28801974,
        "median_ms": 0.2289805,
        "max_ms": 2.741586
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.174213272,
        "median_ms": 4.7070515,
        "max_ms": 16.198911
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.015279196,
        "median_ms": 0.0114325,
        "max_ms": 0.891031
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.38151214,
        "median_ms": 5.834334,
        "max_ms": 19.990228
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040282722,
        "median_ms": 0.034973000000000004,
        "max_ms": 0.284486
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.646728814,
        "median_ms": 0.564752,
        "max_ms": 3.9943
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.69410857,
        "median_ms": 5.184178,
        "max_ms": 16.986706
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.213302681,
    "goodput_successful_per_second": 311.2062881324313,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.134262,
        "p95_ms": 7.701892,
        "p99_ms": 9.582412999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.134262,
            "p95_ms": 7.701892,
            "p99_ms": 9.582412999999999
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
        "p50_ms": 23.708408,
        "p95_ms": 38.090434,
        "p99_ms": 46.143868999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 23.708408,
            "p95_ms": 38.090434,
            "p99_ms": 46.143868999999995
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.96396,
    "sql_cumulative_exec_ms": 1590.6231559999999,
    "max_statement_exec_ms": 5.390768,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 137,
        "mean_ms": 0.6394471897810219,
        "median_ms": 0.5869230000000001,
        "max_ms": 1.476573
      },
      "passport-compute:decode": {
        "count": 137,
        "mean_ms": 0.5036609781021898,
        "median_ms": 0.465577,
        "max_ms": 1.3195450000000002
      },
      "passport-compute:serialize": {
        "count": 137,
        "mean_ms": 0.13453758394160584,
        "median_ms": 0.109722,
        "max_ms": 0.7782690000000001
      },
      "passport-compute:finish": {
        "count": 137,
        "mean_ms": 0.00036634306569343066,
        "median_ms": 0.000355,
        "max_ms": 0.000701
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.496169056,
        "median_ms": 4.0691315,
        "max_ms": 19.481073000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.490168926,
        "median_ms": 0.4251145,
        "max_ms": 6.5725999999999996
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.09378132,
        "median_ms": 0.9957959999999999,
        "max_ms": 3.979669
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.81004661,
        "median_ms": 0.6925209999999999,
        "max_ms": 5.607794999999999
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.688407908,
        "median_ms": 0.618005,
        "max_ms": 4.312596
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.410918578,
        "median_ms": 1.284093,
        "max_ms": 6.76074
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001505914,
        "median_ms": 0.0007595,
        "max_ms": 0.28571599999999997
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.976527158,
        "median_ms": 4.491639,
        "max_ms": 20.102403000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00433019,
        "median_ms": 0.003757,
        "max_ms": 0.089127
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.166208714,
        "median_ms": 0.13952599999999998,
        "max_ms": 1.562338
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.548369476,
        "median_ms": 4.1115565,
        "max_ms": 19.521416
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.253373966,
        "median_ms": 0.20600249999999998,
        "max_ms": 2.633906
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002992578,
        "median_ms": 0.0026845000000000003,
        "max_ms": 0.046734
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.51174781,
        "median_ms": 4.996675,
        "max_ms": 20.896034
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00085832,
        "median_ms": 0.0007645,
        "max_ms": 0.036854000000000005
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.141619892,
        "median_ms": 0.1324105,
        "max_ms": 0.5804309999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02835229,
        "median_ms": 0.024419500000000004,
        "max_ms": 0.11
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.268494132,
        "median_ms": 0.22279949999999998,
        "max_ms": 2.7307439999999996
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.058653248,
        "median_ms": 4.5764905,
        "max_ms": 20.354999
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012623364,
        "median_ms": 0.010714000000000001,
        "max_ms": 0.10421799999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.238195068,
        "median_ms": 5.673888,
        "max_ms": 22.880537
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040876812,
        "median_ms": 0.035283999999999996,
        "max_ms": 0.30748899999999996
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.64860304,
        "median_ms": 0.5692125000000001,
        "max_ms": 4.872707
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.548349378,
        "median_ms": 5.031566,
        "max_ms": 20.914375999999997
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
    "goodput_ratio": 1.1208109205447494,
    "p99_ratio": {
      "read": 10.477364579182087,
      "write": 1.420007124053455
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1482794883523224,
    "p99_ratio": {
      "read": 0.9370428112565635,
      "write": 0.8424143692695812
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
    "wall_seconds": 3.490880169,
    "goodput_successful_per_second": 286.46070663790806,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.495127,
        "p95_ms": 9.515369,
        "p99_ms": 10.641883,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.495127,
            "p95_ms": 9.515369,
            "p99_ms": 10.641883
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
        "p50_ms": 106.474847,
        "p95_ms": 149.9713,
        "p99_ms": 193.648182,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 106.474847,
            "p95_ms": 149.9713,
            "p99_ms": 193.648182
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.943435,
    "sql_cumulative_exec_ms": 1680.0154489999993,
    "max_statement_exec_ms": 7.999188000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6463179189189189,
        "median_ms": 0.5735020000000001,
        "max_ms": 1.4295289999999998
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.5221300540540541,
        "median_ms": 0.43904000000000004,
        "max_ms": 1.342777
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.12290618918918919,
        "median_ms": 0.10098900000000001,
        "max_ms": 0.498672
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.00041451351351351354,
        "median_ms": 0.000417,
        "max_ms": 0.000638
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.113339084,
        "median_ms": 4.8310145,
        "max_ms": 21.719267000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.438950904,
        "median_ms": 0.4008595,
        "max_ms": 4.114258
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.047556032,
        "median_ms": 0.9862085,
        "max_ms": 3.2690599999999996
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.720515122,
        "median_ms": 0.6794910000000001,
        "max_ms": 3.018424
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.994646632,
        "median_ms": 0.9115635,
        "max_ms": 5.754011
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.909398022,
        "median_ms": 1.786219,
        "max_ms": 9.538351
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000949006,
        "median_ms": 0.000827,
        "max_ms": 0.003026
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.546663348,
        "median_ms": 5.2202095,
        "max_ms": 22.75066
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00821893,
        "median_ms": 0.0039755,
        "max_ms": 1.3699599999999998
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.156693182,
        "median_ms": 0.13601950000000002,
        "max_ms": 2.433844
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.16301263,
        "median_ms": 4.871346,
        "max_ms": 21.762786
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.21473927,
        "median_ms": 0.1868955,
        "max_ms": 3.7524300000000004
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002904274,
        "median_ms": 0.0028269999999999997,
        "max_ms": 0.034466
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.084081894,
        "median_ms": 5.734643,
        "max_ms": 24.90543
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000949686,
        "median_ms": 0.0007825,
        "max_ms": 0.06182800000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14303587,
        "median_ms": 0.13555650000000002,
        "max_ms": 0.396907
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030097476,
        "median_ms": 0.024713,
        "max_ms": 0.162884
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.260753212,
        "median_ms": 0.226321,
        "max_ms": 4.544714
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.634980924,
        "median_ms": 5.3070330000000006,
        "max_ms": 22.825789999999998
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012955832,
        "median_ms": 0.010867,
        "max_ms": 0.283016
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.78624902,
        "median_ms": 6.3556555,
        "max_ms": 27.834256000000003
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043164178,
        "median_ms": 0.035546999999999995,
        "max_ms": 0.32218399999999997
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.623605756,
        "median_ms": 0.540532,
        "max_ms": 8.72985
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.11898638,
        "median_ms": 5.7681725,
        "max_ms": 24.959174
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.466432652,
    "goodput_successful_per_second": 288.4810121503552,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.840006,
        "p95_ms": 10.586269,
        "p99_ms": 12.058067000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.840006,
            "p95_ms": 10.586269,
            "p99_ms": 12.058067000000001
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
        "p50_ms": 105.83052900000001,
        "p95_ms": 114.876144,
        "p99_ms": 220.538642,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 105.83052900000001,
            "p95_ms": 114.876144,
            "p99_ms": 220.538642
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.877441,
    "sql_cumulative_exec_ms": 1670.999650000001,
    "max_statement_exec_ms": 9.684588,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 36,
        "mean_ms": 0.5760829722222223,
        "median_ms": 0.48580200000000007,
        "max_ms": 1.006656
      },
      "passport-compute:decode": {
        "count": 36,
        "mean_ms": 0.46806094444444446,
        "median_ms": 0.3922875,
        "max_ms": 0.8836579999999999
      },
      "passport-compute:serialize": {
        "count": 36,
        "mean_ms": 0.10676852777777777,
        "median_ms": 0.0922325,
        "max_ms": 0.256653
      },
      "passport-compute:finish": {
        "count": 36,
        "mean_ms": 0.0004333611111111111,
        "median_ms": 0.0003945,
        "max_ms": 0.000789
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.070833088,
        "median_ms": 4.8280385,
        "max_ms": 21.732283000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.440564602,
        "median_ms": 0.4023945,
        "max_ms": 3.3571370000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.0392122,
        "median_ms": 0.9832019999999999,
        "max_ms": 3.592206
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.712487506,
        "median_ms": 0.6741845,
        "max_ms": 2.0527420000000003
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.992766286,
        "median_ms": 0.933987,
        "max_ms": 5.475741999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.883584936,
        "median_ms": 1.7678775,
        "max_ms": 10.690784
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000892656,
        "median_ms": 0.000694,
        "max_ms": 0.01262
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.517891162,
        "median_ms": 5.208606,
        "max_ms": 22.511917
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004684548,
        "median_ms": 0.0038770000000000002,
        "max_ms": 0.090272
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.166543514,
        "median_ms": 0.1364495,
        "max_ms": 2.8949599999999998
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.125267808,
        "median_ms": 4.875294,
        "max_ms": 21.789724
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.217064624,
        "median_ms": 0.1935265,
        "max_ms": 2.754236
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003229512,
        "median_ms": 0.0028179999999999998,
        "max_ms": 0.062049
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.054443584,
        "median_ms": 5.703291500000001,
        "max_ms": 24.868959
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000835964,
        "median_ms": 0.0007335,
        "max_ms": 0.031551
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.133314224,
        "median_ms": 0.1261555,
        "max_ms": 0.360787
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030578496,
        "median_ms": 0.0241525,
        "max_ms": 0.25249
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.281906586,
        "median_ms": 0.2267565,
        "max_ms": 2.6166
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.595117708,
        "median_ms": 5.2819505,
        "max_ms": 22.608812
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011727724,
        "median_ms": 0.010334000000000001,
        "max_ms": 0.095443
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.7378297400000005,
        "median_ms": 6.320240500000001,
        "max_ms": 29.451795999999998
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041358868,
        "median_ms": 0.033754000000000006,
        "max_ms": 0.339743
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.607188824,
        "median_ms": 0.543976,
        "max_ms": 6.77962
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.08887685,
        "median_ms": 5.744855,
        "max_ms": 24.968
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
    "wall_seconds": 3.114602209,
    "goodput_successful_per_second": 321.06828830673317,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.902834,
        "p95_ms": 13.22213,
        "p99_ms": 111.49888800000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.902834,
            "p95_ms": 13.22213,
            "p99_ms": 111.49888800000001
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
        "p50_ms": 92.460529,
        "p95_ms": 104.77122399999999,
        "p99_ms": 274.981798,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 92.460529,
            "p95_ms": 104.77122399999999,
            "p99_ms": 274.981798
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.56147,
    "sql_cumulative_exec_ms": 1342.3931080000004,
    "max_statement_exec_ms": 5.618113999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 39,
        "mean_ms": 0.7449505641025641,
        "median_ms": 0.606237,
        "max_ms": 2.289484
      },
      "passport-compute:decode": {
        "count": 39,
        "mean_ms": 0.6312361794871795,
        "median_ms": 0.49238799999999994,
        "max_ms": 2.1914059999999997
      },
      "passport-compute:serialize": {
        "count": 39,
        "mean_ms": 0.11257138461538461,
        "median_ms": 0.094194,
        "max_ms": 0.32139
      },
      "passport-compute:finish": {
        "count": 39,
        "mean_ms": 0.00034415384615384614,
        "median_ms": 0.000317,
        "max_ms": 0.000702
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.39528344,
        "median_ms": 3.9247905000000003,
        "max_ms": 108.375281
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.442219158,
        "median_ms": 0.40237100000000003,
        "max_ms": 3.886982
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.032384718,
        "median_ms": 0.9613915,
        "max_ms": 3.476301
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.713720764,
        "median_ms": 0.662887,
        "max_ms": 3.200829
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.657306358,
        "median_ms": 0.5976235000000001,
        "max_ms": 3.554261
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.547393804,
        "median_ms": 1.2481995000000001,
        "max_ms": 105.51237400000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000937384,
        "median_ms": 0.0007624999999999999,
        "max_ms": 0.005939
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.829016022,
        "median_ms": 4.317423,
        "max_ms": 110.241541
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00457121,
        "median_ms": 0.003641,
        "max_ms": 0.059403
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.152164032,
        "median_ms": 0.13066,
        "max_ms": 1.7915999999999999
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.444782208,
        "median_ms": 3.9805105000000003,
        "max_ms": 108.95458500000001
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.223428532,
        "median_ms": 0.1916235,
        "max_ms": 1.956611
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002984206,
        "median_ms": 0.002728,
        "max_ms": 0.060699
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.355578094,
        "median_ms": 4.80523,
        "max_ms": 111.62114700000001
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000837294,
        "median_ms": 0.0008035,
        "max_ms": 0.012813000000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.138265688,
        "median_ms": 0.12638,
        "max_ms": 1.576566
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029139068,
        "median_ms": 0.024321,
        "max_ms": 0.095863
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.258573066,
        "median_ms": 0.21468150000000003,
        "max_ms": 2.54006
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.91325581,
        "median_ms": 4.396302,
        "max_ms": 110.316098
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.014204086,
        "median_ms": 0.0109855,
        "max_ms": 0.332731
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.030670462,
        "median_ms": 5.465840999999999,
        "max_ms": 113.951994
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03931642,
        "median_ms": 0.0353435,
        "max_ms": 0.3169
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.60132321,
        "median_ms": 0.553021,
        "max_ms": 3.129989
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.389656208,
        "median_ms": 4.837797,
        "max_ms": 111.647555
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.018805689,
    "goodput_successful_per_second": 331.25682903136993,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.023208,
        "p95_ms": 9.314914,
        "p99_ms": 11.298924999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.023208,
            "p95_ms": 9.314914,
            "p99_ms": 11.298924999999999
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
        "p50_ms": 92.228588,
        "p95_ms": 102.585709,
        "p99_ms": 185.784921,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 92.228588,
            "p95_ms": 102.585709,
            "p99_ms": 185.784921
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.426301,
    "sql_cumulative_exec_ms": 1336.647456,
    "max_statement_exec_ms": 4.235153,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.6819528157894736,
        "median_ms": 0.5451205,
        "max_ms": 2.26514
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.5638739736842105,
        "median_ms": 0.444586,
        "max_ms": 2.03594
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.1168421052631579,
        "median_ms": 0.0913235,
        "max_ms": 0.265698
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.0003740526315789474,
        "median_ms": 0.00035400000000000004,
        "max_ms": 0.000628
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.204128154,
        "median_ms": 3.985732,
        "max_ms": 20.162027
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.454778484,
        "median_ms": 0.4146925,
        "max_ms": 3.03435
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.028322788,
        "median_ms": 0.9785010000000001,
        "max_ms": 4.539891
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.729680556,
        "median_ms": 0.6706889999999999,
        "max_ms": 3.24479
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.6582668779999999,
        "median_ms": 0.6066135,
        "max_ms": 4.654096
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.330828378,
        "median_ms": 1.2531515,
        "max_ms": 8.233997
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000966976,
        "median_ms": 0.000817,
        "max_ms": 0.005835
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.624915874,
        "median_ms": 4.3924795,
        "max_ms": 20.768952
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00506214,
        "median_ms": 0.003693,
        "max_ms": 0.137693
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.15163227,
        "median_ms": 0.1274275,
        "max_ms": 3.29705
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.254167656,
        "median_ms": 4.0378305,
        "max_ms": 20.202266
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.209955766,
        "median_ms": 0.1992605,
        "max_ms": 1.901224
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002864656,
        "median_ms": 0.0027085,
        "max_ms": 0.02245
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.132279396,
        "median_ms": 4.860387,
        "max_ms": 21.346339
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000845834,
        "median_ms": 0.0007754999999999999,
        "max_ms": 0.019667999999999998
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.141165742,
        "median_ms": 0.1321805,
        "max_ms": 0.8508100000000001
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029004354,
        "median_ms": 0.024547,
        "max_ms": 0.106952
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.241732328,
        "median_ms": 0.214852,
        "max_ms": 2.2589680000000003
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.7065493,
        "median_ms": 4.4686775,
        "max_ms": 20.823918
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011918954,
        "median_ms": 0.010835,
        "max_ms": 0.099733
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 5.83929699,
        "median_ms": 5.537437000000001,
        "max_ms": 24.129796
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038800746,
        "median_ms": 0.0350245,
        "max_ms": 0.309121
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.629052582,
        "median_ms": 0.5659304999999999,
        "max_ms": 4.217946
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.171048384,
        "median_ms": 4.906269999999999,
        "max_ms": 21.379832
      }
    },
    "profile_dropped": 0
  }
]
```
