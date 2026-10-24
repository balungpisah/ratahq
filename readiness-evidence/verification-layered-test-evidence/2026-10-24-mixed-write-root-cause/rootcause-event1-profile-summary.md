# rootcause-event1-profile

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 128.929 → 130.777 (+1.43%) | — | 291.866 → 269.864 (-7.54%) |
| mix/8 | 236.027 → 212.652 (-9.90%) | 11.386 → 12.683 (+11.40%) | 72.599 → 89.175 (+22.83%) |
| mix/32 | 241.423 → 244.323 (+1.20%) | 21.199 → 24.096 (+13.66%) | 386.111 → 336.815 (-12.77%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9906858976185762,
    "p99_ratio": {
      "write": 0.9735730982011778
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0385752733333202,
    "p99_ratio": {
      "write": 0.8796658547425226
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
    "wall_seconds": 7.662138125000638,
    "goodput_successful_per_second": 130.51187327687555,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 242.36242700135335,
        "p95_ms": 266.40029899863293,
        "p99_ms": 279.4256420020247,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 242.36242700135335,
            "p95_ms": 266.40029899863293,
            "p99_ms": 279.4256420020247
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
    "cgroup_cpu_seconds": 9.610027,
    "sql_cumulative_exec_ms": 3284.5723079999975,
    "max_statement_exec_ms": 7.986757000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.525087751,
        "median_ms": 6.297412,
        "max_ms": 25.322955
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001161909,
        "median_ms": 0.000792,
        "max_ms": 0.217825
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.144527442,
        "median_ms": 0.13449100000000003,
        "max_ms": 0.840308
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036400593,
        "median_ms": 0.0319925,
        "max_ms": 0.158498
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.34647698,
        "median_ms": 0.321702,
        "max_ms": 2.4169349999999996
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.983028716,
        "median_ms": 5.7610265,
        "max_ms": 24.944263000000003
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012151433,
        "median_ms": 0.0110975,
        "max_ms": 0.337526
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.458250254,
        "median_ms": 7.233965,
        "max_ms": 41.950926
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.04194342,
        "median_ms": 0.035848500000000005,
        "max_ms": 0.657261
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.842591977,
        "median_ms": 0.77124,
        "max_ms": 16.221739
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.573096168,
        "median_ms": 6.3487405,
        "max_ms": 25.643532
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.852603545998136,
    "goodput_successful_per_second": 127.34629911497602,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 249.47797400091076,
        "p95_ms": 278.71686299840803,
        "p99_ms": 304.3057389986643,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 249.47797400091076,
            "p95_ms": 278.71686299840803,
            "p99_ms": 304.3057389986643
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
    "cgroup_cpu_seconds": 9.845471,
    "sql_cumulative_exec_ms": 3362.5274150000005,
    "max_statement_exec_ms": 8.665728,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.709559733,
        "median_ms": 6.4544440000000005,
        "max_ms": 38.236581
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001001527,
        "median_ms": 0.0008425,
        "max_ms": 0.074129
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.143566535,
        "median_ms": 0.13282,
        "max_ms": 1.052908
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037297774,
        "median_ms": 0.032101,
        "max_ms": 0.395372
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.355470703,
        "median_ms": 0.3337415,
        "max_ms": 1.812887
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.158613111,
        "median_ms": 5.923517500000001,
        "max_ms": 37.792138
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012285904,
        "median_ms": 0.011176499999999999,
        "max_ms": 0.17660599999999999
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.656542455,
        "median_ms": 7.402267500000001,
        "max_ms": 41.800041
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043176698,
        "median_ms": 0.036133,
        "max_ms": 0.68837
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.861177803,
        "median_ms": 0.8032885000000001,
        "max_ms": 6.1248439999999995
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.751578307,
        "median_ms": 6.498628,
        "max_ms": 38.313703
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
    "wall_seconds": 7.7341750230007165,
    "goodput_successful_per_second": 129.29627232718332,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 246.07779099824256,
        "p95_ms": 259.1304259985918,
        "p99_ms": 272.0412880007643,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 246.07779099824256,
            "p95_ms": 259.1304259985918,
            "p99_ms": 272.0412880007643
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
    "cgroup_cpu_seconds": 9.796498,
    "sql_cumulative_exec_ms": 3354.1826919999994,
    "max_statement_exec_ms": 6.45014,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.602982798,
        "median_ms": 6.395671999999999,
        "max_ms": 16.86969
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000975769,
        "median_ms": 0.000794,
        "max_ms": 0.044126
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.14458817,
        "median_ms": 0.13458399999999998,
        "max_ms": 1.387793
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.039347483,
        "median_ms": 0.0330905,
        "max_ms": 0.439003
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.356891142,
        "median_ms": 0.33231449999999996,
        "max_ms": 1.918829
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.047345239,
        "median_ms": 5.8576500000000005,
        "max_ms": 15.637837000000001
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012474777,
        "median_ms": 0.011566,
        "max_ms": 0.15639199999999998
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.538995117,
        "median_ms": 7.319815999999999,
        "max_ms": 19.30696
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043061404,
        "median_ms": 0.036281,
        "max_ms": 0.438938
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.851488353,
        "median_ms": 0.8230554999999999,
        "max_ms": 3.051588
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.643830061,
        "median_ms": 6.433227499999999,
        "max_ms": 16.894929
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.560938284997974,
    "goodput_successful_per_second": 132.25871741132298,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 239.09529899901827,
        "p95_ms": 256.9667739990109,
        "p99_ms": 267.68736799931503,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 239.09529899901827,
            "p95_ms": 256.9667739990109,
            "p99_ms": 267.68736799931503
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
    "cgroup_cpu_seconds": 9.59389,
    "sql_cumulative_exec_ms": 3291.438126999998,
    "max_statement_exec_ms": 8.264759999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.448679694,
        "median_ms": 6.2525305,
        "max_ms": 18.381727
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000924269,
        "median_ms": 0.0007765000000000001,
        "max_ms": 0.037073
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.143230071,
        "median_ms": 0.1341175,
        "max_ms": 0.657547
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037460201,
        "median_ms": 0.0317235,
        "max_ms": 0.333409
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.345305068,
        "median_ms": 0.32055700000000004,
        "max_ms": 2.179585
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.907365837,
        "median_ms": 5.7205785,
        "max_ms": 17.832214999999998
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013076503,
        "median_ms": 0.0115215,
        "max_ms": 0.186089
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.362935622,
        "median_ms": 7.1384885,
        "max_ms": 21.291615999999998
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043483891,
        "median_ms": 0.035674,
        "max_ms": 1.637234
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.827308781,
        "median_ms": 0.7768250000000001,
        "max_ms": 4.020181
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.491477987,
        "median_ms": 6.301795500000001,
        "max_ms": 18.412674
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
    "goodput_ratio": 0.997301130063073,
    "p99_ratio": {
      "read": 1.189170421892799,
      "write": 0.9642388772681615
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.8056258611705952,
    "p99_ratio": {
      "read": 1.0458872143280071,
      "write": 1.533094762395869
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
    "wall_seconds": 4.2590154690005875,
    "goodput_successful_per_second": 234.79604788443234,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.427405001886655,
        "p95_ms": 9.356233000289649,
        "p99_ms": 10.821142001077533,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.427405001886655,
            "p95_ms": 9.356233000289649,
            "p99_ms": 10.821142001077533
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
        "p50_ms": 30.640995002613636,
        "p95_ms": 59.938049998891074,
        "p99_ms": 77.79263600241393,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.640995002613636,
            "p95_ms": 59.938049998891074,
            "p99_ms": 77.79263600241393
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
    "cgroup_cpu_seconds": 6.390268,
    "sql_cumulative_exec_ms": 2039.1621390000003,
    "max_statement_exec_ms": 9.588199000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.268574106,
        "median_ms": 6.474329,
        "max_ms": 33.484856
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001007304,
        "median_ms": 0.0008320000000000001,
        "max_ms": 0.060725
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.159197786,
        "median_ms": 0.13389299999999998,
        "max_ms": 2.729871
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040046194,
        "median_ms": 0.032964,
        "max_ms": 0.5048630000000001
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.42455073,
        "median_ms": 0.3432425,
        "max_ms": 4.366316
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.628505832,
        "median_ms": 5.919862,
        "max_ms": 30.315174
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013861616,
        "median_ms": 0.010850499999999999,
        "max_ms": 0.349213
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.306415632,
        "median_ms": 7.3523095000000005,
        "max_ms": 38.922847
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04250805,
        "median_ms": 0.035142999999999994,
        "max_ms": 0.434796
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.951142898,
        "median_ms": 0.8070189999999999,
        "max_ms": 6.893658
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.312214892,
        "median_ms": 6.504756,
        "max_ms": 33.520776000000005
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.214814456998283,
    "goodput_successful_per_second": 237.25836812094983,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.139430002804147,
        "p95_ms": 9.86647499667015,
        "p99_ms": 11.950038999202661,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.139430002804147,
            "p95_ms": 9.86647499667015,
            "p99_ms": 11.950038999202661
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
        "p50_ms": 30.418182999710552,
        "p95_ms": 61.871121997683076,
        "p99_ms": 67.40524300039397,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.418182999710552,
            "p95_ms": 61.871121997683076,
            "p99_ms": 67.40524300039397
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
    "cgroup_cpu_seconds": 6.426509,
    "sql_cumulative_exec_ms": 2032.9476940000004,
    "max_statement_exec_ms": 9.313204,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.238239842,
        "median_ms": 6.505412999999999,
        "max_ms": 27.656618
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000993736,
        "median_ms": 0.000742,
        "max_ms": 0.048684
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.157929232,
        "median_ms": 0.13836749999999998,
        "max_ms": 2.4692149999999997
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.039279352,
        "median_ms": 0.032673,
        "max_ms": 0.214841
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.424794532,
        "median_ms": 0.339456,
        "max_ms": 5.334938
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.596949232,
        "median_ms": 5.929575,
        "max_ms": 26.313867000000002
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.016608384,
        "median_ms": 0.010992,
        "max_ms": 1.389064
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.238816456,
        "median_ms": 7.3993660000000006,
        "max_ms": 30.334767
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042131856,
        "median_ms": 0.0351895,
        "max_ms": 0.436406
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.915440978,
        "median_ms": 0.8092435,
        "max_ms": 5.265364
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.280600134,
        "median_ms": 6.5479485,
        "max_ms": 27.686519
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
    "wall_seconds": 4.270541104000586,
    "goodput_successful_per_second": 234.16236388948778,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.367581001541112,
        "p95_ms": 9.998403998906724,
        "p99_ms": 12.868181998783257,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.367581001541112,
            "p95_ms": 9.998403998906724,
            "p99_ms": 12.868181998783257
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
        "p50_ms": 30.55665899955784,
        "p95_ms": 60.4448650010454,
        "p99_ms": 75.01068399869837,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.55665899955784,
            "p95_ms": 60.4448650010454,
            "p99_ms": 75.01068399869837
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
    "cgroup_cpu_seconds": 6.495719,
    "sql_cumulative_exec_ms": 2072.7658660000006,
    "max_statement_exec_ms": 9.680308,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.249182732,
        "median_ms": 6.425107,
        "max_ms": 29.647403999999998
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.0010657,
        "median_ms": 0.000763,
        "max_ms": 0.061645
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14992974,
        "median_ms": 0.134842,
        "max_ms": 0.7447779999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.039263954,
        "median_ms": 0.033172,
        "max_ms": 0.278711
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.407932014,
        "median_ms": 0.328145,
        "max_ms": 4.346462
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.635675916,
        "median_ms": 5.8704054999999995,
        "max_ms": 28.028668
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013989002,
        "median_ms": 0.011112499999999999,
        "max_ms": 0.47858999999999996
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.25848197,
        "median_ms": 7.3783565,
        "max_ms": 33.390044
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.048762938,
        "median_ms": 0.035261,
        "max_ms": 2.0040359999999997
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.917336484,
        "median_ms": 0.8337125000000001,
        "max_ms": 6.110777000000001
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.291779976,
        "median_ms": 6.4638325,
        "max_ms": 29.754658
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.2317268600018,
    "goodput_successful_per_second": 191.1414771373703,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.609529002162162,
        "p95_ms": 10.575861000688747,
        "p99_ms": 12.498392999987118,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.609529002162162,
            "p95_ms": 10.575861000688747,
            "p99_ms": 12.498392999987118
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
        "p50_ms": 32.443717998830834,
        "p95_ms": 71.83581999925082,
        "p99_ms": 103.33862500192481,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.443717998830834,
            "p95_ms": 71.83581999925082,
            "p99_ms": 103.33862500192481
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
    "cgroup_cpu_seconds": 7.962345,
    "sql_cumulative_exec_ms": 2432.6158519999994,
    "max_statement_exec_ms": 22.459481999999998,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 8.976428678,
        "median_ms": 6.9255295,
        "max_ms": 167.265937
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000962568,
        "median_ms": 0.0008005,
        "max_ms": 0.032207
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.173593632,
        "median_ms": 0.13919700000000002,
        "max_ms": 1.387257
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.049771904,
        "median_ms": 0.034001500000000004,
        "max_ms": 1.245855
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.47021746600000003,
        "median_ms": 0.3546355,
        "max_ms": 3.5349679999999997
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 8.242056564,
        "median_ms": 6.318275999999999,
        "max_ms": 166.05503
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.030720584,
        "median_ms": 0.011261,
        "max_ms": 1.022845
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 10.231760842,
        "median_ms": 7.883129,
        "max_ms": 170.228983
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.063923596,
        "median_ms": 0.0374575,
        "max_ms": 1.135497
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.1289595,
        "median_ms": 0.8798815,
        "max_ms": 22.150682
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 9.038096692,
        "median_ms": 6.9664649999999995,
        "max_ms": 167.423441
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
    "goodput_ratio": 0.9834110189169079,
    "p99_ratio": {
      "read": 1.1309146407049073,
      "write": 0.8595908280104311
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0416624468929658,
    "p99_ratio": {
      "read": 1.142174660911637,
      "write": 0.8843693795286275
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
    "wall_seconds": 4.0690888190001715,
    "goodput_successful_per_second": 245.75526474885675,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.3487639973755,
        "p95_ms": 18.3047649989021,
        "p99_ms": 20.944869000231847,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.3487639973755,
            "p95_ms": 18.3047649989021,
            "p99_ms": 20.944869000231847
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
        "p50_ms": 119.43531699944288,
        "p95_ms": 172.35473500113585,
        "p99_ms": 375.2987019979628,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.43531699944288,
            "p95_ms": 172.35473500113585,
            "p99_ms": 375.2987019979628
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
    "cgroup_cpu_seconds": 6.010244,
    "sql_cumulative_exec_ms": 1755.4065879999987,
    "max_statement_exec_ms": 12.657856,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.942344638,
        "median_ms": 6.368773,
        "max_ms": 53.652035
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00099705,
        "median_ms": 0.000828,
        "max_ms": 0.059446
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.148339642,
        "median_ms": 0.136361,
        "max_ms": 1.1660819999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.037183066,
        "median_ms": 0.0320285,
        "max_ms": 0.13942300000000002
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.40086376,
        "median_ms": 0.34292900000000004,
        "max_ms": 4.983492
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.341009772,
        "median_ms": 5.823709,
        "max_ms": 51.589371
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012502064,
        "median_ms": 0.010819,
        "max_ms": 0.16054000000000002
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.949144478,
        "median_ms": 7.270954,
        "max_ms": 68.42834500000001
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041578883999999997,
        "median_ms": 0.03450299999999999,
        "max_ms": 0.48291399999999995
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.917482322,
        "median_ms": 0.7913455,
        "max_ms": 14.719262
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.989451902,
        "median_ms": 6.4097825,
        "max_ms": 53.678054
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.217807172000903,
    "goodput_successful_per_second": 237.0900231376879,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.31729299959261,
        "p95_ms": 18.33235699814395,
        "p99_ms": 21.45404800103279,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.31729299959261,
            "p95_ms": 18.33235699814395,
            "p99_ms": 21.45404800103279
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
        "p50_ms": 124.86367199744564,
        "p95_ms": 152.17311100059305,
        "p99_ms": 396.92300200113095,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 124.86367199744564,
            "p95_ms": 152.17311100059305,
            "p99_ms": 396.92300200113095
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
    "cgroup_cpu_seconds": 6.246886,
    "sql_cumulative_exec_ms": 1842.2272619999997,
    "max_statement_exec_ms": 12.705727999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.214260506,
        "median_ms": 6.538968000000001,
        "max_ms": 54.923326
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000766214,
        "median_ms": 0.0007509999999999999,
        "max_ms": 0.001832
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.151834476,
        "median_ms": 0.138682,
        "max_ms": 0.6634469999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.0488896,
        "median_ms": 0.033253500000000005,
        "max_ms": 2.110671
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.430150942,
        "median_ms": 0.3401555,
        "max_ms": 15.933497000000001
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.569021924,
        "median_ms": 5.9907070000000004,
        "max_ms": 43.855739
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01221637,
        "median_ms": 0.0112855,
        "max_ms": 0.078491
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.214304138,
        "median_ms": 7.4424255,
        "max_ms": 65.91295099999999
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04537317,
        "median_ms": 0.0365655,
        "max_ms": 0.671266
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.905329392,
        "median_ms": 0.8147545,
        "max_ms": 10.925059000000001
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.263016418,
        "median_ms": 6.587438000000001,
        "max_ms": 54.948834000000005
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
    "wall_seconds": 4.137729535999824,
    "goodput_successful_per_second": 241.67843531086766,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.56594900021446,
        "p95_ms": 18.757756999548292,
        "p99_ms": 23.686859000008553,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.56594900021446,
            "p95_ms": 18.757756999548292,
            "p99_ms": 23.686859000008553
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
        "p50_ms": 123.46353899920359,
        "p95_ms": 148.2069820012839,
        "p99_ms": 322.60332200166886,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 123.46353899920359,
            "p95_ms": 148.2069820012839,
            "p99_ms": 322.60332200166886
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
    "cgroup_cpu_seconds": 6.161048,
    "sql_cumulative_exec_ms": 1913.4089600000002,
    "max_statement_exec_ms": 15.421612,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.033081524,
        "median_ms": 6.5417585,
        "max_ms": 35.306544
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00099368,
        "median_ms": 0.0007574999999999999,
        "max_ms": 0.06986
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146956416,
        "median_ms": 0.1353785,
        "max_ms": 0.723529
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040378728,
        "median_ms": 0.033268,
        "max_ms": 0.5742609999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.373608346,
        "median_ms": 0.32988549999999994,
        "max_ms": 2.735989
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.456481234,
        "median_ms": 5.994483000000001,
        "max_ms": 32.829173000000004
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013367814,
        "median_ms": 0.0110975,
        "max_ms": 0.222191
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.061973874,
        "median_ms": 7.4615235,
        "max_ms": 46.983388
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043359136,
        "median_ms": 0.036861,
        "max_ms": 0.5614520000000001
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.942032898,
        "median_ms": 0.8152505000000001,
        "max_ms": 11.592602000000001
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.075990566,
        "median_ms": 6.5757355,
        "max_ms": 35.32862
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.049111288000859,
    "goodput_successful_per_second": 246.96777363551385,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.359962001733948,
        "p95_ms": 19.206527998903766,
        "p99_ms": 24.504270000761608,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.359962001733948,
            "p95_ms": 19.206527998903766,
            "p99_ms": 24.504270000761608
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
        "p50_ms": 119.94535499979975,
        "p95_ms": 136.05561100121122,
        "p99_ms": 351.0265490003803,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.94535499979975,
            "p95_ms": 136.05561100121122,
            "p99_ms": 351.0265490003803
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
    "cgroup_cpu_seconds": 6.068363,
    "sql_cumulative_exec_ms": 1872.1973670000011,
    "max_statement_exec_ms": 10.492523,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.8889885,
        "median_ms": 6.2101705,
        "max_ms": 39.199446
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001268808,
        "median_ms": 0.000812,
        "max_ms": 0.146751
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.1499808,
        "median_ms": 0.135363,
        "max_ms": 1.732179
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.042295316,
        "median_ms": 0.0330555,
        "max_ms": 1.303738
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.359622166,
        "median_ms": 0.3164895,
        "max_ms": 2.787543
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.320070252,
        "median_ms": 5.6683665,
        "max_ms": 37.058264
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.0142367,
        "median_ms": 0.011141,
        "max_ms": 0.300387
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.883502986,
        "median_ms": 7.1444025,
        "max_ms": 52.790703
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.045016706,
        "median_ms": 0.035874500000000004,
        "max_ms": 2.608212
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.903966546,
        "median_ms": 0.7824985,
        "max_ms": 13.509957
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.933927534,
        "median_ms": 6.245921000000001,
        "max_ms": 39.237684
      }
    },
    "profile_dropped": 0
  }
]
```
