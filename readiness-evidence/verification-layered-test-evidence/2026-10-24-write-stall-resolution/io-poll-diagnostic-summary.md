# io-poll-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 251.217 → 247.987 (-1.29%) | 8.401 → 9.582 (+14.06%) | 66.121 → 57.955 (-12.35%) |
| mix/32 | 259.929 → 263.066 (+1.21%) | 11.585 → 41.788 (+260.71%) | 232.785 → 258.559 (+11.07%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0036119591069845,
    "p99_ratio": {
      "read": 1.121693852382977,
      "write": 0.9058010953888954
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9708882741868148,
    "p99_ratio": {
      "read": 1.161415931589553,
      "write": 0.8468825599557056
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
    "wall_seconds": 4.006563495,
    "goodput_successful_per_second": 249.59045357647577,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.000081,
        "p95_ms": 7.477547,
        "p99_ms": 8.790707,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.000081,
            "p95_ms": 7.477547,
            "p99_ms": 8.790707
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
        "p50_ms": 29.74463,
        "p95_ms": 51.87837,
        "p99_ms": 66.47027399999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.74463,
            "p95_ms": 51.87837,
            "p99_ms": 66.47027399999999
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.82209,
    "sql_cumulative_exec_ms": 1938.6021850000004,
    "max_statement_exec_ms": 9.896924,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 133,
        "mean_ms": 0.6323874360902255,
        "median_ms": 0.560932,
        "max_ms": 1.849699
      },
      "passport-compute:decode": {
        "count": 133,
        "mean_ms": 0.5168016240601504,
        "median_ms": 0.460576,
        "max_ms": 1.701362
      },
      "passport-compute:serialize": {
        "count": 133,
        "mean_ms": 0.11437048872180451,
        "median_ms": 0.095128,
        "max_ms": 0.282566
      },
      "passport-compute:finish": {
        "count": 133,
        "mean_ms": 0.0003120902255639098,
        "median_ms": 0.000292,
        "max_ms": 0.000788
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.7346082560000005,
        "median_ms": 5.221773499999999,
        "max_ms": 23.70337
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.40514068999999997,
        "median_ms": 0.3442075,
        "max_ms": 2.496616
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.275450068,
        "median_ms": 0.2094025,
        "max_ms": 2.720294
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.948556692,
        "median_ms": 0.8786514999999999,
        "max_ms": 4.055326
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.174419338,
        "median_ms": 0.14351550000000002,
        "max_ms": 1.1174600000000001
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.724822082,
        "median_ms": 0.6603885,
        "max_ms": 2.9670389999999998
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.274324408,
        "median_ms": 1.098411,
        "max_ms": 7.278723
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.930003698,
        "median_ms": 1.774982,
        "max_ms": 11.307357
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000441288,
        "median_ms": 0.00029449999999999995,
        "max_ms": 0.053106
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.27559367,
        "median_ms": 5.698332,
        "max_ms": 25.838866
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.132631508,
        "median_ms": 0.1146925,
        "max_ms": 1.091954
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.12576526,
        "median_ms": 0.0977945,
        "max_ms": 2.4694130000000003
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.788533288,
        "median_ms": 5.2893095,
        "max_ms": 23.771423
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22402137,
        "median_ms": 0.1887325,
        "max_ms": 4.54352
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00342286,
        "median_ms": 0.0027025,
        "max_ms": 0.13766599999999998
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.903512364,
        "median_ms": 6.29862,
        "max_ms": 26.689972
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001303298,
        "median_ms": 0.000833,
        "max_ms": 0.205013
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142200946,
        "median_ms": 0.12935549999999998,
        "max_ms": 2.345872
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029365802,
        "median_ms": 0.0249735,
        "max_ms": 0.216123
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36012319,
        "median_ms": 0.31593899999999997,
        "max_ms": 2.258181
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.35663557,
        "median_ms": 5.773375,
        "max_ms": 25.906052
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01260541,
        "median_ms": 0.0107805,
        "max_ms": 0.143105
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.81337704,
        "median_ms": 7.161518,
        "max_ms": 29.3138
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039711878,
        "median_ms": 0.034029000000000004,
        "max_ms": 0.496961
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.832737682,
        "median_ms": 0.7274785,
        "max_ms": 5.442082
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.940470672,
        "median_ms": 6.352022,
        "max_ms": 26.733248
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.95502744,
    "goodput_successful_per_second": 252.8427463957115,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.168938,
        "p95_ms": 6.861314999999999,
        "p99_ms": 8.011291,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.168938,
            "p95_ms": 6.861314999999999,
            "p99_ms": 8.011291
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
        "p50_ms": 29.389803,
        "p95_ms": 51.769011,
        "p99_ms": 65.770888,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.389803,
            "p95_ms": 51.769011,
            "p99_ms": 65.770888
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.777192,
    "sql_cumulative_exec_ms": 1917.9137360000007,
    "max_statement_exec_ms": 10.274568,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 134,
        "mean_ms": 0.6824707089552239,
        "median_ms": 0.617351,
        "max_ms": 2.7183300000000004
      },
      "passport-compute:decode": {
        "count": 134,
        "mean_ms": 0.5555517985074627,
        "median_ms": 0.5086390000000001,
        "max_ms": 2.567182
      },
      "passport-compute:serialize": {
        "count": 134,
        "mean_ms": 0.12566428358208956,
        "median_ms": 0.1070065,
        "max_ms": 0.5156759999999999
      },
      "passport-compute:finish": {
        "count": 134,
        "mean_ms": 0.00035005223880597017,
        "median_ms": 0.00031800000000000003,
        "max_ms": 0.000651
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.677897582,
        "median_ms": 5.2721,
        "max_ms": 25.507434
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.383713858,
        "median_ms": 0.3497025,
        "max_ms": 2.80486
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.265238186,
        "median_ms": 0.20940599999999998,
        "max_ms": 3.2436439999999997
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.949336658,
        "median_ms": 0.8790655,
        "max_ms": 3.707868
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.177013508,
        "median_ms": 0.1487605,
        "max_ms": 2.557406
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.70709901,
        "median_ms": 0.6632875,
        "max_ms": 2.303849
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.257911698,
        "median_ms": 1.1082755,
        "max_ms": 4.694338
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.935844642,
        "median_ms": 1.781498,
        "max_ms": 12.404499
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000332704,
        "median_ms": 0.0003015,
        "max_ms": 0.0029579999999999997
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.225317438,
        "median_ms": 5.7821795,
        "max_ms": 26.418962
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.13760299,
        "median_ms": 0.1105505,
        "max_ms": 2.386037
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.121276982,
        "median_ms": 0.099106,
        "max_ms": 1.9559159999999998
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.733176856,
        "median_ms": 5.321181,
        "max_ms": 25.543373000000003
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.229107062,
        "median_ms": 0.1906445,
        "max_ms": 1.863759
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002938532,
        "median_ms": 0.0026105,
        "max_ms": 0.096267
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.854894582,
        "median_ms": 6.3737975,
        "max_ms": 27.111283
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000881284,
        "median_ms": 0.0008635,
        "max_ms": 0.014206
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.139395514,
        "median_ms": 0.13186799999999999,
        "max_ms": 1.36728
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02937538,
        "median_ms": 0.0250415,
        "max_ms": 0.180784
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36405015,
        "median_ms": 0.30917550000000005,
        "max_ms": 2.527107
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.307446516,
        "median_ms": 5.854607,
        "max_ms": 26.505622
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012658728,
        "median_ms": 0.010747,
        "max_ms": 0.10315200000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.704846076,
        "median_ms": 7.1254785,
        "max_ms": 30.223872
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039177038,
        "median_ms": 0.035195000000000004,
        "max_ms": 0.489369
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.776198802,
        "median_ms": 0.6850955000000001,
        "max_ms": 6.256348999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.889061236,
        "median_ms": 6.3994645000000006,
        "max_ms": 27.13523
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
    "wall_seconds": 3.992144034,
    "goodput_successful_per_second": 250.49196408828772,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.231517,
        "p95_ms": 8.123261999999999,
        "p99_ms": 9.860482000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.231517,
            "p95_ms": 8.123261999999999,
            "p99_ms": 9.860482000000001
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
        "p50_ms": 29.695017,
        "p95_ms": 53.408276,
        "p99_ms": 60.208847000000006,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.695017,
            "p95_ms": 53.408276,
            "p99_ms": 60.208847000000006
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.859517,
    "sql_cumulative_exec_ms": 1959.8984090000001,
    "max_statement_exec_ms": 13.785578999999998,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 130,
        "mean_ms": 0.6630330384615385,
        "median_ms": 0.546066,
        "max_ms": 4.195176
      },
      "passport-compute:decode": {
        "count": 130,
        "mean_ms": 0.5077660692307693,
        "median_ms": 0.4465225,
        "max_ms": 1.848941
      },
      "passport-compute:serialize": {
        "count": 130,
        "mean_ms": 0.1537838923076923,
        "median_ms": 0.099877,
        "max_ms": 3.8012449999999998
      },
      "passport-compute:finish": {
        "count": 130,
        "mean_ms": 0.0003689692307692308,
        "median_ms": 0.0003365,
        "max_ms": 0.0007080000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.711374836,
        "median_ms": 5.2341955,
        "max_ms": 23.908983000000003
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.39773557,
        "median_ms": 0.3492875,
        "max_ms": 3.124876
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.278739676,
        "median_ms": 0.2014915,
        "max_ms": 5.104864
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.942188114,
        "median_ms": 0.883284,
        "max_ms": 2.270054
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.191884332,
        "median_ms": 0.1413235,
        "max_ms": 2.0216879999999997
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.701539782,
        "median_ms": 0.6467839999999999,
        "max_ms": 2.968901
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.225041084,
        "median_ms": 1.0835515,
        "max_ms": 5.772709
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.972369356,
        "median_ms": 1.8103975,
        "max_ms": 14.806338
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000435284,
        "median_ms": 0.000297,
        "max_ms": 0.024324
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.248987366,
        "median_ms": 5.7097405,
        "max_ms": 28.310350000000003
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.140793986,
        "median_ms": 0.109238,
        "max_ms": 2.5538119999999997
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11438088,
        "median_ms": 0.09724150000000001,
        "max_ms": 0.767223
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.76426518,
        "median_ms": 5.286383,
        "max_ms": 24.033887
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.225149506,
        "median_ms": 0.189405,
        "max_ms": 2.43428
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003159156,
        "median_ms": 0.0027805,
        "max_ms": 0.046061
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.877138092,
        "median_ms": 6.262921499999999,
        "max_ms": 28.998316
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000776818,
        "median_ms": 0.0007549999999999999,
        "max_ms": 0.011848000000000001
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.139850356,
        "median_ms": 0.128818,
        "max_ms": 2.258519
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029499356,
        "median_ms": 0.0239855,
        "max_ms": 0.19102799999999998
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36535866,
        "median_ms": 0.308929,
        "max_ms": 4.697672
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.32735765,
        "median_ms": 5.7846519999999995,
        "max_ms": 28.402034999999998
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013058352,
        "median_ms": 0.0108625,
        "max_ms": 0.129305
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.78444181,
        "median_ms": 7.0846225,
        "max_ms": 31.772982999999996
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039416726,
        "median_ms": 0.034129,
        "max_ms": 0.40353999999999995
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.8323545,
        "median_ms": 0.7246305,
        "max_ms": 5.438866
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.912236506,
        "median_ms": 6.2930215,
        "max_ms": 29.042475000000003
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.073617475,
    "goodput_successful_per_second": 245.4820576887868,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.156960000000001,
        "p95_ms": 7.926337999999999,
        "p99_ms": 9.304441,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.156960000000001,
            "p95_ms": 7.926337999999999,
            "p99_ms": 9.304441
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
        "p50_ms": 30.465481999999998,
        "p95_ms": 50.054773,
        "p99_ms": 55.700218,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.465481999999998,
            "p95_ms": 50.054773,
            "p99_ms": 55.700218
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.98635,
    "sql_cumulative_exec_ms": 1976.9936139999995,
    "max_statement_exec_ms": 10.330459,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 133,
        "mean_ms": 0.6371743458646617,
        "median_ms": 0.558777,
        "max_ms": 2.908532
      },
      "passport-compute:decode": {
        "count": 133,
        "mean_ms": 0.5250854060150376,
        "median_ms": 0.460423,
        "max_ms": 2.820529
      },
      "passport-compute:serialize": {
        "count": 133,
        "mean_ms": 0.11089924812030075,
        "median_ms": 0.09134199999999999,
        "max_ms": 0.33596800000000004
      },
      "passport-compute:finish": {
        "count": 133,
        "mean_ms": 0.00033900751879699246,
        "median_ms": 0.000305,
        "max_ms": 0.000709
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.81984708,
        "median_ms": 5.4012755,
        "max_ms": 25.188116
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.406819246,
        "median_ms": 0.37241650000000004,
        "max_ms": 2.905206
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.269789392,
        "median_ms": 0.218056,
        "max_ms": 2.811147
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.9558724160000001,
        "median_ms": 0.900616,
        "max_ms": 3.9823439999999994
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.19303794,
        "median_ms": 0.1526515,
        "max_ms": 1.883698
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.739794848,
        "median_ms": 0.6810860000000001,
        "max_ms": 4.216115
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.274023152,
        "median_ms": 1.150715,
        "max_ms": 6.314996
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.97453338,
        "median_ms": 1.815421,
        "max_ms": 11.11415
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00035514,
        "median_ms": 0.000334,
        "max_ms": 0.000822
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.371826856,
        "median_ms": 5.895618,
        "max_ms": 25.98677
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.14258132,
        "median_ms": 0.1176015,
        "max_ms": 4.557996
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.120514594,
        "median_ms": 0.10041349999999999,
        "max_ms": 2.392398
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.875121652,
        "median_ms": 5.447568,
        "max_ms": 25.220637
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.2294603,
        "median_ms": 0.203847,
        "max_ms": 2.82631
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002897784,
        "median_ms": 0.0027915,
        "max_ms": 0.027318
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.027389086,
        "median_ms": 6.4829095,
        "max_ms": 28.542793
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000971094,
        "median_ms": 0.000748,
        "max_ms": 0.045574
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.147598838,
        "median_ms": 0.13439449999999997,
        "max_ms": 1.269239
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030724032000000002,
        "median_ms": 0.0256615,
        "max_ms": 0.39438500000000004
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.37834278,
        "median_ms": 0.320719,
        "max_ms": 3.088258
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.45561487,
        "median_ms": 5.9840195000000005,
        "max_ms": 26.046045
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01294299,
        "median_ms": 0.011164,
        "max_ms": 0.102256
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.942996686,
        "median_ms": 7.332208,
        "max_ms": 32.147811
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04329607,
        "median_ms": 0.0350935,
        "max_ms": 0.360019
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.833776458,
        "median_ms": 0.7036290000000001,
        "max_ms": 4.410698
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.065508382,
        "median_ms": 6.524129499999999,
        "max_ms": 28.561064000000002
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
    "goodput_ratio": 1.0259724229419733,
    "p99_ratio": {
      "read": 1.0049649046674274,
      "write": 0.9272105268153523
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.998076967752698,
    "p99_ratio": {
      "read": 6.719099358013851,
      "write": 1.3035058649790836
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
    "wall_seconds": 3.835040834,
    "goodput_successful_per_second": 260.7534165306361,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.680155,
        "p95_ms": 10.321219,
        "p99_ms": 12.618772,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.680155,
            "p95_ms": 10.321219,
            "p99_ms": 12.618772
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
        "p50_ms": 117.976888,
        "p95_ms": 134.216365,
        "p99_ms": 238.524408,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 117.976888,
            "p95_ms": 134.216365,
            "p99_ms": 238.524408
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.360426,
    "sql_cumulative_exec_ms": 1700.3238279999998,
    "max_statement_exec_ms": 10.547517,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6275045675675676,
        "median_ms": 0.543701,
        "max_ms": 1.698912
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.5230271351351351,
        "median_ms": 0.44294,
        "max_ms": 1.615937
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.10330521621621622,
        "median_ms": 0.094483,
        "max_ms": 0.17707599999999998
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0003517297297297297,
        "median_ms": 0.00035400000000000004,
        "max_ms": 0.0005899999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.454687506,
        "median_ms": 5.149959,
        "max_ms": 24.263796
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.368519436,
        "median_ms": 0.3373035,
        "max_ms": 2.8729210000000003
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.248811936,
        "median_ms": 0.19949499999999998,
        "max_ms": 2.535486
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.927261046,
        "median_ms": 0.867858,
        "max_ms": 2.827666
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.166071218,
        "median_ms": 0.139164,
        "max_ms": 2.721953
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.69292335,
        "median_ms": 0.643581,
        "max_ms": 3.4589920000000003
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.152016564,
        "median_ms": 1.077701,
        "max_ms": 5.80117
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.897451064,
        "median_ms": 1.758299,
        "max_ms": 11.384711000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00033483,
        "median_ms": 0.00029949999999999996,
        "max_ms": 0.000758
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.970314136,
        "median_ms": 5.628161500000001,
        "max_ms": 28.543799
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.130505444,
        "median_ms": 0.106744,
        "max_ms": 3.505309
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.111532514,
        "median_ms": 0.0936975,
        "max_ms": 2.947607
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.511261266,
        "median_ms": 5.1971715,
        "max_ms": 24.309846
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.212735104,
        "median_ms": 0.182311,
        "max_ms": 2.8973660000000003
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003037876,
        "median_ms": 0.002773,
        "max_ms": 0.105876
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.582969576,
        "median_ms": 6.209463,
        "max_ms": 30.576252
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000826812,
        "median_ms": 0.0008075000000000001,
        "max_ms": 0.0167
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.1400279,
        "median_ms": 0.12810500000000002,
        "max_ms": 1.9223739999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028466564,
        "median_ms": 0.0244425,
        "max_ms": 0.140235
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.34668783599999997,
        "median_ms": 0.3048955,
        "max_ms": 2.598488
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.052920294,
        "median_ms": 5.7021935,
        "max_ms": 28.617498
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01295178,
        "median_ms": 0.010886,
        "max_ms": 0.1805
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.465205428,
        "median_ms": 7.01821,
        "max_ms": 35.001625000000004
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038923434,
        "median_ms": 0.0346215,
        "max_ms": 0.28941999999999996
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.809378582,
        "median_ms": 0.716725,
        "max_ms": 4.35657
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.616493206,
        "median_ms": 6.2402940000000005,
        "max_ms": 30.603236
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.859441822,
    "goodput_successful_per_second": 259.1048255474908,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.8547340000000005,
        "p95_ms": 9.565359,
        "p99_ms": 10.551318,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.8547340000000005,
            "p95_ms": 9.565359,
            "p99_ms": 10.551318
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
        "p50_ms": 118.70957899999999,
        "p95_ms": 130.447581,
        "p99_ms": 227.045652,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.70957899999999,
            "p95_ms": 130.447581,
            "p99_ms": 227.045652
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.350382,
    "sql_cumulative_exec_ms": 1704.1080899999997,
    "max_statement_exec_ms": 8.157831000000002,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 37,
        "mean_ms": 0.6783740810810811,
        "median_ms": 0.603421,
        "max_ms": 2.048659
      },
      "passport-compute:decode": {
        "count": 37,
        "mean_ms": 0.5434851891891892,
        "median_ms": 0.49864099999999995,
        "max_ms": 1.952648
      },
      "passport-compute:serialize": {
        "count": 37,
        "mean_ms": 0.13360662162162162,
        "median_ms": 0.099178,
        "max_ms": 0.5070479999999999
      },
      "passport-compute:finish": {
        "count": 37,
        "mean_ms": 0.0003848108108108108,
        "median_ms": 0.00042,
        "max_ms": 0.000599
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.559812884,
        "median_ms": 5.231125499999999,
        "max_ms": 26.67478
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.38725897,
        "median_ms": 0.350133,
        "max_ms": 2.615662
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.257775158,
        "median_ms": 0.21830500000000003,
        "max_ms": 3.0924590000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.926988778,
        "median_ms": 0.8702505,
        "max_ms": 2.9520850000000003
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.17428401,
        "median_ms": 0.148405,
        "max_ms": 1.297749
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.7106107,
        "median_ms": 0.6556249999999999,
        "max_ms": 2.879936
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.203710426,
        "median_ms": 1.096124,
        "max_ms": 6.6343820000000004
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.89751487,
        "median_ms": 1.7781525,
        "max_ms": 10.420529
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000322826,
        "median_ms": 0.00028950000000000004,
        "max_ms": 0.0006630000000000001
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.078916288,
        "median_ms": 5.7555309999999995,
        "max_ms": 28.147531
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.127000588,
        "median_ms": 0.111845,
        "max_ms": 1.1745029999999999
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11410154,
        "median_ms": 0.10100400000000001,
        "max_ms": 1.504406
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.614636948,
        "median_ms": 5.283034,
        "max_ms": 26.78491
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.218986954,
        "median_ms": 0.191973,
        "max_ms": 2.247034
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002895684,
        "median_ms": 0.0027125,
        "max_ms": 0.030432
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.695153348,
        "median_ms": 6.3143530000000005,
        "max_ms": 29.881769
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001103906,
        "median_ms": 0.00082,
        "max_ms": 0.062032000000000004
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14158366,
        "median_ms": 0.13339600000000001,
        "max_ms": 0.5275329999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029202354,
        "median_ms": 0.025577500000000003,
        "max_ms": 0.181317
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.348303874,
        "median_ms": 0.30539099999999997,
        "max_ms": 3.7748
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.1613673,
        "median_ms": 5.832793499999999,
        "max_ms": 28.315486
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012551734,
        "median_ms": 0.0109055,
        "max_ms": 0.089594
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.517072542,
        "median_ms": 7.092617000000001,
        "max_ms": 36.140445
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.038294318,
        "median_ms": 0.035533999999999996,
        "max_ms": 0.158076
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.749146468,
        "median_ms": 0.6895089999999999,
        "max_ms": 6.20634
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.729263954,
        "median_ms": 6.342181,
        "max_ms": 29.907891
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
    "wall_seconds": 3.737957033,
    "goodput_successful_per_second": 267.5258145483343,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.488471,
        "p95_ms": 9.805559,
        "p99_ms": 12.681423,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.488471,
            "p95_ms": 9.805559,
            "p99_ms": 12.681423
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
        "p50_ms": 114.869466,
        "p95_ms": 127.95479800000001,
        "p99_ms": 221.16234200000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.869466,
            "p95_ms": 127.95479800000001,
            "p99_ms": 221.16234200000002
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.241681,
    "sql_cumulative_exec_ms": 1687.237014999999,
    "max_statement_exec_ms": 10.639963,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 36,
        "mean_ms": 0.8742855,
        "median_ms": 0.592695,
        "max_ms": 8.718227
      },
      "passport-compute:decode": {
        "count": 36,
        "mean_ms": 0.7518261666666667,
        "median_ms": 0.46089,
        "max_ms": 8.552873
      },
      "passport-compute:serialize": {
        "count": 36,
        "mean_ms": 0.12131069444444445,
        "median_ms": 0.1032315,
        "max_ms": 0.242725
      },
      "passport-compute:finish": {
        "count": 36,
        "mean_ms": 0.0002795277777777778,
        "median_ms": 0.000267,
        "max_ms": 0.0004969999999999999
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.359768162,
        "median_ms": 5.0277295,
        "max_ms": 23.196832
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.362711852,
        "median_ms": 0.336588,
        "max_ms": 1.9885049999999997
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.230319144,
        "median_ms": 0.19652150000000002,
        "max_ms": 2.285175
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.896509012,
        "median_ms": 0.8548305,
        "max_ms": 2.174921
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.16486571,
        "median_ms": 0.1339325,
        "max_ms": 5.32237
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.679477236,
        "median_ms": 0.633224,
        "max_ms": 2.695429
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.134453458,
        "median_ms": 1.0485829999999998,
        "max_ms": 5.917017
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.889653084,
        "median_ms": 1.7496525,
        "max_ms": 12.21955
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000327788,
        "median_ms": 0.0002865,
        "max_ms": 0.00089
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.84392289,
        "median_ms": 5.5202705000000005,
        "max_ms": 24.620867
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.123587376,
        "median_ms": 0.1058945,
        "max_ms": 1.829732
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.10964544,
        "median_ms": 0.093518,
        "max_ms": 2.336973
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.41312429,
        "median_ms": 5.07299,
        "max_ms": 23.290199
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.193470988,
        "median_ms": 0.17316399999999998,
        "max_ms": 1.24456
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0029684,
        "median_ms": 0.00283,
        "max_ms": 0.027441999999999998
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.436419658,
        "median_ms": 6.1063615,
        "max_ms": 26.378390000000003
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000842804,
        "median_ms": 0.0007545,
        "max_ms": 0.021192
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.139062308,
        "median_ms": 0.126723,
        "max_ms": 1.518708
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029433544,
        "median_ms": 0.025535500000000003,
        "max_ms": 0.155395
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.330735412,
        "median_ms": 0.297876,
        "max_ms": 2.707225
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.923190186,
        "median_ms": 5.593916,
        "max_ms": 24.731391
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012057658,
        "median_ms": 0.0106025,
        "max_ms": 0.08909700000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.271583506,
        "median_ms": 6.9028465,
        "max_ms": 31.967949
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040578244,
        "median_ms": 0.035306500000000005,
        "max_ms": 0.30299899999999996
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.761303738,
        "median_ms": 0.7066585000000001,
        "max_ms": 5.534348
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.469316432,
        "median_ms": 6.137819,
        "max_ms": 26.403266000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.866877953,
    "goodput_successful_per_second": 258.60655861253144,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.848033,
        "p95_ms": 12.038027,
        "p99_ms": 70.895354,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.848033,
            "p95_ms": 12.038027,
            "p99_ms": 70.895354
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
        "p50_ms": 117.258247,
        "p95_ms": 128.62108999999998,
        "p99_ms": 295.955339,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 117.258247,
            "p95_ms": 128.62108999999998,
            "p99_ms": 295.955339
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.43711,
    "sql_cumulative_exec_ms": 1708.386007,
    "max_statement_exec_ms": 9.96993,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 40,
        "mean_ms": 0.738841775,
        "median_ms": 0.628816,
        "max_ms": 3.7516350000000003
      },
      "passport-compute:decode": {
        "count": 40,
        "mean_ms": 0.578583975,
        "median_ms": 0.49574949999999995,
        "max_ms": 3.1703539999999997
      },
      "passport-compute:serialize": {
        "count": 40,
        "mean_ms": 0.158985175,
        "median_ms": 0.13693149999999998,
        "max_ms": 0.716911
      },
      "passport-compute:finish": {
        "count": 40,
        "mean_ms": 0.00038134999999999997,
        "median_ms": 0.00032700000000000003,
        "max_ms": 0.0007430000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.429827304,
        "median_ms": 5.057765,
        "max_ms": 24.425286
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.370624264,
        "median_ms": 0.34071450000000003,
        "max_ms": 2.678675
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.254448376,
        "median_ms": 0.2037115,
        "max_ms": 3.0962199999999998
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.9095146,
        "median_ms": 0.8640385,
        "max_ms": 2.828481
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.17524382,
        "median_ms": 0.13896199999999997,
        "max_ms": 2.326836
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.683987514,
        "median_ms": 0.647521,
        "max_ms": 1.745101
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.157720682,
        "median_ms": 1.057612,
        "max_ms": 6.364961
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.876548936,
        "median_ms": 1.740478,
        "max_ms": 12.809863
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000338716,
        "median_ms": 0.0002795,
        "max_ms": 0.01238
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.94329695,
        "median_ms": 5.5515825,
        "max_ms": 25.757588000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.125660128,
        "median_ms": 0.108015,
        "max_ms": 1.4144649999999999
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.113242234,
        "median_ms": 0.0972585,
        "max_ms": 2.771544
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.487455006,
        "median_ms": 5.1208765,
        "max_ms": 24.535262
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.21157651,
        "median_ms": 0.188528,
        "max_ms": 3.377171
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003103618,
        "median_ms": 0.0028455,
        "max_ms": 0.08535200000000001
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.564702304,
        "median_ms": 6.13268,
        "max_ms": 30.421196000000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00093449,
        "median_ms": 0.000756,
        "max_ms": 0.066066
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142497022,
        "median_ms": 0.1299445,
        "max_ms": 1.9596330000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029834662,
        "median_ms": 0.0248685,
        "max_ms": 0.34634
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.341695012,
        "median_ms": 0.309735,
        "max_ms": 3.302573
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.030253752,
        "median_ms": 5.6260225,
        "max_ms": 25.838357
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.018329824,
        "median_ms": 0.0105685,
        "max_ms": 3.088457
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.407080796,
        "median_ms": 6.932145500000001,
        "max_ms": 31.977442000000003
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041217164,
        "median_ms": 0.034966,
        "max_ms": 0.25206300000000004
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.767969436,
        "median_ms": 0.7202815,
        "max_ms": 4.698618
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.597502332,
        "median_ms": 6.165203,
        "max_ms": 30.450604
      }
    },
    "profile_dropped": 0
  }
]
```
