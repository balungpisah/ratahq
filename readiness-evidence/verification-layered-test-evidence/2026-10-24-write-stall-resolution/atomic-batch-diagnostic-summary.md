# atomic-batch-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 131.999 → 141.334 (+7.07%) | — | 71.234 → 68.972 (-3.18%) |
| mix/8 | 244.655 → 264.816 (+8.24%) | 9.686 → 9.356 (-3.40%) | 60.935 → 56.936 (-6.56%) |
| mix/32 | 254.561 → 269.742 (+5.96%) | 11.288 → 12.213 (+8.20%) | 240.948 → 223.964 (-7.05%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0507930385197395,
    "p99_ratio": {
      "write": 1.0101085493471462
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0910279598061847,
    "p99_ratio": {
      "write": 0.9243661309045538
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
    "wall_seconds": 7.505101751,
    "goodput_successful_per_second": 133.24269719151474,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.335015,
        "p95_ms": 65.964494,
        "p99_ms": 72.912737,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.335015,
            "p95_ms": 65.964494,
            "p99_ms": 72.912737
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.605796,
    "sql_cumulative_exec_ms": 3223.4693880000004,
    "max_statement_exec_ms": 6.750902,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.478917,
        "median_ms": 0.478917,
        "max_ms": 0.478917
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.394824,
        "median_ms": 0.394824,
        "max_ms": 0.394824
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.08302,
        "median_ms": 0.08302,
        "max_ms": 0.08302
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00036199999999999996,
        "median_ms": 0.00036199999999999996,
        "max_ms": 0.00036199999999999996
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.377549465,
        "median_ms": 5.2054124999999996,
        "max_ms": 15.914388000000002
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.3648224,
        "median_ms": 0.345815,
        "max_ms": 1.6997309999999999
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.232803688,
        "median_ms": 0.20961600000000002,
        "max_ms": 1.540443
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.925421903,
        "median_ms": 0.877965,
        "max_ms": 4.360934
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.166352794,
        "median_ms": 0.14643299999999998,
        "max_ms": 4.568308
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.676483998,
        "median_ms": 0.6477385,
        "max_ms": 2.042815
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.15456583,
        "median_ms": 1.0868190000000002,
        "max_ms": 3.8045940000000003
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.855340173,
        "median_ms": 1.7815105,
        "max_ms": 7.373425999999999
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000322999,
        "median_ms": 0.00029,
        "max_ms": 0.000797
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.884834751,
        "median_ms": 5.7030335,
        "max_ms": 16.730869
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.120665192,
        "median_ms": 0.10701050000000001,
        "max_ms": 2.059185
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.108331583,
        "median_ms": 0.0978185,
        "max_ms": 1.465307
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.431967378,
        "median_ms": 5.2580100000000005,
        "max_ms": 15.999148000000002
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.219855581,
        "median_ms": 0.1945595,
        "max_ms": 4.604484
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002845626,
        "median_ms": 0.002596,
        "max_ms": 0.126743
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.481063942,
        "median_ms": 6.286714999999999,
        "max_ms": 18.136169
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000882734,
        "median_ms": 0.0008145,
        "max_ms": 0.023451
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138582238,
        "median_ms": 0.13003399999999998,
        "max_ms": 0.524415
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.02862976,
        "median_ms": 0.024262,
        "max_ms": 0.112955
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.331615504,
        "median_ms": 0.30769349999999995,
        "max_ms": 2.282278
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.967695145,
        "median_ms": 5.780044999999999,
        "max_ms": 16.817585
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012540672,
        "median_ms": 0.0110455,
        "max_ms": 0.14843399999999998
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.311745965,
        "median_ms": 7.110037,
        "max_ms": 19.811263
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038017225,
        "median_ms": 0.0344945,
        "max_ms": 0.27495200000000003
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.758024945,
        "median_ms": 0.7225469999999999,
        "max_ms": 3.79915
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.515157695,
        "median_ms": 6.326430500000001,
        "max_ms": 18.176249
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.647854297,
    "goodput_successful_per_second": 130.7556291170802,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 60.586507,
        "p95_ms": 66.69103199999999,
        "p99_ms": 69.554937,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 60.586507,
            "p95_ms": 66.69103199999999,
            "p99_ms": 69.554937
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.887547,
    "sql_cumulative_exec_ms": 3296.7296050000014,
    "max_statement_exec_ms": 6.824809,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.6311300000000001,
        "median_ms": 0.6311300000000001,
        "max_ms": 0.6311300000000001
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.5139250000000001,
        "median_ms": 0.5139250000000001,
        "max_ms": 0.5139250000000001
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.115807,
        "median_ms": 0.115807,
        "max_ms": 0.115807
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000523,
        "median_ms": 0.000523,
        "max_ms": 0.000523
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.506301011,
        "median_ms": 5.325414,
        "max_ms": 16.188388
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.375222705,
        "median_ms": 0.3547875,
        "max_ms": 2.295675
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.232798223,
        "median_ms": 0.208893,
        "max_ms": 1.422541
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.926425178,
        "median_ms": 0.891371,
        "max_ms": 3.658417
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.167663617,
        "median_ms": 0.1441,
        "max_ms": 2.300546
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.70424725,
        "median_ms": 0.6644635000000001,
        "max_ms": 3.5273790000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.183716731,
        "median_ms": 1.1122575,
        "max_ms": 3.882336
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.914528197,
        "median_ms": 1.8243445,
        "max_ms": 7.534177000000001
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000320966,
        "median_ms": 0.00028900000000000003,
        "max_ms": 0.000744
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 6.01731012,
        "median_ms": 5.8307275,
        "max_ms": 16.969759
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.127359828,
        "median_ms": 0.1088405,
        "max_ms": 1.6017460000000001
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.115499671,
        "median_ms": 0.098355,
        "max_ms": 2.123389
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.563172823,
        "median_ms": 5.383003,
        "max_ms": 16.293533999999998
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.207095672,
        "median_ms": 0.193982,
        "max_ms": 1.859632
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.00291981,
        "median_ms": 0.0026405,
        "max_ms": 0.160716
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.614012063,
        "median_ms": 6.4136215,
        "max_ms": 18.597677
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000980062,
        "median_ms": 0.00076,
        "max_ms": 0.07225
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137331358,
        "median_ms": 0.12949100000000002,
        "max_ms": 0.717653
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028731303,
        "median_ms": 0.023759500000000003,
        "max_ms": 0.263821
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.332256659,
        "median_ms": 0.31098750000000003,
        "max_ms": 2.118426
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.101367357,
        "median_ms": 5.9121285,
        "max_ms": 17.118179
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012285516,
        "median_ms": 0.010911,
        "max_ms": 0.107556
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.447654108,
        "median_ms": 7.238982,
        "max_ms": 21.103391
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039260722,
        "median_ms": 0.0347345,
        "max_ms": 0.324115
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.755393253,
        "median_ms": 0.7170215,
        "max_ms": 4.209385
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.65259799,
        "median_ms": 6.453584,
        "max_ms": 18.626151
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
    "wall_seconds": 7.142321538,
    "goodput_successful_per_second": 140.01049864243734,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.244901999999996,
        "p95_ms": 61.789499,
        "p99_ms": 73.649779,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.244901999999996,
            "p95_ms": 61.789499,
            "p99_ms": 73.649779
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.251695,
    "sql_cumulative_exec_ms": 3195.0234629999986,
    "max_statement_exec_ms": 13.374657,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.528919,
        "median_ms": 0.528919,
        "max_ms": 0.528919
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.422949,
        "median_ms": 0.422949,
        "max_ms": 0.422949
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.104672,
        "median_ms": 0.104672,
        "max_ms": 0.104672
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000319,
        "median_ms": 0.000319,
        "max_ms": 0.000319
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.004043436,
        "median_ms": 4.8526975,
        "max_ms": 39.771989
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.416673786,
        "median_ms": 0.3884655,
        "max_ms": 3.5860119999999998
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.027841732,
        "median_ms": 0.9829775000000001,
        "max_ms": 10.99145
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.714669069,
        "median_ms": 0.6772050000000001,
        "max_ms": 3.764724
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.976303658,
        "median_ms": 0.919592,
        "max_ms": 7.475952
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.866298772,
        "median_ms": 1.7831115,
        "max_ms": 13.952278999999999
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000902164,
        "median_ms": 0.0007120000000000001,
        "max_ms": 0.019677
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.493667231,
        "median_ms": 5.331373,
        "max_ms": 41.803389
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.12418008,
        "median_ms": 0.11047399999999999,
        "max_ms": 1.346138
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.112082223,
        "median_ms": 0.09961999999999999,
        "max_ms": 1.444701
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.052905898,
        "median_ms": 4.8908685,
        "max_ms": 39.810209
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.200542997,
        "median_ms": 0.18269400000000002,
        "max_ms": 2.512082
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002797407,
        "median_ms": 0.002559,
        "max_ms": 0.117941
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.092908378,
        "median_ms": 5.918991,
        "max_ms": 42.478053
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001205344,
        "median_ms": 0.000788,
        "max_ms": 0.269462
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137859856,
        "median_ms": 0.1313665,
        "max_ms": 0.709145
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.03053179,
        "median_ms": 0.02524,
        "max_ms": 0.733232
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.334745373,
        "median_ms": 0.309662,
        "max_ms": 2.054052
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.574800071,
        "median_ms": 5.4050565,
        "max_ms": 41.871052999999996
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012560258,
        "median_ms": 0.0109285,
        "max_ms": 0.17124499999999998
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.944266361,
        "median_ms": 6.747778,
        "max_ms": 43.401348
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042151645,
        "median_ms": 0.0352545,
        "max_ms": 0.871942
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.771559192,
        "median_ms": 0.707098,
        "max_ms": 5.523054999999999
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.130143522,
        "median_ms": 5.963631,
        "max_ms": 42.496697
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.009769299,
    "goodput_successful_per_second": 142.65804726878216,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.755013,
        "p95_ms": 61.229802,
        "p99_ms": 64.29422799999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.755013,
            "p95_ms": 61.229802,
            "p99_ms": 64.29422799999999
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.113549,
    "sql_cumulative_exec_ms": 3169.3471760000007,
    "max_statement_exec_ms": 7.429575,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.5770540000000001,
        "median_ms": 0.5770540000000001,
        "max_ms": 0.5770540000000001
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.478095,
        "median_ms": 0.478095,
        "max_ms": 0.478095
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.097579,
        "median_ms": 0.097579,
        "max_ms": 0.097579
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00042500000000000003,
        "median_ms": 0.00042500000000000003,
        "max_ms": 0.00042500000000000003
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.897496153,
        "median_ms": 4.7496095,
        "max_ms": 16.451625
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.401768379,
        "median_ms": 0.381253,
        "max_ms": 2.159977
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.00834992,
        "median_ms": 0.9610855,
        "max_ms": 3.035209
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.695918592,
        "median_ms": 0.6607515,
        "max_ms": 2.7005079999999997
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.935316732,
        "median_ms": 0.882435,
        "max_ms": 3.059397
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.853874822,
        "median_ms": 1.7753305,
        "max_ms": 8.229939
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000894365,
        "median_ms": 0.000703,
        "max_ms": 0.02813
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.382992897,
        "median_ms": 5.211821,
        "max_ms": 16.972555
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.11855084,
        "median_ms": 0.1061625,
        "max_ms": 1.371178
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.10536473,
        "median_ms": 0.09435650000000001,
        "max_ms": 1.399285
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.94945237,
        "median_ms": 4.7948665,
        "max_ms": 16.489197
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.205731473,
        "median_ms": 0.1910765,
        "max_ms": 2.797263
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002728902,
        "median_ms": 0.0026810000000000002,
        "max_ms": 0.027645
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.986453528,
        "median_ms": 5.8205305,
        "max_ms": 17.727518
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000895894,
        "median_ms": 0.0007419999999999999,
        "max_ms": 0.028853999999999998
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.143771116,
        "median_ms": 0.133274,
        "max_ms": 2.2046769999999998
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.030424682,
        "median_ms": 0.025354500000000002,
        "max_ms": 0.349161
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.332110039,
        "median_ms": 0.3030575,
        "max_ms": 3.1471649999999998
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.465757876,
        "median_ms": 5.3024265,
        "max_ms": 17.038289000000002
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012346722,
        "median_ms": 0.011056,
        "max_ms": 0.096292
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.813250608,
        "median_ms": 6.6262574999999995,
        "max_ms": 18.648233
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039197873,
        "median_ms": 0.0351705,
        "max_ms": 0.39381099999999997
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.747897303,
        "median_ms": 0.7109920000000001,
        "max_ms": 5.519567
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.025758552,
        "median_ms": 5.859863,
        "max_ms": 17.750624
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
    "goodput_ratio": 1.0850138517823076,
    "p99_ratio": {
      "read": 0.9332457722577011,
      "write": 0.963590264373858
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0797840376400765,
    "p99_ratio": {
      "read": 0.99534813041969,
      "write": 0.9059841660656167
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
    "wall_seconds": 4.079337471,
    "goodput_successful_per_second": 245.13784581663018,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.976592,
        "p95_ms": 7.18218,
        "p99_ms": 9.165412,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.976592,
            "p95_ms": 7.18218,
            "p99_ms": 9.165412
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
        "p50_ms": 30.283155999999998,
        "p95_ms": 52.057531,
        "p99_ms": 60.063276,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.283155999999998,
            "p95_ms": 52.057531,
            "p99_ms": 60.063276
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.010787,
    "sql_cumulative_exec_ms": 1956.907679,
    "max_statement_exec_ms": 11.465470999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 133,
        "mean_ms": 0.6325972781954887,
        "median_ms": 0.600867,
        "max_ms": 1.357869
      },
      "passport-compute:decode": {
        "count": 133,
        "mean_ms": 0.5150961278195488,
        "median_ms": 0.49706100000000003,
        "max_ms": 1.212423
      },
      "passport-compute:serialize": {
        "count": 133,
        "mean_ms": 0.1162536090225564,
        "median_ms": 0.096679,
        "max_ms": 0.259734
      },
      "passport-compute:finish": {
        "count": 133,
        "mean_ms": 0.0003543458646616541,
        "median_ms": 0.000349,
        "max_ms": 0.000778
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.820555056,
        "median_ms": 5.3657319999999995,
        "max_ms": 28.251890000000003
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.400338396,
        "median_ms": 0.355789,
        "max_ms": 3.287089
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.272954806,
        "median_ms": 0.213078,
        "max_ms": 2.5883030000000002
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.973761826,
        "median_ms": 0.8928295,
        "max_ms": 5.470357
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.183636514,
        "median_ms": 0.1543015,
        "max_ms": 1.639499
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.730375806,
        "median_ms": 0.678029,
        "max_ms": 3.1954309999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.293743066,
        "median_ms": 1.1420409999999999,
        "max_ms": 5.585845
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.964005048,
        "median_ms": 1.805891,
        "max_ms": 12.230739
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00039234000000000003,
        "median_ms": 0.0003175,
        "max_ms": 0.019765
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.398274072,
        "median_ms": 5.905661,
        "max_ms": 29.076414
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.144372732,
        "median_ms": 0.1131975,
        "max_ms": 3.268449
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.12718292,
        "median_ms": 0.10097600000000001,
        "max_ms": 2.7364379999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.882568772,
        "median_ms": 5.4396795000000004,
        "max_ms": 28.296713
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.237322756,
        "median_ms": 0.194023,
        "max_ms": 3.740465
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.005603578,
        "median_ms": 0.0027254999999999996,
        "max_ms": 1.302884
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.047764252,
        "median_ms": 6.4844005,
        "max_ms": 30.455411
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001440734,
        "median_ms": 0.0008025,
        "max_ms": 0.06530200000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.144429114,
        "median_ms": 0.133905,
        "max_ms": 1.3517990000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030303888,
        "median_ms": 0.024537,
        "max_ms": 0.441864
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.370559374,
        "median_ms": 0.31664749999999997,
        "max_ms": 2.6536429999999998
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.48542947,
        "median_ms": 5.98604,
        "max_ms": 29.158065
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.014297252,
        "median_ms": 0.0111615,
        "max_ms": 0.611108
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.95434892,
        "median_ms": 7.2667035,
        "max_ms": 37.335011
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040506362,
        "median_ms": 0.035319500000000004,
        "max_ms": 0.387182
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.828479884,
        "median_ms": 0.71742,
        "max_ms": 6.828685
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.08497738,
        "median_ms": 6.520284,
        "max_ms": 30.480356
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.095458303,
    "goodput_successful_per_second": 244.17291692787623,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.951197,
        "p95_ms": 7.794124,
        "p99_ms": 10.206649,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.951197,
            "p95_ms": 7.794124,
            "p99_ms": 10.206649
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
        "p50_ms": 30.293181,
        "p95_ms": 50.942709,
        "p99_ms": 61.805738,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.293181,
            "p95_ms": 50.942709,
            "p99_ms": 61.805738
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.032368,
    "sql_cumulative_exec_ms": 1974.3218010000005,
    "max_statement_exec_ms": 10.783264,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 131,
        "mean_ms": 0.6601189236641222,
        "median_ms": 0.5602689999999999,
        "max_ms": 2.461253
      },
      "passport-compute:decode": {
        "count": 131,
        "mean_ms": 0.5198840076335878,
        "median_ms": 0.434919,
        "max_ms": 2.179246
      },
      "passport-compute:serialize": {
        "count": 131,
        "mean_ms": 0.13884970992366413,
        "median_ms": 0.118505,
        "max_ms": 0.505151
      },
      "passport-compute:finish": {
        "count": 131,
        "mean_ms": 0.00033537404580152673,
        "median_ms": 0.00032,
        "max_ms": 0.000594
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.869475354,
        "median_ms": 5.443589,
        "max_ms": 27.001319
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.401136414,
        "median_ms": 0.35653749999999995,
        "max_ms": 3.160412
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.275983228,
        "median_ms": 0.21437650000000003,
        "max_ms": 3.4782279999999997
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.975478254,
        "median_ms": 0.8993040000000001,
        "max_ms": 3.66204
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.194656664,
        "median_ms": 0.1528915,
        "max_ms": 2.366839
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.743246022,
        "median_ms": 0.683584,
        "max_ms": 2.8111159999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.293570472,
        "median_ms": 1.1529435000000001,
        "max_ms": 6.832996
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.983588374,
        "median_ms": 1.863416,
        "max_ms": 11.566267999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000331618,
        "median_ms": 0.000295,
        "max_ms": 0.000723
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.442329338,
        "median_ms": 5.936949,
        "max_ms": 27.864639
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.142268392,
        "median_ms": 0.11289350000000001,
        "max_ms": 2.8847199999999997
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.132237456,
        "median_ms": 0.1038905,
        "max_ms": 2.6067159999999996
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.933286696,
        "median_ms": 5.497793,
        "max_ms": 27.134522
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.23047556,
        "median_ms": 0.1926275,
        "max_ms": 3.296456
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002907716,
        "median_ms": 0.0026335,
        "max_ms": 0.060008
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.085572032,
        "median_ms": 6.508026,
        "max_ms": 28.687037
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00093343,
        "median_ms": 0.000762,
        "max_ms": 0.054877
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.140741248,
        "median_ms": 0.131753,
        "max_ms": 0.597017
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028608594,
        "median_ms": 0.024127,
        "max_ms": 0.142843
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.368759954,
        "median_ms": 0.31784749999999995,
        "max_ms": 2.39443
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.533516878,
        "median_ms": 6.0280035,
        "max_ms": 27.934521
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011964818,
        "median_ms": 0.010107999999999999,
        "max_ms": 0.08820199999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.98805418,
        "median_ms": 7.3216145,
        "max_ms": 33.375338
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042830764,
        "median_ms": 0.034631499999999996,
        "max_ms": 1.038884
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.8158389620000001,
        "median_ms": 0.6998545,
        "max_ms": 7.11327
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.128979322,
        "median_ms": 6.555783,
        "max_ms": 28.705907999999997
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
    "wall_seconds": 3.759710039,
    "goodput_successful_per_second": 265.97795830711937,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.939049,
        "p95_ms": 7.4175059999999995,
        "p99_ms": 8.553582,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.939049,
            "p95_ms": 7.4175059999999995,
            "p99_ms": 8.553582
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
        "p50_ms": 27.786009,
        "p95_ms": 48.103632,
        "p99_ms": 57.876388,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.786009,
            "p95_ms": 48.103632,
            "p99_ms": 57.876388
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.530827,
    "sql_cumulative_exec_ms": 1901.312153,
    "max_statement_exec_ms": 9.468637000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 129,
        "mean_ms": 0.6073287131782946,
        "median_ms": 0.5374359999999999,
        "max_ms": 2.001509
      },
      "passport-compute:decode": {
        "count": 129,
        "mean_ms": 0.5012295581395348,
        "median_ms": 0.444347,
        "max_ms": 1.865568
      },
      "passport-compute:serialize": {
        "count": 129,
        "mean_ms": 0.10496822480620155,
        "median_ms": 0.08991,
        "max_ms": 0.22261
      },
      "passport-compute:finish": {
        "count": 129,
        "mean_ms": 0.0002736356589147287,
        "median_ms": 0.00025899999999999995,
        "max_ms": 0.0005390000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.259161478,
        "median_ms": 4.843321,
        "max_ms": 25.970302
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.429339074,
        "median_ms": 0.3908205,
        "max_ms": 2.685864
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.06604707,
        "median_ms": 0.9793635,
        "max_ms": 6.69975
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.753328074,
        "median_ms": 0.6802675,
        "max_ms": 3.078536
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.041709534,
        "median_ms": 0.9114499999999999,
        "max_ms": 4.6656759999999995
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.96664633,
        "median_ms": 1.808242,
        "max_ms": 11.539258
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000856028,
        "median_ms": 0.0006709999999999999,
        "max_ms": 0.015315000000000002
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.789545528,
        "median_ms": 5.315821,
        "max_ms": 27.820541000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.133501952,
        "median_ms": 0.1093235,
        "max_ms": 1.2624870000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.1303108,
        "median_ms": 0.09981100000000001,
        "max_ms": 2.592867
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.312867046,
        "median_ms": 4.8904955,
        "max_ms": 26.014074
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.208928144,
        "median_ms": 0.1896575,
        "max_ms": 2.3283240000000003
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002759372,
        "median_ms": 0.0025945,
        "max_ms": 0.021646
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.428330146,
        "median_ms": 5.9144515,
        "max_ms": 29.6458
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000892354,
        "median_ms": 0.000752,
        "max_ms": 0.031545
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.136126326,
        "median_ms": 0.128206,
        "max_ms": 0.515314
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029138194,
        "median_ms": 0.023897,
        "max_ms": 0.29866400000000004
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.378192404,
        "median_ms": 0.3083725,
        "max_ms": 4.437486
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.870611928,
        "median_ms": 5.392434,
        "max_ms": 27.886423
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012186264,
        "median_ms": 0.010276,
        "max_ms": 0.352645
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.319757912,
        "median_ms": 6.685893999999999,
        "max_ms": 35.379117
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.03786534,
        "median_ms": 0.033661,
        "max_ms": 0.238617
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.816968394,
        "median_ms": 0.706893,
        "max_ms": 5.6249530000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.464553102,
        "median_ms": 5.9489035,
        "max_ms": 29.697938
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.792849459,
    "goodput_successful_per_second": 263.65401812273717,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.097081,
        "p95_ms": 7.646003,
        "p99_ms": 10.159168999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.097081,
            "p95_ms": 7.646003,
            "p99_ms": 10.159168999999999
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
        "p50_ms": 28.189247,
        "p95_ms": 45.297865,
        "p99_ms": 55.99502,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.189247,
            "p95_ms": 45.297865,
            "p99_ms": 55.99502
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.720679,
    "sql_cumulative_exec_ms": 1946.7563460000006,
    "max_statement_exec_ms": 7.6734350000000004,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 133,
        "mean_ms": 0.6279585037593985,
        "median_ms": 0.553778,
        "max_ms": 1.546949
      },
      "passport-compute:decode": {
        "count": 133,
        "mean_ms": 0.5091941203007518,
        "median_ms": 0.437579,
        "max_ms": 1.4198410000000001
      },
      "passport-compute:serialize": {
        "count": 133,
        "mean_ms": 0.11714612030075187,
        "median_ms": 0.093596,
        "max_ms": 0.5847880000000001
      },
      "passport-compute:finish": {
        "count": 133,
        "mean_ms": 0.00034121804511278196,
        "median_ms": 0.000307,
        "max_ms": 0.000603
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.299172896,
        "median_ms": 4.9581055,
        "max_ms": 20.720503
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.442416058,
        "median_ms": 0.406247,
        "max_ms": 2.965263
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.077527542,
        "median_ms": 0.9950289999999999,
        "max_ms": 4.829896
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.753031976,
        "median_ms": 0.692953,
        "max_ms": 3.298594
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.060898476,
        "median_ms": 0.9469019999999999,
        "max_ms": 5.49996
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.962889348,
        "median_ms": 1.824725,
        "max_ms": 8.554082
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001117776,
        "median_ms": 0.0007565,
        "max_ms": 0.092648
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.840505134,
        "median_ms": 5.462963,
        "max_ms": 21.361854
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.130276528,
        "median_ms": 0.10875699999999999,
        "max_ms": 1.898879
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.117841738,
        "median_ms": 0.099788,
        "max_ms": 1.682607
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.354609318,
        "median_ms": 5.0100435,
        "max_ms": 20.771604999999997
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.229315898,
        "median_ms": 0.1981935,
        "max_ms": 1.839551
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003212284,
        "median_ms": 0.002732,
        "max_ms": 0.056449
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.49514099,
        "median_ms": 6.0705635000000004,
        "max_ms": 22.855747
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000941528,
        "median_ms": 0.000776,
        "max_ms": 0.053588000000000004
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.148427716,
        "median_ms": 0.1329975,
        "max_ms": 2.267781
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031309546,
        "median_ms": 0.0253525,
        "max_ms": 0.500008
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.375331344,
        "median_ms": 0.315516,
        "max_ms": 3.183911
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.926267256,
        "median_ms": 5.535180499999999,
        "max_ms": 21.450215
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011819174,
        "median_ms": 0.010243,
        "max_ms": 0.17737499999999998
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.379999994,
        "median_ms": 6.8414405,
        "max_ms": 24.9132
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037840432,
        "median_ms": 0.0348825,
        "max_ms": 0.225816
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.810605364,
        "median_ms": 0.6939065,
        "max_ms": 4.7610600000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.531124158,
        "median_ms": 6.0987565,
        "max_ms": 22.905169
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
    "goodput_ratio": 1.0809021924515239,
    "p99_ratio": {
      "read": 1.1133202594960263,
      "write": 0.8722267244459457
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0378955134084697,
    "p99_ratio": {
      "read": 1.052001330889899,
      "write": 0.9885473953722962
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
    "wall_seconds": 3.885237507,
    "goodput_successful_per_second": 257.38452236145366,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.651594,
        "p95_ms": 10.216223999999999,
        "p99_ms": 11.046489,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.651594,
            "p95_ms": 10.216223999999999,
            "p99_ms": 11.046489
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
        "p50_ms": 120.03855200000001,
        "p95_ms": 128.525016,
        "p99_ms": 244.566799,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.03855200000001,
            "p95_ms": 128.525016,
            "p99_ms": 244.566799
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.400124,
    "sql_cumulative_exec_ms": 1706.3742130000003,
    "max_statement_exec_ms": 10.189517,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 36,
        "mean_ms": 0.6483158611111112,
        "median_ms": 0.572348,
        "max_ms": 1.4136549999999999
      },
      "passport-compute:decode": {
        "count": 36,
        "mean_ms": 0.5074766666666667,
        "median_ms": 0.44906650000000004,
        "max_ms": 1.253684
      },
      "passport-compute:serialize": {
        "count": 36,
        "mean_ms": 0.13961627777777777,
        "median_ms": 0.10938800000000001,
        "max_ms": 0.898297
      },
      "passport-compute:finish": {
        "count": 36,
        "mean_ms": 0.00031455555555555555,
        "median_ms": 0.0003025,
        "max_ms": 0.000557
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.59236893,
        "median_ms": 5.260864,
        "max_ms": 30.740611
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.393484326,
        "median_ms": 0.35470999999999997,
        "max_ms": 6.296475
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.26435529,
        "median_ms": 0.2134265,
        "max_ms": 4.494221
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.919469936,
        "median_ms": 0.8777375,
        "max_ms": 5.257362
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.177863436,
        "median_ms": 0.1443935,
        "max_ms": 2.042252
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.705318274,
        "median_ms": 0.656929,
        "max_ms": 4.357947
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.209668784,
        "median_ms": 1.1148384999999998,
        "max_ms": 6.933831
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.920458882,
        "median_ms": 1.801337,
        "max_ms": 11.830433
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000336304,
        "median_ms": 0.00029049999999999996,
        "max_ms": 0.000906
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.10187226,
        "median_ms": 5.728726,
        "max_ms": 34.912132
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.131910434,
        "median_ms": 0.10979850000000001,
        "max_ms": 2.309125
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.115981108,
        "median_ms": 0.098504,
        "max_ms": 3.366534
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.64735708,
        "median_ms": 5.3069305,
        "max_ms": 30.771744
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.20241847,
        "median_ms": 0.185108,
        "max_ms": 1.3860249999999998
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002948254,
        "median_ms": 0.002741,
        "max_ms": 0.058705
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.720448122,
        "median_ms": 6.336909500000001,
        "max_ms": 36.589009999999995
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000761802,
        "median_ms": 0.000765,
        "max_ms": 0.001887
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.143205746,
        "median_ms": 0.133876,
        "max_ms": 0.585529
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031359098,
        "median_ms": 0.026134,
        "max_ms": 0.285142
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.346765012,
        "median_ms": 0.3098375,
        "max_ms": 2.8034079999999997
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.184808348,
        "median_ms": 5.811712,
        "max_ms": 35.010782999999996
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012081788,
        "median_ms": 0.010977500000000001,
        "max_ms": 0.11372700000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.574530326,
        "median_ms": 7.174557,
        "max_ms": 40.153461
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039473188,
        "median_ms": 0.0355275,
        "max_ms": 0.219723
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.780059,
        "median_ms": 0.6981145,
        "max_ms": 4.928538
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.754627476,
        "median_ms": 6.3708035,
        "max_ms": 36.635492
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.972401054,
    "goodput_successful_per_second": 251.73691840431175,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.473956,
        "p95_ms": 9.531129,
        "p99_ms": 11.529128,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.473956,
            "p95_ms": 9.531129,
            "p99_ms": 11.529128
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
        "p50_ms": 121.76721599999999,
        "p95_ms": 140.75708600000002,
        "p99_ms": 237.328371,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.76721599999999,
            "p95_ms": 140.75708600000002,
            "p99_ms": 237.328371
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.682643,
    "sql_cumulative_exec_ms": 1733.6857139999997,
    "max_statement_exec_ms": 10.350783,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 40,
        "mean_ms": 0.7689273249999999,
        "median_ms": 0.5739915,
        "max_ms": 2.181812
      },
      "passport-compute:decode": {
        "count": 40,
        "mean_ms": 0.628433125,
        "median_ms": 0.4607715,
        "max_ms": 2.0692280000000003
      },
      "passport-compute:serialize": {
        "count": 40,
        "mean_ms": 0.13921865,
        "median_ms": 0.1113005,
        "max_ms": 1.0113839999999998
      },
      "passport-compute:finish": {
        "count": 40,
        "mean_ms": 0.000418075,
        "median_ms": 0.000411,
        "max_ms": 0.000699
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.685483502,
        "median_ms": 5.4123745,
        "max_ms": 31.104291
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.392675674,
        "median_ms": 0.35758599999999996,
        "max_ms": 2.881303
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.258513656,
        "median_ms": 0.22129,
        "max_ms": 4.421887
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.949299944,
        "median_ms": 0.9036915,
        "max_ms": 3.394745
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.19054632800000001,
        "median_ms": 0.154275,
        "max_ms": 3.170478
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.714579224,
        "median_ms": 0.673364,
        "max_ms": 5.127474
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.212192044,
        "median_ms": 1.1398505,
        "max_ms": 6.99619
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.965956588,
        "median_ms": 1.849559,
        "max_ms": 12.254843
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000365754,
        "median_ms": 0.000312,
        "max_ms": 0.012342
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.220304264,
        "median_ms": 5.9073045,
        "max_ms": 34.639214
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.130560586,
        "median_ms": 0.1138855,
        "max_ms": 1.6952340000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.114320514,
        "median_ms": 0.102867,
        "max_ms": 1.206516
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.738895546,
        "median_ms": 5.462144500000001,
        "max_ms": 31.187255
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.231748084,
        "median_ms": 0.2022355,
        "max_ms": 2.553029
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00348,
        "median_ms": 0.0027860000000000003,
        "max_ms": 0.268637
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.860352778,
        "median_ms": 6.538935499999999,
        "max_ms": 35.463525000000004
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000921024,
        "median_ms": 0.0007934999999999999,
        "max_ms": 0.019456
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.144919908,
        "median_ms": 0.134843,
        "max_ms": 1.5515489999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030317594,
        "median_ms": 0.025608,
        "max_ms": 0.17586500000000002
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36564964,
        "median_ms": 0.324264,
        "max_ms": 3.4681059999999997
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.303411262,
        "median_ms": 6.01055,
        "max_ms": 34.697936999999996
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01402612,
        "median_ms": 0.011392,
        "max_ms": 0.314414
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.747223122,
        "median_ms": 7.4002155,
        "max_ms": 38.390648999999996
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043325626,
        "median_ms": 0.036503,
        "max_ms": 0.351039
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.811379224,
        "median_ms": 0.74748,
        "max_ms": 4.262162
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.892092986,
        "median_ms": 6.58117,
        "max_ms": 35.482223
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
    "wall_seconds": 3.594439473,
    "goodput_successful_per_second": 278.20749452358353,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.872166,
        "p95_ms": 10.352035,
        "p99_ms": 12.29828,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.872166,
            "p95_ms": 10.352035,
            "p99_ms": 12.29828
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
        "p50_ms": 110.132278,
        "p95_ms": 126.608708,
        "p99_ms": 213.317698,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.132278,
            "p95_ms": 126.608708,
            "p99_ms": 213.317698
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.112736,
    "sql_cumulative_exec_ms": 1682.4477089999998,
    "max_statement_exec_ms": 9.481342,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6708975945945946,
        "median_ms": 0.650224,
        "max_ms": 1.3366660000000001
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.5425374594594594,
        "median_ms": 0.510603,
        "max_ms": 1.134926
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.12704954054054055,
        "median_ms": 0.124683,
        "max_ms": 0.222314
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0003995135135135135,
        "median_ms": 0.000366,
        "max_ms": 0.001753
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.03609455,
        "median_ms": 4.730530999999999,
        "max_ms": 23.768963
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.412337688,
        "median_ms": 0.3804035,
        "max_ms": 2.1357
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.021418058,
        "median_ms": 0.954704,
        "max_ms": 4.442861000000001
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.715231948,
        "median_ms": 0.666533,
        "max_ms": 3.8215139999999996
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.9838196,
        "median_ms": 0.880091,
        "max_ms": 6.5871949999999995
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.900917112,
        "median_ms": 1.770017,
        "max_ms": 10.136132000000002
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001116536,
        "median_ms": 0.0007105,
        "max_ms": 0.032925
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.521198032,
        "median_ms": 5.180173,
        "max_ms": 26.412861
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.12379893,
        "median_ms": 0.101766,
        "max_ms": 1.992996
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11427278,
        "median_ms": 0.09582299999999999,
        "max_ms": 1.3222880000000001
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.083358144,
        "median_ms": 4.777582,
        "max_ms": 23.804064
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.195658658,
        "median_ms": 0.18083,
        "max_ms": 1.198038
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00299427,
        "median_ms": 0.002728,
        "max_ms": 0.071867
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.1054475,
        "median_ms": 5.7491734999999995,
        "max_ms": 27.260858
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000867244,
        "median_ms": 0.0007379999999999999,
        "max_ms": 0.032511
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.137605126,
        "median_ms": 0.12846,
        "max_ms": 0.774948
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028830086,
        "median_ms": 0.024524999999999998,
        "max_ms": 0.13342700000000002
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.324601562,
        "median_ms": 0.294097,
        "max_ms": 3.194436
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.59987116,
        "median_ms": 5.263503,
        "max_ms": 26.522181999999997
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012642892,
        "median_ms": 0.010757500000000001,
        "max_ms": 0.305114
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.981741812,
        "median_ms": 6.5156975,
        "max_ms": 30.701059
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038744414,
        "median_ms": 0.033474000000000004,
        "max_ms": 0.25508600000000003
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.804864688,
        "median_ms": 0.7098724999999999,
        "max_ms": 6.657859
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.137651394,
        "median_ms": 5.7817235,
        "max_ms": 27.279065000000003
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.827361235,
    "goodput_successful_per_second": 261.2766181711092,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.982651000000001,
        "p95_ms": 10.486963,
        "p99_ms": 12.128658,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.982651000000001,
            "p95_ms": 10.486963,
            "p99_ms": 12.128658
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
        "p50_ms": 117.368236,
        "p95_ms": 139.44256299999998,
        "p99_ms": 234.610343,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 117.368236,
            "p95_ms": 139.44256299999998,
            "p99_ms": 234.610343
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20402,
      "largest_ordinary_authority_bytes": 20354,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.376668,
    "sql_cumulative_exec_ms": 1726.525094,
    "max_statement_exec_ms": 10.858725,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.7833947027027027,
        "median_ms": 0.6129560000000001,
        "max_ms": 4.918627
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.6558091081081081,
        "median_ms": 0.5250539999999999,
        "max_ms": 4.82211
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.12636764864864863,
        "median_ms": 0.095053,
        "max_ms": 0.698226
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0003681891891891892,
        "median_ms": 0.000336,
        "max_ms": 0.0007549999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.328143354,
        "median_ms": 4.9877460000000005,
        "max_ms": 27.352296000000003
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.450672052,
        "median_ms": 0.4108975,
        "max_ms": 5.916831
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.071554704,
        "median_ms": 1.005555,
        "max_ms": 3.966491
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.777835442,
        "median_ms": 0.6981935,
        "max_ms": 4.487782
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.076815994,
        "median_ms": 0.9729410000000001,
        "max_ms": 6.417689
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.948997408,
        "median_ms": 1.802143,
        "max_ms": 11.766036
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000977346,
        "median_ms": 0.0007840000000000001,
        "max_ms": 0.016850999999999998
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.877355344,
        "median_ms": 5.484339,
        "max_ms": 28.537602
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.141239482,
        "median_ms": 0.115857,
        "max_ms": 3.205232
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.116247612,
        "median_ms": 0.10008700000000001,
        "max_ms": 0.81054
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.378947208,
        "median_ms": 5.036194,
        "max_ms": 27.404435000000003
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.236933186,
        "median_ms": 0.1904405,
        "max_ms": 6.131074
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002869064,
        "median_ms": 0.0027595,
        "max_ms": 0.025625
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.54140526,
        "median_ms": 6.0769779999999995,
        "max_ms": 31.625831
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000922184,
        "median_ms": 0.000783,
        "max_ms": 0.041542
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.143110432,
        "median_ms": 0.1324155,
        "max_ms": 1.080507
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03077571,
        "median_ms": 0.025577,
        "max_ms": 0.25176000000000004
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.39002577,
        "median_ms": 0.32785949999999997,
        "max_ms": 3.218903
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.962842092,
        "median_ms": 5.566714,
        "max_ms": 28.625633
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012414194,
        "median_ms": 0.010419,
        "max_ms": 0.117297
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.44501358,
        "median_ms": 6.955394500000001,
        "max_ms": 36.935641999999994
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039717376,
        "median_ms": 0.034701499999999996,
        "max_ms": 0.458302
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.82695668,
        "median_ms": 0.7424465,
        "max_ms": 5.2421619999999995
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.577960166,
        "median_ms": 6.126146,
        "max_ms": 31.65751
      }
    },
    "profile_dropped": 0
  }
]
```
