# roundtrip-profile-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 133.132 → 137.658 (+3.40%) | — | 69.101 → 74.529 (+7.86%) |
| mix/8 | 230.878 → 246.822 (+6.91%) | 14.123 → 11.314 (-19.89%) | 83.344 → 69.896 (-16.14%) |
| mix/32 | 244.341 → 250.484 (+2.51%) | 17.760 → 17.373 (-2.18%) | 339.417 → 339.418 (+0.00%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0536856784570732,
    "p99_ratio": {
      "write": 1.1513979820315317
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0149372370065826,
    "p99_ratio": {
      "write": 1.0034154185763813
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
    "wall_seconds": 7.636856126,
    "goodput_successful_per_second": 130.94393602564512,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 60.755769,
        "p95_ms": 66.503907,
        "p99_ms": 70.173148,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 60.755769,
            "p95_ms": 66.503907,
            "p99_ms": 70.173148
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.806684,
    "sql_cumulative_exec_ms": 3257.6311869999995,
    "max_statement_exec_ms": 7.685292,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.446686643,
        "median_ms": 5.2996905000000005,
        "max_ms": 15.358535
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.381911293,
        "median_ms": 0.3591855,
        "max_ms": 2.1097609999999998
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.239317307,
        "median_ms": 0.21251750000000003,
        "max_ms": 2.1092440000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.9233688290000001,
        "median_ms": 0.892177,
        "max_ms": 3.440084
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.165255749,
        "median_ms": 0.147895,
        "max_ms": 1.4413239999999998
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.692168377,
        "median_ms": 0.6654355000000001,
        "max_ms": 2.052187
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.158368088,
        "median_ms": 1.1087440000000002,
        "max_ms": 3.340877
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.884566874,
        "median_ms": 1.80276,
        "max_ms": 8.235984
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000317478,
        "median_ms": 0.0002835,
        "max_ms": 0.000722
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.96591191,
        "median_ms": 5.818674,
        "max_ms": 15.805868
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.123858672,
        "median_ms": 0.1117255,
        "max_ms": 2.166175
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.111511507,
        "median_ms": 0.1004315,
        "max_ms": 1.8205339999999999
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.510791067,
        "median_ms": 5.367583,
        "max_ms": 15.400686
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.215624147,
        "median_ms": 0.1901825,
        "max_ms": 4.2962110000000004
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002871975,
        "median_ms": 0.002614,
        "max_ms": 0.072872
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.585596697,
        "median_ms": 6.4297695,
        "max_ms": 16.31522
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000913451,
        "median_ms": 0.000806,
        "max_ms": 0.04426
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.1436394,
        "median_ms": 0.13502699999999998,
        "max_ms": 0.429514
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037259549,
        "median_ms": 0.0319755,
        "max_ms": 0.220378
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.336820327,
        "median_ms": 0.319879,
        "max_ms": 1.59965
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.053862905,
        "median_ms": 5.910547000000001,
        "max_ms": 15.865084000000001
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012103407,
        "median_ms": 0.010702,
        "max_ms": 0.108324
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.426118048,
        "median_ms": 7.2488980000000005,
        "max_ms": 18.052991000000002
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.044703975,
        "median_ms": 0.036587999999999996,
        "max_ms": 1.263833
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.75144565,
        "median_ms": 0.7020795,
        "max_ms": 4.706933
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.629553281,
        "median_ms": 6.4714085,
        "max_ms": 16.333814
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.389835642,
    "goodput_successful_per_second": 135.3210069134038,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.556937000000005,
        "p95_ms": 64.48820099999999,
        "p99_ms": 68.028265,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.556937000000005,
            "p95_ms": 64.48820099999999,
            "p99_ms": 68.028265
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.655069,
    "sql_cumulative_exec_ms": 3250.120796999999,
    "max_statement_exec_ms": 8.91788,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.329007633,
        "median_ms": 5.1595595,
        "max_ms": 17.497843
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.360830613,
        "median_ms": 0.33890750000000003,
        "max_ms": 1.9895260000000001
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.220601826,
        "median_ms": 0.1954535,
        "max_ms": 2.270184
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.916640472,
        "median_ms": 0.869229,
        "max_ms": 4.929793
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.160471983,
        "median_ms": 0.137431,
        "max_ms": 1.46556
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.681381078,
        "median_ms": 0.646928,
        "max_ms": 2.466892
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.116206646,
        "median_ms": 1.0666149999999999,
        "max_ms": 3.170828
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.871207105,
        "median_ms": 1.790325,
        "max_ms": 9.626043000000001
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000330387,
        "median_ms": 0.000277,
        "max_ms": 0.017495
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.799328819,
        "median_ms": 5.634138500000001,
        "max_ms": 18.079611
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.114778635,
        "median_ms": 0.10356699999999999,
        "max_ms": 2.35182
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.105716967,
        "median_ms": 0.093806,
        "max_ms": 1.6830129999999999
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.383819296,
        "median_ms": 5.2092075,
        "max_ms": 17.537257
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.191054852,
        "median_ms": 0.1807825,
        "max_ms": 1.298934
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002861565,
        "median_ms": 0.0026065000000000003,
        "max_ms": 0.078401
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.380326544,
        "median_ms": 6.223552,
        "max_ms": 18.73386
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000921915,
        "median_ms": 0.0007654999999999999,
        "max_ms": 0.07606800000000001
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139420476,
        "median_ms": 0.1328685,
        "max_ms": 0.5306879999999999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036676954,
        "median_ms": 0.0319885,
        "max_ms": 0.357581
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.307936797,
        "median_ms": 0.28511050000000004,
        "max_ms": 2.4412040000000004
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.881170446,
        "median_ms": 5.71726,
        "max_ms": 18.136494
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013115892,
        "median_ms": 0.010983,
        "max_ms": 0.201662
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.192010606,
        "median_ms": 6.979992,
        "max_ms": 21.874399
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041338358,
        "median_ms": 0.036251,
        "max_ms": 0.248888
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.73247876,
        "median_ms": 0.6892324999999999,
        "max_ms": 3.4536670000000003
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.417806726,
        "median_ms": 6.2618755,
        "max_ms": 18.776826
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
    "wall_seconds": 7.247755457,
    "goodput_successful_per_second": 137.97375007102147,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.161476,
        "p95_ms": 64.51219599999999,
        "p99_ms": 80.79722100000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.161476,
            "p95_ms": 64.51219599999999,
            "p99_ms": 80.79722100000001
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.425733,
    "sql_cumulative_exec_ms": 3200.8964960000035,
    "max_statement_exec_ms": 11.845237,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.09898212,
        "median_ms": 4.8890104999999995,
        "max_ms": 40.35864900000001
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.379713436,
        "median_ms": 0.35238349999999996,
        "max_ms": 1.948342
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.169591044,
        "median_ms": 0.1491575,
        "max_ms": 2.0145210000000002
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.899090148,
        "median_ms": 0.8595905,
        "max_ms": 2.183204
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.181826442,
        "median_ms": 0.1371715,
        "max_ms": 28.015567
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.687895016,
        "median_ms": 0.6529,
        "max_ms": 2.88442
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.940650687,
        "median_ms": 0.8874305,
        "max_ms": 3.8418390000000002
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.838564611,
        "median_ms": 1.756516,
        "max_ms": 8.188369
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.00032121,
        "median_ms": 0.000275,
        "max_ms": 0.000936
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.600485496,
        "median_ms": 5.3865485,
        "max_ms": 41.243531
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.115834573,
        "median_ms": 0.10291700000000001,
        "max_ms": 1.39997
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.101513335,
        "median_ms": 0.0928205,
        "max_ms": 0.414093
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.158827808,
        "median_ms": 4.940516000000001,
        "max_ms": 40.401458
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.220312031,
        "median_ms": 0.2064765,
        "max_ms": 3.156046
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002761514,
        "median_ms": 0.0027324999999999997,
        "max_ms": 0.022108
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.196009101,
        "median_ms": 5.963424,
        "max_ms": 41.688388
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000852385,
        "median_ms": 0.000793,
        "max_ms": 0.022024000000000002
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.137212626,
        "median_ms": 0.12989299999999998,
        "max_ms": 0.5913010000000001
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036425512,
        "median_ms": 0.0315625,
        "max_ms": 0.277887
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.32056449,
        "median_ms": 0.293405,
        "max_ms": 2.271849
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.687497006,
        "median_ms": 5.47184,
        "max_ms": 41.307449000000005
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012383337,
        "median_ms": 0.0109005,
        "max_ms": 0.097225
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.046581472,
        "median_ms": 6.790466,
        "max_ms": 43.162766999999995
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041228727,
        "median_ms": 0.0352165,
        "max_ms": 0.31620200000000004
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.766917263,
        "median_ms": 0.7064765,
        "max_ms": 15.031001
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.237995245,
        "median_ms": 6.005424,
        "max_ms": 41.706313
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.281076477,
    "goodput_successful_per_second": 137.3423288656387,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.794755,
        "p95_ms": 63.845684,
        "p99_ms": 68.26061,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.794755,
            "p95_ms": 63.845684,
            "p99_ms": 68.26061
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.388233,
    "sql_cumulative_exec_ms": 3185.980906999999,
    "max_statement_exec_ms": 6.495156000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.118248722,
        "median_ms": 4.9711455,
        "max_ms": 14.359179999999999
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.382477048,
        "median_ms": 0.3600695,
        "max_ms": 2.0561030000000002
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.177415559,
        "median_ms": 0.1545385,
        "max_ms": 2.725655
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.902213159,
        "median_ms": 0.870578,
        "max_ms": 2.3564179999999997
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.16122489,
        "median_ms": 0.1439725,
        "max_ms": 3.146159
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.691704679,
        "median_ms": 0.662501,
        "max_ms": 1.933024
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.951929822,
        "median_ms": 0.911466,
        "max_ms": 4.070676
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.849506496,
        "median_ms": 1.771792,
        "max_ms": 7.18611
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000476417,
        "median_ms": 0.0002705,
        "max_ms": 0.15892099999999998
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.638745551,
        "median_ms": 5.4716985000000005,
        "max_ms": 16.231417
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.121364755,
        "median_ms": 0.10921449999999999,
        "max_ms": 1.571165
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.109665482,
        "median_ms": 0.0973545,
        "max_ms": 1.370434
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.177486792,
        "median_ms": 5.028750499999999,
        "max_ms": 14.456384
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.225925603,
        "median_ms": 0.2088415,
        "max_ms": 1.6575900000000001
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.003070003,
        "median_ms": 0.0026385000000000002,
        "max_ms": 0.13636700000000002
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.244386009,
        "median_ms": 6.0830375,
        "max_ms": 16.976418
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000893354,
        "median_ms": 0.000758,
        "max_ms": 0.041041999999999995
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139364831,
        "median_ms": 0.1310065,
        "max_ms": 0.675446
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.03544302,
        "median_ms": 0.0307345,
        "max_ms": 0.127045
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.334623042,
        "median_ms": 0.308438,
        "max_ms": 3.7789099999999998
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.720278033,
        "median_ms": 5.552051499999999,
        "max_ms": 16.341814
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012750624,
        "median_ms": 0.0109825,
        "max_ms": 0.167567
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.080301153,
        "median_ms": 6.9024485,
        "max_ms": 20.276982
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039792254,
        "median_ms": 0.0348995,
        "max_ms": 0.35583400000000004
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.757556049,
        "median_ms": 0.7161105,
        "max_ms": 4.768293
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.282533316,
        "median_ms": 6.121804,
        "max_ms": 17.025306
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
    "goodput_ratio": 1.102890895337062,
    "p99_ratio": {
      "read": 0.6070049189255682,
      "write": 0.7241291301951017
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0365783890737694,
    "p99_ratio": {
      "read": 1.098462695618178,
      "write": 0.9866556571891196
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
    "wall_seconds": 4.421488834,
    "goodput_successful_per_second": 226.16816134653163,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.682267,
        "p95_ms": 10.482953,
        "p99_ms": 17.087878,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.682267,
            "p95_ms": 10.482953,
            "p99_ms": 17.087878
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
        "p50_ms": 30.900002999999998,
        "p95_ms": 66.973095,
        "p99_ms": 93.980064,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.900002999999998,
            "p95_ms": 66.973095,
            "p99_ms": 93.980064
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
    "cgroup_cpu_seconds": 6.974997,
    "sql_cumulative_exec_ms": 2170.6470319999994,
    "max_statement_exec_ms": 11.456637,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.315459228,
        "median_ms": 5.4870705,
        "max_ms": 28.724982
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.441794198,
        "median_ms": 0.3715495,
        "max_ms": 3.209776
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.289768598,
        "median_ms": 0.2183635,
        "max_ms": 3.383403
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.038192312,
        "median_ms": 0.9245019999999999,
        "max_ms": 4.899398
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.232218766,
        "median_ms": 0.149804,
        "max_ms": 3.10832
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.789846892,
        "median_ms": 0.664636,
        "max_ms": 4.4277
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.335956172,
        "median_ms": 1.119492,
        "max_ms": 7.485213999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.182581432,
        "median_ms": 1.883991,
        "max_ms": 13.681821000000001
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000379946,
        "median_ms": 0.0003155,
        "max_ms": 0.007244
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.946412636,
        "median_ms": 6.016511,
        "max_ms": 29.620599000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.145213952,
        "median_ms": 0.110231,
        "max_ms": 2.46318
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.129957382,
        "median_ms": 0.100039,
        "max_ms": 3.866171
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.376310592,
        "median_ms": 5.5532509999999995,
        "max_ms": 28.768748
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.290141066,
        "median_ms": 0.22496899999999997,
        "max_ms": 3.969016
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003440286,
        "median_ms": 0.0027875,
        "max_ms": 0.06339
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.651047474,
        "median_ms": 6.5992355,
        "max_ms": 31.953634
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00089808,
        "median_ms": 0.000762,
        "max_ms": 0.034797
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.149928614,
        "median_ms": 0.13365100000000002,
        "max_ms": 1.9561600000000001
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03884652,
        "median_ms": 0.032202,
        "max_ms": 0.213517
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.410048596,
        "median_ms": 0.312014,
        "max_ms": 5.491303
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.034829294,
        "median_ms": 6.0993655,
        "max_ms": 29.753403000000002
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01543893,
        "median_ms": 0.011481000000000002,
        "max_ms": 0.21177300000000002
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.636012694,
        "median_ms": 7.450620000000001,
        "max_ms": 36.983200000000004
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04332492,
        "median_ms": 0.0355795,
        "max_ms": 0.688224
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.909927728,
        "median_ms": 0.7354915,
        "max_ms": 8.422269
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.682349214,
        "median_ms": 6.630809,
        "max_ms": 31.977520000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.244685372,
    "goodput_successful_per_second": 235.58872150960448,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.528878,
        "p95_ms": 8.956547,
        "p99_ms": 11.157322,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.528878,
            "p95_ms": 8.956547,
            "p99_ms": 11.157322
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
        "p50_ms": 30.626088,
        "p95_ms": 60.176083999999996,
        "p99_ms": 72.708264,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.626088,
            "p95_ms": 60.176083999999996,
            "p99_ms": 72.708264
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
    "cgroup_cpu_seconds": 6.52066,
    "sql_cumulative_exec_ms": 2053.5216499999997,
    "max_statement_exec_ms": 7.908943999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.030541112,
        "median_ms": 5.50605,
        "max_ms": 24.49954
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.424898532,
        "median_ms": 0.379165,
        "max_ms": 3.7204479999999998
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.27679428,
        "median_ms": 0.22616799999999998,
        "max_ms": 3.012508
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.974577276,
        "median_ms": 0.909602,
        "max_ms": 3.3448919999999998
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.207360178,
        "median_ms": 0.154839,
        "max_ms": 2.602145
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.754496514,
        "median_ms": 0.686455,
        "max_ms": 2.6621230000000002
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.350539714,
        "median_ms": 1.1777395,
        "max_ms": 9.943642
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.039949768,
        "median_ms": 1.8518005,
        "max_ms": 9.616891
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000524182,
        "median_ms": 0.00032050000000000004,
        "max_ms": 0.07274
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.628442098,
        "median_ms": 6.010018,
        "max_ms": 25.893761
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.148724418,
        "median_ms": 0.11686099999999999,
        "max_ms": 2.311794
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.138418342,
        "median_ms": 0.10094700000000001,
        "max_ms": 4.635467
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.08759535,
        "median_ms": 5.5644405,
        "max_ms": 24.546851
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.249105368,
        "median_ms": 0.192175,
        "max_ms": 5.316738
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003079862,
        "median_ms": 0.0027324999999999997,
        "max_ms": 0.06837800000000001
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.313437936,
        "median_ms": 6.6195115,
        "max_ms": 27.286513
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000938036,
        "median_ms": 0.0007624999999999999,
        "max_ms": 0.08226299999999999
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146833884,
        "median_ms": 0.1350205,
        "max_ms": 2.3054609999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.038310154,
        "median_ms": 0.032558000000000004,
        "max_ms": 0.18107499999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.399511994,
        "median_ms": 0.3305825,
        "max_ms": 3.672101
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.71279288,
        "median_ms": 6.088843000000001,
        "max_ms": 25.991475
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.014019442,
        "median_ms": 0.011096,
        "max_ms": 0.23126
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.288373024,
        "median_ms": 7.444428499999999,
        "max_ms": 29.468532
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04208944,
        "median_ms": 0.036239,
        "max_ms": 0.255901
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.89847655,
        "median_ms": 0.7647079999999999,
        "max_ms": 7.061207
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.347430496,
        "median_ms": 6.648837,
        "max_ms": 27.31501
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
    "wall_seconds": 4.008999306,
    "goodput_successful_per_second": 249.43880596421337,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.612076,
        "p95_ms": 8.510744,
        "p99_ms": 10.372426,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.612076,
            "p95_ms": 8.510744,
            "p99_ms": 10.372426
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
        "p50_ms": 29.298413999999998,
        "p95_ms": 55.994067,
        "p99_ms": 68.05370199999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.298413999999998,
            "p95_ms": 55.994067,
            "p99_ms": 68.05370199999999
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
    "cgroup_cpu_seconds": 6.241884,
    "sql_cumulative_exec_ms": 2008.748594,
    "max_statement_exec_ms": 9.159021,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.57896086,
        "median_ms": 5.095396,
        "max_ms": 22.812698
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.411113302,
        "median_ms": 0.368051,
        "max_ms": 2.969882
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.199252902,
        "median_ms": 0.15819,
        "max_ms": 1.997894
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.957891358,
        "median_ms": 0.884684,
        "max_ms": 3.173381
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.20220481,
        "median_ms": 0.14955849999999998,
        "max_ms": 1.960168
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.737716456,
        "median_ms": 0.680937,
        "max_ms": 3.885484
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.073761098,
        "median_ms": 0.93194,
        "max_ms": 5.191706
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.995382842,
        "median_ms": 1.8186875,
        "max_ms": 10.892305
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00032923,
        "median_ms": 0.000282,
        "max_ms": 0.000824
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.206392204,
        "median_ms": 5.6142465,
        "max_ms": 23.460631
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.162210714,
        "median_ms": 0.1165085,
        "max_ms": 3.000632
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.128392398,
        "median_ms": 0.101649,
        "max_ms": 1.9707549999999998
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.634646498,
        "median_ms": 5.146205500000001,
        "max_ms": 22.874068
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.275977374,
        "median_ms": 0.21571200000000001,
        "max_ms": 2.343768
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00388775,
        "median_ms": 0.002796,
        "max_ms": 0.10177
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.890450862,
        "median_ms": 6.222205000000001,
        "max_ms": 25.391422
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00097917,
        "median_ms": 0.0007365,
        "max_ms": 0.070403
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.141381278,
        "median_ms": 0.1301845,
        "max_ms": 0.49222299999999997
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03687318,
        "median_ms": 0.0318985,
        "max_ms": 0.182471
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.402813206,
        "median_ms": 0.320483,
        "max_ms": 5.648204000000001
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.292328184,
        "median_ms": 5.6952940000000005,
        "max_ms": 23.545761
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.015034526,
        "median_ms": 0.0109655,
        "max_ms": 0.694179
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.815392354,
        "median_ms": 7.0439095,
        "max_ms": 29.271385000000002
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039347576,
        "median_ms": 0.0348685,
        "max_ms": 0.295391
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.84949245,
        "median_ms": 0.7321405000000001,
        "max_ms": 5.2700819999999995
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.92597364,
        "median_ms": 6.2601415,
        "max_ms": 25.410742
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.094900508,
    "goodput_successful_per_second": 244.20617742637472,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.616918999999999,
        "p95_ms": 9.516459999999999,
        "p99_ms": 12.255902,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.616918999999999,
            "p95_ms": 9.516459999999999,
            "p99_ms": 12.255902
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
        "p50_ms": 29.871477,
        "p95_ms": 56.935975,
        "p99_ms": 71.73802,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.871477,
            "p95_ms": 56.935975,
            "p99_ms": 71.73802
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
    "cgroup_cpu_seconds": 6.456091,
    "sql_cumulative_exec_ms": 2019.5739990000004,
    "max_statement_exec_ms": 15.776851,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.690951556,
        "median_ms": 5.215975500000001,
        "max_ms": 22.096382000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.425401502,
        "median_ms": 0.382574,
        "max_ms": 2.71028
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.205982862,
        "median_ms": 0.168941,
        "max_ms": 2.988673
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.963955932,
        "median_ms": 0.8934215000000001,
        "max_ms": 3.540953
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.202649308,
        "median_ms": 0.151645,
        "max_ms": 3.54907
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.7661897599999999,
        "median_ms": 0.6977365,
        "max_ms": 4.992772
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.11348686,
        "median_ms": 0.9485625,
        "max_ms": 5.269979
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.011407254,
        "median_ms": 1.8174834999999998,
        "max_ms": 10.460384
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000370316,
        "median_ms": 0.00031150000000000004,
        "max_ms": 0.015531999999999999
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.315033864,
        "median_ms": 5.7595624999999995,
        "max_ms": 24.170868000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.15861704000000001,
        "median_ms": 0.11500350000000001,
        "max_ms": 2.2646390000000003
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.130303798,
        "median_ms": 0.102634,
        "max_ms": 1.6064269999999998
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.74969013,
        "median_ms": 5.2747195,
        "max_ms": 22.140336
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.26754592,
        "median_ms": 0.21827449999999998,
        "max_ms": 3.404805
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0030877499999999998,
        "median_ms": 0.002775,
        "max_ms": 0.061349
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.025682422,
        "median_ms": 6.362125499999999,
        "max_ms": 25.517253
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000941572,
        "median_ms": 0.0008014999999999999,
        "max_ms": 0.025766
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.144378412,
        "median_ms": 0.136017,
        "max_ms": 0.533801
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.038555846,
        "median_ms": 0.032328499999999996,
        "max_ms": 0.390777
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.419865988,
        "median_ms": 0.3254625,
        "max_ms": 6.374549999999999
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.40373782,
        "median_ms": 5.8395405,
        "max_ms": 24.235223
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.017007252,
        "median_ms": 0.011323,
        "max_ms": 1.0944369999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.979600192,
        "median_ms": 7.1815975000000005,
        "max_ms": 28.527843
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043678504,
        "median_ms": 0.036249500000000004,
        "max_ms": 0.728189
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.875904784,
        "median_ms": 0.7499255,
        "max_ms": 6.318457
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.059588078,
        "median_ms": 6.3921415,
        "max_ms": 25.56497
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
    "goodput_ratio": 1.0251527573080093,
    "p99_ratio": {
      "read": 1.0237180193147983,
      "write": 0.9666812941587728
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0251256862155986,
    "p99_ratio": {
      "read": 0.9395220372182093,
      "write": 1.0312217522922578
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
    "wall_seconds": 4.060673042,
    "goodput_successful_per_second": 246.26459447901541,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.420655,
        "p95_ms": 14.750388999999998,
        "p99_ms": 16.316919,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.420655,
            "p95_ms": 14.750388999999998,
            "p99_ms": 16.316919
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
        "p50_ms": 122.056709,
        "p95_ms": 138.258701,
        "p99_ms": 328.33835300000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 122.056709,
            "p95_ms": 138.258701,
            "p99_ms": 328.33835300000004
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
    "cgroup_cpu_seconds": 6.132412,
    "sql_cumulative_exec_ms": 1768.0205730000007,
    "max_statement_exec_ms": 9.388698,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.811236896,
        "median_ms": 5.3682289999999995,
        "max_ms": 36.558082999999996
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.395375472,
        "median_ms": 0.360475,
        "max_ms": 5.656305000000001
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.254992042,
        "median_ms": 0.20959499999999998,
        "max_ms": 7.14378
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.95979709,
        "median_ms": 0.8980895,
        "max_ms": 6.5552209999999995
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.200333572,
        "median_ms": 0.151392,
        "max_ms": 5.461385
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.723589376,
        "median_ms": 0.6776804999999999,
        "max_ms": 4.683089
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.266131032,
        "median_ms": 1.1181375,
        "max_ms": 10.357589
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.009128728,
        "median_ms": 1.8227099999999998,
        "max_ms": 10.390799
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000342094,
        "median_ms": 0.000329,
        "max_ms": 0.000861
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.367626542,
        "median_ms": 5.877191,
        "max_ms": 39.814623
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.15056333,
        "median_ms": 0.10663550000000001,
        "max_ms": 5.8180760000000005
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.124359832,
        "median_ms": 0.09864049999999999,
        "max_ms": 5.552009999999999
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.867973504,
        "median_ms": 5.430621,
        "max_ms": 36.60219
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.22049814,
        "median_ms": 0.191016,
        "max_ms": 2.35792
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002936144,
        "median_ms": 0.002741,
        "max_ms": 0.044869
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.024074268,
        "median_ms": 6.4591970000000005,
        "max_ms": 47.174735000000005
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001081294,
        "median_ms": 0.0007675,
        "max_ms": 0.080429
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146985288,
        "median_ms": 0.134418,
        "max_ms": 1.230003
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.03723143,
        "median_ms": 0.0316085,
        "max_ms": 0.285396
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.37013987,
        "median_ms": 0.30715950000000003,
        "max_ms": 7.2127
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.453972674,
        "median_ms": 5.9570495,
        "max_ms": 39.884575
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013524518,
        "median_ms": 0.010574,
        "max_ms": 0.383845
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.912973328,
        "median_ms": 7.2855145,
        "max_ms": 51.106381999999996
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04186298,
        "median_ms": 0.035566,
        "max_ms": 0.245515
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.808493322,
        "median_ms": 0.7148735,
        "max_ms": 8.914161
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.06224751,
        "median_ms": 6.5067705,
        "max_ms": 47.229051
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.125107339,
    "goodput_successful_per_second": 242.4179343275993,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.416934999999999,
        "p95_ms": 14.775443,
        "p99_ms": 19.203127000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.416934999999999,
            "p95_ms": 14.775443,
            "p99_ms": 19.203127000000002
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
        "p50_ms": 122.998392,
        "p95_ms": 142.03438,
        "p99_ms": 350.495254,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 122.998392,
            "p95_ms": 142.03438,
            "p99_ms": 350.495254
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
    "cgroup_cpu_seconds": 6.277703,
    "sql_cumulative_exec_ms": 1772.0497609999995,
    "max_statement_exec_ms": 11.047353,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.843936732,
        "median_ms": 5.3943435,
        "max_ms": 44.923623000000006
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.399629962,
        "median_ms": 0.3629825,
        "max_ms": 4.97727
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.282903264,
        "median_ms": 0.21738749999999998,
        "max_ms": 6.833108
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.94019118,
        "median_ms": 0.90456,
        "max_ms": 4.246983999999999
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.169241244,
        "median_ms": 0.15378750000000002,
        "max_ms": 2.015608
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.730922344,
        "median_ms": 0.6763444999999999,
        "max_ms": 6.952701
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.28775977,
        "median_ms": 1.1392514999999999,
        "max_ms": 14.880944
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.03143219,
        "median_ms": 1.8340955,
        "max_ms": 18.601001999999998
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00034019,
        "median_ms": 0.0003125,
        "max_ms": 0.000839
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.384117736,
        "median_ms": 5.882957,
        "max_ms": 45.94906700000001
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.136745566,
        "median_ms": 0.1092275,
        "max_ms": 4.19845
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.13153391,
        "median_ms": 0.09797449999999999,
        "max_ms": 5.20104
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.903920248,
        "median_ms": 5.4513085,
        "max_ms": 45.037057
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.207218008,
        "median_ms": 0.181534,
        "max_ms": 2.989162
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003428798,
        "median_ms": 0.002913,
        "max_ms": 0.169042
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.094414406,
        "median_ms": 6.511347,
        "max_ms": 57.492762000000006
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001035708,
        "median_ms": 0.0008775,
        "max_ms": 0.0461
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.149483108,
        "median_ms": 0.135908,
        "max_ms": 2.386566
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.039086234,
        "median_ms": 0.0325425,
        "max_ms": 0.240514
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.4101514,
        "median_ms": 0.3189575,
        "max_ms": 8.943527999999999
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.480288888,
        "median_ms": 5.96288,
        "max_ms": 46.063147
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013204064,
        "median_ms": 0.011365,
        "max_ms": 0.082993
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.040075298,
        "median_ms": 7.343774499999999,
        "max_ms": 64.059361
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042542592,
        "median_ms": 0.0360905,
        "max_ms": 0.316386
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.852653016,
        "median_ms": 0.724101,
        "max_ms": 8.190187
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.144472396,
        "median_ms": 6.57178,
        "max_ms": 57.513929999999995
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
    "wall_seconds": 3.961041916,
    "goodput_successful_per_second": 252.45882805750142,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.026078,
        "p95_ms": 15.150111,
        "p99_ms": 16.703923999999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.026078,
            "p95_ms": 15.150111,
            "p99_ms": 16.703923999999997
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
        "p50_ms": 118.65408099999999,
        "p95_ms": 132.096586,
        "p99_ms": 317.398544,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.65408099999999,
            "p95_ms": 132.096586,
            "p99_ms": 317.398544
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
    "cgroup_cpu_seconds": 5.895651,
    "sql_cumulative_exec_ms": 1759.880223000001,
    "max_statement_exec_ms": 10.029010999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.601199876,
        "median_ms": 5.166195500000001,
        "max_ms": 36.484225
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.406105102,
        "median_ms": 0.36501649999999997,
        "max_ms": 7.7222599999999995
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.229269614,
        "median_ms": 0.15788049999999998,
        "max_ms": 6.375914
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.969192968,
        "median_ms": 0.904115,
        "max_ms": 5.953391
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.19495283,
        "median_ms": 0.15116649999999998,
        "max_ms": 4.5803650000000005
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.745170128,
        "median_ms": 0.698965,
        "max_ms": 4.751115
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.06883125,
        "median_ms": 0.953759,
        "max_ms": 9.800493000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.986066914,
        "median_ms": 1.8374795000000002,
        "max_ms": 15.679555
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00031276,
        "median_ms": 0.00026399999999999997,
        "max_ms": 0.0007250000000000001
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.196986534,
        "median_ms": 5.6826045,
        "max_ms": 38.113365
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.137984526,
        "median_ms": 0.111599,
        "max_ms": 5.884793
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11842978,
        "median_ms": 0.102102,
        "max_ms": 2.556381
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.659769342,
        "median_ms": 5.2180105,
        "max_ms": 36.522968000000006
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.27662594,
        "median_ms": 0.21202,
        "max_ms": 7.08717
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003004806,
        "median_ms": 0.0029224999999999998,
        "max_ms": 0.019471
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.8452658920000005,
        "median_ms": 6.296194,
        "max_ms": 40.070868000000004
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000783948,
        "median_ms": 0.000746,
        "max_ms": 0.021199000000000003
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14331295,
        "median_ms": 0.1365125,
        "max_ms": 0.9784399999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.037935984,
        "median_ms": 0.032068,
        "max_ms": 0.322312
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.367066114,
        "median_ms": 0.321782,
        "max_ms": 7.327427
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.28225735,
        "median_ms": 5.760095,
        "max_ms": 38.192619
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012924390000000001,
        "median_ms": 0.0110805,
        "max_ms": 0.093532
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.70803191,
        "median_ms": 7.1121875,
        "max_ms": 50.350001999999996
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04635248,
        "median_ms": 0.03665,
        "max_ms": 2.084383
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.779750274,
        "median_ms": 0.7010255,
        "max_ms": 10.216417999999999
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.881524018,
        "median_ms": 6.3251505,
        "max_ms": 40.099168
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.024001539,
    "goodput_successful_per_second": 248.50885127854815,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.875627,
        "p95_ms": 14.905256,
        "p99_ms": 18.041761,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.875627,
            "p95_ms": 14.905256,
            "p99_ms": 18.041761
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
        "p50_ms": 120.095751,
        "p95_ms": 134.557521,
        "p99_ms": 361.43832999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.095751,
            "p95_ms": 134.557521,
            "p99_ms": 361.43832999999995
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
    "cgroup_cpu_seconds": 5.974777,
    "sql_cumulative_exec_ms": 1777.404771,
    "max_statement_exec_ms": 11.336238999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.669335028,
        "median_ms": 5.2088745,
        "max_ms": 37.552778
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.425328666,
        "median_ms": 0.377722,
        "max_ms": 5.386145
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.19592474,
        "median_ms": 0.1631245,
        "max_ms": 6.410958
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.980692426,
        "median_ms": 0.9017495,
        "max_ms": 6.30809
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.17871761,
        "median_ms": 0.1471935,
        "max_ms": 1.5820109999999998
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.774246942,
        "median_ms": 0.6882615,
        "max_ms": 8.627111
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.062207364,
        "median_ms": 0.9365495,
        "max_ms": 10.485685
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.050417164,
        "median_ms": 1.857517,
        "max_ms": 16.597376
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000348852,
        "median_ms": 0.000299,
        "max_ms": 0.00089
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.2546458,
        "median_ms": 5.7299430000000005,
        "max_ms": 39.735221
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.148682212,
        "median_ms": 0.1131595,
        "max_ms": 7.782945000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.126944274,
        "median_ms": 0.10069900000000001,
        "max_ms": 5.567988000000001
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.726669914,
        "median_ms": 5.25481,
        "max_ms": 37.805467
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.248000196,
        "median_ms": 0.211715,
        "max_ms": 5.0359039999999995
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003081138,
        "median_ms": 0.0029115,
        "max_ms": 0.046256
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.947189438,
        "median_ms": 6.3461359999999996,
        "max_ms": 43.556547
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00103897,
        "median_ms": 0.000817,
        "max_ms": 0.026326
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.152192318,
        "median_ms": 0.1361485,
        "max_ms": 4.051186
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.037404694,
        "median_ms": 0.03217,
        "max_ms": 0.250398
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.40442993,
        "median_ms": 0.312764,
        "max_ms": 8.087284
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.338479024,
        "median_ms": 5.8074345,
        "max_ms": 39.813264000000004
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012488486,
        "median_ms": 0.011282,
        "max_ms": 0.088905
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.842141014,
        "median_ms": 7.1887425,
        "max_ms": 47.108533
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040915084,
        "median_ms": 0.036226999999999995,
        "max_ms": 0.229192
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.816258386,
        "median_ms": 0.7244635,
        "max_ms": 10.270547
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.984484076,
        "median_ms": 6.3856874999999995,
        "max_ms": 43.57717400000001
      }
    },
    "profile_dropped": 0
  }
]
```
