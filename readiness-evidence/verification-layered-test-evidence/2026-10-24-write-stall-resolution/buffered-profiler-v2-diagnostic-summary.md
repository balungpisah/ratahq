# buffered-profiler-v2-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 153.041 → 174.976 (+14.33%) | — | 62.952 → 53.013 (-15.79%) |
| mix/8 | 285.596 → 315.671 (+10.53%) | 8.847 → 9.239 (+4.44%) | 49.778 → 45.615 (-8.36%) |
| mix/32 | 289.551 → 334.701 (+15.59%) | 11.419 → 10.193 (-10.74%) | 203.129 → 170.409 (-16.11%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1535369175068206,
    "p99_ratio": {
      "write": 0.8239189853587304
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1405937090410097,
    "p99_ratio": {
      "write": 0.8972906448209717
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1455637169678001,
    "p99_ratio": {
      "write": 0.850314219624256
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1380038352005153,
    "p99_ratio": {
      "write": 0.7840174824318923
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
    "wall_seconds": 6.57581531,
    "goodput_successful_per_second": 152.0723975442674,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 52.041282,
        "p95_ms": 57.787839,
        "p99_ms": 66.947405,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 52.041282,
            "p95_ms": 57.787839,
            "p99_ms": 66.947405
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
    "cgroup_cpu_seconds": 8.44618,
    "sql_cumulative_exec_ms": 3137.852499000002,
    "max_statement_exec_ms": 6.117988,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.562419,
        "median_ms": 0.562419,
        "max_ms": 0.562419
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.471374,
        "median_ms": 0.471374,
        "max_ms": 0.471374
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.090103,
        "median_ms": 0.090103,
        "max_ms": 0.090103
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00021,
        "median_ms": 0.00021,
        "max_ms": 0.00021
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.911355207,
        "median_ms": 4.792015,
        "max_ms": 12.661521
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.423682935,
        "median_ms": 0.40341550000000004,
        "max_ms": 2.6126180000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.020087158,
        "median_ms": 0.976985,
        "max_ms": 5.625177
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.697795831,
        "median_ms": 0.670292,
        "max_ms": 2.0470520000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.941829868,
        "median_ms": 0.8959735,
        "max_ms": 2.845282
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.825681813,
        "median_ms": 1.7649635,
        "max_ms": 6.720762
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001070232,
        "median_ms": 0.0008195,
        "max_ms": 0.030876
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.3078858030000005,
        "median_ms": 5.188158,
        "max_ms": 13.089506
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004979558,
        "median_ms": 0.0038795,
        "max_ms": 0.097036
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.146015219,
        "median_ms": 0.133606,
        "max_ms": 1.803135
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.940273879,
        "median_ms": 4.820952500000001,
        "max_ms": 12.753023
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.212576771,
        "median_ms": 0.195017,
        "max_ms": 5.1655
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002864915,
        "median_ms": 0.002707,
        "max_ms": 0.033499
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.798463421,
        "median_ms": 5.6614059999999995,
        "max_ms": 14.178293
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000762656,
        "median_ms": 0.0007034999999999999,
        "max_ms": 0.026824
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.136157287,
        "median_ms": 0.128403,
        "max_ms": 0.817879
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028773685,
        "median_ms": 0.025453999999999997,
        "max_ms": 0.140851
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.252401954,
        "median_ms": 0.226408,
        "max_ms": 1.93215
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.366984883,
        "median_ms": 5.244311,
        "max_ms": 13.135479
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012304681,
        "median_ms": 0.0110125,
        "max_ms": 0.085951
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.440067437,
        "median_ms": 6.280505,
        "max_ms": 16.352024999999998
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038192782,
        "median_ms": 0.033874,
        "max_ms": 0.3699
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.593192278,
        "median_ms": 0.5548195,
        "max_ms": 3.542834
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.808128253,
        "median_ms": 5.672347,
        "max_ms": 14.186131
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.535173377,
    "goodput_successful_per_second": 153.01812856555833,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 51.922146000000005,
        "p95_ms": 56.317164000000005,
        "p99_ms": 58.587409,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 51.922146000000005,
            "p95_ms": 56.317164000000005,
            "p99_ms": 58.587409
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
    "cgroup_cpu_seconds": 8.483624,
    "sql_cumulative_exec_ms": 3151.5125950000015,
    "max_statement_exec_ms": 6.175688,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.5717800000000001,
        "median_ms": 0.5717800000000001,
        "max_ms": 0.5717800000000001
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.455063,
        "median_ms": 0.455063,
        "max_ms": 0.455063
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.115212,
        "median_ms": 0.115212,
        "max_ms": 0.115212
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00036399999999999996,
        "median_ms": 0.00036399999999999996,
        "max_ms": 0.00036399999999999996
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.914031676,
        "median_ms": 4.7882815,
        "max_ms": 14.751719
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.416878495,
        "median_ms": 0.403158,
        "max_ms": 1.684816
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.014043539,
        "median_ms": 0.979525,
        "max_ms": 3.213184
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.704436193,
        "median_ms": 0.6689315,
        "max_ms": 2.939398
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.937101348,
        "median_ms": 0.905268,
        "max_ms": 3.228328
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.839369858,
        "median_ms": 1.780738,
        "max_ms": 6.839218
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001045671,
        "median_ms": 0.0007905,
        "max_ms": 0.06600400000000001
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.29391355,
        "median_ms": 5.173215,
        "max_ms": 15.077594
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.00439885,
        "median_ms": 0.003889,
        "max_ms": 0.079481
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.142248231,
        "median_ms": 0.132709,
        "max_ms": 0.996256
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.942132809,
        "median_ms": 4.8160255,
        "max_ms": 14.770962
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.201270678,
        "median_ms": 0.1918665,
        "max_ms": 1.43308
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002785228,
        "median_ms": 0.00267,
        "max_ms": 0.032777999999999995
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.777429631,
        "median_ms": 5.656669000000001,
        "max_ms": 16.501088
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000855314,
        "median_ms": 0.000767,
        "max_ms": 0.030979000000000003
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138020222,
        "median_ms": 0.13073849999999998,
        "max_ms": 0.854106
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029250123,
        "median_ms": 0.025597,
        "max_ms": 0.134689
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.244685894,
        "median_ms": 0.224611,
        "max_ms": 2.225957
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.351381283,
        "median_ms": 5.226578999999999,
        "max_ms": 15.125967000000001
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012128565,
        "median_ms": 0.0108965,
        "max_ms": 0.136302
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.403155239,
        "median_ms": 6.2696515,
        "max_ms": 17.269387000000002
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.037411664,
        "median_ms": 0.033770499999999995,
        "max_ms": 0.24707
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.578960236,
        "median_ms": 0.5407775,
        "max_ms": 3.63313
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.786338804,
        "median_ms": 5.6631135,
        "max_ms": 16.508499999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.484497324,
    "goodput_successful_per_second": 154.21395831236833,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 51.490722000000005,
        "p95_ms": 55.952996999999996,
        "p99_ms": 58.956375,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 51.490722000000005,
            "p95_ms": 55.952996999999996,
            "p99_ms": 58.956375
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
    "cgroup_cpu_seconds": 8.463318,
    "sql_cumulative_exec_ms": 3135.5478869999974,
    "max_statement_exec_ms": 6.46983,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.573268,
        "median_ms": 0.573268,
        "max_ms": 0.573268
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.469042,
        "median_ms": 0.469042,
        "max_ms": 0.469042
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.103198,
        "median_ms": 0.103198,
        "max_ms": 0.103198
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000167,
        "median_ms": 0.000167,
        "max_ms": 0.000167
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.857963112,
        "median_ms": 4.723612,
        "max_ms": 14.041143
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.417825396,
        "median_ms": 0.3987725,
        "max_ms": 1.79561
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.009680442,
        "median_ms": 0.963804,
        "max_ms": 2.704763
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.679685279,
        "median_ms": 0.6516815,
        "max_ms": 1.797167
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.919974436,
        "median_ms": 0.882857,
        "max_ms": 2.6725030000000003
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.82855069,
        "median_ms": 1.762459,
        "max_ms": 7.181702
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001030152,
        "median_ms": 0.000812,
        "max_ms": 0.022492
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.241028445,
        "median_ms": 5.1071314999999995,
        "max_ms": 14.569592
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004422045,
        "median_ms": 0.0038529999999999997,
        "max_ms": 0.050653
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.141364833,
        "median_ms": 0.133181,
        "max_ms": 1.56532
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.886338121,
        "median_ms": 4.748199,
        "max_ms": 14.06693
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.20506433599999999,
        "median_ms": 0.1902855,
        "max_ms": 3.5346290000000002
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002791448,
        "median_ms": 0.0027545,
        "max_ms": 0.029094
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.72069212,
        "median_ms": 5.597095,
        "max_ms": 15.730794
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001042422,
        "median_ms": 0.000863,
        "max_ms": 0.07549499999999999
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.13634390700000001,
        "median_ms": 0.128564,
        "max_ms": 0.598448
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029229518,
        "median_ms": 0.025794499999999998,
        "max_ms": 0.30890300000000004
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.242543489,
        "median_ms": 0.2218515,
        "max_ms": 1.499833
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.298262057,
        "median_ms": 5.164114,
        "max_ms": 14.642684
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012148815,
        "median_ms": 0.0109625,
        "max_ms": 0.329332
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.347832134,
        "median_ms": 6.216906999999999,
        "max_ms": 17.964351999999998
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.037536679,
        "median_ms": 0.034332,
        "max_ms": 0.28873800000000005
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.579374855,
        "median_ms": 0.547736,
        "max_ms": 4.360293
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.730505836,
        "median_ms": 5.60621,
        "max_ms": 15.738776999999999
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.533211724,
    "goodput_successful_per_second": 153.0640735744813,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 51.545196000000004,
        "p95_ms": 56.364147,
        "p99_ms": 68.181361,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 51.545196000000004,
            "p95_ms": 56.364147,
            "p99_ms": 68.181361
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
    "cgroup_cpu_seconds": 8.476882,
    "sql_cumulative_exec_ms": 3157.478240999999,
    "max_statement_exec_ms": 6.724997,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.630047,
        "median_ms": 0.630047,
        "max_ms": 0.630047
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.508185,
        "median_ms": 0.508185,
        "max_ms": 0.508185
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.120585,
        "median_ms": 0.120585,
        "max_ms": 0.120585
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000229,
        "median_ms": 0.000229,
        "max_ms": 0.000229
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.904333178,
        "median_ms": 4.7721345,
        "max_ms": 15.025198
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.421735987,
        "median_ms": 0.4031885,
        "max_ms": 1.940445
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.014156879,
        "median_ms": 0.969754,
        "max_ms": 2.7540669999999996
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.699901135,
        "median_ms": 0.6623135,
        "max_ms": 2.772008
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.930423326,
        "median_ms": 0.8973865,
        "max_ms": 3.718448
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.835844123,
        "median_ms": 1.7612390000000002,
        "max_ms": 7.4023639999999995
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000957329,
        "median_ms": 0.0007585,
        "max_ms": 0.006202
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.289416009,
        "median_ms": 5.149012,
        "max_ms": 15.504422
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004713153,
        "median_ms": 0.0038435,
        "max_ms": 0.123685
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.14664544,
        "median_ms": 0.13352350000000002,
        "max_ms": 1.601771
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.933199289,
        "median_ms": 4.798726,
        "max_ms": 15.088468
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.200838911,
        "median_ms": 0.19628600000000002,
        "max_ms": 1.451032
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.00294693,
        "median_ms": 0.0027394999999999997,
        "max_ms": 0.071473
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.773654017,
        "median_ms": 5.632028999999999,
        "max_ms": 16.536324
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001114688,
        "median_ms": 0.0007505000000000001,
        "max_ms": 0.129837
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138022889,
        "median_ms": 0.130778,
        "max_ms": 0.555788
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.030363705,
        "median_ms": 0.0260215,
        "max_ms": 0.29907700000000004
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.242820852,
        "median_ms": 0.2220665,
        "max_ms": 2.7304730000000004
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.348032861,
        "median_ms": 5.2066835000000005,
        "max_ms": 15.569213999999999
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012229453,
        "median_ms": 0.0108925,
        "max_ms": 0.082616
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.396331879,
        "median_ms": 6.222761500000001,
        "max_ms": 18.902507
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038807494,
        "median_ms": 0.03351899999999999,
        "max_ms": 1.06492
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.572959969,
        "median_ms": 0.5473855000000001,
        "max_ms": 3.951108
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.78407848,
        "median_ms": 5.640114,
        "max_ms": 16.545416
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
    "wall_seconds": 5.700567715,
    "goodput_successful_per_second": 175.42112470108603,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.269875,
        "p95_ms": 49.326879999999996,
        "p99_ms": 55.159238,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.269875,
            "p95_ms": 49.326879999999996,
            "p99_ms": 55.159238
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
    "cgroup_cpu_seconds": 7.484597,
    "sql_cumulative_exec_ms": 2466.7110269999994,
    "max_statement_exec_ms": 3.094417,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.531359,
        "median_ms": 0.531359,
        "max_ms": 0.531359
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.430973,
        "median_ms": 0.430973,
        "max_ms": 0.430973
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.09915,
        "median_ms": 0.09915,
        "max_ms": 0.09915
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000288,
        "median_ms": 0.000288,
        "max_ms": 0.000288
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.061398197,
        "median_ms": 3.935723,
        "max_ms": 11.197085000000001
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.431848015,
        "median_ms": 0.4076605,
        "max_ms": 1.788537
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.004382433,
        "median_ms": 0.970148,
        "max_ms": 3.0145150000000003
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.70357393,
        "median_ms": 0.6675785,
        "max_ms": 2.047337
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.628578014,
        "median_ms": 0.598168,
        "max_ms": 3.6448639999999997
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.290900066,
        "median_ms": 1.2432310000000002,
        "max_ms": 4.810145
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000993591,
        "median_ms": 0.0007845,
        "max_ms": 0.013082
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.465298115,
        "median_ms": 4.317038999999999,
        "max_ms": 11.693365
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004731635,
        "median_ms": 0.003755,
        "max_ms": 0.104797
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.141012383,
        "median_ms": 0.13369150000000002,
        "max_ms": 1.231273
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.091020341,
        "median_ms": 3.9660915,
        "max_ms": 11.230789
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.224655178,
        "median_ms": 0.20360050000000002,
        "max_ms": 3.8883099999999997
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002765669,
        "median_ms": 0.0026735,
        "max_ms": 0.04016
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 4.940322881,
        "median_ms": 4.792728500000001,
        "max_ms": 12.754938000000001
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000984832,
        "median_ms": 0.000813,
        "max_ms": 0.062684
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138428336,
        "median_ms": 0.1313115,
        "max_ms": 0.407856
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029912293,
        "median_ms": 0.025103,
        "max_ms": 0.242593
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.234122866,
        "median_ms": 0.2146785,
        "max_ms": 2.226341
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.523627696,
        "median_ms": 4.378895,
        "max_ms": 11.750831
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.01208434,
        "median_ms": 0.011064500000000001,
        "max_ms": 0.106239
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.561786386,
        "median_ms": 5.416823,
        "max_ms": 14.759518
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.03698784,
        "median_ms": 0.034074,
        "max_ms": 0.23941
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.573976117,
        "median_ms": 0.538032,
        "max_ms": 2.73174
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 4.950441724,
        "median_ms": 4.800549,
        "max_ms": 12.768236
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.729624252,
    "goodput_successful_per_second": 174.53151481110424,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.354446,
        "p95_ms": 49.745256000000005,
        "p99_ms": 52.569933999999996,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.354446,
            "p95_ms": 49.745256000000005,
            "p99_ms": 52.569933999999996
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
    "cgroup_cpu_seconds": 7.572,
    "sql_cumulative_exec_ms": 2478.324376999999,
    "max_statement_exec_ms": 2.37999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.669185,
        "median_ms": 0.669185,
        "max_ms": 0.669185
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.559809,
        "median_ms": 0.559809,
        "max_ms": 0.559809
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.108208,
        "median_ms": 0.108208,
        "max_ms": 0.108208
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000174,
        "median_ms": 0.000174,
        "max_ms": 0.000174
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.091172424,
        "median_ms": 3.9659395,
        "max_ms": 11.161201
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.439467639,
        "median_ms": 0.42069449999999997,
        "max_ms": 3.203652
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.009099277,
        "median_ms": 0.9777065,
        "max_ms": 2.767192
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.705622054,
        "median_ms": 0.6733439999999999,
        "max_ms": 3.1346410000000002
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.637742171,
        "median_ms": 0.6070955,
        "max_ms": 2.309914
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.296962971,
        "median_ms": 1.2482255,
        "max_ms": 3.956787
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001035369,
        "median_ms": 0.0007925,
        "max_ms": 0.034661
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.486539757,
        "median_ms": 4.3549904999999995,
        "max_ms": 11.493824
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004280212,
        "median_ms": 0.003581,
        "max_ms": 0.076467
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.142963833,
        "median_ms": 0.13134449999999998,
        "max_ms": 1.611255
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.12075294,
        "median_ms": 3.990851,
        "max_ms": 11.184755
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.213424455,
        "median_ms": 0.200683,
        "max_ms": 1.376319
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.0040434979999999995,
        "median_ms": 0.002674,
        "max_ms": 1.2530709999999998
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 4.964519582,
        "median_ms": 4.8283655,
        "max_ms": 12.625351
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000896363,
        "median_ms": 0.000752,
        "max_ms": 0.054357
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.13765858,
        "median_ms": 0.129523,
        "max_ms": 0.550999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028892351,
        "median_ms": 0.024322499999999997,
        "max_ms": 0.5127390000000001
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.237651187,
        "median_ms": 0.2176145,
        "max_ms": 2.3219980000000002
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.545344466,
        "median_ms": 4.4147845000000006,
        "max_ms": 11.547928
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012940169,
        "median_ms": 0.0114485,
        "max_ms": 0.230188
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.594889277,
        "median_ms": 5.4467205,
        "max_ms": 14.726474999999999
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.037758714,
        "median_ms": 0.034034,
        "max_ms": 0.240153
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.583181369,
        "median_ms": 0.552467,
        "max_ms": 3.72171
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 4.973586485,
        "median_ms": 4.836985,
        "max_ms": 12.633511
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.660529596,
    "goodput_successful_per_second": 176.66191529263403,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.155569,
        "p95_ms": 47.97072,
        "p99_ms": 50.131443999999995,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.155569,
            "p95_ms": 47.97072,
            "p99_ms": 50.131443999999995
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
    "cgroup_cpu_seconds": 7.519152,
    "sql_cumulative_exec_ms": 2492.230925999999,
    "max_statement_exec_ms": 1.907347,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.5584490000000001,
        "median_ms": 0.5584490000000001,
        "max_ms": 0.5584490000000001
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.44709699999999997,
        "median_ms": 0.44709699999999997,
        "max_ms": 0.44709699999999997
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.109971,
        "median_ms": 0.109971,
        "max_ms": 0.109971
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000183,
        "median_ms": 0.000183,
        "max_ms": 0.000183
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.073656885,
        "median_ms": 4.0078265,
        "max_ms": 10.302374
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.43315141,
        "median_ms": 0.411984,
        "max_ms": 1.9955319999999999
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.002713016,
        "median_ms": 0.9742615,
        "max_ms": 2.122452
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.701227712,
        "median_ms": 0.676327,
        "max_ms": 2.229029
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.633482818,
        "median_ms": 0.6110765,
        "max_ms": 2.217209
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.300780982,
        "median_ms": 1.2524285,
        "max_ms": 3.989616
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.001021695,
        "median_ms": 0.000761,
        "max_ms": 0.054791
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.454151142,
        "median_ms": 4.387783000000001,
        "max_ms": 10.683714
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004328357,
        "median_ms": 0.0035240000000000002,
        "max_ms": 0.08975
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.143582223,
        "median_ms": 0.132061,
        "max_ms": 1.2465499999999998
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.103393856,
        "median_ms": 4.0336805,
        "max_ms": 10.331567999999999
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.198772967,
        "median_ms": 0.1907625,
        "max_ms": 1.177929
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.00301826,
        "median_ms": 0.0025265,
        "max_ms": 0.251631
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 4.919310541,
        "median_ms": 4.847141499999999,
        "max_ms": 11.899147000000001
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000902211,
        "median_ms": 0.00074,
        "max_ms": 0.054307
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.133333443,
        "median_ms": 0.12647999999999998,
        "max_ms": 0.442855
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.02830716,
        "median_ms": 0.0243325,
        "max_ms": 0.40922400000000003
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.231888396,
        "median_ms": 0.21671,
        "max_ms": 1.8085849999999999
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.511556326,
        "median_ms": 4.447483,
        "max_ms": 10.762751
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012129162,
        "median_ms": 0.0108375,
        "max_ms": 0.255402
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.528524298,
        "median_ms": 5.449932499999999,
        "max_ms": 15.011465
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.037055408,
        "median_ms": 0.033728999999999995,
        "max_ms": 0.251277
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.562067252,
        "median_ms": 0.5384720000000001,
        "max_ms": 3.0690679999999997
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 4.92902823,
        "median_ms": 4.859361,
        "max_ms": 11.911918
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.740939988,
    "goodput_successful_per_second": 174.18750275917358,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.442577,
        "p95_ms": 50.607149,
        "p99_ms": 53.455379,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.442577,
            "p95_ms": 50.607149,
            "p99_ms": 53.455379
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
    "cgroup_cpu_seconds": 7.712767,
    "sql_cumulative_exec_ms": 2496.634298999999,
    "max_statement_exec_ms": 3.363576,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.521452,
        "median_ms": 0.521452,
        "max_ms": 0.521452
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.409456,
        "median_ms": 0.409456,
        "max_ms": 0.409456
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.11074200000000001,
        "median_ms": 0.11074200000000001,
        "max_ms": 0.11074200000000001
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000207,
        "median_ms": 0.000207,
        "max_ms": 0.000207
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.108231665,
        "median_ms": 3.985649,
        "max_ms": 11.528817
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.431214426,
        "median_ms": 0.4133795,
        "max_ms": 1.983176
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.01563343,
        "median_ms": 0.9780555,
        "max_ms": 3.1728210000000003
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.713690471,
        "median_ms": 0.679637,
        "max_ms": 3.116444
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.644292155,
        "median_ms": 0.6156440000000001,
        "max_ms": 3.712688
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.30124751,
        "median_ms": 1.2536745,
        "max_ms": 4.149675
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000972587,
        "median_ms": 0.0007795,
        "max_ms": 0.002656
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 4.506956916,
        "median_ms": 4.3738265,
        "max_ms": 12.151775
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004212103,
        "median_ms": 0.0035895,
        "max_ms": 0.078495
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.14654869,
        "median_ms": 0.1331125,
        "max_ms": 1.4099780000000002
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.137343183,
        "median_ms": 4.012446499999999,
        "max_ms": 11.559508
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.214796324,
        "median_ms": 0.199763,
        "max_ms": 2.587986
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002821859,
        "median_ms": 0.0027329999999999998,
        "max_ms": 0.02776
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 4.98794163,
        "median_ms": 4.8423895,
        "max_ms": 12.572636999999999
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001037655,
        "median_ms": 0.000762,
        "max_ms": 0.071948
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139663623,
        "median_ms": 0.12989699999999998,
        "max_ms": 1.7597349999999998
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029149029,
        "median_ms": 0.024273,
        "max_ms": 0.264455
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.238063516,
        "median_ms": 0.22001749999999998,
        "max_ms": 3.291628
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 4.565906406,
        "median_ms": 4.433814,
        "max_ms": 12.209394999999999
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012829883,
        "median_ms": 0.011295,
        "max_ms": 0.324805
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 5.607650643,
        "median_ms": 5.468336,
        "max_ms": 14.043190000000001
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.036967613,
        "median_ms": 0.033141500000000004,
        "max_ms": 0.291693
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.572770606,
        "median_ms": 0.5426225,
        "max_ms": 3.413751
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 4.997564521,
        "median_ms": 4.849717500000001,
        "max_ms": 12.602217000000001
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
    "goodput_ratio": 1.2569203171281351,
    "p99_ratio": {
      "read": 1.007575459050496,
      "write": 0.5182068799994191
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1215924716918637,
    "p99_ratio": {
      "read": 1.178315331483038,
      "write": 0.9869123105957041
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1294331322362205,
    "p99_ratio": {
      "read": 0.9945153128205018,
      "write": 0.7699155868318173
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.062443081386596,
    "p99_ratio": {
      "read": 1.087815068906263,
      "write": 1.010237382688717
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
    "wall_seconds": 4.03866453,
    "goodput_successful_per_second": 247.6066017793263,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.105747,
        "p95_ms": 7.730596,
        "p99_ms": 9.237328,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.105747,
            "p95_ms": 7.730596,
            "p99_ms": 9.237328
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
        "p50_ms": 28.063289,
        "p95_ms": 55.431933,
        "p99_ms": 89.780182,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.063289,
            "p95_ms": 55.431933,
            "p99_ms": 89.780182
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.087154,
    "sql_cumulative_exec_ms": 2170.0919730000005,
    "max_statement_exec_ms": 14.444459,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 130,
        "mean_ms": 0.6478704692307692,
        "median_ms": 0.5728795,
        "max_ms": 3.844866
      },
      "passport-compute:decode": {
        "count": 130,
        "mean_ms": 0.535454776923077,
        "median_ms": 0.475862,
        "max_ms": 3.704596
      },
      "passport-compute:serialize": {
        "count": 130,
        "mean_ms": 0.11124371538461539,
        "median_ms": 0.09530650000000002,
        "max_ms": 0.273895
      },
      "passport-compute:finish": {
        "count": 130,
        "mean_ms": 0.0002793923076923077,
        "median_ms": 0.000242,
        "max_ms": 0.000673
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.99812059,
        "median_ms": 5.243848999999999,
        "max_ms": 27.959842
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.518003364,
        "median_ms": 0.419677,
        "max_ms": 6.240738
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.245446208,
        "median_ms": 1.086163,
        "max_ms": 7.094688
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.83443421,
        "median_ms": 0.712382,
        "max_ms": 4.871008
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.152110644,
        "median_ms": 0.9848335,
        "max_ms": 8.954409
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.244758328,
        "median_ms": 1.92643,
        "max_ms": 17.40659
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001735424,
        "median_ms": 0.000945,
        "max_ms": 0.044549000000000005
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.568403414,
        "median_ms": 5.73607,
        "max_ms": 30.449634
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.006246832,
        "median_ms": 0.004086,
        "max_ms": 0.231279
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.168294304,
        "median_ms": 0.1406285,
        "max_ms": 1.9630429999999999
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.037490462,
        "median_ms": 5.2770665,
        "max_ms": 28.216013
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.349045082,
        "median_ms": 0.27342900000000003,
        "max_ms": 3.198449
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.005857842,
        "median_ms": 0.0028215000000000002,
        "max_ms": 0.655956
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.15476793,
        "median_ms": 6.212555,
        "max_ms": 31.801734999999997
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000953958,
        "median_ms": 0.0007825,
        "max_ms": 0.024443999999999997
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.158553332,
        "median_ms": 0.13226100000000002,
        "max_ms": 2.06279
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.032993696,
        "median_ms": 0.026677,
        "max_ms": 0.348921
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.294438956,
        "median_ms": 0.23574649999999997,
        "max_ms": 4.1125609999999995
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.64471051,
        "median_ms": 5.8097785,
        "max_ms": 30.627303
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.021861016,
        "median_ms": 0.011372,
        "max_ms": 1.389642
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.918560864,
        "median_ms": 6.8835055,
        "max_ms": 33.497766
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.051967585999999996,
        "median_ms": 0.034736500000000003,
        "max_ms": 1.87157
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.700003272,
        "median_ms": 0.5919675,
        "max_ms": 4.1274880000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.165984776,
        "median_ms": 6.224532999999999,
        "max_ms": 31.849926
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.453483106,
    "goodput_successful_per_second": 289.5627311054812,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.043255,
        "p95_ms": 6.681499,
        "p99_ms": 7.48349,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.043255,
            "p95_ms": 6.681499,
            "p99_ms": 7.48349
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
        "p50_ms": 25.755575,
        "p95_ms": 38.895432,
        "p99_ms": 45.298141,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.755575,
            "p95_ms": 38.895432,
            "p99_ms": 45.298141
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.208535,
    "sql_cumulative_exec_ms": 1910.2881409999998,
    "max_statement_exec_ms": 9.997789,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 127,
        "mean_ms": 0.6640213543307086,
        "median_ms": 0.613303,
        "max_ms": 1.604086
      },
      "passport-compute:decode": {
        "count": 127,
        "mean_ms": 0.542709251968504,
        "median_ms": 0.49676699999999996,
        "max_ms": 1.480843
      },
      "passport-compute:serialize": {
        "count": 127,
        "mean_ms": 0.12014192913385827,
        "median_ms": 0.09779499999999999,
        "max_ms": 0.551469
      },
      "passport-compute:finish": {
        "count": 127,
        "mean_ms": 0.0002479291338582677,
        "median_ms": 0.000229,
        "max_ms": 0.0007700000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.169728046,
        "median_ms": 4.798413,
        "max_ms": 23.616097999999997
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.452593004,
        "median_ms": 0.403131,
        "max_ms": 3.298576
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.059239212,
        "median_ms": 0.9731894999999999,
        "max_ms": 5.804773
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.742638344,
        "median_ms": 0.664639,
        "max_ms": 3.422445
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.999786796,
        "median_ms": 0.91847,
        "max_ms": 4.20971
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.913369586,
        "median_ms": 1.7605024999999999,
        "max_ms": 10.934124
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00096927,
        "median_ms": 0.000777,
        "max_ms": 0.012602
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.6212357,
        "median_ms": 5.1889544999999995,
        "max_ms": 25.940617
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004975262,
        "median_ms": 0.003818,
        "max_ms": 0.12344100000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.174799012,
        "median_ms": 0.13752599999999998,
        "max_ms": 2.268228
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.198190334,
        "median_ms": 4.8272245,
        "max_ms": 23.635355
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.239032942,
        "median_ms": 0.19775900000000002,
        "max_ms": 4.289308
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002962798,
        "median_ms": 0.002735,
        "max_ms": 0.025741
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.11691042,
        "median_ms": 5.650944000000001,
        "max_ms": 27.262143
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.003654158,
        "median_ms": 0.0007490000000000001,
        "max_ms": 1.3652149999999998
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.136085756,
        "median_ms": 0.129463,
        "max_ms": 0.542554
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03077188,
        "median_ms": 0.0251945,
        "max_ms": 0.6288549999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.252244044,
        "median_ms": 0.220086,
        "max_ms": 1.723512
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.680888756,
        "median_ms": 5.2418365,
        "max_ms": 26.080845
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01219471,
        "median_ms": 0.010907,
        "max_ms": 0.049196000000000004
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.776039454,
        "median_ms": 6.2613785,
        "max_ms": 29.576586
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03513248,
        "median_ms": 0.031622,
        "max_ms": 0.194382
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.614185902,
        "median_ms": 0.554677,
        "max_ms": 3.282416
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.126307732,
        "median_ms": 5.6583805,
        "max_ms": 27.277949999999997
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.528156949,
    "goodput_successful_per_second": 283.43410297646597,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.900289000000001,
        "p95_ms": 7.236985,
        "p99_ms": 9.33107,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.900289000000001,
            "p95_ms": 7.236985,
            "p99_ms": 9.33107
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
        "p50_ms": 26.215557,
        "p95_ms": 39.792429999999996,
        "p99_ms": 50.09408,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.215557,
            "p95_ms": 39.792429999999996,
            "p99_ms": 50.09408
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.289688,
    "sql_cumulative_exec_ms": 1915.9320999999995,
    "max_statement_exec_ms": 8.523036,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 131,
        "mean_ms": 0.6083630687022901,
        "median_ms": 0.56699,
        "max_ms": 1.389721
      },
      "passport-compute:decode": {
        "count": 131,
        "mean_ms": 0.4870290916030534,
        "median_ms": 0.459275,
        "max_ms": 1.305009
      },
      "passport-compute:serialize": {
        "count": 131,
        "mean_ms": 0.12013784732824427,
        "median_ms": 0.094276,
        "max_ms": 0.463154
      },
      "passport-compute:finish": {
        "count": 131,
        "mean_ms": 0.0002950229007633588,
        "median_ms": 0.000275,
        "max_ms": 0.000616
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.2353915,
        "median_ms": 4.86707,
        "max_ms": 19.388516000000003
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.445530992,
        "median_ms": 0.4080945,
        "max_ms": 2.2415540000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.067173706,
        "median_ms": 0.9887840000000001,
        "max_ms": 3.4756129999999996
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.73735404,
        "median_ms": 0.679543,
        "max_ms": 2.15882
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.055094214,
        "median_ms": 0.9389025,
        "max_ms": 4.851431
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.927785088,
        "median_ms": 1.7770685,
        "max_ms": 9.634119
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001175812,
        "median_ms": 0.000967,
        "max_ms": 0.051888000000000004
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.685715188,
        "median_ms": 5.263351999999999,
        "max_ms": 19.947739
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004577428,
        "median_ms": 0.0039785,
        "max_ms": 0.043038
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.164711778,
        "median_ms": 0.134659,
        "max_ms": 3.1198129999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.270309684,
        "median_ms": 4.896300999999999,
        "max_ms": 19.419465
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.241742296,
        "median_ms": 0.1992525,
        "max_ms": 2.067056
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00322243,
        "median_ms": 0.0027915,
        "max_ms": 0.0784
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.215303906,
        "median_ms": 5.7374005,
        "max_ms": 21.146012
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001121862,
        "median_ms": 0.0007285,
        "max_ms": 0.12135699999999999
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.143336014,
        "median_ms": 0.130886,
        "max_ms": 0.809102
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031109346,
        "median_ms": 0.024850999999999998,
        "max_ms": 0.291056
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.27386186,
        "median_ms": 0.22638399999999997,
        "max_ms": 2.310282
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.747435016,
        "median_ms": 5.3178325,
        "max_ms": 20.021196
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.017325998,
        "median_ms": 0.011034,
        "max_ms": 2.318621
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.909998382,
        "median_ms": 6.3833044999999995,
        "max_ms": 23.680839
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037507854,
        "median_ms": 0.033289,
        "max_ms": 0.26515099999999997
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.647112466,
        "median_ms": 0.5704635,
        "max_ms": 4.290669
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.224946802,
        "median_ms": 5.7470865,
        "max_ms": 21.152957999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.475155013,
    "goodput_successful_per_second": 287.75694789416866,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.160255,
        "p95_ms": 7.775751,
        "p99_ms": 8.45569,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.160255,
            "p95_ms": 7.775751,
            "p99_ms": 8.45569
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
        "p50_ms": 25.895507000000002,
        "p95_ms": 41.949400999999995,
        "p99_ms": 49.461568,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.895507000000002,
            "p95_ms": 41.949400999999995,
            "p99_ms": 49.461568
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.287608,
    "sql_cumulative_exec_ms": 1906.0115169999995,
    "max_statement_exec_ms": 7.58277,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 131,
        "mean_ms": 0.6034273664122137,
        "median_ms": 0.5337090000000001,
        "max_ms": 1.403939
      },
      "passport-compute:decode": {
        "count": 131,
        "mean_ms": 0.4897607786259542,
        "median_ms": 0.425657,
        "max_ms": 1.24322
      },
      "passport-compute:serialize": {
        "count": 131,
        "mean_ms": 0.11251977862595419,
        "median_ms": 0.09214699999999999,
        "max_ms": 0.6508529999999999
      },
      "passport-compute:finish": {
        "count": 131,
        "mean_ms": 0.00027198473282442746,
        "median_ms": 0.000246,
        "max_ms": 0.000519
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.186029466,
        "median_ms": 4.8134625,
        "max_ms": 17.96519
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.442005506,
        "median_ms": 0.395631,
        "max_ms": 2.760906
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.05652288,
        "median_ms": 0.9806630000000001,
        "max_ms": 4.337219
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.742203308,
        "median_ms": 0.669694,
        "max_ms": 3.415341
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.01510342,
        "median_ms": 0.9295495,
        "max_ms": 4.059899
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.92793309,
        "median_ms": 1.7596595000000002,
        "max_ms": 9.313528999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001009176,
        "median_ms": 0.0008215,
        "max_ms": 0.021696999999999998
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.624795182,
        "median_ms": 5.199857,
        "max_ms": 18.666265000000003
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00497177,
        "median_ms": 0.0040420000000000005,
        "max_ms": 0.066557
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.16860798,
        "median_ms": 0.13973000000000002,
        "max_ms": 3.2990570000000004
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.215664848,
        "median_ms": 4.8427015,
        "max_ms": 18.002539000000002
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.231488324,
        "median_ms": 0.1970745,
        "max_ms": 2.533618
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002831062,
        "median_ms": 0.0026425,
        "max_ms": 0.02812
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.147847526,
        "median_ms": 5.6994225,
        "max_ms": 19.793326
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001057306,
        "median_ms": 0.000719,
        "max_ms": 0.053585999999999995
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14228403,
        "median_ms": 0.12796849999999999,
        "max_ms": 2.6463490000000003
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030529996,
        "median_ms": 0.0259975,
        "max_ms": 0.138253
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.274192984,
        "median_ms": 0.22363300000000003,
        "max_ms": 2.552872
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.686469376,
        "median_ms": 5.2505675,
        "max_ms": 18.721137
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012132066,
        "median_ms": 0.010446500000000001,
        "max_ms": 0.097434
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.817641876,
        "median_ms": 6.2972615,
        "max_ms": 23.319574
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03842651,
        "median_ms": 0.032824,
        "max_ms": 0.90335
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.621503716,
        "median_ms": 0.561983,
        "max_ms": 3.470716
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.157120794,
        "median_ms": 5.70679,
        "max_ms": 19.801671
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
    "wall_seconds": 3.21314285,
    "goodput_successful_per_second": 311.22176843149066,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.863397,
        "p95_ms": 7.033503,
        "p99_ms": 9.307305,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.863397,
            "p95_ms": 7.033503,
            "p99_ms": 9.307305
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
        "p50_ms": 23.680721,
        "p95_ms": 39.652210000000004,
        "p99_ms": 46.524708,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 23.680721,
            "p95_ms": 39.652210000000004,
            "p99_ms": 46.524708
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.929687,
    "sql_cumulative_exec_ms": 1585.1397220000001,
    "max_statement_exec_ms": 5.6379969999999995,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 135,
        "mean_ms": 0.6734315481481481,
        "median_ms": 0.5319780000000001,
        "max_ms": 3.105975
      },
      "passport-compute:decode": {
        "count": 135,
        "mean_ms": 0.5531424666666667,
        "median_ms": 0.432027,
        "max_ms": 2.898042
      },
      "passport-compute:serialize": {
        "count": 135,
        "mean_ms": 0.11901568148148148,
        "median_ms": 0.090745,
        "max_ms": 1.298815
      },
      "passport-compute:finish": {
        "count": 135,
        "mean_ms": 0.00026722222222222224,
        "median_ms": 0.000253,
        "max_ms": 0.000494
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.52916244,
        "median_ms": 4.1983955,
        "max_ms": 14.843836
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.4975058,
        "median_ms": 0.44312450000000003,
        "max_ms": 3.005664
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.103459064,
        "median_ms": 1.0187255,
        "max_ms": 4.176080000000001
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.805015042,
        "median_ms": 0.722675,
        "max_ms": 4.686016
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.719622656,
        "median_ms": 0.6537245,
        "max_ms": 2.79364
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.400013044,
        "median_ms": 1.300953,
        "max_ms": 5.885887
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001209694,
        "median_ms": 0.0010605,
        "max_ms": 0.036907999999999996
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.0048597280000005,
        "median_ms": 4.618216,
        "max_ms": 15.556825
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004964544,
        "median_ms": 0.0038285000000000003,
        "max_ms": 0.0966
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.182913032,
        "median_ms": 0.14629399999999998,
        "max_ms": 2.280924
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.560627408,
        "median_ms": 4.2291245,
        "max_ms": 14.879208
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.252109928,
        "median_ms": 0.21289799999999998,
        "max_ms": 2.581957
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002980754,
        "median_ms": 0.0027875,
        "max_ms": 0.030319
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.55435774,
        "median_ms": 5.1101315,
        "max_ms": 18.794919
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001167858,
        "median_ms": 0.000773,
        "max_ms": 0.06792
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14182464,
        "median_ms": 0.1344765,
        "max_ms": 0.419168
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031470036,
        "median_ms": 0.02424,
        "max_ms": 0.5873360000000001
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.300827438,
        "median_ms": 0.2479895,
        "max_ms": 3.287778
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.06553309,
        "median_ms": 4.678504500000001,
        "max_ms": 15.650101999999999
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012326,
        "median_ms": 0.0111495,
        "max_ms": 0.188843
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.288174614,
        "median_ms": 5.794748,
        "max_ms": 26.234393
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037593168,
        "median_ms": 0.0345815,
        "max_ms": 0.2475
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.685852496,
        "median_ms": 0.628939,
        "max_ms": 7.3842159999999994
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.564340072,
        "median_ms": 5.118535,
        "max_ms": 18.81482
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.079089057,
    "goodput_successful_per_second": 324.7713792904432,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.846157,
        "p95_ms": 7.258729000000001,
        "p99_ms": 8.817910999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.846157,
            "p95_ms": 7.258729000000001,
            "p99_ms": 8.817910999999999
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
        "p50_ms": 22.803252,
        "p95_ms": 37.080545,
        "p99_ms": 44.705293,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.803252,
            "p95_ms": 37.080545,
            "p99_ms": 44.705293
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.964074,
    "sql_cumulative_exec_ms": 1587.052409,
    "max_statement_exec_ms": 4.094040000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 135,
        "mean_ms": 0.6260704888888889,
        "median_ms": 0.543145,
        "max_ms": 2.148822
      },
      "passport-compute:decode": {
        "count": 135,
        "mean_ms": 0.5082548,
        "median_ms": 0.449732,
        "max_ms": 2.063834
      },
      "passport-compute:serialize": {
        "count": 135,
        "mean_ms": 0.11668393333333334,
        "median_ms": 0.098746,
        "max_ms": 0.36826699999999996
      },
      "passport-compute:finish": {
        "count": 135,
        "mean_ms": 0.0002590222222222222,
        "median_ms": 0.000229,
        "max_ms": 0.000633
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.384038574,
        "median_ms": 4.018321,
        "max_ms": 17.69104
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.46473135,
        "median_ms": 0.4189965,
        "max_ms": 4.683555
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.0761237240000001,
        "median_ms": 0.981374,
        "max_ms": 3.9923770000000003
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.762220894,
        "median_ms": 0.6796685,
        "max_ms": 2.9009069999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.698512542,
        "median_ms": 0.6196885000000001,
        "max_ms": 3.568503
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.380206932,
        "median_ms": 1.2561795,
        "max_ms": 7.620799
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001050948,
        "median_ms": 0.0007795,
        "max_ms": 0.023223
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.823793668,
        "median_ms": 4.4278925000000005,
        "max_ms": 18.799551
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005013566,
        "median_ms": 0.0037015,
        "max_ms": 0.103197
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.160317578,
        "median_ms": 0.1381255,
        "max_ms": 2.104851
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.412792322,
        "median_ms": 4.0556585,
        "max_ms": 17.715358000000002
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.241614634,
        "median_ms": 0.206438,
        "max_ms": 2.093466
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002949266,
        "median_ms": 0.0025935,
        "max_ms": 0.028954
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.333605524,
        "median_ms": 4.883982,
        "max_ms": 19.479557
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000964812,
        "median_ms": 0.0007884999999999999,
        "max_ms": 0.041315
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142666088,
        "median_ms": 0.1304855,
        "max_ms": 2.438614
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030337522,
        "median_ms": 0.0258625,
        "max_ms": 0.328464
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.256219694,
        "median_ms": 0.22760249999999999,
        "max_ms": 2.0526199999999997
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.886301038,
        "median_ms": 4.4804285,
        "max_ms": 18.856894
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.016023662,
        "median_ms": 0.010636,
        "max_ms": 2.1783129999999997
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.0182964,
        "median_ms": 5.512389,
        "max_ms": 21.171392
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038881846,
        "median_ms": 0.03356050000000001,
        "max_ms": 0.282719
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.636056204,
        "median_ms": 0.5614095,
        "max_ms": 4.63737
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.342955812,
        "median_ms": 4.897843,
        "max_ms": 19.486079999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.123829865,
    "goodput_successful_per_second": 320.11986670727345,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.822525000000001,
        "p95_ms": 7.821501999999999,
        "p99_ms": 9.279892,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.822525000000001,
            "p95_ms": 7.821501999999999,
            "p99_ms": 9.279892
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
        "p50_ms": 23.415653000000002,
        "p95_ms": 35.466256,
        "p99_ms": 38.568213,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 23.415653000000002,
            "p95_ms": 35.466256,
            "p99_ms": 38.568213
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.854612,
    "sql_cumulative_exec_ms": 1567.1747099999998,
    "max_statement_exec_ms": 4.71096,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 132,
        "mean_ms": 0.6212812878787879,
        "median_ms": 0.547072,
        "max_ms": 1.8004769999999999
      },
      "passport-compute:decode": {
        "count": 132,
        "mean_ms": 0.4913783409090909,
        "median_ms": 0.4381175,
        "max_ms": 1.595699
      },
      "passport-compute:serialize": {
        "count": 132,
        "mean_ms": 0.12881217424242425,
        "median_ms": 0.1154575,
        "max_ms": 0.416193
      },
      "passport-compute:finish": {
        "count": 132,
        "mean_ms": 0.0002451060606060606,
        "median_ms": 0.0002275,
        "max_ms": 0.000503
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.4430066,
        "median_ms": 4.1462354999999995,
        "max_ms": 15.633662999999999
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.478151072,
        "median_ms": 0.432906,
        "max_ms": 3.402323
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.093813934,
        "median_ms": 1.0056464999999999,
        "max_ms": 3.8743380000000003
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.77108151,
        "median_ms": 0.7006205,
        "max_ms": 3.49539
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.698656698,
        "median_ms": 0.639556,
        "max_ms": 3.491961
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.398921908,
        "median_ms": 1.2907465,
        "max_ms": 5.961408
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001184204,
        "median_ms": 0.001027,
        "max_ms": 0.013379
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.876590842,
        "median_ms": 4.5397965,
        "max_ms": 16.419435999999997
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00454567,
        "median_ms": 0.0038250000000000003,
        "max_ms": 0.055119
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.172047416,
        "median_ms": 0.1385845,
        "max_ms": 4.142271
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.473570844,
        "median_ms": 4.178744999999999,
        "max_ms": 15.658994
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22220763600000001,
        "median_ms": 0.20471999999999999,
        "max_ms": 1.3202800000000001
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002935098,
        "median_ms": 0.0028185,
        "max_ms": 0.023676000000000003
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.41336712,
        "median_ms": 5.052751000000001,
        "max_ms": 18.094312000000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000888512,
        "median_ms": 0.0007214999999999999,
        "max_ms": 0.028446
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.145160134,
        "median_ms": 0.1340605,
        "max_ms": 1.401587
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.034364844,
        "median_ms": 0.0254575,
        "max_ms": 1.997454
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.274846166,
        "median_ms": 0.23308849999999998,
        "max_ms": 3.9300819999999996
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.944111756,
        "median_ms": 4.595703500000001,
        "max_ms": 16.499554
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012851096,
        "median_ms": 0.0113465,
        "max_ms": 0.07926
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.103196016,
        "median_ms": 5.675202499999999,
        "max_ms": 20.328458
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037841762,
        "median_ms": 0.034827,
        "max_ms": 0.24022400000000002
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.64145016,
        "median_ms": 0.5701719999999999,
        "max_ms": 3.551262
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.423556376,
        "median_ms": 5.0626895,
        "max_ms": 18.103494
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.270909354,
    "goodput_successful_per_second": 305.72537841108266,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.970854999999999,
        "p95_ms": 7.0242439999999995,
        "p99_ms": 9.198227,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.970854999999999,
            "p95_ms": 7.0242439999999995,
            "p99_ms": 9.198227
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
        "p50_ms": 23.175345,
        "p95_ms": 38.326091,
        "p99_ms": 49.967925,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 23.175345,
            "p95_ms": 38.326091,
            "p99_ms": 49.967925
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.072504,
    "sql_cumulative_exec_ms": 1568.051924,
    "max_statement_exec_ms": 3.832022,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 133,
        "mean_ms": 0.6253713834586466,
        "median_ms": 0.5496570000000001,
        "max_ms": 1.8251700000000002
      },
      "passport-compute:decode": {
        "count": 133,
        "mean_ms": 0.5095839548872181,
        "median_ms": 0.453757,
        "max_ms": 1.737414
      },
      "passport-compute:serialize": {
        "count": 133,
        "mean_ms": 0.11462762406015038,
        "median_ms": 0.096724,
        "max_ms": 0.378244
      },
      "passport-compute:finish": {
        "count": 133,
        "mean_ms": 0.0003045187969924812,
        "median_ms": 0.000309,
        "max_ms": 0.000751
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.421701708,
        "median_ms": 4.0634405000000005,
        "max_ms": 15.869610999999999
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.478680172,
        "median_ms": 0.4239635,
        "max_ms": 2.752274
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.074566114,
        "median_ms": 0.9892605,
        "max_ms": 3.07006
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.777494062,
        "median_ms": 0.686704,
        "max_ms": 3.101816
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.698015952,
        "median_ms": 0.6211125,
        "max_ms": 3.651544
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.39026092,
        "median_ms": 1.2706555000000002,
        "max_ms": 5.46792
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001102786,
        "median_ms": 0.0008880000000000001,
        "max_ms": 0.013842
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.171237822,
        "median_ms": 4.4790385,
        "max_ms": 151.868746
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00674677,
        "median_ms": 0.003653,
        "max_ms": 0.889765
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.170600856,
        "median_ms": 0.13932250000000002,
        "max_ms": 1.448327
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.745694194,
        "median_ms": 4.0982945,
        "max_ms": 150.720518
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.243835012,
        "median_ms": 0.206986,
        "max_ms": 2.595897
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002965502,
        "median_ms": 0.0026825,
        "max_ms": 0.026746000000000002
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.699674602,
        "median_ms": 4.9606915,
        "max_ms": 152.352449
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000792282,
        "median_ms": 0.000778,
        "max_ms": 0.0023599999999999997
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.148525188,
        "median_ms": 0.133513,
        "max_ms": 1.884588
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031330546,
        "median_ms": 0.0263345,
        "max_ms": 0.30727499999999996
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.271560556,
        "median_ms": 0.228308,
        "max_ms": 4.259329
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.233146462,
        "median_ms": 4.532674,
        "max_ms": 151.921263
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013240752,
        "median_ms": 0.011344,
        "max_ms": 0.16952699999999998
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.400888078,
        "median_ms": 5.596025,
        "max_ms": 154.013507
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037447138,
        "median_ms": 0.034043000000000004,
        "max_ms": 0.162973
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.652456558,
        "median_ms": 0.5898319999999999,
        "max_ms": 4.8621
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.710539528,
        "median_ms": 4.968178,
        "max_ms": 152.3604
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
    "goodput_ratio": 1.1678639353556541,
    "p99_ratio": {
      "read": 0.9218810563673538,
      "write": 0.8111505867951366
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1311362894559114,
    "p99_ratio": {
      "read": 0.874640531061334,
      "write": 0.9829131245847598
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1395476440123398,
    "p99_ratio": {
      "read": 1.0528203529037559,
      "write": 0.8499491301762737
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1492975935206073,
    "p99_ratio": {
      "read": 0.8648442120441022,
      "write": 0.7584366794105813
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 16,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.484457507,
    "goodput_successful_per_second": 286.9887200492699,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.4138340000000005,
        "p95_ms": 9.777918,
        "p99_ms": 11.104016,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.4138340000000005,
            "p95_ms": 9.777918,
            "p99_ms": 11.104016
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
        "p50_ms": 106.92974,
        "p95_ms": 116.00888900000001,
        "p99_ms": 212.919539,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 106.92974,
            "p95_ms": 116.00888900000001,
            "p99_ms": 212.919539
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.970633,
    "sql_cumulative_exec_ms": 1735.9706739999995,
    "max_statement_exec_ms": 12.34078,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 40,
        "mean_ms": 0.6770378,
        "median_ms": 0.5277295,
        "max_ms": 2.663432
      },
      "passport-compute:decode": {
        "count": 40,
        "mean_ms": 0.541854925,
        "median_ms": 0.3941995,
        "max_ms": 2.562521
      },
      "passport-compute:serialize": {
        "count": 40,
        "mean_ms": 0.1339923,
        "median_ms": 0.0924265,
        "max_ms": 0.761957
      },
      "passport-compute:finish": {
        "count": 40,
        "mean_ms": 0.000288525,
        "median_ms": 0.000223,
        "max_ms": 0.0007120000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.223716122,
        "median_ms": 4.909110500000001,
        "max_ms": 28.540943
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.45794827,
        "median_ms": 0.40414,
        "max_ms": 3.045218
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.059910248,
        "median_ms": 0.9853989999999999,
        "max_ms": 6.365228
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.747554856,
        "median_ms": 0.6856285,
        "max_ms": 3.813711
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.009117068,
        "median_ms": 0.9403060000000001,
        "max_ms": 5.942614
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.94670171,
        "median_ms": 1.7965495,
        "max_ms": 13.086225
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00103997,
        "median_ms": 0.0008145,
        "max_ms": 0.036636
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.646982378,
        "median_ms": 5.3080245,
        "max_ms": 30.627997
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.0048040620000000004,
        "median_ms": 0.0038865,
        "max_ms": 0.119739
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.156262318,
        "median_ms": 0.13974550000000002,
        "max_ms": 2.07118
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.254420464,
        "median_ms": 4.9332525,
        "max_ms": 28.580585
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.227231344,
        "median_ms": 0.2002525,
        "max_ms": 2.199322
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003101424,
        "median_ms": 0.002801,
        "max_ms": 0.028501000000000002
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.159379234,
        "median_ms": 5.8128535,
        "max_ms": 33.3478
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000967234,
        "median_ms": 0.000752,
        "max_ms": 0.06752899999999999
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142012298,
        "median_ms": 0.129076,
        "max_ms": 1.344062
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030287568,
        "median_ms": 0.02504,
        "max_ms": 0.226114
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.267599708,
        "median_ms": 0.224525,
        "max_ms": 2.48444
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.705359494,
        "median_ms": 5.3768595,
        "max_ms": 30.697017
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01206655,
        "median_ms": 0.010744,
        "max_ms": 0.123595
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.832916486,
        "median_ms": 6.414437,
        "max_ms": 37.676379000000004
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.036457194,
        "median_ms": 0.032908,
        "max_ms": 0.178287
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.6272198959999999,
        "median_ms": 0.5619505,
        "max_ms": 4.2821430000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.168827246,
        "median_ms": 5.819948999999999,
        "max_ms": 33.355221
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.468829852,
    "goodput_successful_per_second": 288.28165193038706,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.912324,
        "p95_ms": 11.018945,
        "p99_ms": 12.679816,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.912324,
            "p95_ms": 11.018945,
            "p99_ms": 12.679816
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
        "p50_ms": 105.544252,
        "p95_ms": 131.14447800000002,
        "p99_ms": 193.338391,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 105.544252,
            "p95_ms": 131.14447800000002,
            "p99_ms": 193.338391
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.914305,
    "sql_cumulative_exec_ms": 1704.7077460000003,
    "max_statement_exec_ms": 10.448025999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 35,
        "mean_ms": 0.6431183142857143,
        "median_ms": 0.480354,
        "max_ms": 2.4796169999999997
      },
      "passport-compute:decode": {
        "count": 35,
        "mean_ms": 0.5435119142857143,
        "median_ms": 0.389915,
        "max_ms": 2.3020929999999997
      },
      "passport-compute:serialize": {
        "count": 35,
        "mean_ms": 0.09856902857142857,
        "median_ms": 0.092537,
        "max_ms": 0.193525
      },
      "passport-compute:finish": {
        "count": 35,
        "mean_ms": 0.00019965714285714287,
        "median_ms": 0.00018199999999999998,
        "max_ms": 0.000478
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.170463868,
        "median_ms": 4.7648475,
        "max_ms": 24.502312
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.43164089,
        "median_ms": 0.3932015,
        "max_ms": 4.020608
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.04999538,
        "median_ms": 0.9722065,
        "max_ms": 4.235018999999999
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.729456926,
        "median_ms": 0.670482,
        "max_ms": 2.475072
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.020817008,
        "median_ms": 0.8871260000000001,
        "max_ms": 4.539874
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.935724104,
        "median_ms": 1.7678160000000003,
        "max_ms": 11.292999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001143118,
        "median_ms": 0.0008860000000000001,
        "max_ms": 0.024755
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.588640692,
        "median_ms": 5.1455079999999995,
        "max_ms": 25.211392999999997
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004905558,
        "median_ms": 0.0037945,
        "max_ms": 0.080348
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.156629842,
        "median_ms": 0.13409300000000002,
        "max_ms": 1.640732
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.20031861,
        "median_ms": 4.7958275,
        "max_ms": 24.534217
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.221957892,
        "median_ms": 0.1899545,
        "max_ms": 3.155492
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003245514,
        "median_ms": 0.0028250000000000003,
        "max_ms": 0.105238
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.106730106,
        "median_ms": 5.602373500000001,
        "max_ms": 26.641242
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001043582,
        "median_ms": 0.000788,
        "max_ms": 0.098276
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.1335625,
        "median_ms": 0.1264845,
        "max_ms": 0.43089
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030356664,
        "median_ms": 0.024852,
        "max_ms": 0.30811700000000003
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.28076248,
        "median_ms": 0.229595,
        "max_ms": 4.282843
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.648258062,
        "median_ms": 5.2056055,
        "max_ms": 25.293243
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011677082,
        "median_ms": 0.010488500000000001,
        "max_ms": 0.092087
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.797584078,
        "median_ms": 6.2570845,
        "max_ms": 30.259439
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038829306,
        "median_ms": 0.032878000000000004,
        "max_ms": 0.466209
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.642367296,
        "median_ms": 0.581288,
        "max_ms": 3.9358860000000004
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.115882084,
        "median_ms": 5.614098,
        "max_ms": 26.64922
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.356488055,
    "goodput_successful_per_second": 297.93045099932584,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.0036830000000005,
        "p95_ms": 8.876937,
        "p99_ms": 9.617182999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.0036830000000005,
            "p95_ms": 8.876937,
            "p99_ms": 9.617182999999999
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
        "p50_ms": 103.455161,
        "p95_ms": 118.571469,
        "p99_ms": 185.438032,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 103.455161,
            "p95_ms": 118.571469,
            "p99_ms": 185.438032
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.75169,
    "sql_cumulative_exec_ms": 1666.1586440000005,
    "max_statement_exec_ms": 9.677119,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 34,
        "mean_ms": 0.6918435882352941,
        "median_ms": 0.6134474999999999,
        "max_ms": 2.654508
      },
      "passport-compute:decode": {
        "count": 34,
        "mean_ms": 0.5455299705882353,
        "median_ms": 0.49227200000000004,
        "max_ms": 2.3248930000000003
      },
      "passport-compute:serialize": {
        "count": 34,
        "mean_ms": 0.14505594117647058,
        "median_ms": 0.127265,
        "max_ms": 0.41579
      },
      "passport-compute:finish": {
        "count": 34,
        "mean_ms": 0.00028544117647058824,
        "median_ms": 0.00025949999999999997,
        "max_ms": 0.0005589999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.002148956,
        "median_ms": 4.7083325,
        "max_ms": 23.091546
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.423662556,
        "median_ms": 0.389621,
        "max_ms": 3.206899
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.018403314,
        "median_ms": 0.9634605,
        "max_ms": 4.358188
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.711376352,
        "median_ms": 0.659486,
        "max_ms": 4.307183
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.958351726,
        "median_ms": 0.8514679999999999,
        "max_ms": 6.6481580000000005
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.888168952,
        "median_ms": 1.764945,
        "max_ms": 10.550101
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001033964,
        "median_ms": 0.000829,
        "max_ms": 0.02387
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.408436018,
        "median_ms": 5.080825,
        "max_ms": 23.873094000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00490332,
        "median_ms": 0.0039725,
        "max_ms": 0.039397
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.152676322,
        "median_ms": 0.132608,
        "max_ms": 2.2712209999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.032202064,
        "median_ms": 4.736633,
        "max_ms": 23.149333000000002
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.214680846,
        "median_ms": 0.199066,
        "max_ms": 2.6666060000000003
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002882456,
        "median_ms": 0.002777,
        "max_ms": 0.019371000000000003
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.896627178,
        "median_ms": 5.556451,
        "max_ms": 25.256871
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000956958,
        "median_ms": 0.000773,
        "max_ms": 0.041288000000000005
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.13633309799999999,
        "median_ms": 0.127031,
        "max_ms": 0.414022
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028902904,
        "median_ms": 0.024870999999999997,
        "max_ms": 0.106626
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.24985933800000001,
        "median_ms": 0.223058,
        "max_ms": 1.8317450000000002
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.46779204,
        "median_ms": 5.1365715000000005,
        "max_ms": 23.980473
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011692708,
        "median_ms": 0.0103795,
        "max_ms": 0.072741
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.568644292,
        "median_ms": 6.2173235,
        "max_ms": 31.091007
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037479946,
        "median_ms": 0.033728,
        "max_ms": 0.241432
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.623965972,
        "median_ms": 0.567825,
        "max_ms": 5.799074
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.90673318,
        "median_ms": 5.563772999999999,
        "max_ms": 25.264431000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.438552716,
    "goodput_successful_per_second": 290.82002882982704,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.368695,
        "p95_ms": 10.321663,
        "p99_ms": 11.734539999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.368695,
            "p95_ms": 10.321663,
            "p99_ms": 11.734539999999999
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
        "p50_ms": 105.163053,
        "p95_ms": 113.88486999999999,
        "p99_ms": 221.65088999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 105.163053,
            "p95_ms": 113.88486999999999,
            "p99_ms": 221.65088999999998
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.920578,
    "sql_cumulative_exec_ms": 1701.8430139999998,
    "max_statement_exec_ms": 12.058822000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.6105882368421053,
        "median_ms": 0.563463,
        "max_ms": 1.14427
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.48721565789473686,
        "median_ms": 0.46876399999999996,
        "max_ms": 0.9946539999999999
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.120495,
        "median_ms": 0.1066135,
        "max_ms": 0.323746
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.0002843157894736842,
        "median_ms": 0.0002245,
        "max_ms": 0.0009629999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.137803314,
        "median_ms": 4.844609500000001,
        "max_ms": 43.723228000000006
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.460593376,
        "median_ms": 0.402814,
        "max_ms": 14.115924999999999
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.053963358,
        "median_ms": 0.9915634999999999,
        "max_ms": 4.915379
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.716998484,
        "median_ms": 0.673453,
        "max_ms": 2.770848
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.001522094,
        "median_ms": 0.9273015,
        "max_ms": 9.236016999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.902383642,
        "median_ms": 1.7856415,
        "max_ms": 13.412983
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001062866,
        "median_ms": 0.0008110000000000001,
        "max_ms": 0.035549000000000004
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.556507596,
        "median_ms": 5.2241015,
        "max_ms": 46.192530000000005
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.006191834,
        "median_ms": 0.00402,
        "max_ms": 0.377455
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.166167838,
        "median_ms": 0.1380555,
        "max_ms": 2.2565910000000002
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.16761032,
        "median_ms": 4.874886999999999,
        "max_ms": 43.751169
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.21241813,
        "median_ms": 0.1945225,
        "max_ms": 1.779772
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003001146,
        "median_ms": 0.0027875,
        "max_ms": 0.054419999999999996
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.087517872,
        "median_ms": 5.711119500000001,
        "max_ms": 49.028872
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000899216,
        "median_ms": 0.000759,
        "max_ms": 0.028161
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146189956,
        "median_ms": 0.13424750000000002,
        "max_ms": 1.458399
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03041048,
        "median_ms": 0.025669499999999998,
        "max_ms": 0.292947
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.276349832,
        "median_ms": 0.2222985,
        "max_ms": 3.191836
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.618618572,
        "median_ms": 5.2758455,
        "max_ms": 46.693243
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013880006,
        "median_ms": 0.010748,
        "max_ms": 0.935334
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.736968018,
        "median_ms": 6.3142925000000005,
        "max_ms": 49.579191
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040253552,
        "median_ms": 0.0342185,
        "max_ms": 0.3382
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.598202926,
        "median_ms": 0.560718,
        "max_ms": 4.126824
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.098057422,
        "median_ms": 5.720019,
        "max_ms": 49.048387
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
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.983615986,
    "goodput_successful_per_second": 335.16377599942246,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.1472560000000005,
        "p95_ms": 9.222006,
        "p99_ms": 10.236581999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.1472560000000005,
            "p95_ms": 9.222006,
            "p99_ms": 10.236581999999999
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
        "p50_ms": 91.67625799999999,
        "p95_ms": 99.690052,
        "p99_ms": 172.70980899999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 91.67625799999999,
            "p95_ms": 99.690052,
            "p99_ms": 172.70980899999998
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.404752,
    "sql_cumulative_exec_ms": 1352.9655819999996,
    "max_statement_exec_ms": 4.89006,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 39,
        "mean_ms": 0.8762698205128205,
        "median_ms": 0.56582,
        "max_ms": 3.610257
      },
      "passport-compute:decode": {
        "count": 39,
        "mean_ms": 0.7341821538461538,
        "median_ms": 0.45862600000000003,
        "max_ms": 3.3236440000000003
      },
      "passport-compute:serialize": {
        "count": 39,
        "mean_ms": 0.14089346153846152,
        "median_ms": 0.095299,
        "max_ms": 1.1499119999999998
      },
      "passport-compute:finish": {
        "count": 39,
        "mean_ms": 0.0002985641025641026,
        "median_ms": 0.00025899999999999995,
        "max_ms": 0.0005139999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.254348282,
        "median_ms": 3.9997820000000006,
        "max_ms": 18.950145000000003
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.4556285,
        "median_ms": 0.4195805,
        "max_ms": 2.249572
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.049925904,
        "median_ms": 0.9810905,
        "max_ms": 4.678874
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.732659948,
        "median_ms": 0.677271,
        "max_ms": 3.631242
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.668013862,
        "median_ms": 0.6146955000000001,
        "max_ms": 4.148071
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.345858428,
        "median_ms": 1.256959,
        "max_ms": 6.365966
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000925206,
        "median_ms": 0.000771,
        "max_ms": 0.002467
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.673674566,
        "median_ms": 4.384198,
        "max_ms": 20.058517000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004284662,
        "median_ms": 0.0035585,
        "max_ms": 0.066902
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.157022366,
        "median_ms": 0.135299,
        "max_ms": 2.444025
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.282759666,
        "median_ms": 4.0288235,
        "max_ms": 18.972884999999998
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22545024,
        "median_ms": 0.2057985,
        "max_ms": 1.70828
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003029178,
        "median_ms": 0.0027645,
        "max_ms": 0.116302
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.158115926,
        "median_ms": 4.861003,
        "max_ms": 20.812569999999997
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000872682,
        "median_ms": 0.0007535,
        "max_ms": 0.021869
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.136937198,
        "median_ms": 0.13025550000000002,
        "max_ms": 0.407303
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02845705,
        "median_ms": 0.024276,
        "max_ms": 0.091608
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.247258688,
        "median_ms": 0.21659450000000002,
        "max_ms": 2.1735740000000003
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.731380912,
        "median_ms": 4.4413465,
        "max_ms": 20.127377
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01208477,
        "median_ms": 0.010768999999999999,
        "max_ms": 0.065014
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 5.832018952,
        "median_ms": 5.4885225,
        "max_ms": 24.272482
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03681966,
        "median_ms": 0.033428,
        "max_ms": 0.236286
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.628279274,
        "median_ms": 0.5649135000000001,
        "max_ms": 4.605714000000001
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.166549222,
        "median_ms": 4.8703129999999994,
        "max_ms": 20.819537
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.066677185,
    "goodput_successful_per_second": 326.0858380827586,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.827214,
        "p95_ms": 9.740578999999999,
        "p99_ms": 11.090281000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.827214,
            "p95_ms": 9.740578999999999,
            "p99_ms": 11.090281000000001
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
        "p50_ms": 90.92403999999999,
        "p95_ms": 155.999661,
        "p99_ms": 190.034842,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 90.92403999999999,
            "p95_ms": 155.999661,
            "p99_ms": 190.034842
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.707841,
    "sql_cumulative_exec_ms": 1352.4688969999995,
    "max_statement_exec_ms": 6.217519,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6820166756756757,
        "median_ms": 0.521338,
        "max_ms": 2.2638469999999997
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.5165156486486486,
        "median_ms": 0.422572,
        "max_ms": 1.400728
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.16429575675675676,
        "median_ms": 0.10851999999999999,
        "max_ms": 1.231935
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0003086756756756757,
        "median_ms": 0.00026,
        "max_ms": 0.0007549999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.244540192,
        "median_ms": 4.011791499999999,
        "max_ms": 24.400359
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.456650818,
        "median_ms": 0.4209195,
        "max_ms": 3.8027
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.04858176,
        "median_ms": 0.982916,
        "max_ms": 4.957734
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.728168636,
        "median_ms": 0.6820775,
        "max_ms": 4.754686
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.652295596,
        "median_ms": 0.6131345,
        "max_ms": 2.9380100000000002
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.35661838,
        "median_ms": 1.2608495,
        "max_ms": 12.877342
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00104299,
        "median_ms": 0.0007815000000000001,
        "max_ms": 0.027138
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.843419218,
        "median_ms": 4.3969065,
        "max_ms": 96.04187399999999
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004523844,
        "median_ms": 0.0035499999999999998,
        "max_ms": 0.092878
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.15739353,
        "median_ms": 0.13547,
        "max_ms": 1.773997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.45372015,
        "median_ms": 4.039477,
        "max_ms": 95.56149699999999
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.223598322,
        "median_ms": 0.20131349999999998,
        "max_ms": 2.258661
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00304967,
        "median_ms": 0.002803,
        "max_ms": 0.037656
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.356871458,
        "median_ms": 4.871914,
        "max_ms": 96.491706
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000708126,
        "median_ms": 0.000686,
        "max_ms": 0.002082
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.141127222,
        "median_ms": 0.131268,
        "max_ms": 0.628247
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030573944,
        "median_ms": 0.025924,
        "max_ms": 0.138795
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.270759736,
        "median_ms": 0.22630999999999998,
        "max_ms": 2.88948
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.900534916,
        "median_ms": 4.4505485,
        "max_ms": 96.097712
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011915816,
        "median_ms": 0.0107855,
        "max_ms": 0.075035
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 5.992043384,
        "median_ms": 5.4583695,
        "max_ms": 97.082765
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039771438,
        "median_ms": 0.033803,
        "max_ms": 1.002463
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.585204784,
        "median_ms": 0.544732,
        "max_ms": 4.773876
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.36670989,
        "median_ms": 4.879656000000001,
        "max_ms": 96.499588
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.945456535,
    "goodput_successful_per_second": 339.5059435158156,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.6984330000000005,
        "p95_ms": 8.698125,
        "p99_ms": 10.125166,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.6984330000000005,
            "p95_ms": 8.698125,
            "p99_ms": 10.125166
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
        "p50_ms": 91.310624,
        "p95_ms": 97.914395,
        "p99_ms": 157.612894,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 91.310624,
            "p95_ms": 97.914395,
            "p99_ms": 157.612894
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.348802,
    "sql_cumulative_exec_ms": 1325.3760590000004,
    "max_statement_exec_ms": 3.213865,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 36,
        "mean_ms": 0.6058865833333333,
        "median_ms": 0.5760025,
        "max_ms": 0.9372980000000001
      },
      "passport-compute:decode": {
        "count": 36,
        "mean_ms": 0.49245316666666666,
        "median_ms": 0.470534,
        "max_ms": 0.7013969999999999
      },
      "passport-compute:serialize": {
        "count": 36,
        "mean_ms": 0.11232047222222222,
        "median_ms": 0.0953555,
        "max_ms": 0.368579
      },
      "passport-compute:finish": {
        "count": 36,
        "mean_ms": 0.0002521388888888889,
        "median_ms": 0.0002175,
        "max_ms": 0.000504
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.174650654,
        "median_ms": 3.9764385,
        "max_ms": 16.267354
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.450534208,
        "median_ms": 0.41501599999999994,
        "max_ms": 2.833256
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.033711904,
        "median_ms": 0.975176,
        "max_ms": 3.851878
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.71105444,
        "median_ms": 0.6761935,
        "max_ms": 2.306358
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.647719988,
        "median_ms": 0.6025445,
        "max_ms": 2.4318690000000003
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.3292089,
        "median_ms": 1.251639,
        "max_ms": 7.125966
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001041016,
        "median_ms": 0.0008,
        "max_ms": 0.01889
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.603177994,
        "median_ms": 4.3665544999999995,
        "max_ms": 16.988948
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004923786,
        "median_ms": 0.0036725,
        "max_ms": 0.069637
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.16056526,
        "median_ms": 0.133863,
        "max_ms": 4.615454
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.204477592,
        "median_ms": 4.003864,
        "max_ms": 16.307163
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.229097834,
        "median_ms": 0.2014835,
        "max_ms": 2.541048
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00294082,
        "median_ms": 0.0027530000000000002,
        "max_ms": 0.028335
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.098914884,
        "median_ms": 4.854781000000001,
        "max_ms": 19.438856
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001098634,
        "median_ms": 0.0008075000000000001,
        "max_ms": 0.049724
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.134445284,
        "median_ms": 0.12389349999999999,
        "max_ms": 1.365678
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028736546,
        "median_ms": 0.024362500000000002,
        "max_ms": 0.143303
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.259496504,
        "median_ms": 0.2234885,
        "max_ms": 2.612829
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.661987346,
        "median_ms": 4.426643,
        "max_ms": 17.058703
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011813618,
        "median_ms": 0.010676499999999998,
        "max_ms": 0.131687
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 5.752662662,
        "median_ms": 5.4639825,
        "max_ms": 24.539928999999997
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.036011222,
        "median_ms": 0.032027,
        "max_ms": 0.338081
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.607967034,
        "median_ms": 0.5573714999999999,
        "max_ms": 5.455267
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.108269396,
        "median_ms": 4.862799,
        "max_ms": 19.447368
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.991873241,
    "goodput_successful_per_second": 334.23875928171384,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.1497280000000005,
        "p95_ms": 8.836636,
        "p99_ms": 10.148549,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.1497280000000005,
            "p95_ms": 8.836636,
            "p99_ms": 10.148549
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
        "p50_ms": 92.14043500000001,
        "p95_ms": 98.86818799999999,
        "p99_ms": 168.108165,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 92.14043500000001,
            "p95_ms": 98.86818799999999,
            "p99_ms": 168.108165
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
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.428392,
    "sql_cumulative_exec_ms": 1357.685975,
    "max_statement_exec_ms": 3.404244,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6058393513513514,
        "median_ms": 0.5456909999999999,
        "max_ms": 1.547935
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.49141705405405406,
        "median_ms": 0.440587,
        "max_ms": 1.394314
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.11331481081081081,
        "median_ms": 0.109901,
        "max_ms": 0.191182
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0002511081081081081,
        "median_ms": 0.00023799999999999998,
        "max_ms": 0.00045
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.236819616,
        "median_ms": 4.0426839999999995,
        "max_ms": 15.735551000000001
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.46113288,
        "median_ms": 0.42452900000000005,
        "max_ms": 2.656962
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.030592414,
        "median_ms": 0.9858754999999999,
        "max_ms": 3.729305
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.721443386,
        "median_ms": 0.677655,
        "max_ms": 2.551754
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.658206908,
        "median_ms": 0.616066,
        "max_ms": 3.117879
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.363308268,
        "median_ms": 1.2737380000000003,
        "max_ms": 7.042189
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000997238,
        "median_ms": 0.000773,
        "max_ms": 0.019622
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 4.674629088,
        "median_ms": 4.4474745,
        "max_ms": 17.972996000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004630402,
        "median_ms": 0.0038160000000000004,
        "max_ms": 0.068167
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.164781456,
        "median_ms": 0.1379915,
        "max_ms": 2.513007
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.266207194,
        "median_ms": 4.0666995,
        "max_ms": 15.766397000000001
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.234896354,
        "median_ms": 0.2033615,
        "max_ms": 2.440581
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002890292,
        "median_ms": 0.0027205,
        "max_ms": 0.059871
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.177991704,
        "median_ms": 4.9172465,
        "max_ms": 19.658797
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000851746,
        "median_ms": 0.0008055,
        "max_ms": 0.016909999999999998
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.13753599,
        "median_ms": 0.1284285,
        "max_ms": 1.080304
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03004731,
        "median_ms": 0.0246395,
        "max_ms": 0.194274
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.25880999,
        "median_ms": 0.229622,
        "max_ms": 2.2880550000000004
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 4.733459464,
        "median_ms": 4.5021495,
        "max_ms": 18.047917
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.016218792,
        "median_ms": 0.0105315,
        "max_ms": 2.236641
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 5.850175408,
        "median_ms": 5.52483,
        "max_ms": 21.451909
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037110482,
        "median_ms": 0.033158,
        "max_ms": 0.28240699999999996
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.625830064,
        "median_ms": 0.5709215,
        "max_ms": 3.530086
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 5.186890794,
        "median_ms": 4.923959,
        "max_ms": 19.688381
      }
    },
    "profile_dropped": 0
  }
]
```
