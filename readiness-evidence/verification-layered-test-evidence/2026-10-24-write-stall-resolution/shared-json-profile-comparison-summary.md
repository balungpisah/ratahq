# shared-json-profile-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 134.953 → 135.164 (+0.16%) | — | 72.798 → 68.356 (-6.10%) |
| mix/8 | 245.416 → 243.838 (-0.64%) | 10.093 → 8.917 (-11.65%) | 70.807 → 72.266 (+2.06%) |
| mix/32 | 257.079 → 234.283 (-8.87%) | 12.548 → 13.987 (+11.47%) | 262.094 → 348.056 (+32.80%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9848795536647617,
    "p99_ratio": {
      "write": 1.00581877637544
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0192051275736675,
    "p99_ratio": {
      "write": 0.8807112346884589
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
    "wall_seconds": 7.206948753,
    "goodput_successful_per_second": 138.75497582575915,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.169548,
        "p95_ms": 63.08778900000001,
        "p99_ms": 67.801712,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.169548,
            "p95_ms": 63.08778900000001,
            "p99_ms": 67.801712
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
    "cgroup_cpu_seconds": 9.334223,
    "sql_cumulative_exec_ms": 3133.778274000001,
    "max_statement_exec_ms": 6.403994,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.153633859,
        "median_ms": 4.95789,
        "max_ms": 14.447918000000001
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.347551515,
        "median_ms": 0.330579,
        "max_ms": 1.8147250000000001
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.218290145,
        "median_ms": 0.191089,
        "max_ms": 4.264097
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.874121605,
        "median_ms": 0.8390635,
        "max_ms": 2.5212160000000003
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.148138003,
        "median_ms": 0.13472099999999998,
        "max_ms": 1.535705
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.652611188,
        "median_ms": 0.6201515,
        "max_ms": 2.082798
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.083444919,
        "median_ms": 1.013033,
        "max_ms": 3.531381
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.8278602,
        "median_ms": 1.751118,
        "max_ms": 7.097461
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000331179,
        "median_ms": 0.000278,
        "max_ms": 0.000752
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.640393225,
        "median_ms": 5.4203015,
        "max_ms": 15.192041999999999
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.117219521,
        "median_ms": 0.1049145,
        "max_ms": 1.522129
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.102102725,
        "median_ms": 0.0951185,
        "max_ms": 0.7325889999999999
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.207650218,
        "median_ms": 5.0089570000000005,
        "max_ms": 14.487535
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.209490658,
        "median_ms": 0.18853350000000002,
        "max_ms": 5.80734
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002779965,
        "median_ms": 0.002444,
        "max_ms": 0.061969
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.206889339,
        "median_ms": 5.9983265,
        "max_ms": 15.828591999999999
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001087572,
        "median_ms": 0.000805,
        "max_ms": 0.097693
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.135803432,
        "median_ms": 0.12822799999999998,
        "max_ms": 0.6649820000000001
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028068717,
        "median_ms": 0.0240155,
        "max_ms": 0.163551
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.308360474,
        "median_ms": 0.285319,
        "max_ms": 1.915529
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.719498613,
        "median_ms": 5.5013375,
        "max_ms": 15.26695
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012995013,
        "median_ms": 0.0110945,
        "max_ms": 0.08245
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.014569507,
        "median_ms": 6.8149085,
        "max_ms": 17.656782999999997
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040520755,
        "median_ms": 0.0349625,
        "max_ms": 0.249001
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.733301058,
        "median_ms": 0.6843425000000001,
        "max_ms": 3.035589
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.240344847,
        "median_ms": 6.031732,
        "max_ms": 15.848574000000001
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.624743644,
    "goodput_successful_per_second": 131.151950372379,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 60.419725,
        "p95_ms": 66.460155,
        "p99_ms": 77.794912,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 60.419725,
            "p95_ms": 66.460155,
            "p99_ms": 77.794912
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
    "cgroup_cpu_seconds": 9.800747,
    "sql_cumulative_exec_ms": 3252.7520310000004,
    "max_statement_exec_ms": 6.981842,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.461091384,
        "median_ms": 5.304516,
        "max_ms": 17.106403999999998
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.38014544,
        "median_ms": 0.354321,
        "max_ms": 1.983251
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.235313259,
        "median_ms": 0.2164165,
        "max_ms": 1.814452
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.926308373,
        "median_ms": 0.885875,
        "max_ms": 4.971741
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.168792933,
        "median_ms": 0.147701,
        "max_ms": 4.189427
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.688564559,
        "median_ms": 0.6554125,
        "max_ms": 2.746841
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.177138861,
        "median_ms": 1.1122675,
        "max_ms": 6.508849
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.883124541,
        "median_ms": 1.7916215,
        "max_ms": 7.603716
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.00033031,
        "median_ms": 0.000282,
        "max_ms": 0.000836
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.974007842,
        "median_ms": 5.8214765,
        "max_ms": 17.841725
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.127549075,
        "median_ms": 0.1098355,
        "max_ms": 1.349964
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.110746987,
        "median_ms": 0.10007350000000001,
        "max_ms": 1.574905
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.515652148,
        "median_ms": 5.36318,
        "max_ms": 17.182716
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.21590895,
        "median_ms": 0.1953185,
        "max_ms": 2.077505
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002874111,
        "median_ms": 0.0026275,
        "max_ms": 0.177999
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.580877086,
        "median_ms": 6.4039895,
        "max_ms": 18.630487000000002
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001024559,
        "median_ms": 0.0008075000000000001,
        "max_ms": 0.030892000000000003
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.1416538,
        "median_ms": 0.135226,
        "max_ms": 0.434321
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029819514000000002,
        "median_ms": 0.025061,
        "max_ms": 0.313226
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.33831567,
        "median_ms": 0.3087175,
        "max_ms": 3.906162
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.05542358,
        "median_ms": 5.901344999999999,
        "max_ms": 17.954192
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013333964,
        "median_ms": 0.011561,
        "max_ms": 0.094318
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.430438634,
        "median_ms": 7.222673,
        "max_ms": 20.984948
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042641033,
        "median_ms": 0.036749500000000004,
        "max_ms": 0.47862000000000005
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.772216163,
        "median_ms": 0.720785,
        "max_ms": 12.191863000000001
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.615169502,
        "median_ms": 6.441573,
        "max_ms": 18.677121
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
    "wall_seconds": 7.317594041,
    "goodput_successful_per_second": 136.65693866003846,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.100509,
        "p95_ms": 64.524838,
        "p99_ms": 68.19623499999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.100509,
            "p95_ms": 64.524838,
            "p99_ms": 68.19623499999999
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
    "cgroup_cpu_seconds": 9.475117,
    "sql_cumulative_exec_ms": 3156.214555,
    "max_statement_exec_ms": 8.242322,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.23400444,
        "median_ms": 5.0193235000000005,
        "max_ms": 16.722715
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.355935456,
        "median_ms": 0.3305095,
        "max_ms": 1.9077709999999999
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.224881727,
        "median_ms": 0.20061,
        "max_ms": 2.996747
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.88753689,
        "median_ms": 0.850608,
        "max_ms": 2.141744
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.151888011,
        "median_ms": 0.136645,
        "max_ms": 1.280132
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.670620865,
        "median_ms": 0.6353359999999999,
        "max_ms": 1.663477
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.105921534,
        "median_ms": 1.0410825,
        "max_ms": 3.7259379999999998
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.835569191,
        "median_ms": 1.748021,
        "max_ms": 8.889451
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000299921,
        "median_ms": 0.00025100000000000003,
        "max_ms": 0.000704
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.717232621,
        "median_ms": 5.4918705,
        "max_ms": 17.423538999999998
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.117783398,
        "median_ms": 0.10645500000000001,
        "max_ms": 2.443387
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.104789252,
        "median_ms": 0.09671500000000001,
        "max_ms": 0.677835
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.291033052,
        "median_ms": 5.07489,
        "max_ms": 16.76822
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.199518679,
        "median_ms": 0.18248399999999998,
        "max_ms": 1.619709
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002989537,
        "median_ms": 0.00264,
        "max_ms": 0.08661300000000001
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.309758545,
        "median_ms": 6.095594500000001,
        "max_ms": 18.57304
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001047651,
        "median_ms": 0.000863,
        "max_ms": 0.062693
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.140043325,
        "median_ms": 0.133338,
        "max_ms": 0.566475
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.034832952,
        "median_ms": 0.0296345,
        "max_ms": 0.219803
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.319570873,
        "median_ms": 0.29357999999999995,
        "max_ms": 2.05469
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.800196193,
        "median_ms": 5.5807685,
        "max_ms": 17.488167999999998
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013005905,
        "median_ms": 0.011449500000000001,
        "max_ms": 0.102474
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.115001607,
        "median_ms": 6.89884,
        "max_ms": 20.780673
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042489417,
        "median_ms": 0.036546999999999996,
        "max_ms": 0.35568
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.727002923,
        "median_ms": 0.6955435,
        "max_ms": 2.815685
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.345063019,
        "median_ms": 6.126751,
        "max_ms": 18.598568999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.481068764,
    "goodput_successful_per_second": 133.67074031081583,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.28937,
        "p95_ms": 65.585508,
        "p99_ms": 68.514853,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.28937,
            "p95_ms": 65.585508,
            "p99_ms": 68.514853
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
    "cgroup_cpu_seconds": 9.638839,
    "sql_cumulative_exec_ms": 3230.7228559999976,
    "max_statement_exec_ms": 7.229022,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.399499447,
        "median_ms": 5.252972,
        "max_ms": 16.08117
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.375484203,
        "median_ms": 0.3525715,
        "max_ms": 1.766883
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.227237136,
        "median_ms": 0.2048975,
        "max_ms": 1.75732
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.917562121,
        "median_ms": 0.887598,
        "max_ms": 2.3266139999999997
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.170570803,
        "median_ms": 0.14794200000000002,
        "max_ms": 3.8469260000000003
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.696432708,
        "median_ms": 0.664857,
        "max_ms": 2.6139140000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.14266179,
        "median_ms": 1.0910115,
        "max_ms": 3.849854
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.867918734,
        "median_ms": 1.8000275000000001,
        "max_ms": 7.963596999999999
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000342033,
        "median_ms": 0.00028050000000000004,
        "max_ms": 0.019101
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.881834924,
        "median_ms": 5.732884,
        "max_ms": 16.647645999999998
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.117400757,
        "median_ms": 0.106876,
        "max_ms": 0.904424
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.110329061,
        "median_ms": 0.0993875,
        "max_ms": 2.4610119999999998
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.451783232,
        "median_ms": 5.311279,
        "max_ms": 16.12533
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.19833681,
        "median_ms": 0.1846645,
        "max_ms": 1.153494
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002818324,
        "median_ms": 0.0026414999999999998,
        "max_ms": 0.074449
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.475121776,
        "median_ms": 6.319758,
        "max_ms": 17.854339
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000940436,
        "median_ms": 0.000824,
        "max_ms": 0.044184
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.140515822,
        "median_ms": 0.13274049999999998,
        "max_ms": 0.503831
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.034240506,
        "median_ms": 0.0295925,
        "max_ms": 0.284901
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.325279638,
        "median_ms": 0.30732950000000003,
        "max_ms": 1.8004769999999999
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.960381972,
        "median_ms": 5.8109465,
        "max_ms": 16.715093
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012750286,
        "median_ms": 0.011613,
        "max_ms": 0.087783
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.288654239,
        "median_ms": 7.115755,
        "max_ms": 19.952175999999998
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039436312,
        "median_ms": 0.035900999999999995,
        "max_ms": 0.28242
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.740008298,
        "median_ms": 0.700787,
        "max_ms": 3.278431
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.508737439,
        "median_ms": 6.360607,
        "max_ms": 17.873737000000002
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
    "goodput_ratio": 0.9862636710463997,
    "p99_ratio": {
      "read": 0.7991998523781211,
      "write": 0.9757213655477388
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.000867778563492,
    "p99_ratio": {
      "read": 0.9763915423897942,
      "write": 1.0621368652455303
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
    "wall_seconds": 4.077360136,
    "goodput_successful_per_second": 245.25672656941873,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.150901,
        "p95_ms": 7.841025999999999,
        "p99_ms": 10.583797,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.150901,
            "p95_ms": 7.841025999999999,
            "p99_ms": 10.583797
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
        "p50_ms": 29.72054,
        "p95_ms": 60.762434999999996,
        "p99_ms": 68.055475,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.72054,
            "p95_ms": 60.762434999999996,
            "p99_ms": 68.055475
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.084869,
    "sql_cumulative_exec_ms": 1975.6036460000007,
    "max_statement_exec_ms": 9.748092999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.835150662,
        "median_ms": 5.3227025,
        "max_ms": 24.058315
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.409699544,
        "median_ms": 0.3607325,
        "max_ms": 3.456464
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.26606485,
        "median_ms": 0.21506350000000002,
        "max_ms": 4.295755
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.964995586,
        "median_ms": 0.887732,
        "max_ms": 3.812791
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.207888494,
        "median_ms": 0.14947300000000002,
        "max_ms": 3.119078
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.724373986,
        "median_ms": 0.670372,
        "max_ms": 2.725934
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.279890262,
        "median_ms": 1.1143435,
        "max_ms": 5.919232
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.980662398,
        "median_ms": 1.8012075,
        "max_ms": 11.561744000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000340234,
        "median_ms": 0.000289,
        "max_ms": 0.000757
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.40503646,
        "median_ms": 5.8116775,
        "max_ms": 27.161112000000003
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.14076972199999999,
        "median_ms": 0.1134675,
        "max_ms": 2.907238
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.125552584,
        "median_ms": 0.0998835,
        "max_ms": 2.404526
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.899352554,
        "median_ms": 5.384518999999999,
        "max_ms": 24.338742
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.23524992,
        "median_ms": 0.198599,
        "max_ms": 2.108279
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002841702,
        "median_ms": 0.0026290000000000003,
        "max_ms": 0.024415
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.040981832,
        "median_ms": 6.4122390000000005,
        "max_ms": 28.373903
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00098617,
        "median_ms": 0.0007545,
        "max_ms": 0.06386700000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14229002,
        "median_ms": 0.125097,
        "max_ms": 2.064572
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028960888,
        "median_ms": 0.0248055,
        "max_ms": 0.16038
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.365367248,
        "median_ms": 0.314018,
        "max_ms": 3.577225
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.489750386,
        "median_ms": 5.894985500000001,
        "max_ms": 27.457394
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012437086,
        "median_ms": 0.010488999999999998,
        "max_ms": 0.12108300000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.950695556,
        "median_ms": 7.2805230000000005,
        "max_ms": 29.949745
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040335932,
        "median_ms": 0.035181000000000004,
        "max_ms": 0.550886
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.833906146,
        "median_ms": 0.717116,
        "max_ms": 4.698594
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.075999642,
        "median_ms": 6.452102999999999,
        "max_ms": 28.583903
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.072073133,
    "goodput_successful_per_second": 245.57515725737335,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.160782,
        "p95_ms": 8.023806,
        "p99_ms": 9.602618,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.160782,
            "p95_ms": 8.023806,
            "p99_ms": 9.602618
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
        "p50_ms": 29.542272,
        "p95_ms": 55.610772000000004,
        "p99_ms": 73.55826499999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.542272,
            "p95_ms": 55.610772000000004,
            "p99_ms": 73.55826499999999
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.002825,
    "sql_cumulative_exec_ms": 2002.904211,
    "max_statement_exec_ms": 11.228503,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.8115637079999996,
        "median_ms": 5.273374500000001,
        "max_ms": 25.83378
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.392808696,
        "median_ms": 0.3496675,
        "max_ms": 3.093462
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.292535346,
        "median_ms": 0.2129675,
        "max_ms": 3.878202
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.965155308,
        "median_ms": 0.881808,
        "max_ms": 7.344758
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.198456452,
        "median_ms": 0.149261,
        "max_ms": 3.3915379999999997
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.708566846,
        "median_ms": 0.65179,
        "max_ms": 1.914397
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.258201122,
        "median_ms": 1.0770145,
        "max_ms": 6.425305
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.994202088,
        "median_ms": 1.812315,
        "max_ms": 11.884237
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000348212,
        "median_ms": 0.00030199999999999997,
        "max_ms": 0.000773
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.374315106,
        "median_ms": 5.758503,
        "max_ms": 28.823332
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.141363264,
        "median_ms": 0.112943,
        "max_ms": 2.154112
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.129453416,
        "median_ms": 0.1011255,
        "max_ms": 2.844379
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.869925516,
        "median_ms": 5.311919,
        "max_ms": 28.102174
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.229155566,
        "median_ms": 0.181531,
        "max_ms": 2.1955859999999996
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003245392,
        "median_ms": 0.002574,
        "max_ms": 0.080072
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.015180748,
        "median_ms": 6.3325265,
        "max_ms": 31.079847
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000807222,
        "median_ms": 0.0007390000000000001,
        "max_ms": 0.019487
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.140493482,
        "median_ms": 0.131363,
        "max_ms": 0.522138
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029648706,
        "median_ms": 0.025186,
        "max_ms": 0.157345
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.372358774,
        "median_ms": 0.30701599999999996,
        "max_ms": 3.107456
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.456166942,
        "median_ms": 5.840873,
        "max_ms": 28.908407
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.014527486000000001,
        "median_ms": 0.0110775,
        "max_ms": 0.328867
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.941611118,
        "median_ms": 7.142868,
        "max_ms": 34.345091000000004
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042339718,
        "median_ms": 0.036060499999999995,
        "max_ms": 0.9722959999999999
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.847106916,
        "median_ms": 0.7146414999999999,
        "max_ms": 7.447003
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.051766992,
        "median_ms": 6.3612975,
        "max_ms": 31.145227000000002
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
    "wall_seconds": 4.134148155,
    "goodput_successful_per_second": 241.88779949517797,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.967542,
        "p95_ms": 7.141315,
        "p99_ms": 8.458569,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.967542,
            "p95_ms": 7.141315,
            "p99_ms": 8.458569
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
        "p50_ms": 30.156938,
        "p95_ms": 53.163277,
        "p99_ms": 66.403181,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.156938,
            "p95_ms": 53.163277,
            "p99_ms": 66.403181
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.045234,
    "sql_cumulative_exec_ms": 1991.3942209999987,
    "max_statement_exec_ms": 12.530692,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.895387996,
        "median_ms": 5.4140630000000005,
        "max_ms": 25.832921
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.390517642,
        "median_ms": 0.359839,
        "max_ms": 2.607321
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.259597402,
        "median_ms": 0.216674,
        "max_ms": 1.8617009999999998
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.958527606,
        "median_ms": 0.8891070000000001,
        "max_ms": 3.444893
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.201626214,
        "median_ms": 0.1506655,
        "max_ms": 5.21396
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.723505052,
        "median_ms": 0.6640064999999999,
        "max_ms": 4.481116999999999
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.332481666,
        "median_ms": 1.1561875000000001,
        "max_ms": 6.964433
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.027372128,
        "median_ms": 1.8319215,
        "max_ms": 13.786814999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000472116,
        "median_ms": 0.0002725,
        "max_ms": 0.058371
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.47558749,
        "median_ms": 5.897252999999999,
        "max_ms": 27.550758000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.140879204,
        "median_ms": 0.11436099999999999,
        "max_ms": 1.477128
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.134482382,
        "median_ms": 0.100392,
        "max_ms": 2.6747110000000003
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.954531344,
        "median_ms": 5.4632585,
        "max_ms": 25.895586
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.24139847,
        "median_ms": 0.18992550000000002,
        "max_ms": 5.639623
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003067686,
        "median_ms": 0.0027005,
        "max_ms": 0.08461099999999999
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.123307458,
        "median_ms": 6.506149499999999,
        "max_ms": 28.824092
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.0007732080000000001,
        "median_ms": 0.00076,
        "max_ms": 0.0025459999999999997
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142009152,
        "median_ms": 0.12947550000000002,
        "max_ms": 2.119241
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.034168086,
        "median_ms": 0.0296695,
        "max_ms": 0.14532
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.37457445,
        "median_ms": 0.31943849999999996,
        "max_ms": 3.294188
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.557730958,
        "median_ms": 5.98002,
        "max_ms": 27.711561
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012923624,
        "median_ms": 0.011301499999999999,
        "max_ms": 0.161985
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.062803552,
        "median_ms": 7.3314565,
        "max_ms": 34.693113999999994
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04584818,
        "median_ms": 0.0360645,
        "max_ms": 1.792854
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.85900398,
        "median_ms": 0.7220025000000001,
        "max_ms": 14.626028
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.157488006,
        "median_ms": 6.534255,
        "max_ms": 28.84359
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.068542539,
    "goodput_successful_per_second": 245.78826211456752,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.982894,
        "p95_ms": 8.060905,
        "p99_ms": 9.375915,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.982894,
            "p95_ms": 8.060905,
            "p99_ms": 9.375915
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
        "p50_ms": 29.875084,
        "p95_ms": 55.297006,
        "p99_ms": 78.128945,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.875084,
            "p95_ms": 55.297006,
            "p99_ms": 78.128945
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.973535,
    "sql_cumulative_exec_ms": 1931.7705560000013,
    "max_statement_exec_ms": 10.491145,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.8109732,
        "median_ms": 5.289864,
        "max_ms": 25.567823999999998
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.411527296,
        "median_ms": 0.36083149999999997,
        "max_ms": 3.478423
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.291321242,
        "median_ms": 0.21484999999999999,
        "max_ms": 4.737617
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.950928238,
        "median_ms": 0.8945585,
        "max_ms": 4.038171
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.200270834,
        "median_ms": 0.15422000000000002,
        "max_ms": 1.983477
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.75858998,
        "median_ms": 0.6734054999999999,
        "max_ms": 6.394969000000001
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.241601898,
        "median_ms": 1.09688,
        "max_ms": 6.451325
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.955044038,
        "median_ms": 1.794666,
        "max_ms": 11.612683
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00033822,
        "median_ms": 0.000313,
        "max_ms": 0.0009040000000000001
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.380217226,
        "median_ms": 5.8016665,
        "max_ms": 27.744054000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.138526968,
        "median_ms": 0.116408,
        "max_ms": 2.400223
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.130673172,
        "median_ms": 0.1017255,
        "max_ms": 3.673145
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.874192536,
        "median_ms": 5.3399205,
        "max_ms": 25.626958
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.232652,
        "median_ms": 0.1943985,
        "max_ms": 3.333499
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002982082,
        "median_ms": 0.002787,
        "max_ms": 0.021507
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.019148812,
        "median_ms": 6.394088,
        "max_ms": 30.354909
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000878548,
        "median_ms": 0.000834,
        "max_ms": 0.028351
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142093602,
        "median_ms": 0.1332585,
        "max_ms": 1.0508089999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.035518114,
        "median_ms": 0.030182,
        "max_ms": 0.185255
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.363243238,
        "median_ms": 0.3172465,
        "max_ms": 3.793806
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.463384284,
        "median_ms": 5.884836,
        "max_ms": 27.823966
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012978144,
        "median_ms": 0.0111915,
        "max_ms": 0.1893
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.936716534,
        "median_ms": 7.2107995,
        "max_ms": 35.240093
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039217058,
        "median_ms": 0.0353305,
        "max_ms": 0.30371899999999996
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.843661556,
        "median_ms": 0.7137199999999999,
        "max_ms": 7.449741
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.053420594,
        "median_ms": 6.421967,
        "max_ms": 30.402836999999998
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
    "goodput_ratio": 1.0193108058356677,
    "p99_ratio": {
      "read": 1.1700967141957586,
      "write": 0.8648700378425392
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.8067629817880944,
    "p99_ratio": {
      "read": 1.0597197655973258,
      "write": 1.8156809372813167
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
    "wall_seconds": 3.953411031,
    "goodput_successful_per_second": 252.94612479164704,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.335574,
        "p95_ms": 10.574499,
        "p99_ms": 12.491858,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.335574,
            "p95_ms": 10.574499,
            "p99_ms": 12.491858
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
        "p50_ms": 117.516065,
        "p95_ms": 168.415375,
        "p99_ms": 268.87122899999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 117.516065,
            "p95_ms": 168.415375,
            "p99_ms": 268.87122899999997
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.786485,
    "sql_cumulative_exec_ms": 1745.6331930000001,
    "max_statement_exec_ms": 8.984985,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.628704834,
        "median_ms": 5.18185,
        "max_ms": 29.706411
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.40234025,
        "median_ms": 0.349568,
        "max_ms": 5.362513
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.253605696,
        "median_ms": 0.2086445,
        "max_ms": 6.011418999999999
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.958838648,
        "median_ms": 0.878285,
        "max_ms": 5.526618
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.163583848,
        "median_ms": 0.1429085,
        "max_ms": 1.437862
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.699581322,
        "median_ms": 0.651945,
        "max_ms": 3.816467
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.172250734,
        "median_ms": 1.0783230000000001,
        "max_ms": 8.114372
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.976707438,
        "median_ms": 1.7951515,
        "max_ms": 11.825199999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000360368,
        "median_ms": 0.000281,
        "max_ms": 0.012719
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.187183012,
        "median_ms": 5.6826095,
        "max_ms": 35.155245
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.139077244,
        "median_ms": 0.109199,
        "max_ms": 3.163207
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.132130502,
        "median_ms": 0.09997249999999999,
        "max_ms": 4.900901
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.686069996,
        "median_ms": 5.239041500000001,
        "max_ms": 29.770263
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.225540226,
        "median_ms": 0.193042,
        "max_ms": 3.067113
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003179788,
        "median_ms": 0.002541,
        "max_ms": 0.063663
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.815712526,
        "median_ms": 6.255866,
        "max_ms": 36.478597
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00088801,
        "median_ms": 0.00083,
        "max_ms": 0.016221
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.141744626,
        "median_ms": 0.13228499999999999,
        "max_ms": 0.6766190000000001
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02970747,
        "median_ms": 0.0254905,
        "max_ms": 0.124554
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.359644184,
        "median_ms": 0.30645599999999995,
        "max_ms": 5.516509999999999
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.269750644,
        "median_ms": 5.7749135,
        "max_ms": 35.243627
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012760816,
        "median_ms": 0.0104505,
        "max_ms": 0.23169900000000002
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.700761288,
        "median_ms": 7.0765554999999996,
        "max_ms": 39.704864
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041688802,
        "median_ms": 0.0356825,
        "max_ms": 0.256415
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.805968532,
        "median_ms": 0.696994,
        "max_ms": 9.955037
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.85269812,
        "median_ms": 6.286395000000001,
        "max_ms": 36.511756999999996
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.828321608,
    "goodput_successful_per_second": 261.2110743021985,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.502843,
        "p95_ms": 10.423449,
        "p99_ms": 12.604805,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.502843,
            "p95_ms": 10.423449,
            "p99_ms": 12.604805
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
        "p50_ms": 116.64262599999999,
        "p95_ms": 132.833281,
        "p99_ms": 255.316473,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.64262599999999,
            "p95_ms": 132.833281,
            "p99_ms": 255.316473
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.64475,
    "sql_cumulative_exec_ms": 1698.5980789999992,
    "max_statement_exec_ms": 10.174593,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.514440914,
        "median_ms": 5.057308,
        "max_ms": 28.476072000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.363178468,
        "median_ms": 0.3358775,
        "max_ms": 3.478689
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.267825834,
        "median_ms": 0.19729400000000002,
        "max_ms": 5.523493
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.917222354,
        "median_ms": 0.8572715,
        "max_ms": 3.267074
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.173289388,
        "median_ms": 0.1392745,
        "max_ms": 3.805037
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.687453474,
        "median_ms": 0.640206,
        "max_ms": 3.9652469999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.187556022,
        "median_ms": 1.049004,
        "max_ms": 8.766318
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.915885302,
        "median_ms": 1.7642069999999999,
        "max_ms": 11.637984000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000368224,
        "median_ms": 0.000294,
        "max_ms": 0.017901999999999998
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.014865486,
        "median_ms": 5.53454,
        "max_ms": 33.828402
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.134131356,
        "median_ms": 0.105556,
        "max_ms": 4.130307
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11334388,
        "median_ms": 0.0990495,
        "max_ms": 2.752862
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.56776497,
        "median_ms": 5.1098095,
        "max_ms": 28.542767
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.195181964,
        "median_ms": 0.1796795,
        "max_ms": 1.396404
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002965356,
        "median_ms": 0.0026850000000000003,
        "max_ms": 0.059422
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.622346116,
        "median_ms": 6.1383975,
        "max_ms": 35.182417
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000745042,
        "median_ms": 0.0007495000000000001,
        "max_ms": 0.00183
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142520058,
        "median_ms": 0.135016,
        "max_ms": 0.593201
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030970442,
        "median_ms": 0.026322,
        "max_ms": 0.347136
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.339688242,
        "median_ms": 0.3037005,
        "max_ms": 3.715396
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.094890662,
        "median_ms": 5.620855499999999,
        "max_ms": 34.125166
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012428436,
        "median_ms": 0.0108105,
        "max_ms": 0.064616
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.457271182,
        "median_ms": 6.9473155,
        "max_ms": 37.506721
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043817284,
        "median_ms": 0.03614,
        "max_ms": 1.295188
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.757436994,
        "median_ms": 0.679101,
        "max_ms": 6.341868
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.655625318,
        "median_ms": 6.1858865,
        "max_ms": 35.206351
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
    "wall_seconds": 3.878513804,
    "goodput_successful_per_second": 257.8307182943831,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.343053,
        "p95_ms": 12.717762,
        "p99_ms": 14.616682,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.343053,
            "p95_ms": 12.717762,
            "p99_ms": 14.616682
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
        "p50_ms": 118.97005300000001,
        "p95_ms": 140.21411,
        "p99_ms": 232.53867,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.97005300000001,
            "p95_ms": 140.21411,
            "p99_ms": 232.53867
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.364972,
    "sql_cumulative_exec_ms": 1703.5470209999999,
    "max_statement_exec_ms": 9.456494,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.512972964,
        "median_ms": 5.190252,
        "max_ms": 27.016773
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.372738772,
        "median_ms": 0.352206,
        "max_ms": 2.075474
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.265950144,
        "median_ms": 0.206563,
        "max_ms": 4.060847
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.92111359,
        "median_ms": 0.8618079999999999,
        "max_ms": 3.18359
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.16232062,
        "median_ms": 0.143651,
        "max_ms": 2.10575
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.693764938,
        "median_ms": 0.6536355,
        "max_ms": 3.555863
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.194029836,
        "median_ms": 1.0911985,
        "max_ms": 7.339968
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.901260636,
        "median_ms": 1.779783,
        "max_ms": 10.952359
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000351792,
        "median_ms": 0.00030199999999999997,
        "max_ms": 0.012683999999999999
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.029970198,
        "median_ms": 5.684392,
        "max_ms": 28.606567
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.12700868,
        "median_ms": 0.10814449999999999,
        "max_ms": 2.1353470000000003
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.10940351,
        "median_ms": 0.0976725,
        "max_ms": 1.206221
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.569859888,
        "median_ms": 5.2431225,
        "max_ms": 27.066455
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.219634036,
        "median_ms": 0.1961565,
        "max_ms": 2.0862860000000003
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0029158920000000002,
        "median_ms": 0.0027784999999999997,
        "max_ms": 0.033658
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.673500474,
        "median_ms": 6.287613,
        "max_ms": 32.251719
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00104916,
        "median_ms": 0.00081,
        "max_ms": 0.042848
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.15048282,
        "median_ms": 0.13505699999999998,
        "max_ms": 3.179125
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.036074802,
        "median_ms": 0.030447500000000002,
        "max_ms": 0.238652
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.356777648,
        "median_ms": 0.315611,
        "max_ms": 5.241118999999999
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.11467036,
        "median_ms": 5.7556125,
        "max_ms": 28.682640999999997
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013421572,
        "median_ms": 0.011366000000000001,
        "max_ms": 0.135686
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.548078216,
        "median_ms": 7.1137675,
        "max_ms": 35.458225000000006
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.045120688,
        "median_ms": 0.036224,
        "max_ms": 1.339111
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.796009648,
        "median_ms": 0.7253879999999999,
        "max_ms": 4.975115
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.706527284,
        "median_ms": 6.332724000000001,
        "max_ms": 32.269991999999995
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.745286651,
    "goodput_successful_per_second": 210.7354251801131,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.672834,
        "p95_ms": 10.122311999999999,
        "p99_ms": 13.357561,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.672834,
            "p95_ms": 10.122311999999999,
            "p99_ms": 13.357561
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
        "p50_ms": 119.279852,
        "p95_ms": 319.783216,
        "p99_ms": 463.573253,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.279852,
            "p95_ms": 319.783216,
            "p99_ms": 463.573253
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20401,
      "largest_ordinary_authority_bytes": 20353,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 7.050406,
    "sql_cumulative_exec_ms": 2193.056774999999,
    "max_statement_exec_ms": 143.120859,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.896695776,
        "median_ms": 5.319641,
        "max_ms": 169.29108100000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.472540796,
        "median_ms": 0.3555375,
        "max_ms": 9.424142999999999
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.27603953,
        "median_ms": 0.22269899999999998,
        "max_ms": 3.807377
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.329332832,
        "median_ms": 0.900498,
        "max_ms": 144.928423
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.207259988,
        "median_ms": 0.153843,
        "max_ms": 3.4627920000000003
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.795361068,
        "median_ms": 0.667717,
        "max_ms": 8.512566
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.523739586,
        "median_ms": 1.1444085,
        "max_ms": 66.500844
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.289304742,
        "median_ms": 1.8181414999999999,
        "max_ms": 16.110086
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000719886,
        "median_ms": 0.0003155,
        "max_ms": 0.049177
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 7.535811992,
        "median_ms": 5.8147315,
        "max_ms": 170.346045
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.13364364,
        "median_ms": 0.111431,
        "max_ms": 2.088281
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.137900702,
        "median_ms": 0.10333149999999999,
        "max_ms": 2.409303
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.964417546,
        "median_ms": 5.401967,
        "max_ms": 169.482811
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.293038966,
        "median_ms": 0.203068,
        "max_ms": 4.3697989999999995
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.005207254,
        "median_ms": 0.0029955000000000003,
        "max_ms": 0.079962
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 8.261155448,
        "median_ms": 6.430291,
        "max_ms": 171.188244
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001313386,
        "median_ms": 0.000894,
        "max_ms": 0.07896600000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.170478966,
        "median_ms": 0.13835350000000002,
        "max_ms": 1.322433
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.0404946,
        "median_ms": 0.032126499999999995,
        "max_ms": 0.339458
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.392358244,
        "median_ms": 0.31766150000000004,
        "max_ms": 6.040529
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.631351418,
        "median_ms": 5.908404,
        "max_ms": 170.489681
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.022584976,
        "median_ms": 0.0117915,
        "max_ms": 0.295055
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 9.263186252,
        "median_ms": 7.216477,
        "max_ms": 172.26824399999998
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.052894554,
        "median_ms": 0.0364795,
        "max_ms": 0.7934990000000001
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.912591382,
        "median_ms": 0.7217089999999999,
        "max_ms": 7.470991
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 8.296936804,
        "median_ms": 6.4818315,
        "max_ms": 171.234139
      }
    },
    "profile_dropped": 0
  }
]
```
