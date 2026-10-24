# write-attribution-pool4

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 109.637 → 114.330 (+4.28%) | — | 383.316 → 358.440 (-6.49%) |
| mix/32 | 201.113 → 219.839 (+9.31%) | 27.318 → 27.327 (+0.03%) | 432.158 → 354.437 (-17.98%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9656181950278429,
    "p99_ratio": {
      "write": 1.2966724921892154
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.8457557006933503,
    "p99_ratio": {
      "write": 1.0957868689794867
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0976233735899674,
    "p99_ratio": {
      "write": 0.8735430052254777
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2811739274280602,
    "p99_ratio": {
      "write": 0.7913204693148423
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
    "wall_seconds": 19.671722891998797,
    "goodput_successful_per_second": 101.66877659777693,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 316.9230029998289,
        "p95_ms": 386.306461001368,
        "p99_ms": 393.30927899936796,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 316.9230029998289,
            "p95_ms": 386.306461001368,
            "p99_ms": 393.30927899936796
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
    "cgroup_cpu_seconds": 23.530675,
    "sql_cumulative_exec_ms": 11792.375616999998,
    "max_statement_exec_ms": 11.220331,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.4064720385,
        "median_ms": 8.3968185,
        "max_ms": 26.733843
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000927556,
        "median_ms": 0.000837,
        "max_ms": 0.037184
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1348254375,
        "median_ms": 0.126027,
        "max_ms": 0.831906
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0355520905,
        "median_ms": 0.031779,
        "max_ms": 0.33523400000000003
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.632047662,
        "median_ms": 0.6213175,
        "max_ms": 2.604083
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.589475085,
        "median_ms": 7.5836855,
        "max_ms": 25.389902
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0123295135,
        "median_ms": 0.0113765,
        "max_ms": 0.098673
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.7177846715,
        "median_ms": 9.738846,
        "max_ms": 28.426806
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0459742255,
        "median_ms": 0.038084999999999994,
        "max_ms": 0.60998
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.223242296,
        "median_ms": 1.2045915,
        "max_ms": 12.064349
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.447985035,
        "median_ms": 8.438571499999998,
        "max_ms": 26.813371
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.006034871999873,
    "goodput_successful_per_second": 117.60530982404156,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 257.2477419998904,
        "p95_ms": 330.1803309987008,
        "p99_ms": 356.6078040021239,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 257.2477419998904,
            "p95_ms": 330.1803309987008,
            "p99_ms": 356.6078040021239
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
    "cgroup_cpu_seconds": 20.762166,
    "sql_cumulative_exec_ms": 8659.978321000006,
    "max_statement_exec_ms": 9.077791,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.329255699,
        "median_ms": 7.1160595,
        "max_ms": 21.455722
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.00088384,
        "median_ms": 0.0008190000000000001,
        "max_ms": 0.023351999999999998
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1419329305,
        "median_ms": 0.13495200000000002,
        "max_ms": 1.529609
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0365718645,
        "median_ms": 0.031953999999999996,
        "max_ms": 0.361164
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.4556200565,
        "median_ms": 0.4250895,
        "max_ms": 1.619537
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.680257919,
        "median_ms": 6.50625,
        "max_ms": 18.558615
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0126616035,
        "median_ms": 0.011526499999999999,
        "max_ms": 0.316419
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.3823776415,
        "median_ms": 8.1226185,
        "max_ms": 24.583941000000003
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0468399645,
        "median_ms": 0.038540000000000005,
        "max_ms": 0.52176
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.962958556,
        "median_ms": 0.921969,
        "max_ms": 3.5965670000000003
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.3719694585,
        "median_ms": 7.168369,
        "max_ms": 21.487664
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.99180877099934,
    "goodput_successful_per_second": 117.70377285633575,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 263.92992999899434,
        "p95_ms": 320.09421499969903,
        "p99_ms": 373.3234060018731,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 263.92992999899434,
            "p95_ms": 320.09421499969903,
            "p99_ms": 373.3234060018731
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
    "cgroup_cpu_seconds": 20.872619,
    "sql_cumulative_exec_ms": 8182.766727000004,
    "max_statement_exec_ms": 8.361725,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.3252212215,
        "median_ms": 7.0787095,
        "max_ms": 27.482057
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0010002095,
        "median_ms": 0.0008500000000000001,
        "max_ms": 0.06890500000000001
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.145872487,
        "median_ms": 0.132635,
        "max_ms": 1.36769
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0389041785,
        "median_ms": 0.032073000000000004,
        "max_ms": 1.232219
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.434700297,
        "median_ms": 0.3863845,
        "max_ms": 4.8159149999999995
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.6903429355,
        "median_ms": 6.4849925,
        "max_ms": 25.842153
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0130312935,
        "median_ms": 0.011639,
        "max_ms": 0.382
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.370401096,
        "median_ms": 8.071202,
        "max_ms": 28.28867
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0482728845,
        "median_ms": 0.038086999999999996,
        "max_ms": 2.047431
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.9539516795,
        "median_ms": 0.8934580000000001,
        "max_ms": 4.367127999999999
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.3675857,
        "median_ms": 7.1139565000000005,
        "max_ms": 27.522931
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 19.740955821998796,
    "goodput_successful_per_second": 101.31221699869533,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 323.0384620001132,
        "p95_ms": 374.8027429974172,
        "p99_ms": 393.49966300142114,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 323.0384620001132,
            "p95_ms": 374.8027429974172,
            "p99_ms": 393.49966300142114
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
    "cgroup_cpu_seconds": 24.116405,
    "sql_cumulative_exec_ms": 11795.167678000007,
    "max_statement_exec_ms": 7.386215,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.4184089175,
        "median_ms": 8.4770085,
        "max_ms": 33.112590999999995
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0011553655,
        "median_ms": 0.000772,
        "max_ms": 0.530255
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.138496701,
        "median_ms": 0.1275425,
        "max_ms": 2.842858
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.035879874,
        "median_ms": 0.0314155,
        "max_ms": 0.6745180000000001
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.6393207915,
        "median_ms": 0.6183339999999999,
        "max_ms": 3.722827
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.5901656615,
        "median_ms": 7.6123475,
        "max_ms": 29.638823000000002
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012114727,
        "median_ms": 0.011389,
        "max_ms": 0.084148
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.748269662,
        "median_ms": 9.806312000000002,
        "max_ms": 34.326722
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.045530185,
        "median_ms": 0.0378305,
        "max_ms": 0.596283
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.239904085,
        "median_ms": 1.2165145,
        "max_ms": 6.450931
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.462066668,
        "median_ms": 8.5142855,
        "max_ms": 33.143102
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
    "wall_seconds": 20.372154329001205,
    "goodput_successful_per_second": 98.17322054903434,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 314.2388669984939,
        "p95_ms": 418.65126400080044,
        "p99_ms": 509.9933230012539,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 314.2388669984939,
            "p95_ms": 418.65126400080044,
            "p99_ms": 509.9933230012539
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
    "cgroup_cpu_seconds": 24.436508,
    "sql_cumulative_exec_ms": 12189.474342000003,
    "max_statement_exec_ms": 16.361355,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.7205287225,
        "median_ms": 8.4051935,
        "max_ms": 33.173598
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0009365975,
        "median_ms": 0.000809,
        "max_ms": 0.087395
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1403724825,
        "median_ms": 0.129611,
        "max_ms": 0.9408930000000001
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.036957243,
        "median_ms": 0.031786999999999996,
        "max_ms": 0.33712800000000004
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.7127239949999999,
        "median_ms": 0.6727585,
        "max_ms": 5.329396999999999
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.8149064015,
        "median_ms": 7.503932000000001,
        "max_ms": 28.792835
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0134100715,
        "median_ms": 0.0115745,
        "max_ms": 0.745498
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 10.059456591,
        "median_ms": 9.75086,
        "max_ms": 36.766203999999995
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.045684094,
        "median_ms": 0.037044,
        "max_ms": 1.0623150000000001
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.2474557995,
        "median_ms": 1.195188,
        "max_ms": 5.959034
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.7657782725,
        "median_ms": 8.4431115,
        "max_ms": 33.199649
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 20.10750250699857,
    "goodput_successful_per_second": 99.46536121549082,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 319.29319899791153,
        "p95_ms": 381.37805099904654,
        "p99_ms": 390.7661490011378,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 319.29319899791153,
            "p95_ms": 381.37805099904654,
            "p99_ms": 390.7661490011378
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
    "cgroup_cpu_seconds": 24.084903,
    "sql_cumulative_exec_ms": 11960.161960000009,
    "max_statement_exec_ms": 10.036355,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.5951963505,
        "median_ms": 8.539526,
        "max_ms": 19.593508999999997
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0010480985,
        "median_ms": 0.0008365,
        "max_ms": 0.158932
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.13673926,
        "median_ms": 0.1271855,
        "max_ms": 1.009845
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.035622804,
        "median_ms": 0.031420500000000004,
        "max_ms": 0.23572400000000002
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.7093146085,
        "median_ms": 0.68296,
        "max_ms": 5.189642
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.698961918,
        "median_ms": 7.6327795,
        "max_ms": 18.236095000000002
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0122644905,
        "median_ms": 0.0112495,
        "max_ms": 0.10205
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.934187419,
        "median_ms": 9.8700795,
        "max_ms": 21.992096999999998
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0458848495,
        "median_ms": 0.0373705,
        "max_ms": 0.6469410000000001
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.250701398,
        "median_ms": 1.21529,
        "max_ms": 3.862798
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.6369459245,
        "median_ms": 8.5867845,
        "max_ms": 19.623521
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.48054567699728,
    "goodput_successful_per_second": 129.19441224683848,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 238.56321700077388,
        "p95_ms": 286.2954929987609,
        "p99_ms": 326.11404999988736,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 238.56321700077388,
            "p95_ms": 286.2954929987609,
            "p99_ms": 326.11404999988736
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
    "cgroup_cpu_seconds": 19.226808,
    "sql_cumulative_exec_ms": 7169.403431000003,
    "max_statement_exec_ms": 7.5903350000000005,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.7342664365,
        "median_ms": 6.513114,
        "max_ms": 30.110339
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.00092983,
        "median_ms": 0.0008010000000000001,
        "max_ms": 0.064259
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1452359365,
        "median_ms": 0.137025,
        "max_ms": 0.661238
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0388359795,
        "median_ms": 0.0327365,
        "max_ms": 0.763046
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.392917311,
        "median_ms": 0.3519565,
        "max_ms": 11.090667
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.1427388795,
        "median_ms": 5.9199459999999995,
        "max_ms": 29.208482
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0123127125,
        "median_ms": 0.0114975,
        "max_ms": 0.14720799999999998
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.62169173,
        "median_ms": 7.3912580000000005,
        "max_ms": 31.274729
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0456237795,
        "median_ms": 0.037311,
        "max_ms": 0.626872
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.799893165,
        "median_ms": 0.7736835,
        "max_ms": 3.911569
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.7755208405,
        "median_ms": 6.550779,
        "max_ms": 30.144471
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.408490135003376,
    "goodput_successful_per_second": 129.7985709486624,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 244.3802540001343,
        "p95_ms": 267.6187199976994,
        "p99_ms": 311.3843380015169,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 244.3802540001343,
            "p95_ms": 267.6187199976994,
            "p99_ms": 311.3843380015169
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
    "cgroup_cpu_seconds": 19.197907,
    "sql_cumulative_exec_ms": 6855.620623000002,
    "max_statement_exec_ms": 9.093122000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.7171576665,
        "median_ms": 6.550036499999999,
        "max_ms": 57.696005
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0011671115,
        "median_ms": 0.0008500000000000001,
        "max_ms": 0.144373
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.144391728,
        "median_ms": 0.1353085,
        "max_ms": 0.749098
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0376478695,
        "median_ms": 0.032022999999999996,
        "max_ms": 0.423968
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.3722448395,
        "median_ms": 0.3462605,
        "max_ms": 4.868473
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.1483069375,
        "median_ms": 5.9689055,
        "max_ms": 57.158724
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012167335,
        "median_ms": 0.011399,
        "max_ms": 0.15661
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.58330152,
        "median_ms": 7.409306,
        "max_ms": 58.553090000000005
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0437667755,
        "median_ms": 0.0371485,
        "max_ms": 0.665952
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.7801312745,
        "median_ms": 0.7521255,
        "max_ms": 3.675933
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.758842156,
        "median_ms": 6.589802499999999,
        "max_ms": 57.736577999999994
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
    "goodput_ratio": 1.0166174798522192,
    "p99_ratio": {
      "read": 1.06230071382021,
      "write": 0.8539722997030224
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3538461842859852,
    "p99_ratio": {
      "read": 1.1227798335705945,
      "write": 0.6818137340439603
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2055200017248702,
    "p99_ratio": {
      "read": 0.28578024803972424,
      "write": 0.7833710513329514
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.001162617312403,
    "p99_ratio": {
      "read": 0.9757596226983631,
      "write": 0.8750202847672621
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
    "wall_seconds": 9.4179416199986,
    "goodput_successful_per_second": 212.36062833019528,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.817637002124684,
        "p95_ms": 23.187055998278083,
        "p99_ms": 26.687752000725595,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.817637002124684,
            "p95_ms": 23.187055998278083,
            "p99_ms": 26.687752000725595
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
        "p50_ms": 140.263484998286,
        "p95_ms": 189.18842899802257,
        "p99_ms": 387.6855890011939,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 140.263484998286,
            "p95_ms": 189.18842899802257,
            "p99_ms": 387.6855890011939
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
    "cgroup_cpu_seconds": 13.379496,
    "sql_cumulative_exec_ms": 5266.237921999999,
    "max_statement_exec_ms": 10.408966000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 8.068784057,
        "median_ms": 7.4794205,
        "max_ms": 37.679096
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000951659,
        "median_ms": 0.000868,
        "max_ms": 0.037507
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.144345032,
        "median_ms": 0.13019999999999998,
        "max_ms": 2.5126660000000003
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036618765,
        "median_ms": 0.031803,
        "max_ms": 0.349645
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.57767448,
        "median_ms": 0.488176,
        "max_ms": 9.085942
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.292266652,
        "median_ms": 6.7756925,
        "max_ms": 29.884177
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.015588588,
        "median_ms": 0.0110665,
        "max_ms": 3.261323
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.29505238,
        "median_ms": 8.578101499999999,
        "max_ms": 38.912658
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046794074,
        "median_ms": 0.03777900000000001,
        "max_ms": 2.079774
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.138175331,
        "median_ms": 1.0089645,
        "max_ms": 15.00481
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 8.109223044,
        "median_ms": 7.517361,
        "max_ms": 37.719339999999995
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.750477058001707,
    "goodput_successful_per_second": 156.85687609193238,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.171553000778658,
        "p95_ms": 21.192349999182625,
        "p99_ms": 24.388826001086272,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.171553000778658,
            "p95_ms": 21.192349999182625,
            "p99_ms": 24.388826001086272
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
        "p50_ms": 162.27531999902567,
        "p95_ms": 441.0263620011392,
        "p99_ms": 574.342156000057,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 162.27531999902567,
            "p95_ms": 441.0263620011392,
            "p99_ms": 574.342156000057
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
    "cgroup_cpu_seconds": 18.886361,
    "sql_cumulative_exec_ms": 6485.242374000004,
    "max_statement_exec_ms": 143.637345,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 10.752213307,
        "median_ms": 8.2490835,
        "max_ms": 152.15508699999998
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00150937,
        "median_ms": 0.000836,
        "max_ms": 0.170088
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.178716624,
        "median_ms": 0.1373445,
        "max_ms": 3.250083
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.043560641,
        "median_ms": 0.0331395,
        "max_ms": 2.678073
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 1.013420768,
        "median_ms": 0.5512605,
        "max_ms": 118.38465099999999
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 9.483978188,
        "median_ms": 7.4439065,
        "max_ms": 151.338839
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.02828114,
        "median_ms": 0.0108155,
        "max_ms": 3.759042
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 12.343403265,
        "median_ms": 9.50601,
        "max_ms": 153.726791
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.064070708,
        "median_ms": 0.0391745,
        "max_ms": 1.590121
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.475942154,
        "median_ms": 1.0794555,
        "max_ms": 100.86580500000001
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 10.802580614,
        "median_ms": 8.283693500000002,
        "max_ms": 152.214819
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 10.53373019799983,
    "goodput_successful_per_second": 189.86626412548185,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.44508999743266,
        "p95_ms": 30.97566500218818,
        "p99_ms": 87.03886000148486,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.44508999743266,
            "p95_ms": 30.97566500218818,
            "p99_ms": 87.03886000148486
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
        "p50_ms": 148.2247269996151,
        "p95_ms": 280.88850199856097,
        "p99_ms": 476.6296869966027,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 148.2247269996151,
            "p95_ms": 280.88850199856097,
            "p99_ms": 476.6296869966027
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
    "cgroup_cpu_seconds": 15.236299,
    "sql_cumulative_exec_ms": 5526.4129,
    "max_statement_exec_ms": 66.71276,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 9.119120686,
        "median_ms": 7.7996385,
        "max_ms": 105.292862
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000892777,
        "median_ms": 0.000736,
        "max_ms": 0.025745
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.147896115,
        "median_ms": 0.13544499999999998,
        "max_ms": 0.960026
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.039281027,
        "median_ms": 0.032368999999999995,
        "max_ms": 0.418939
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.623191416,
        "median_ms": 0.468287,
        "max_ms": 59.343699
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 8.289899548,
        "median_ms": 7.0867605,
        "max_ms": 104.494119
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.016436486,
        "median_ms": 0.010787999999999999,
        "max_ms": 1.025224
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 10.400903293,
        "median_ms": 8.9288715,
        "max_ms": 109.197387
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.049308141,
        "median_ms": 0.037391,
        "max_ms": 0.562455
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.187146596,
        "median_ms": 1.002888,
        "max_ms": 10.435535
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 9.163709624,
        "median_ms": 7.8422540000000005,
        "max_ms": 105.369276
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.947384350998618,
    "goodput_successful_per_second": 223.52901379236937,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.344456998514943,
        "p95_ms": 22.915010998985963,
        "p99_ms": 27.947460999712348,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.344456998514943,
            "p95_ms": 22.915010998985963,
            "p99_ms": 27.947460999712348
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
        "p50_ms": 130.6911060019047,
        "p95_ms": 212.0186640022439,
        "p99_ms": 383.41564400252537,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 130.6911060019047,
            "p95_ms": 212.0186640022439,
            "p99_ms": 383.41564400252537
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
    "cgroup_cpu_seconds": 12.910399,
    "sql_cumulative_exec_ms": 4499.695444999998,
    "max_statement_exec_ms": 11.967775999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.651253457,
        "median_ms": 6.9570875,
        "max_ms": 29.569437
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000978712,
        "median_ms": 0.0007390000000000001,
        "max_ms": 0.054262000000000005
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.141528816,
        "median_ms": 0.128361,
        "max_ms": 1.238692
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038487585,
        "median_ms": 0.032054,
        "max_ms": 0.42427
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.489697874,
        "median_ms": 0.4011285,
        "max_ms": 8.458864
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.967821993,
        "median_ms": 6.354664,
        "max_ms": 28.407615
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.011412713,
        "median_ms": 0.010166,
        "max_ms": 0.2029
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.805609131,
        "median_ms": 7.955137499999999,
        "max_ms": 40.368422
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046404773,
        "median_ms": 0.036005,
        "max_ms": 1.4679490000000002
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.06559811,
        "median_ms": 0.902493,
        "max_ms": 11.874298
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.692926065,
        "median_ms": 6.998007,
        "max_ms": 29.597822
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
    "wall_seconds": 9.2639973309997,
    "goodput_successful_per_second": 215.88952679287692,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.468184999917867,
        "p95_ms": 24.443278001854196,
        "p99_ms": 28.350418000627542,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.468184999917867,
            "p95_ms": 24.443278001854196,
            "p99_ms": 28.350418000627542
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
        "p50_ms": 139.30455400259234,
        "p95_ms": 193.8624139984313,
        "p99_ms": 331.0727540010703,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 139.30455400259234,
            "p95_ms": 193.8624139984313,
            "p99_ms": 331.0727540010703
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
    "cgroup_cpu_seconds": 13.372838,
    "sql_cumulative_exec_ms": 5357.097830000001,
    "max_statement_exec_ms": 14.654766,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 8.024967165,
        "median_ms": 7.4732915,
        "max_ms": 32.570111
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000986582,
        "median_ms": 0.000737,
        "max_ms": 0.10625599999999999
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.141200546,
        "median_ms": 0.132498,
        "max_ms": 0.712271
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036326432,
        "median_ms": 0.031734,
        "max_ms": 0.161994
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.581335264,
        "median_ms": 0.530948,
        "max_ms": 6.946203
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.252041498,
        "median_ms": 6.7208095,
        "max_ms": 31.136607
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.011873545,
        "median_ms": 0.0103695,
        "max_ms": 0.114579
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.141433183,
        "median_ms": 8.5392635,
        "max_ms": 46.057701
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043512354,
        "median_ms": 0.0367615,
        "max_ms": 0.479104
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.029118308,
        "median_ms": 0.9689745000000001,
        "max_ms": 13.435939
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 8.068243966,
        "median_ms": 7.509684,
        "max_ms": 32.591719
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 9.417965796998033,
    "goodput_successful_per_second": 212.36008317608224,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.68021199980285,
        "p95_ms": 23.11263699812116,
        "p99_ms": 27.383281998481834,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.68021199980285,
            "p95_ms": 23.11263699812116,
            "p99_ms": 27.383281998481834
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
        "p50_ms": 141.30040900272434,
        "p95_ms": 167.6211339981819,
        "p99_ms": 391.59437000125763,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 141.30040900272434,
            "p95_ms": 167.6211339981819,
            "p99_ms": 391.59437000125763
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
    "cgroup_cpu_seconds": 13.415745,
    "sql_cumulative_exec_ms": 5338.064336000002,
    "max_statement_exec_ms": 12.802035,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 8.114084507,
        "median_ms": 7.5492835000000005,
        "max_ms": 38.140947000000004
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000864242,
        "median_ms": 0.000758,
        "max_ms": 0.054685000000000004
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.142159059,
        "median_ms": 0.13088899999999998,
        "max_ms": 1.005176
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036723936,
        "median_ms": 0.031984,
        "max_ms": 0.40543399999999996
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.613350324,
        "median_ms": 0.5334620000000001,
        "max_ms": 9.389718
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.307395638,
        "median_ms": 6.8307845,
        "max_ms": 29.675120999999997
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012447547,
        "median_ms": 0.010313,
        "max_ms": 0.6206360000000001
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.294668372,
        "median_ms": 8.669604499999998,
        "max_ms": 39.014694000000006
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.045439801,
        "median_ms": 0.0368625,
        "max_ms": 0.701848
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.093424644,
        "median_ms": 0.980151,
        "max_ms": 11.07415
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 8.155190081,
        "median_ms": 7.587696,
        "max_ms": 38.180299
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.737914081000781,
    "goodput_successful_per_second": 228.88757905604555,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.505643001029966,
        "p95_ms": 21.616871999867726,
        "p99_ms": 24.873987000319175,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.505643001029966,
            "p95_ms": 21.616871999867726,
            "p99_ms": 24.873987000319175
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
        "p50_ms": 130.78309599950444,
        "p95_ms": 175.8121150014631,
        "p99_ms": 373.3778989990242,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 130.78309599950444,
            "p95_ms": 175.8121150014631,
            "p99_ms": 373.3778989990242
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
    "cgroup_cpu_seconds": 12.687501,
    "sql_cumulative_exec_ms": 4605.479719000003,
    "max_statement_exec_ms": 10.504470999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.508187399,
        "median_ms": 6.917284499999999,
        "max_ms": 34.66368
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00087777,
        "median_ms": 0.0007689999999999999,
        "max_ms": 0.07465
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.140444442,
        "median_ms": 0.134686,
        "max_ms": 0.571814
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038827871,
        "median_ms": 0.032874,
        "max_ms": 0.39536699999999997
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.516872136,
        "median_ms": 0.46123250000000005,
        "max_ms": 8.135952999999999
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.797145481,
        "median_ms": 6.230413,
        "max_ms": 34.005766
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012728655,
        "median_ms": 0.010492999999999999,
        "max_ms": 0.274038
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.607096697,
        "median_ms": 7.909749,
        "max_ms": 39.486138
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.053438109,
        "median_ms": 0.036240999999999995,
        "max_ms": 6.235345
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.00191624,
        "median_ms": 0.8770899999999999,
        "max_ms": 9.92205
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.55110357,
        "median_ms": 6.965026999999999,
        "max_ms": 34.694061999999995
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.936994046998734,
    "goodput_successful_per_second": 223.78889249362877,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.79290999850491,
        "p95_ms": 23.739675001706928,
        "p99_ms": 27.270004000456538,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.79290999850491,
            "p95_ms": 23.739675001706928,
            "p99_ms": 27.270004000456538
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
        "p50_ms": 130.873561000044,
        "p95_ms": 190.5904430022929,
        "p99_ms": 335.49646599931293,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 130.873561000044,
            "p95_ms": 190.5904430022929,
            "p99_ms": 335.49646599931293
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
    "cgroup_cpu_seconds": 13.150345,
    "sql_cumulative_exec_ms": 4740.824108999997,
    "max_statement_exec_ms": 15.473666,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.677952987,
        "median_ms": 6.972355,
        "max_ms": 32.469718
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00099079,
        "median_ms": 0.0006845,
        "max_ms": 0.083359
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.15220034,
        "median_ms": 0.1341465,
        "max_ms": 5.394503
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.041733449,
        "median_ms": 0.032161,
        "max_ms": 2.901681
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.556818468,
        "median_ms": 0.45499449999999997,
        "max_ms": 13.212659
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.912606455,
        "median_ms": 6.29345,
        "max_ms": 31.826567999999998
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012227897,
        "median_ms": 0.010315500000000002,
        "max_ms": 0.182301
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.810353069,
        "median_ms": 7.966987,
        "max_ms": 35.084784
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043211196,
        "median_ms": 0.0359895,
        "max_ms": 1.566727
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.046417319,
        "median_ms": 0.8853979999999999,
        "max_ms": 10.132788999999999
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.720131033,
        "median_ms": 7.0164715,
        "max_ms": 32.513749000000004
      }
    },
    "profile_dropped": 0
  }
]
```
