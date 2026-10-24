# rootcause-shared-profile-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/32 | 1584.614 → 1590.835 (+0.39%) | 34.473 → 42.110 (+22.16%) | — |
| mix/8 | 207.743 → 227.073 (+9.30%) | 12.081 → 11.934 (-1.22%) | 80.308 → 76.106 (-5.23%) |
| mix/32 | 231.864 → 236.517 (+2.01%) | 25.224 → 24.806 (-1.66%) | 370.837 → 324.779 (-12.42%) |

## read/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.016838672436764,
    "p99_ratio": {
      "read": 1.2572273008260242
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9913076920031584,
    "p99_ratio": {
      "read": 1.18374890249464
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
    "wall_seconds": 0.6384387979996973,
    "goodput_successful_per_second": 1566.3208488160742,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 19.357151999429334,
        "p95_ms": 31.041401998663787,
        "p99_ms": 35.470504000841174,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 19.357151999429334,
            "p95_ms": 31.041401998663787,
            "p99_ms": 35.470504000841174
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
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 2.24845,
    "sql_cumulative_exec_ms": 176.437361,
    "max_statement_exec_ms": 5.820811,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.6238661489987862,
    "goodput_successful_per_second": 1602.907934025357,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 18.753903998003807,
        "p95_ms": 28.203118999954313,
        "p99_ms": 33.4751169939409,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 18.753903998003807,
            "p95_ms": 28.203118999954313,
            "p99_ms": 33.4751169939409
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
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 2.182149,
    "sql_cumulative_exec_ms": 176.26251100000002,
    "max_statement_exec_ms": 4.775672,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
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
    "wall_seconds": 0.6278663619959843,
    "goodput_successful_per_second": 1592.695612520162,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.65978500043275,
        "p95_ms": 32.91239700047299,
        "p99_ms": 44.594486003916245,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.65978500043275,
            "p95_ms": 32.91239700047299,
            "p99_ms": 44.594486003916245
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
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 1.841368,
    "sql_cumulative_exec_ms": 214.04489,
    "max_statement_exec_ms": 4.932756,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.6293365360033931,
    "goodput_successful_per_second": 1588.9749645722275,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 18.227388995001093,
        "p95_ms": 32.42684900033055,
        "p99_ms": 39.62613300245721,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 18.227388995001093,
            "p95_ms": 32.42684900033055,
            "p99_ms": 39.62613300245721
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
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "restart_checks": {
      "admissions": 256,
      "expected": 256,
      "identical_replay": true,
      "divergent_replay_409": true
    },
    "snapshot_preflight": {
      "snapshot_rows": 1,
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 1.855382,
    "sql_cumulative_exec_ms": 214.21436800000004,
    "max_statement_exec_ms": 5.292926,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": 0
  }
]
```

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9888921501792463,
    "p99_ratio": {
      "read": 0.9495402222840671,
      "write": 0.9329711337812928
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2135509438724557,
    "p99_ratio": {
      "read": 1.028762871564205,
      "write": 0.9606638659132144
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
    "wall_seconds": 4.487148291998892,
    "goodput_successful_per_second": 222.8586921861077,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.5223309939028695,
        "p95_ms": 9.941450000042096,
        "p99_ms": 12.507031002314761,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.5223309939028695,
            "p95_ms": 9.941450000042096,
            "p99_ms": 12.507031002314761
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
        "p50_ms": 32.14928899978986,
        "p95_ms": 63.076641999941785,
        "p99_ms": 75.33452799543738,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.14928899978986,
            "p95_ms": 63.076641999941785,
            "p99_ms": 75.33452799543738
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.761347,
    "sql_cumulative_exec_ms": 2093.357023,
    "max_statement_exec_ms": 7.677729,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.308796048,
        "median_ms": 5.749461500000001,
        "max_ms": 25.722384
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.418135926,
        "median_ms": 0.373221,
        "max_ms": 2.510134
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.301814358,
        "median_ms": 0.2335545,
        "max_ms": 3.020553
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.021011272,
        "median_ms": 0.9388460000000001,
        "max_ms": 4.517013
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.235107378,
        "median_ms": 0.16417150000000003,
        "max_ms": 3.043536
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.81541577,
        "median_ms": 0.71576,
        "max_ms": 4.182442
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.390841728,
        "median_ms": 1.2143709999999999,
        "max_ms": 8.078109999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.124664396,
        "median_ms": 1.9215295000000001,
        "max_ms": 10.597768
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000448774,
        "median_ms": 0.00031800000000000003,
        "max_ms": 0.029972
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.948504606,
        "median_ms": 6.264576,
        "max_ms": 28.457416
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.161312932,
        "median_ms": 0.120369,
        "max_ms": 2.084823
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.133355702,
        "median_ms": 0.1050825,
        "max_ms": 2.559418
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.369670896,
        "median_ms": 5.809582000000001,
        "max_ms": 25.825516999999998
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.279529872,
        "median_ms": 0.1922485,
        "max_ms": 20.963222000000002
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003172732,
        "median_ms": 0.0026825,
        "max_ms": 0.06573
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.68176203,
        "median_ms": 6.895865,
        "max_ms": 29.383365
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000968578,
        "median_ms": 0.000774,
        "max_ms": 0.054836
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.148213832,
        "median_ms": 0.13608800000000001,
        "max_ms": 1.029474
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.045243602,
        "median_ms": 0.0323985,
        "max_ms": 2.510525
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.430418748,
        "median_ms": 0.34501350000000003,
        "max_ms": 5.526776
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.042583644,
        "median_ms": 6.345843,
        "max_ms": 28.549726
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013359954,
        "median_ms": 0.0107755,
        "max_ms": 0.116867
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.717032434,
        "median_ms": 7.8011345,
        "max_ms": 34.364729
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041888242,
        "median_ms": 0.0355495,
        "max_ms": 0.419865
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.953271336,
        "median_ms": 0.8219695,
        "max_ms": 5.646409
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.721472514,
        "median_ms": 6.943174,
        "max_ms": 29.401187
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.191360513003019,
    "goodput_successful_per_second": 192.62773168907418,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.396838005457539,
        "p95_ms": 10.032619000412524,
        "p99_ms": 11.655825001071207,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.396838005457539,
            "p95_ms": 10.032619000412524,
            "p99_ms": 11.655825001071207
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
        "p50_ms": 36.13189300085651,
        "p95_ms": 64.39057499665068,
        "p99_ms": 85.28090199979488,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 36.13189300085651,
            "p95_ms": 64.39057499665068,
            "p99_ms": 85.28090199979488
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 7.598145,
    "sql_cumulative_exec_ms": 2406.719659999999,
    "max_statement_exec_ms": 64.610749,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 7.318220428,
        "median_ms": 6.054503499999999,
        "max_ms": 118.508133
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.486446738,
        "median_ms": 0.389405,
        "max_ms": 4.165954
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.372067094,
        "median_ms": 0.2544605,
        "max_ms": 2.925681
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.108099448,
        "median_ms": 0.9834715,
        "max_ms": 5.139513
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.251264056,
        "median_ms": 0.1755715,
        "max_ms": 2.802484
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.900461966,
        "median_ms": 0.7291865,
        "max_ms": 7.775415
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.721313364,
        "median_ms": 1.2854215,
        "max_ms": 48.404664
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.476555894,
        "median_ms": 2.001207,
        "max_ms": 66.225518
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000385776,
        "median_ms": 0.0003505,
        "max_ms": 0.010975
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 8.070391096,
        "median_ms": 6.741152,
        "max_ms": 119.363279
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.188721276,
        "median_ms": 0.1301905,
        "max_ms": 2.30288
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.161355704,
        "median_ms": 0.11314550000000001,
        "max_ms": 3.151951
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 7.38850437,
        "median_ms": 6.121206,
        "max_ms": 118.558368
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.326060288,
        "median_ms": 0.2426275,
        "max_ms": 6.960959
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.004408894,
        "median_ms": 0.00297,
        "max_ms": 0.34563900000000003
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 8.91697309,
        "median_ms": 7.454109,
        "max_ms": 119.97779
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000889842,
        "median_ms": 0.000794,
        "max_ms": 0.032942
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.16490308,
        "median_ms": 0.13897749999999998,
        "max_ms": 1.472429
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.0433577,
        "median_ms": 0.032573500000000005,
        "max_ms": 0.673028
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.522046114,
        "median_ms": 0.384415,
        "max_ms": 6.19161
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 8.167376126,
        "median_ms": 6.832100500000001,
        "max_ms": 119.44784899999999
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01731937,
        "median_ms": 0.0115315,
        "max_ms": 0.7063510000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 10.153286826,
        "median_ms": 8.651835,
        "max_ms": 121.108109
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.044439776,
        "median_ms": 0.0354795,
        "max_ms": 0.49226300000000006
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.154115894,
        "median_ms": 0.9101905,
        "max_ms": 7.464806
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 8.954255836,
        "median_ms": 7.500826,
        "max_ms": 120.026393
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
    "wall_seconds": 4.537550723995082,
    "goodput_successful_per_second": 220.38321130205483,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.30259500030661,
        "p95_ms": 9.41626999701839,
        "p99_ms": 11.875928998051677,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.30259500030661,
            "p95_ms": 9.41626999701839,
            "p99_ms": 11.875928998051677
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
        "p50_ms": 32.926262996625155,
        "p95_ms": 59.415588999399915,
        "p99_ms": 70.28493999678176,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.926262996625155,
            "p95_ms": 59.415588999399915,
            "p99_ms": 70.28493999678176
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.653718,
    "sql_cumulative_exec_ms": 2118.964193,
    "max_statement_exec_ms": 11.017528,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.418085008,
        "median_ms": 5.7455514999999995,
        "max_ms": 31.153097000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.442552098,
        "median_ms": 0.3817025,
        "max_ms": 3.7979860000000003
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.328379096,
        "median_ms": 0.237447,
        "max_ms": 3.101614
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.027902098,
        "median_ms": 0.9198135000000001,
        "max_ms": 3.9095759999999995
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.2336597,
        "median_ms": 0.169686,
        "max_ms": 2.020521
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.796400394,
        "median_ms": 0.7130575,
        "max_ms": 3.2192499999999997
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.429932026,
        "median_ms": 1.2465045,
        "max_ms": 8.956328
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.157309724,
        "median_ms": 1.9137935000000001,
        "max_ms": 11.781114
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000355148,
        "median_ms": 0.0003295,
        "max_ms": 0.0007490000000000001
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 7.06792252,
        "median_ms": 6.3269649999999995,
        "max_ms": 31.913173000000004
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.167227832,
        "median_ms": 0.124801,
        "max_ms": 1.81958
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.14661394,
        "median_ms": 0.108393,
        "max_ms": 2.77855
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.474237194,
        "median_ms": 5.8025345,
        "max_ms": 31.190347
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.274656604,
        "median_ms": 0.20132899999999998,
        "max_ms": 3.5326519999999997
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003838648,
        "median_ms": 0.0027565,
        "max_ms": 0.159943
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.806328214,
        "median_ms": 6.97394,
        "max_ms": 33.891394999999996
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001273376,
        "median_ms": 0.0008255,
        "max_ms": 0.068295
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.159482296,
        "median_ms": 0.138384,
        "max_ms": 2.602015
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031673032,
        "median_ms": 0.026401,
        "max_ms": 0.29226
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.44109749,
        "median_ms": 0.36049549999999997,
        "max_ms": 5.105788
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.157833038,
        "median_ms": 6.4113945,
        "max_ms": 32.002929
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013818036,
        "median_ms": 0.0114655,
        "max_ms": 0.09764099999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.857986896,
        "median_ms": 7.9737865,
        "max_ms": 38.164258
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.045322848,
        "median_ms": 0.037399,
        "max_ms": 0.419971
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.964694578,
        "median_ms": 0.8572505,
        "max_ms": 6.685566000000001
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.847541356,
        "median_ms": 7.014852,
        "max_ms": 33.910551999999996
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.2778266039968,
    "goodput_successful_per_second": 233.76356560728613,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.372810996253975,
        "p95_ms": 9.769810996658634,
        "p99_ms": 11.991079998551868,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.372810996253975,
            "p95_ms": 9.769810996658634,
            "p99_ms": 11.991079998551868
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
        "p50_ms": 30.37094599858392,
        "p95_ms": 63.89972699980717,
        "p99_ms": 81.92628100368893,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.37094599858392,
            "p95_ms": 63.89972699980717,
            "p99_ms": 81.92628100368893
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.373825,
    "sql_cumulative_exec_ms": 2037.4076279999992,
    "max_statement_exec_ms": 12.682331999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.013444816,
        "median_ms": 5.371652,
        "max_ms": 27.43758
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.402354532,
        "median_ms": 0.357373,
        "max_ms": 2.8318890000000003
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.313473892,
        "median_ms": 0.215612,
        "max_ms": 4.3965250000000005
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.972268514,
        "median_ms": 0.897032,
        "max_ms": 2.81348
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.208994482,
        "median_ms": 0.14599050000000002,
        "max_ms": 3.3189420000000003
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.728889736,
        "median_ms": 0.65763,
        "max_ms": 3.44793
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.34714977,
        "median_ms": 1.1115655,
        "max_ms": 8.056279
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.037879394,
        "median_ms": 1.8372945,
        "max_ms": 13.514346
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000398594,
        "median_ms": 0.00034,
        "max_ms": 0.021253
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.600772608,
        "median_ms": 5.884784,
        "max_ms": 28.420016
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.149042016,
        "median_ms": 0.110462,
        "max_ms": 1.615502
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.128011772,
        "median_ms": 0.09731699999999999,
        "max_ms": 2.359906
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.06899279,
        "median_ms": 5.4405405,
        "max_ms": 27.516149
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.247273628,
        "median_ms": 0.18665949999999998,
        "max_ms": 4.1376420000000005
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003094422,
        "median_ms": 0.0027665,
        "max_ms": 0.047303
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.271948514,
        "median_ms": 6.469117000000001,
        "max_ms": 29.281454
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00101811,
        "median_ms": 0.0007825,
        "max_ms": 0.071301
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.145111558,
        "median_ms": 0.13336900000000002,
        "max_ms": 1.144286
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030064124,
        "median_ms": 0.025995,
        "max_ms": 0.10095
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.396668818,
        "median_ms": 0.328349,
        "max_ms": 5.051722
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.685713808,
        "median_ms": 5.9706779999999995,
        "max_ms": 28.506173999999998
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012089534,
        "median_ms": 0.0107715,
        "max_ms": 0.064174
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.266496958,
        "median_ms": 7.3625795,
        "max_ms": 32.372373
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.044717352,
        "median_ms": 0.0357445,
        "max_ms": 0.566618
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.90534875,
        "median_ms": 0.795221,
        "max_ms": 5.7114210000000005
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.316038728,
        "median_ms": 6.5131685,
        "max_ms": 29.305132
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
    "goodput_ratio": 1.0130353234548486,
    "p99_ratio": {
      "read": 0.956567379705766,
      "write": 0.8660140728049346
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.027235906558414,
    "p99_ratio": {
      "read": 1.0159521731394516,
      "write": 0.8848974417773157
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
    "wall_seconds": 4.270345101002022,
    "goodput_successful_per_second": 234.17311162167044,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 12.8704159942572,
        "p95_ms": 21.68375800101785,
        "p99_ms": 27.638350999040995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 12.8704159942572,
            "p95_ms": 21.68375800101785,
            "p99_ms": 27.638350999040995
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
        "p50_ms": 126.63945600070292,
        "p95_ms": 185.99191999965115,
        "p99_ms": 357.27652900095563,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.63945600070292,
            "p95_ms": 185.99191999965115,
            "p99_ms": 357.27652900095563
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.499639,
    "sql_cumulative_exec_ms": 1840.8668910000015,
    "max_statement_exec_ms": 7.808731,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.021784286,
        "median_ms": 5.5521525,
        "max_ms": 40.452538000000004
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.410817986,
        "median_ms": 0.372679,
        "max_ms": 6.783057
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.289020362,
        "median_ms": 0.2293345,
        "max_ms": 5.910406
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.010246184,
        "median_ms": 0.916102,
        "max_ms": 7.944907
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.18796849,
        "median_ms": 0.1528265,
        "max_ms": 1.672259
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.752803168,
        "median_ms": 0.6899485,
        "max_ms": 6.035926
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.371618108,
        "median_ms": 1.1778404999999998,
        "max_ms": 17.744170999999998
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.997494428,
        "median_ms": 1.8659305,
        "max_ms": 9.895912999999998
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000333442,
        "median_ms": 0.00030500000000000004,
        "max_ms": 0.00092
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.618574314,
        "median_ms": 6.055001,
        "max_ms": 49.454055
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.14002620600000001,
        "median_ms": 0.1127475,
        "max_ms": 1.375018
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.14047874800000001,
        "median_ms": 0.10611499999999999,
        "max_ms": 8.531313
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.08274776,
        "median_ms": 5.6123595,
        "max_ms": 40.497419
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.251001592,
        "median_ms": 0.18794899999999998,
        "max_ms": 6.804183
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00285238,
        "median_ms": 0.0028150000000000002,
        "max_ms": 0.014273000000000001
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.321688388,
        "median_ms": 6.7031665,
        "max_ms": 50.808246000000004
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001167188,
        "median_ms": 0.000771,
        "max_ms": 0.137821
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14925723,
        "median_ms": 0.137432,
        "max_ms": 1.379528
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040645752,
        "median_ms": 0.0324695,
        "max_ms": 0.8425239999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.408381002,
        "median_ms": 0.33722700000000005,
        "max_ms": 6.116802
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.707146638,
        "median_ms": 6.1280015,
        "max_ms": 49.532821999999996
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.014133796,
        "median_ms": 0.0109045,
        "max_ms": 0.441408
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.321365058,
        "median_ms": 7.610051,
        "max_ms": 56.095186
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041497944,
        "median_ms": 0.0363695,
        "max_ms": 0.20802400000000001
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.913540376,
        "median_ms": 0.7912399999999999,
        "max_ms": 10.699862
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.365627022,
        "median_ms": 6.7453235000000005,
        "max_ms": 50.87178299999999
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.3562425339987385,
    "goodput_successful_per_second": 229.55563015497833,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.561139996047132,
        "p95_ms": 19.927638000808656,
        "p99_ms": 22.8097449944471,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.561139996047132,
            "p95_ms": 19.927638000808656,
            "p99_ms": 22.8097449944471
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
        "p50_ms": 130.37534799514106,
        "p95_ms": 140.73645500320708,
        "p99_ms": 384.3968430010136,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.37534799514106,
            "p95_ms": 140.73645500320708,
            "p99_ms": 384.3968430010136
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.391987,
    "sql_cumulative_exec_ms": 1853.6451219999997,
    "max_statement_exec_ms": 12.36128,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.136044568,
        "median_ms": 5.6184650000000005,
        "max_ms": 34.213812000000004
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.440411298,
        "median_ms": 0.367953,
        "max_ms": 6.319463
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.27160915,
        "median_ms": 0.23297,
        "max_ms": 3.186763
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.01494306,
        "median_ms": 0.924269,
        "max_ms": 8.039008
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.201474892,
        "median_ms": 0.1570435,
        "max_ms": 6.682957
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.78681097,
        "median_ms": 0.6944655,
        "max_ms": 8.04149
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.366484294,
        "median_ms": 1.2039085,
        "max_ms": 10.978579
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.05234538,
        "median_ms": 1.884623,
        "max_ms": 17.388886
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00038803,
        "median_ms": 0.00030849999999999996,
        "max_ms": 0.026133
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.738693106,
        "median_ms": 6.151097999999999,
        "max_ms": 36.258477
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.14810563,
        "median_ms": 0.11723249999999999,
        "max_ms": 3.4068869999999998
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.134925986,
        "median_ms": 0.1060085,
        "max_ms": 3.201913
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.201208784,
        "median_ms": 5.704742,
        "max_ms": 34.274418000000004
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.249568594,
        "median_ms": 0.1954505,
        "max_ms": 7.226831000000001
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00321303,
        "median_ms": 0.0028425,
        "max_ms": 0.063778
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.487230552,
        "median_ms": 6.867602,
        "max_ms": 40.000413
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00081375,
        "median_ms": 0.000785,
        "max_ms": 0.012578
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.155542324,
        "median_ms": 0.1367155,
        "max_ms": 2.977264
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.038518462,
        "median_ms": 0.032374,
        "max_ms": 0.162363
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.446556246,
        "median_ms": 0.3581445,
        "max_ms": 6.245255
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.831330082,
        "median_ms": 6.2657825,
        "max_ms": 36.339204
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013461898,
        "median_ms": 0.0105195,
        "max_ms": 0.109108
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.483283376,
        "median_ms": 7.8287855,
        "max_ms": 43.314710999999996
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.046344752,
        "median_ms": 0.036346,
        "max_ms": 1.027926
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.905415676,
        "median_ms": 0.834395,
        "max_ms": 8.689440999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.531103504,
        "median_ms": 6.913621,
        "max_ms": 40.018681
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
    "wall_seconds": 4.215396049999981,
    "goodput_successful_per_second": 237.22563387608727,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.556630000995938,
        "p95_ms": 20.309141000325326,
        "p99_ms": 26.437944994540885,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.556630000995938,
            "p95_ms": 20.309141000325326,
            "p99_ms": 26.437944994540885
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
        "p50_ms": 126.8190710034105,
        "p95_ms": 164.96175799693447,
        "p99_ms": 309.4065019977279,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.8190710034105,
            "p95_ms": 164.96175799693447,
            "p99_ms": 309.4065019977279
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.147911,
    "sql_cumulative_exec_ms": 1852.4955830000001,
    "max_statement_exec_ms": 9.685938,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.934340444,
        "median_ms": 5.4973825000000005,
        "max_ms": 32.387749
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.41077531,
        "median_ms": 0.36523950000000005,
        "max_ms": 2.045405
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.297749494,
        "median_ms": 0.222094,
        "max_ms": 6.263726
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.962219308,
        "median_ms": 0.9093530000000001,
        "max_ms": 4.118499
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.204940904,
        "median_ms": 0.15912300000000001,
        "max_ms": 2.349841
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.751333638,
        "median_ms": 0.683308,
        "max_ms": 6.178395
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.32592124,
        "median_ms": 1.170382,
        "max_ms": 8.034396
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.979465802,
        "median_ms": 1.8185609999999999,
        "max_ms": 12.202126
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000350076,
        "median_ms": 0.00033099999999999997,
        "max_ms": 0.000773
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.502501688,
        "median_ms": 6.043251,
        "max_ms": 33.64124
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.155742182,
        "median_ms": 0.11610200000000001,
        "max_ms": 3.630917
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.119749036,
        "median_ms": 0.10017200000000001,
        "max_ms": 0.8354280000000001
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.99050819,
        "median_ms": 5.5614384999999995,
        "max_ms": 32.557633
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.231462748,
        "median_ms": 0.18873600000000001,
        "max_ms": 6.7581359999999995
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002965486,
        "median_ms": 0.0027884999999999997,
        "max_ms": 0.02671
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.208548938,
        "median_ms": 6.698657,
        "max_ms": 35.170407
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00114109,
        "median_ms": 0.000813,
        "max_ms": 0.0897
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.15325794,
        "median_ms": 0.1353915,
        "max_ms": 1.263068
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.032676824,
        "median_ms": 0.025306500000000003,
        "max_ms": 0.504765
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.409250492,
        "median_ms": 0.3428795,
        "max_ms": 5.691276
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.590881718,
        "median_ms": 6.129504,
        "max_ms": 33.861769
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.020223288,
        "median_ms": 0.0113385,
        "max_ms": 3.289994
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.214341594,
        "median_ms": 7.626225,
        "max_ms": 41.143012
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043942146,
        "median_ms": 0.036075,
        "max_ms": 0.527807
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.920179972,
        "median_ms": 0.830457,
        "max_ms": 5.898099
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.249781408,
        "median_ms": 6.726072,
        "max_ms": 35.194995999999996
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.2407420789968455,
    "goodput_successful_per_second": 235.80778584783718,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.620924003887922,
        "p95_ms": 18.51745000021765,
        "p99_ms": 23.173609995865263,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.620924003887922,
            "p95_ms": 18.51745000021765,
            "p99_ms": 23.173609995865263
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
        "p50_ms": 126.74354299815604,
        "p95_ms": 148.09811399754835,
        "p99_ms": 340.1517829988734,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.74354299815604,
            "p95_ms": 148.09811399754835,
            "p99_ms": 340.1517829988734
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
      "largest_encoded_bytes": 27759,
      "largest_authority_bytes": 20382,
      "largest_ordinary_authority_bytes": 20334,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.084872,
    "sql_cumulative_exec_ms": 1822.1827920000003,
    "max_statement_exec_ms": 9.860875,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.942962378,
        "median_ms": 5.4640835,
        "max_ms": 36.009314
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.39688347,
        "median_ms": 0.35955000000000004,
        "max_ms": 2.482829
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.27934321,
        "median_ms": 0.2141165,
        "max_ms": 6.508238
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.992966174,
        "median_ms": 0.9002755,
        "max_ms": 6.645015
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.207109968,
        "median_ms": 0.1509865,
        "max_ms": 3.278586
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.736715384,
        "median_ms": 0.6740360000000001,
        "max_ms": 6.764246
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.309199712,
        "median_ms": 1.1551330000000002,
        "max_ms": 13.296052
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.018945388,
        "median_ms": 1.8465845,
        "max_ms": 14.286619
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000355932,
        "median_ms": 0.000296,
        "max_ms": 0.014882000000000001
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.52192935,
        "median_ms": 5.9819415,
        "max_ms": 36.591149
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.154340002,
        "median_ms": 0.1154985,
        "max_ms": 5.025363
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.121490366,
        "median_ms": 0.10235999999999999,
        "max_ms": 0.834124
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.00625826,
        "median_ms": 5.521478,
        "max_ms": 36.043042
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.23314244,
        "median_ms": 0.193326,
        "max_ms": 3.454147
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.005213044,
        "median_ms": 0.0027445,
        "max_ms": 0.546538
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.23081647,
        "median_ms": 6.6103895,
        "max_ms": 38.982898
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001026556,
        "median_ms": 0.00088,
        "max_ms": 0.029172
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.153819096,
        "median_ms": 0.13702600000000004,
        "max_ms": 1.3111240000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03120024,
        "median_ms": 0.026475,
        "max_ms": 0.174482
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.42041154000000003,
        "median_ms": 0.34160900000000005,
        "max_ms": 5.205709000000001
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.60942747,
        "median_ms": 6.0436095000000005,
        "max_ms": 36.651158
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013729062,
        "median_ms": 0.011052,
        "max_ms": 0.12301799999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.258408992,
        "median_ms": 7.5654094999999995,
        "max_ms": 48.026538
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.049759218,
        "median_ms": 0.037032,
        "max_ms": 1.3188570000000002
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.93236115,
        "median_ms": 0.8313790000000001,
        "max_ms": 12.626704
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.275858152,
        "median_ms": 6.6587825,
        "max_ms": 39.003096
      }
    },
    "profile_dropped": 0
  }
]
```
