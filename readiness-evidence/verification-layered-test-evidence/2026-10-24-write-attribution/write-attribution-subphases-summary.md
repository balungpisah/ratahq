# write-attribution-subphases

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 115.541 → 112.624 (-2.52%) | — | 348.480 → 368.917 (+5.86%) |
| mix/32 | 154.338 → 225.559 (+46.15%) | 473.894 → 26.462 (-94.42%) | 264.284 → 359.773 (+36.13%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9360110140969303,
    "p99_ratio": {
      "write": 1.0604284679369322
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9033289315894882,
    "p99_ratio": {
      "write": 1.0251124069468995
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0439284137795533,
    "p99_ratio": {
      "write": 1.0938890332229543
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9935977553348483,
    "p99_ratio": {
      "write": 0.8739082178241165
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
    "wall_seconds": 18.526344768000854,
    "goodput_successful_per_second": 107.95437659426742,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 291.87034300048253,
        "p95_ms": 340.17729699917254,
        "p99_ms": 368.02637499931734,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 291.87034300048253,
            "p95_ms": 340.17729699917254,
            "p99_ms": 368.02637499931734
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
    "cgroup_cpu_seconds": 22.134077,
    "sql_cumulative_exec_ms": 10390.424183999998,
    "max_statement_exec_ms": 11.1255,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.1166279705,
        "median_ms": 8.009982999999998,
        "max_ms": 28.490308
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0009733785,
        "median_ms": 0.000683,
        "max_ms": 0.26616999999999996
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.141456307,
        "median_ms": 0.13185400000000003,
        "max_ms": 0.796358
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.036349233,
        "median_ms": 0.0319355,
        "max_ms": 0.416607
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.6793847615,
        "median_ms": 0.6690575,
        "max_ms": 3.087078
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.245562445,
        "median_ms": 7.1115305,
        "max_ms": 27.819123
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0113663415,
        "median_ms": 0.0103085,
        "max_ms": 0.155333
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.1424427175,
        "median_ms": 9.004003999999998,
        "max_ms": 29.758894
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0455967475,
        "median_ms": 0.037078,
        "max_ms": 0.794087
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.939115113,
        "median_ms": 0.8603265,
        "max_ms": 7.143797
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.1571401135,
        "median_ms": 8.046175,
        "max_ms": 28.521658
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.590861352997308,
    "goodput_successful_per_second": 113.69539898392865,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 270.33731599658495,
        "p95_ms": 338.67000800091773,
        "p99_ms": 357.128013001784,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 270.33731599658495,
            "p95_ms": 338.67000800091773,
            "p99_ms": 357.128013001784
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
    "cgroup_cpu_seconds": 21.436964,
    "sql_cumulative_exec_ms": 9257.482752000009,
    "max_statement_exec_ms": 11.635549000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.629270491,
        "median_ms": 7.31602,
        "max_ms": 29.465874
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0008906045,
        "median_ms": 0.000718,
        "max_ms": 0.085729
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.141138375,
        "median_ms": 0.1314465,
        "max_ms": 1.251809
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.03845676,
        "median_ms": 0.0318675,
        "max_ms": 3.282129
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.5498197255,
        "median_ms": 0.5200404999999999,
        "max_ms": 4.138106
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.885872142,
        "median_ms": 6.6091795,
        "max_ms": 28.871865
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.011078374,
        "median_ms": 0.010424,
        "max_ms": 0.092562
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.6717771955,
        "median_ms": 8.346746,
        "max_ms": 30.541927
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.043875323,
        "median_ms": 0.037042500000000006,
        "max_ms": 0.457822
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.95466602,
        "median_ms": 0.8860029999999999,
        "max_ms": 8.008105
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.6726535885,
        "median_ms": 7.35764,
        "max_ms": 29.500426
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.037693300000683,
    "goodput_successful_per_second": 117.38678263447316,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 263.24503700016066,
        "p95_ms": 323.9249819998804,
        "p99_ms": 339.83177700065426,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 263.24503700016066,
            "p95_ms": 323.9249819998804,
            "p99_ms": 339.83177700065426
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
    "cgroup_cpu_seconds": 21.171865,
    "sql_cumulative_exec_ms": 8500.606777000003,
    "max_statement_exec_ms": 11.857159000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.394913392,
        "median_ms": 7.115375,
        "max_ms": 30.158241
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000862563,
        "median_ms": 0.0007245,
        "max_ms": 0.15243900000000002
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.142821201,
        "median_ms": 0.13379049999999998,
        "max_ms": 0.958856
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.038000716,
        "median_ms": 0.0318865,
        "max_ms": 1.19431
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.5045821025,
        "median_ms": 0.44857800000000003,
        "max_ms": 4.204821
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.696161804,
        "median_ms": 6.4546149999999995,
        "max_ms": 29.361634000000002
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0109803035,
        "median_ms": 0.01043,
        "max_ms": 0.07373900000000001
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.3959035985,
        "median_ms": 8.084921000000001,
        "max_ms": 30.873972
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.045027294,
        "median_ms": 0.037493,
        "max_ms": 0.906658
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.910354505,
        "median_ms": 0.8577239999999999,
        "max_ms": 7.6409959999999995
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.4399236915,
        "median_ms": 7.156993,
        "max_ms": 30.216466
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.528308469001786,
    "goodput_successful_per_second": 128.79702924452317,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 242.07271900013438,
        "p95_ms": 302.04186999981175,
        "p99_ms": 336.4304339993396,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 242.07271900013438,
            "p95_ms": 302.04186999981175,
            "p99_ms": 336.4304339993396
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
    "cgroup_cpu_seconds": 19.272777,
    "sql_cumulative_exec_ms": 6900.720262,
    "max_statement_exec_ms": 15.473427999999998,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.725546194,
        "median_ms": 6.3540635000000005,
        "max_ms": 34.240814
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.00075948,
        "median_ms": 0.0006770000000000001,
        "max_ms": 0.047714
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1482727285,
        "median_ms": 0.13618049999999998,
        "max_ms": 1.524025
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0384641945,
        "median_ms": 0.032164,
        "max_ms": 0.755459
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.4092377885,
        "median_ms": 0.35497599999999996,
        "max_ms": 10.231055
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.11499545,
        "median_ms": 5.771637,
        "max_ms": 33.656483
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.011470574,
        "median_ms": 0.010381,
        "max_ms": 0.5957650000000001
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.645315295,
        "median_ms": 7.240184,
        "max_ms": 35.035215
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.046535069,
        "median_ms": 0.037752499999999994,
        "max_ms": 0.5055940000000001
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.829667156,
        "median_ms": 0.755319,
        "max_ms": 7.8985579999999995
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.768473603,
        "median_ms": 6.396453,
        "max_ms": 34.32982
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
    "wall_seconds": 19.792870477998804,
    "goodput_successful_per_second": 101.04648551220217,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 316.57077799900435,
        "p95_ms": 368.41115999777685,
        "p99_ms": 390.265645000909,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 316.57077799900435,
            "p95_ms": 368.41115999777685,
            "p99_ms": 390.265645000909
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
    "cgroup_cpu_seconds": 23.753165,
    "sql_cumulative_exec_ms": 11827.987721999996,
    "max_statement_exec_ms": 6.240778,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.457640392,
        "median_ms": 8.440164,
        "max_ms": 20.701477
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.0008552515,
        "median_ms": 0.000778,
        "max_ms": 0.053437
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1361029565,
        "median_ms": 0.1274815,
        "max_ms": 1.036203
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.0351311385,
        "median_ms": 0.031334999999999995,
        "max_ms": 0.336937
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.6388352745,
        "median_ms": 0.628609,
        "max_ms": 4.766066
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.6330817185,
        "median_ms": 7.590638,
        "max_ms": 19.649052
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.0123317305,
        "median_ms": 0.01133,
        "max_ms": 0.137016
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.776310235,
        "median_ms": 9.779508,
        "max_ms": 22.811969
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0453871265,
        "median_ms": 0.0377925,
        "max_ms": 0.537292
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.2298556505,
        "median_ms": 1.211831,
        "max_ms": 4.3565760000000004
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.500411381,
        "median_ms": 8.479522,
        "max_ms": 20.733059
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 19.47337313999742,
    "goodput_successful_per_second": 102.70434329079286,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 309.76915000064764,
        "p95_ms": 362.2982699998829,
        "p99_ms": 366.0963569964224,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 309.76915000064764,
            "p95_ms": 362.2982699998829,
            "p99_ms": 366.0963569964224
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
    "cgroup_cpu_seconds": 23.585758,
    "sql_cumulative_exec_ms": 11654.997753999993,
    "max_statement_exec_ms": 6.321415,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 8.3061177195,
        "median_ms": 8.271758499999999,
        "max_ms": 14.954452999999999
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000799905,
        "median_ms": 0.0007379999999999999,
        "max_ms": 0.07663700000000001
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.134529663,
        "median_ms": 0.125967,
        "max_ms": 0.716012
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.035384654,
        "median_ms": 0.031271,
        "max_ms": 0.27228
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.6350195145,
        "median_ms": 0.627324,
        "max_ms": 2.8981380000000003
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 7.4867961315,
        "median_ms": 7.4402115,
        "max_ms": 14.017363999999999
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012378825,
        "median_ms": 0.011386,
        "max_ms": 0.120379
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 9.6139996325,
        "median_ms": 9.5915305,
        "max_ms": 17.11485
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0450650495,
        "median_ms": 0.0381135,
        "max_ms": 0.651722
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 1.2202063095,
        "median_ms": 1.209522,
        "max_ms": 3.719141
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 8.3481274395,
        "median_ms": 8.3111945,
        "max_ms": 15.232423
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.320748698002717,
    "goodput_successful_per_second": 122.54339779429077,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 249.5223919977434,
        "p95_ms": 330.31999000013457,
        "p99_ms": 371.73825400168425,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 249.5223919977434,
            "p95_ms": 330.31999000013457,
            "p99_ms": 371.73825400168425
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
    "cgroup_cpu_seconds": 20.161642,
    "sql_cumulative_exec_ms": 7863.187140000014,
    "max_statement_exec_ms": 36.298938,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 7.055208335,
        "median_ms": 6.8006025,
        "max_ms": 51.876002
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000938735,
        "median_ms": 0.000836,
        "max_ms": 0.031964
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1446873625,
        "median_ms": 0.1335495,
        "max_ms": 2.132562
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.036883457,
        "median_ms": 0.032075,
        "max_ms": 0.187318
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.4105780175,
        "median_ms": 0.36391049999999997,
        "max_ms": 5.168004000000001
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.4478452565,
        "median_ms": 6.223077,
        "max_ms": 50.136746
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012841579,
        "median_ms": 0.011525,
        "max_ms": 1.046036
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 8.040936711,
        "median_ms": 7.762188,
        "max_ms": 53.351757
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.046820834,
        "median_ms": 0.038432999999999995,
        "max_ms": 0.685316
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.89652804,
        "median_ms": 0.8499265,
        "max_ms": 10.255415000000001
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 7.0969679385,
        "median_ms": 6.8442704999999995,
        "max_ms": 52.171175
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.628365085998666,
    "goodput_successful_per_second": 127.97243915115503,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 247.62707599802525,
        "p95_ms": 268.7787120012217,
        "p99_ms": 294.0093209981569,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 247.62707599802525,
            "p95_ms": 268.7787120012217,
            "p99_ms": 294.0093209981569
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
    "cgroup_cpu_seconds": 19.171465,
    "sql_cumulative_exec_ms": 7158.722628,
    "max_statement_exec_ms": 7.284536999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 2000,
        "mean_ms": 6.765601206,
        "median_ms": 6.601189,
        "max_ms": 17.117261000000003
      },
      "persist-command:capacity": {
        "count": 2000,
        "mean_ms": 0.000947227,
        "median_ms": 0.000786,
        "max_ms": 0.089359
      },
      "persist-command:stage": {
        "count": 2000,
        "mean_ms": 0.1420685655,
        "median_ms": 0.13333899999999999,
        "max_ms": 0.659068
      },
      "persist-command:serialize-preflight": {
        "count": 2000,
        "mean_ms": 0.036384301,
        "median_ms": 0.0320565,
        "max_ms": 0.34272699999999995
      },
      "persist-command:history-probe": {
        "count": 2000,
        "mean_ms": 0.361354695,
        "median_ms": 0.33091000000000004,
        "max_ms": 2.931427
      },
      "persist-command:store-commit": {
        "count": 2000,
        "mean_ms": 6.210798552,
        "median_ms": 6.054207,
        "max_ms": 16.663973
      },
      "persist-command:finish": {
        "count": 2000,
        "mean_ms": 0.012752779,
        "median_ms": 0.011617,
        "max_ms": 0.534768
      },
      "typed-claim:total": {
        "count": 2000,
        "mean_ms": 7.6939577965,
        "median_ms": 7.5238135,
        "max_ms": 18.250231
      },
      "typed-claim:prepare": {
        "count": 2000,
        "mean_ms": 0.0454944005,
        "median_ms": 0.037528000000000006,
        "max_ms": 0.724074
      },
      "typed-claim:pre-read": {
        "count": 2000,
        "mean_ms": 0.8379580845,
        "median_ms": 0.8057065,
        "max_ms": 4.966758
      },
      "typed-claim:finish": {
        "count": 2000,
        "mean_ms": 6.8099365695,
        "median_ms": 6.6455400000000004,
        "max_ms": 17.158247000000003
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
    "goodput_ratio": 1.9014403102933115,
    "p99_ratio": {
      "read": 0.04910494546697201,
      "write": 1.2700859120908974
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.4787930169674073,
    "p99_ratio": {
      "read": 0.051920700219206216,
      "write": 1.2263752511343091
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.4460210803431155,
    "p99_ratio": {
      "read": 0.06067308166983997,
      "write": 1.5813151727728467
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3650910592185759,
    "p99_ratio": {
      "read": 0.06388346063471496,
      "write": 1.3952368839096356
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
    "wall_seconds": 17.911662022997916,
    "goodput_successful_per_second": 111.65909659483712,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 346.3331050006673,
        "p95_ms": 505.3516200023296,
        "p99_ms": 543.8967449990741,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 346.3331050006673,
            "p95_ms": 505.3516200023296,
            "p99_ms": 543.8967449990741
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
        "p50_ms": 189.6080910009914,
        "p95_ms": 271.273922000546,
        "p99_ms": 285.52174899959937,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 189.6080910009914,
            "p95_ms": 271.273922000546,
            "p99_ms": 285.52174899959937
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
    "cpu_throttled_ms": 4856.605,
    "cgroup_cpu_seconds": 51.631751,
    "sql_cumulative_exec_ms": 95188.35992600003,
    "max_statement_exec_ms": 546.953339,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 9.891715351,
        "median_ms": 8.1282845,
        "max_ms": 44.497161
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000802311,
        "median_ms": 0.0007385,
        "max_ms": 0.057743
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.157306743,
        "median_ms": 0.1383145,
        "max_ms": 4.337721
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.03966457,
        "median_ms": 0.033025000000000006,
        "max_ms": 0.347972
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.878549274,
        "median_ms": 0.5099595,
        "max_ms": 19.058941
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 8.801204913,
        "median_ms": 7.278276,
        "max_ms": 43.316764
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012680701,
        "median_ms": 0.0109795,
        "max_ms": 0.162581
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 11.959791899,
        "median_ms": 9.6043635,
        "max_ms": 64.65524
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041378919,
        "median_ms": 0.0330965,
        "max_ms": 0.765717
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.96884092,
        "median_ms": 1.1277955,
        "max_ms": 36.441126
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 9.94890782,
        "median_ms": 8.169563499999999,
        "max_ms": 44.535861000000004
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 13.753186040998116,
    "goodput_successful_per_second": 145.4208496880664,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 77.94840999849839,
        "p95_ms": 486.13765299887746,
        "p99_ms": 504.90549800088047,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 77.94840999849839,
            "p95_ms": 486.13765299887746,
            "p99_ms": 504.90549800088047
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
        "p50_ms": 181.06782199902227,
        "p95_ms": 269.90581800055224,
        "p99_ms": 291.0275379981613,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 181.06782199902227,
            "p95_ms": 269.90581800055224,
            "p99_ms": 291.0275379981613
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
    "cpu_throttled_ms": 1013.13,
    "cgroup_cpu_seconds": 35.375795,
    "sql_cumulative_exec_ms": 32575.232536999938,
    "max_statement_exec_ms": 146.6868,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 9.590355839,
        "median_ms": 7.808873,
        "max_ms": 46.908394
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00075378,
        "median_ms": 0.0007225,
        "max_ms": 0.02152
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.155371764,
        "median_ms": 0.13713399999999998,
        "max_ms": 4.6186430000000005
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.040343797,
        "median_ms": 0.033143000000000006,
        "max_ms": 0.497433
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.907821513,
        "median_ms": 0.510652,
        "max_ms": 12.074707
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 8.472235385,
        "median_ms": 6.9905185,
        "max_ms": 45.431005000000006
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012423688,
        "median_ms": 0.010700999999999999,
        "max_ms": 0.119003
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 11.54176744,
        "median_ms": 9.1301795,
        "max_ms": 52.298339
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.047964334,
        "median_ms": 0.033539,
        "max_ms": 4.5524759999999995
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.856445768,
        "median_ms": 1.065741,
        "max_ms": 32.212259
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 9.636742468,
        "median_ms": 7.864622999999999,
        "max_ms": 46.941807000000004
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.250759685000958,
    "goodput_successful_per_second": 163.25518183567598,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 141.29309100098908,
        "p95_ms": 420.77394599982654,
        "p99_ms": 442.88159200004884,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 141.29309100098908,
            "p95_ms": 420.77394599982654,
            "p99_ms": 442.88159200004884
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
        "p50_ms": 161.99291800148785,
        "p95_ms": 219.62016500037862,
        "p99_ms": 239.21486400286085,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 161.99291800148785,
            "p95_ms": 219.62016500037862,
            "p99_ms": 239.21486400286085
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
    "cpu_throttled_ms": 747.229,
    "cgroup_cpu_seconds": 27.213914,
    "sql_cumulative_exec_ms": 21624.890936999996,
    "max_statement_exec_ms": 93.231198,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 8.495778888,
        "median_ms": 7.2068639999999995,
        "max_ms": 32.762296000000006
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000741305,
        "median_ms": 0.0007255,
        "max_ms": 0.01131
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.154685554,
        "median_ms": 0.137615,
        "max_ms": 3.793258
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.042298252,
        "median_ms": 0.032828500000000004,
        "max_ms": 3.784483
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.756452638,
        "median_ms": 0.4625265,
        "max_ms": 11.038681
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.5278845,
        "median_ms": 6.4919695,
        "max_ms": 27.556675
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012265958,
        "median_ms": 0.010780000000000001,
        "max_ms": 0.104485
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 10.072606896,
        "median_ms": 8.206464500000001,
        "max_ms": 46.674465
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046968439,
        "median_ms": 0.033132499999999995,
        "max_ms": 4.50373
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.481198685,
        "median_ms": 0.877782,
        "max_ms": 25.181283
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 8.543813365,
        "median_ms": 7.255514999999999,
        "max_ms": 32.795164
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 11.54584066100142,
    "goodput_successful_per_second": 173.22255336117996,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 189.43837299957522,
        "p95_ms": 364.2836660001194,
        "p99_ms": 389.48610099760117,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 189.43837299957522,
            "p95_ms": 364.2836660001194,
            "p99_ms": 389.48610099760117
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
        "p50_ms": 156.5991750030662,
        "p95_ms": 202.12455399814644,
        "p99_ms": 243.04652199862176,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 156.5991750030662,
            "p95_ms": 202.12455399814644,
            "p99_ms": 243.04652199862176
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
    "cpu_throttled_ms": 755.368,
    "cgroup_cpu_seconds": 22.428099,
    "sql_cumulative_exec_ms": 16179.313306999993,
    "max_statement_exec_ms": 55.473185,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.913575533,
        "median_ms": 6.897049000000001,
        "max_ms": 34.227861999999995
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000806205,
        "median_ms": 0.000722,
        "max_ms": 0.029895
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.154770102,
        "median_ms": 0.1352775,
        "max_ms": 2.7014460000000002
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.042246048,
        "median_ms": 0.0325075,
        "max_ms": 3.8019719999999997
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.62846216,
        "median_ms": 0.382618,
        "max_ms": 9.898553
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.073276288,
        "median_ms": 6.2432335,
        "max_ms": 29.064501999999997
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012392084,
        "median_ms": 0.010572999999999999,
        "max_ms": 0.26788799999999996
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.441200189,
        "median_ms": 7.837439,
        "max_ms": 37.84338
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.058494738,
        "median_ms": 0.0323255,
        "max_ms": 4.1237699999999995
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.427245333,
        "median_ms": 0.82587,
        "max_ms": 26.07657
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.95486873,
        "median_ms": 6.940897,
        "max_ms": 34.259302999999996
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
    "wall_seconds": 9.420049594002194,
    "goodput_successful_per_second": 212.31310727635795,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.665238999441499,
        "p95_ms": 22.549040000740206,
        "p99_ms": 26.708020002843114,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.665238999441499,
            "p95_ms": 22.549040000740206,
            "p99_ms": 26.708020002843114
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
        "p50_ms": 141.15512200078228,
        "p95_ms": 167.45919499953743,
        "p99_ms": 362.6371509999444,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 141.15512200078228,
            "p95_ms": 167.45919499953743,
            "p99_ms": 362.6371509999444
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
    "cgroup_cpu_seconds": 13.793052,
    "sql_cumulative_exec_ms": 5318.764770000003,
    "max_statement_exec_ms": 10.063044999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 8.072658262,
        "median_ms": 7.553812000000001,
        "max_ms": 38.010999
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000816943,
        "median_ms": 0.0008110000000000001,
        "max_ms": 0.022674999999999997
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139708006,
        "median_ms": 0.1299885,
        "max_ms": 0.6293479999999999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036743486,
        "median_ms": 0.0322975,
        "max_ms": 0.258668
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.580086112,
        "median_ms": 0.5063945000000001,
        "max_ms": 7.537274
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.301008282,
        "median_ms": 6.863692,
        "max_ms": 36.234905999999995
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013063782,
        "median_ms": 0.010943999999999999,
        "max_ms": 0.343506
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.296935397,
        "median_ms": 8.704335,
        "max_ms": 38.929134999999995
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.043740799,
        "median_ms": 0.036776500000000004,
        "max_ms": 0.569299
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.137886729,
        "median_ms": 1.032015,
        "max_ms": 9.675303999999999
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 8.114563085,
        "median_ms": 7.599105,
        "max_ms": 38.038711000000006
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 9.300277918002394,
    "goodput_successful_per_second": 215.04733704017954,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.17050999973435,
        "p95_ms": 22.967380999034503,
        "p99_ms": 26.21504700073274,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.17050999973435,
            "p95_ms": 22.967380999034503,
            "p99_ms": 26.21504700073274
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
        "p50_ms": 139.93410900002345,
        "p95_ms": 175.58770500181708,
        "p99_ms": 356.90896999949473,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 139.93410900002345,
            "p95_ms": 175.58770500181708,
            "p99_ms": 356.90896999949473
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
    "cgroup_cpu_seconds": 13.24461,
    "sql_cumulative_exec_ms": 5288.900901999999,
    "max_statement_exec_ms": 10.869398,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.9529847,
        "median_ms": 7.425852000000001,
        "max_ms": 34.156299000000004
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000861751,
        "median_ms": 0.000751,
        "max_ms": 0.04396
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.142041234,
        "median_ms": 0.1306265,
        "max_ms": 1.685796
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036477375,
        "median_ms": 0.0319135,
        "max_ms": 0.175408
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.577732187,
        "median_ms": 0.49917399999999995,
        "max_ms": 10.566126
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 7.176848909,
        "median_ms": 6.694357,
        "max_ms": 32.493462
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.017734785,
        "median_ms": 0.0108915,
        "max_ms": 4.353326999999999
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 9.177641245,
        "median_ms": 8.5599435,
        "max_ms": 36.146845
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046757183,
        "median_ms": 0.037479,
        "max_ms": 0.539691
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 1.135350104,
        "median_ms": 1.0140495,
        "max_ms": 10.391542
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.994923981,
        "median_ms": 7.462172,
        "max_ms": 34.194378
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.472047781000583,
    "goodput_successful_per_second": 236.07043440963596,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.0772630002175,
        "p95_ms": 22.766486999898916,
        "p99_ms": 26.87099100148771,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.0772630002175,
            "p95_ms": 22.766486999898916,
            "p99_ms": 26.87099100148771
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
        "p50_ms": 125.01746199995978,
        "p95_ms": 172.7176469976257,
        "p99_ms": 378.2740940005169,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 125.01746199995978,
            "p95_ms": 172.7176469976257,
            "p99_ms": 378.2740940005169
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
    "cgroup_cpu_seconds": 12.264426,
    "sql_cumulative_exec_ms": 4032.610295000001,
    "max_statement_exec_ms": 9.535221,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.352423394,
        "median_ms": 6.80241,
        "max_ms": 36.226575
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000995345,
        "median_ms": 0.000804,
        "max_ms": 0.039582
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.145438026,
        "median_ms": 0.13749450000000002,
        "max_ms": 0.6268159999999999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037992174,
        "median_ms": 0.033059500000000006,
        "max_ms": 0.174834
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.399106621,
        "median_ms": 0.34366050000000004,
        "max_ms": 7.358168
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.755290188,
        "median_ms": 6.234645,
        "max_ms": 35.390321
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012332896,
        "median_ms": 0.011373000000000001,
        "max_ms": 0.091183
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.350982434,
        "median_ms": 7.6855744999999995,
        "max_ms": 40.694252999999996
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.046098805,
        "median_ms": 0.0377565,
        "max_ms": 0.6308509999999999
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.908691619,
        "median_ms": 0.8090745,
        "max_ms": 8.004788000000001
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.395535257,
        "median_ms": 6.8332654999999995,
        "max_ms": 36.279438999999996
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.457927097999345,
    "goodput_successful_per_second": 236.46455884835942,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.638602999184513,
        "p95_ms": 22.07658299812465,
        "p99_ms": 24.881720000848873,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.638602999184513,
            "p95_ms": 22.07658299812465,
            "p99_ms": 24.881720000848873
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
        "p50_ms": 122.52484599957825,
        "p95_ms": 180.24824600070133,
        "p99_ms": 339.1074719984317,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 122.52484599957825,
            "p95_ms": 180.24824600070133,
            "p99_ms": 339.1074719984317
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
    "cgroup_cpu_seconds": 12.415942,
    "sql_cumulative_exec_ms": 4050.979955999999,
    "max_statement_exec_ms": 9.975519,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 7.34518652,
        "median_ms": 6.605995,
        "max_ms": 28.488609
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001354952,
        "median_ms": 0.0008855,
        "max_ms": 0.160529
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.146954323,
        "median_ms": 0.13703949999999998,
        "max_ms": 1.0704390000000001
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.038820875,
        "median_ms": 0.03289449999999999,
        "max_ms": 0.608575
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.388340712,
        "median_ms": 0.3354195,
        "max_ms": 6.65765
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.755593193,
        "median_ms": 6.0436435,
        "max_ms": 26.354162
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012848681,
        "median_ms": 0.011272,
        "max_ms": 0.198186
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 8.334651238,
        "median_ms": 7.5094145,
        "max_ms": 35.713851999999996
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.044654677,
        "median_ms": 0.038271,
        "max_ms": 0.5526300000000001
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.901643966,
        "median_ms": 0.792554,
        "max_ms": 9.875935
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 7.387625403,
        "median_ms": 6.6425365,
        "max_ms": 28.529415
      }
    },
    "profile_dropped": 0
  }
]
```
