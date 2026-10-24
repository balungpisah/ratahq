# writer-reuse-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 146.113 → 150.971 (+3.32%) | — | 69.688 → 61.952 (-11.10%) |
| mix/8 | 270.999 → 281.342 (+3.82%) | 8.721 → 8.541 (-2.07%) | 52.798 → 50.841 (-3.71%) |
| mix/32 | 281.477 → 291.016 (+3.39%) | 11.681 → 12.221 (+4.62%) | 217.887 → 204.043 (-6.35%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0409515322048202,
    "p99_ratio": {
      "write": 0.8493354344077565
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0256618570220366,
    "p99_ratio": {
      "write": 0.9295757274686538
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
    "wall_seconds": 6.896442642,
    "goodput_successful_per_second": 145.0022934882259,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.430167000000004,
        "p95_ms": 60.721182,
        "p99_ms": 70.498534,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.430167000000004,
            "p95_ms": 60.721182,
            "p99_ms": 70.498534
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.97109,
    "sql_cumulative_exec_ms": 3151.6061799999998,
    "max_statement_exec_ms": 6.636352,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.485873,
        "median_ms": 0.485873,
        "max_ms": 0.485873
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.39428199999999997,
        "median_ms": 0.39428199999999997,
        "max_ms": 0.39428199999999997
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.090516,
        "median_ms": 0.090516,
        "max_ms": 0.090516
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00029499999999999996,
        "median_ms": 0.00029499999999999996,
        "max_ms": 0.00029499999999999996
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.839361691,
        "median_ms": 4.6711275,
        "max_ms": 13.121663
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.407611218,
        "median_ms": 0.38244500000000003,
        "max_ms": 2.947502
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.992467482,
        "median_ms": 0.9454255,
        "max_ms": 2.526602
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.695308759,
        "median_ms": 0.6538125,
        "max_ms": 3.855126
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.919702042,
        "median_ms": 0.8754040000000001,
        "max_ms": 2.54617
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.822162542,
        "median_ms": 1.751869,
        "max_ms": 7.133358
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000877802,
        "median_ms": 0.0007035,
        "max_ms": 0.002553
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.313040945,
        "median_ms": 5.116672,
        "max_ms": 13.585481999999999
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.110318862,
        "median_ms": 0.10297049999999999,
        "max_ms": 1.729007
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.103014617,
        "median_ms": 0.09630449999999999,
        "max_ms": 1.277947
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.889101656,
        "median_ms": 4.723912500000001,
        "max_ms": 13.20092
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.20659839,
        "median_ms": 0.1876045,
        "max_ms": 6.428781
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.0028188139999999998,
        "median_ms": 0.002696,
        "max_ms": 0.07249799999999999
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.88965288,
        "median_ms": 5.689109,
        "max_ms": 14.626439
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.001016038,
        "median_ms": 0.0008320000000000001,
        "max_ms": 0.032719000000000005
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138220837,
        "median_ms": 0.1304455,
        "max_ms": 1.336082
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028284975,
        "median_ms": 0.0239465,
        "max_ms": 0.15567399999999998
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.314627572,
        "median_ms": 0.29114399999999996,
        "max_ms": 1.892273
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.394443885,
        "median_ms": 5.191143,
        "max_ms": 13.644308
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.01204572,
        "median_ms": 0.010904500000000001,
        "max_ms": 0.113789
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.700428737,
        "median_ms": 6.482714,
        "max_ms": 18.044836
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041626764,
        "median_ms": 0.035701,
        "max_ms": 0.314356
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.729055484,
        "median_ms": 0.6969164999999999,
        "max_ms": 4.766341000000001
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.929352702,
        "median_ms": 5.726205500000001,
        "max_ms": 14.672492
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.79241155,
    "goodput_successful_per_second": 147.22311695026784,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.702960000000004,
        "p95_ms": 59.208397000000005,
        "p99_ms": 68.877332,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.702960000000004,
            "p95_ms": 59.208397000000005,
            "p99_ms": 68.877332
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.924302,
    "sql_cumulative_exec_ms": 3092.317538999998,
    "max_statement_exec_ms": 15.863465,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.5930230000000001,
        "median_ms": 0.5930230000000001,
        "max_ms": 0.5930230000000001
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.48851199999999995,
        "median_ms": 0.48851199999999995,
        "max_ms": 0.48851199999999995
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.10302499999999999,
        "median_ms": 0.10302499999999999,
        "max_ms": 0.10302499999999999
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000355,
        "median_ms": 0.000355,
        "max_ms": 0.000355
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.762403683,
        "median_ms": 4.570682,
        "max_ms": 18.895719
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.383990918,
        "median_ms": 0.3624155,
        "max_ms": 2.176946
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.979807263,
        "median_ms": 0.939959,
        "max_ms": 2.475597
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.676204827,
        "median_ms": 0.6396120000000001,
        "max_ms": 2.733863
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.90795762,
        "median_ms": 0.8482989999999999,
        "max_ms": 2.655905
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.812276576,
        "median_ms": 1.7205255,
        "max_ms": 16.086208000000003
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000837263,
        "median_ms": 0.0006755,
        "max_ms": 0.003514
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.22191116,
        "median_ms": 5.014958,
        "max_ms": 19.268582
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.109808729,
        "median_ms": 0.1031765,
        "max_ms": 1.5282799999999999
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.101533241,
        "median_ms": 0.094194,
        "max_ms": 0.615202
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.811505434,
        "median_ms": 4.6158775,
        "max_ms": 18.929449
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.195229549,
        "median_ms": 0.18296249999999997,
        "max_ms": 4.237931000000001
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002763206,
        "median_ms": 0.0026295,
        "max_ms": 0.022547
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.786272004,
        "median_ms": 5.570209,
        "max_ms": 19.665401
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000915142,
        "median_ms": 0.0007765000000000001,
        "max_ms": 0.036219
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.135473643,
        "median_ms": 0.13071,
        "max_ms": 0.390789
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028981576,
        "median_ms": 0.024734,
        "max_ms": 0.16951100000000002
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.306066715,
        "median_ms": 0.28744499999999995,
        "max_ms": 2.260551
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.300874415,
        "median_ms": 5.090901,
        "max_ms": 19.329362999999997
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012810051,
        "median_ms": 0.0110045,
        "max_ms": 0.382255
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.596954224,
        "median_ms": 6.3673125,
        "max_ms": 20.389415
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040913793,
        "median_ms": 0.03484,
        "max_ms": 1.5860729999999998
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.732957561,
        "median_ms": 0.695383,
        "max_ms": 4.50784
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.822679193,
        "median_ms": 5.610199,
        "max_ms": 19.690088000000003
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
    "wall_seconds": 6.625133283,
    "goodput_successful_per_second": 150.94035957978176,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 52.484815999999995,
        "p95_ms": 57.527002,
        "p99_ms": 59.876903,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 52.484815999999995,
            "p95_ms": 57.527002,
            "p99_ms": 59.876903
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.559886,
    "sql_cumulative_exec_ms": 3137.058606000001,
    "max_statement_exec_ms": 6.0331660000000005,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.5591879999999999,
        "median_ms": 0.5591879999999999,
        "max_ms": 0.5591879999999999
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.463308,
        "median_ms": 0.463308,
        "max_ms": 0.463308
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.094571,
        "median_ms": 0.094571,
        "max_ms": 0.094571
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.00046,
        "median_ms": 0.00046,
        "max_ms": 0.00046
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.887276008,
        "median_ms": 4.716003499999999,
        "max_ms": 13.248072
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.420977781,
        "median_ms": 0.39653099999999997,
        "max_ms": 3.5370079999999997
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.008222117,
        "median_ms": 0.965943,
        "max_ms": 4.2653229999999995
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.704176464,
        "median_ms": 0.6683235,
        "max_ms": 5.554451
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.938469398,
        "median_ms": 0.884837,
        "max_ms": 3.96075
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.813131329,
        "median_ms": 1.7482005,
        "max_ms": 6.58054
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000937243,
        "median_ms": 0.000739,
        "max_ms": 0.042367
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.284723569,
        "median_ms": 5.1030999999999995,
        "max_ms": 13.670839
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004906837,
        "median_ms": 0.00388,
        "max_ms": 0.27424
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.146670262,
        "median_ms": 0.12838650000000001,
        "max_ms": 3.6385300000000003
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.936053007,
        "median_ms": 4.7670580000000005,
        "max_ms": 13.282298999999998
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.193146611,
        "median_ms": 0.1846605,
        "max_ms": 1.381002
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002836698,
        "median_ms": 0.0027005,
        "max_ms": 0.10516299999999999
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.779297261,
        "median_ms": 5.6028565,
        "max_ms": 14.705799
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000938221,
        "median_ms": 0.0007279999999999999,
        "max_ms": 0.049464
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.13675487,
        "median_ms": 0.12747050000000001,
        "max_ms": 0.8161480000000001
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028324141,
        "median_ms": 0.024493,
        "max_ms": 0.14688900000000002
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.235204389,
        "median_ms": 0.2201335,
        "max_ms": 1.56337
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.364541633,
        "median_ms": 5.185454999999999,
        "max_ms": 13.744701999999998
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012433295,
        "median_ms": 0.011101999999999999,
        "max_ms": 0.24636
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.43546293,
        "median_ms": 6.246555,
        "max_ms": 16.967191
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.038379643,
        "median_ms": 0.0341635,
        "max_ms": 0.29082199999999997
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.581924028,
        "median_ms": 0.5444340000000001,
        "max_ms": 4.40314
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.8147614149999995,
        "median_ms": 5.630062,
        "max_ms": 14.743229999999999
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.622466755,
    "goodput_successful_per_second": 151.0011355277842,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 52.240178,
        "p95_ms": 58.306464000000005,
        "p99_ms": 64.02669599999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 52.240178,
            "p95_ms": 58.306464000000005,
            "p99_ms": 64.02669599999999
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 8.573979,
    "sql_cumulative_exec_ms": 3129.731541999998,
    "max_statement_exec_ms": 8.847235,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 1,
        "mean_ms": 0.591577,
        "median_ms": 0.591577,
        "max_ms": 0.591577
      },
      "passport-compute:decode": {
        "count": 1,
        "mean_ms": 0.477881,
        "median_ms": 0.477881,
        "max_ms": 0.477881
      },
      "passport-compute:serialize": {
        "count": 1,
        "mean_ms": 0.11230000000000001,
        "median_ms": 0.11230000000000001,
        "max_ms": 0.11230000000000001
      },
      "passport-compute:finish": {
        "count": 1,
        "mean_ms": 0.000379,
        "median_ms": 0.000379,
        "max_ms": 0.000379
      },
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 4.883526836,
        "median_ms": 4.7113675,
        "max_ms": 15.750384999999998
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.413719409,
        "median_ms": 0.39691,
        "max_ms": 1.866034
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 1.003241037,
        "median_ms": 0.961082,
        "max_ms": 5.000084
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.697615379,
        "median_ms": 0.6638235000000001,
        "max_ms": 2.9619400000000002
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 0.940879976,
        "median_ms": 0.8939715,
        "max_ms": 3.072642
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.825935779,
        "median_ms": 1.7495155,
        "max_ms": 9.446855000000001
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000924086,
        "median_ms": 0.0006935,
        "max_ms": 0.026602999999999998
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.288459203,
        "median_ms": 5.102565500000001,
        "max_ms": 16.310742
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.004850445,
        "median_ms": 0.0037615,
        "max_ms": 0.189976
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.145105576,
        "median_ms": 0.13091000000000003,
        "max_ms": 2.957404
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 4.931373321,
        "median_ms": 4.760401,
        "max_ms": 15.784774000000002
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.203065509,
        "median_ms": 0.1844085,
        "max_ms": 4.179472
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002953089,
        "median_ms": 0.0026575,
        "max_ms": 0.11246
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 5.786657387,
        "median_ms": 5.595772999999999,
        "max_ms": 17.214282
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000801774,
        "median_ms": 0.000676,
        "max_ms": 0.054777
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.13493964,
        "median_ms": 0.12734,
        "max_ms": 0.322302
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029011324,
        "median_ms": 0.02503,
        "max_ms": 0.189137
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.242497922,
        "median_ms": 0.2172245,
        "max_ms": 1.704309
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.365717042,
        "median_ms": 5.168005000000001,
        "max_ms": 16.381759
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012410497,
        "median_ms": 0.010989,
        "max_ms": 0.070507
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 6.431749946,
        "median_ms": 6.228092999999999,
        "max_ms": 18.332735
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039487125,
        "median_ms": 0.035397,
        "max_ms": 0.318177
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.571668402,
        "median_ms": 0.5429975,
        "max_ms": 4.111348
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 5.820110234,
        "median_ms": 5.6229175,
        "max_ms": 17.233310000000003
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
    "goodput_ratio": 1.038128322257966,
    "p99_ratio": {
      "read": 0.9572912321163096,
      "write": 0.948562923556693
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0382083180494774,
    "p99_ratio": {
      "read": 1.0019717127273882,
      "write": 0.9780008999658293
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
    "wall_seconds": 3.684511418,
    "goodput_successful_per_second": 271.40640550459,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.025301000000001,
        "p95_ms": 7.588495,
        "p99_ms": 8.84535,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.025301000000001,
            "p95_ms": 7.588495,
            "p99_ms": 8.84535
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
        "p50_ms": 27.120321999999998,
        "p95_ms": 48.469183,
        "p99_ms": 54.060207,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.120321999999998,
            "p95_ms": 48.469183,
            "p99_ms": 54.060207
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.483863,
    "sql_cumulative_exec_ms": 1888.730187,
    "max_statement_exec_ms": 8.412365,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 135,
        "mean_ms": 0.6547384666666667,
        "median_ms": 0.6022179999999999,
        "max_ms": 1.789539
      },
      "passport-compute:decode": {
        "count": 135,
        "mean_ms": 0.5342785629629629,
        "median_ms": 0.48979199999999995,
        "max_ms": 1.6968429999999999
      },
      "passport-compute:serialize": {
        "count": 135,
        "mean_ms": 0.11854848888888889,
        "median_ms": 0.09520300000000001,
        "max_ms": 0.598962
      },
      "passport-compute:finish": {
        "count": 135,
        "mean_ms": 0.0003224962962962963,
        "median_ms": 0.000301,
        "max_ms": 0.000808
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.10107675,
        "median_ms": 4.689458999999999,
        "max_ms": 19.247647
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.410444944,
        "median_ms": 0.37518300000000004,
        "max_ms": 2.243808
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.047754178,
        "median_ms": 0.9625360000000001,
        "max_ms": 4.230988
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.735585788,
        "median_ms": 0.65699,
        "max_ms": 3.4402719999999998
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.00272249,
        "median_ms": 0.888765,
        "max_ms": 5.330724
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.902216878,
        "median_ms": 1.733217,
        "max_ms": 9.148147
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.001165032,
        "median_ms": 0.0007125,
        "max_ms": 0.081829
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.634483208,
        "median_ms": 5.159587999999999,
        "max_ms": 20.213281
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.128006324,
        "median_ms": 0.106546,
        "max_ms": 2.1418280000000003
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.119450418,
        "median_ms": 0.097115,
        "max_ms": 3.244722
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.153812416,
        "median_ms": 4.746945,
        "max_ms": 19.284542
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.226860232,
        "median_ms": 0.18501449999999997,
        "max_ms": 3.090509
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00444931,
        "median_ms": 0.002659,
        "max_ms": 0.504876
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.271823198,
        "median_ms": 5.715565,
        "max_ms": 21.923235
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000920358,
        "median_ms": 0.0007865000000000001,
        "max_ms": 0.02917
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.144610206,
        "median_ms": 0.1338745,
        "max_ms": 2.187876
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030939794,
        "median_ms": 0.0258165,
        "max_ms": 0.145168
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36679638,
        "median_ms": 0.30153300000000005,
        "max_ms": 3.5088440000000003
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.71469917,
        "median_ms": 5.243994,
        "max_ms": 20.29302
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012730992,
        "median_ms": 0.0108375,
        "max_ms": 0.124933
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.1613208760000004,
        "median_ms": 6.525417,
        "max_ms": 26.892658
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042557036,
        "median_ms": 0.0357655,
        "max_ms": 1.024077
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.806118686,
        "median_ms": 0.7066615,
        "max_ms": 6.735254
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.312019928,
        "median_ms": 5.7580645,
        "max_ms": 21.95105
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.695615026,
    "goodput_successful_per_second": 270.59095521709787,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.999728999999999,
        "p95_ms": 7.196225,
        "p99_ms": 8.596587,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.999728999999999,
            "p95_ms": 7.196225,
            "p99_ms": 8.596587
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
        "p50_ms": 27.350192999999997,
        "p95_ms": 45.282967,
        "p99_ms": 51.535289999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.350192999999997,
            "p95_ms": 45.282967,
            "p99_ms": 51.535289999999996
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.490474,
    "sql_cumulative_exec_ms": 1867.8777530000002,
    "max_statement_exec_ms": 7.862556999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 135,
        "mean_ms": 0.5978048,
        "median_ms": 0.546668,
        "max_ms": 1.485927
      },
      "passport-compute:decode": {
        "count": 135,
        "mean_ms": 0.4824419555555556,
        "median_ms": 0.449133,
        "max_ms": 1.238835
      },
      "passport-compute:serialize": {
        "count": 135,
        "mean_ms": 0.1141344074074074,
        "median_ms": 0.09214599999999999,
        "max_ms": 0.647227
      },
      "passport-compute:finish": {
        "count": 135,
        "mean_ms": 0.00035265185185185186,
        "median_ms": 0.00032,
        "max_ms": 0.000625
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.12464095,
        "median_ms": 4.735794,
        "max_ms": 18.657895
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.441317112,
        "median_ms": 0.3878355,
        "max_ms": 3.054336
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.040673098,
        "median_ms": 0.9642059999999999,
        "max_ms": 2.555621
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.720532636,
        "median_ms": 0.6613034999999999,
        "max_ms": 3.207755
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.025615816,
        "median_ms": 0.908499,
        "max_ms": 4.779294
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.89432044,
        "median_ms": 1.7523895,
        "max_ms": 8.729317
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.00093173,
        "median_ms": 0.0007095000000000001,
        "max_ms": 0.016946
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.67544357,
        "median_ms": 5.2212075,
        "max_ms": 19.56245
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.145574738,
        "median_ms": 0.1081355,
        "max_ms": 2.082649
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.124369618,
        "median_ms": 0.097801,
        "max_ms": 2.0432639999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.171770198,
        "median_ms": 4.7732685,
        "max_ms": 18.699415000000002
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.229423164,
        "median_ms": 0.19407950000000002,
        "max_ms": 2.124819
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003065994,
        "median_ms": 0.0026885,
        "max_ms": 0.032893
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.293192038,
        "median_ms": 5.7918294999999995,
        "max_ms": 20.205629
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00072955,
        "median_ms": 0.0007225,
        "max_ms": 0.00206
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.135304856,
        "median_ms": 0.127842,
        "max_ms": 0.639976
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.028509282,
        "median_ms": 0.023851499999999998,
        "max_ms": 0.125527
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.354888158,
        "median_ms": 0.300008,
        "max_ms": 4.9997560000000005
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.759413492,
        "median_ms": 5.2911625,
        "max_ms": 19.647986
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013112472,
        "median_ms": 0.011283,
        "max_ms": 0.09705899999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.201322342,
        "median_ms": 6.5667575,
        "max_ms": 22.209394
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.037928218,
        "median_ms": 0.035153500000000004,
        "max_ms": 0.186979
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.83752327,
        "median_ms": 0.7147889999999999,
        "max_ms": 4.200535
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.325445304,
        "median_ms": 5.8186005000000005,
        "max_ms": 20.23353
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
    "wall_seconds": 3.549186877,
    "goodput_successful_per_second": 281.7546763965452,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.943266,
        "p95_ms": 6.943673,
        "p99_ms": 8.467576,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.943266,
            "p95_ms": 6.943673,
            "p99_ms": 8.467576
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
        "p50_ms": 26.662246,
        "p95_ms": 41.269776,
        "p99_ms": 51.279508,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.662246,
            "p95_ms": 41.269776,
            "p99_ms": 51.279508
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.315352,
    "sql_cumulative_exec_ms": 1907.6076679999999,
    "max_statement_exec_ms": 8.32304,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 132,
        "mean_ms": 0.5932487121212121,
        "median_ms": 0.5083880000000001,
        "max_ms": 2.269218
      },
      "passport-compute:decode": {
        "count": 132,
        "mean_ms": 0.4898867727272727,
        "median_ms": 0.39927199999999996,
        "max_ms": 2.184612
      },
      "passport-compute:serialize": {
        "count": 132,
        "mean_ms": 0.1017135,
        "median_ms": 0.0876005,
        "max_ms": 0.374367
      },
      "passport-compute:finish": {
        "count": 132,
        "mean_ms": 0.0003300530303030303,
        "median_ms": 0.00028700000000000004,
        "max_ms": 0.0007430000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.21794337,
        "median_ms": 4.88354,
        "max_ms": 18.965188
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.448130728,
        "median_ms": 0.400806,
        "max_ms": 2.929223
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.05951757,
        "median_ms": 0.993507,
        "max_ms": 3.487879
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.7564691139999999,
        "median_ms": 0.6812914999999999,
        "max_ms": 4.946070000000001
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.028892972,
        "median_ms": 0.9232500000000001,
        "max_ms": 4.3262789999999995
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.922654632,
        "median_ms": 1.7781785,
        "max_ms": 9.132272
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000993738,
        "median_ms": 0.0006975,
        "max_ms": 0.034777999999999996
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.668652454,
        "median_ms": 5.2907075,
        "max_ms": 20.065528
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.005652536,
        "median_ms": 0.00402,
        "max_ms": 0.16142700000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.16675941,
        "median_ms": 0.13408199999999998,
        "max_ms": 2.566066
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.26535954,
        "median_ms": 4.9318919999999995,
        "max_ms": 19.058508
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.226731658,
        "median_ms": 0.179973,
        "max_ms": 3.324073
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002938676,
        "median_ms": 0.002707,
        "max_ms": 0.033384
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.214094884,
        "median_ms": 5.7836655,
        "max_ms": 21.486663999999998
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000769642,
        "median_ms": 0.00066,
        "max_ms": 0.035674
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.140403874,
        "median_ms": 0.1312795,
        "max_ms": 1.0219669999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029870516,
        "median_ms": 0.024302999999999998,
        "max_ms": 0.12745599999999999
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.276790694,
        "median_ms": 0.231869,
        "max_ms": 2.516106
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.75188958,
        "median_ms": 5.381893,
        "max_ms": 20.145979
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013191342,
        "median_ms": 0.0111885,
        "max_ms": 0.266241
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.90164919,
        "median_ms": 6.407719,
        "max_ms": 25.101322999999997
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.044142002,
        "median_ms": 0.035457,
        "max_ms": 1.320613
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.60897693,
        "median_ms": 0.5534985000000001,
        "max_ms": 3.5588759999999997
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.248158724,
        "median_ms": 5.821979499999999,
        "max_ms": 21.505881000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.559608377,
    "goodput_successful_per_second": 280.92978049534463,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.090469000000001,
        "p95_ms": 7.523782,
        "p99_ms": 8.613536999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.090469000000001,
            "p95_ms": 7.523782,
            "p99_ms": 8.613536999999999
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
        "p50_ms": 26.529602999999998,
        "p95_ms": 43.155565,
        "p99_ms": 50.401559999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.529602999999998,
            "p95_ms": 43.155565,
            "p99_ms": 50.401559999999996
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.302738,
    "sql_cumulative_exec_ms": 1885.2104609999997,
    "max_statement_exec_ms": 7.725054,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 131,
        "mean_ms": 0.5970948854961832,
        "median_ms": 0.554425,
        "max_ms": 1.314899
      },
      "passport-compute:decode": {
        "count": 131,
        "mean_ms": 0.4835524427480916,
        "median_ms": 0.446135,
        "max_ms": 0.994532
      },
      "passport-compute:serialize": {
        "count": 131,
        "mean_ms": 0.11231796946564886,
        "median_ms": 0.089467,
        "max_ms": 0.52427
      },
      "passport-compute:finish": {
        "count": 131,
        "mean_ms": 0.0003460763358778626,
        "median_ms": 0.00031600000000000004,
        "max_ms": 0.000797
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.192834822,
        "median_ms": 4.8327575,
        "max_ms": 18.871189
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.44320834,
        "median_ms": 0.40669500000000003,
        "max_ms": 3.1195060000000003
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.05731246,
        "median_ms": 0.9819325000000001,
        "max_ms": 3.743448
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.741207978,
        "median_ms": 0.676026,
        "max_ms": 3.396412
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.054445582,
        "median_ms": 0.943429,
        "max_ms": 4.52511
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.894235614,
        "median_ms": 1.7466465000000002,
        "max_ms": 8.502761
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000876144,
        "median_ms": 0.0007185,
        "max_ms": 0.003067
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.66331336,
        "median_ms": 5.2525135,
        "max_ms": 19.900629
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004660748,
        "median_ms": 0.0038870000000000003,
        "max_ms": 0.139561
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.161952818,
        "median_ms": 0.1331795,
        "max_ms": 2.684245
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.24802607,
        "median_ms": 4.884589500000001,
        "max_ms": 18.902010999999998
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.244344632,
        "median_ms": 0.1980005,
        "max_ms": 2.529816
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00299207,
        "median_ms": 0.0027264999999999998,
        "max_ms": 0.061368
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.203545104,
        "median_ms": 5.7279285,
        "max_ms": 21.155655999999997
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00085707,
        "median_ms": 0.000766,
        "max_ms": 0.019982
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.142392604,
        "median_ms": 0.1323875,
        "max_ms": 1.3159070000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030615346,
        "median_ms": 0.025789,
        "max_ms": 0.212113
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.270742958,
        "median_ms": 0.22860350000000002,
        "max_ms": 2.548205
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.74544425,
        "median_ms": 5.329758,
        "max_ms": 19.982315
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01214091,
        "median_ms": 0.0107435,
        "max_ms": 0.063891
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.921589606,
        "median_ms": 6.3977699999999995,
        "max_ms": 24.812647000000002
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039112254,
        "median_ms": 0.034578,
        "max_ms": 0.275009
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.645102108,
        "median_ms": 0.5684009999999999,
        "max_ms": 3.596634
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.236932814,
        "median_ms": 5.76795,
        "max_ms": 21.180609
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
    "goodput_ratio": 1.0189743335798243,
    "p99_ratio": {
      "read": 0.9437180964258318,
      "write": 0.8990611558315517
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0490946508134908,
    "p99_ratio": {
      "read": 1.1705855344675227,
      "write": 0.9768948180102195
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
    "wall_seconds": 3.518697588,
    "goodput_successful_per_second": 284.1960626029224,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.968814,
        "p95_ms": 10.111347,
        "p99_ms": 12.810281,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.968814,
            "p95_ms": 10.111347,
            "p99_ms": 12.810281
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
        "p50_ms": 108.12809299999999,
        "p95_ms": 117.47300200000001,
        "p99_ms": 226.365788,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 108.12809299999999,
            "p95_ms": 117.47300200000001,
            "p99_ms": 226.365788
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.975931,
    "sql_cumulative_exec_ms": 1653.6789700000002,
    "max_statement_exec_ms": 8.661346,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.6092303684210526,
        "median_ms": 0.5478095000000001,
        "max_ms": 1.13302
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.4921491052631579,
        "median_ms": 0.4248635,
        "max_ms": 1.018876
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.1159352105263158,
        "median_ms": 0.09700249999999999,
        "max_ms": 0.228818
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.0003215263157894737,
        "median_ms": 0.00030199999999999997,
        "max_ms": 0.000567
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 4.91107757,
        "median_ms": 4.561745,
        "max_ms": 23.718313000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.412628376,
        "median_ms": 0.365954,
        "max_ms": 4.749797
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.010066182,
        "median_ms": 0.9383565,
        "max_ms": 6.7961089999999995
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.701677496,
        "median_ms": 0.6408465,
        "max_ms": 3.3864530000000004
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.932341172,
        "median_ms": 0.8385715,
        "max_ms": 4.402269
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.852168712,
        "median_ms": 1.7337155000000002,
        "max_ms": 9.799455
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000833326,
        "median_ms": 0.0006305,
        "max_ms": 0.004098
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.413752682,
        "median_ms": 5.0178015,
        "max_ms": 25.743222
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.126326976,
        "median_ms": 0.103262,
        "max_ms": 1.776218
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.11743563,
        "median_ms": 0.095446,
        "max_ms": 2.3284339999999997
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 4.958183824,
        "median_ms": 4.6071425,
        "max_ms": 23.785617
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.20754983800000001,
        "median_ms": 0.178709,
        "max_ms": 2.052898
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003031796,
        "median_ms": 0.0027285,
        "max_ms": 0.099688
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.00853166,
        "median_ms": 5.5841335,
        "max_ms": 27.120824000000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00110213,
        "median_ms": 0.0007915,
        "max_ms": 0.058102
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.136446766,
        "median_ms": 0.127668,
        "max_ms": 0.613082
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029087294,
        "median_ms": 0.024619000000000002,
        "max_ms": 0.43459899999999996
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.330295046,
        "median_ms": 0.29401,
        "max_ms": 3.562502
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.498122776,
        "median_ms": 5.106316,
        "max_ms": 25.876364
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011891714,
        "median_ms": 0.010644,
        "max_ms": 0.084924
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.84064004,
        "median_ms": 6.377826499999999,
        "max_ms": 31.098395
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.045326488,
        "median_ms": 0.035127,
        "max_ms": 0.376139
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.751825238,
        "median_ms": 0.676089,
        "max_ms": 5.123882
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.043105752,
        "median_ms": 5.621186999999999,
        "max_ms": 27.173615
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.587338783,
    "goodput_successful_per_second": 278.7581715835953,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.312901,
        "p95_ms": 9.188492,
        "p99_ms": 10.552325,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.312901,
            "p95_ms": 9.188492,
            "p99_ms": 10.552325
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
        "p50_ms": 110.802036,
        "p95_ms": 117.73244600000001,
        "p99_ms": 209.408132,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.802036,
            "p95_ms": 117.73244600000001,
            "p99_ms": 209.408132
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.072424,
    "sql_cumulative_exec_ms": 1666.1998889999986,
    "max_statement_exec_ms": 9.917417,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 39,
        "mean_ms": 0.6625070512820512,
        "median_ms": 0.618253,
        "max_ms": 1.563215
      },
      "passport-compute:decode": {
        "count": 39,
        "mean_ms": 0.5460859743589743,
        "median_ms": 0.509797,
        "max_ms": 1.433076
      },
      "passport-compute:serialize": {
        "count": 39,
        "mean_ms": 0.11514010256410256,
        "median_ms": 0.093336,
        "max_ms": 0.253221
      },
      "passport-compute:finish": {
        "count": 39,
        "mean_ms": 0.00043374358974358974,
        "median_ms": 0.000443,
        "max_ms": 0.000643
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.006298622,
        "median_ms": 4.791408499999999,
        "max_ms": 22.72946
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.408530784,
        "median_ms": 0.3866195,
        "max_ms": 1.979603
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.016520742,
        "median_ms": 0.9692215000000001,
        "max_ms": 3.6062809999999996
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.70994781,
        "median_ms": 0.6576424999999999,
        "max_ms": 2.953027
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.978025568,
        "median_ms": 0.8959775,
        "max_ms": 5.687143000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.891000056,
        "median_ms": 1.7674485,
        "max_ms": 10.880056000000002
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000942058,
        "median_ms": 0.0007099999999999999,
        "max_ms": 0.027769000000000002
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.509278662,
        "median_ms": 5.244384500000001,
        "max_ms": 23.596483000000003
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.12978113,
        "median_ms": 0.11072099999999999,
        "max_ms": 1.98526
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.114617552,
        "median_ms": 0.0996565,
        "max_ms": 1.5566950000000002
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.062118118,
        "median_ms": 4.835143,
        "max_ms": 22.791985
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.198350982,
        "median_ms": 0.18400299999999997,
        "max_ms": 1.383334
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0031304,
        "median_ms": 0.002739,
        "max_ms": 0.087006
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.12876501,
        "median_ms": 5.833080000000001,
        "max_ms": 26.493735
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000829798,
        "median_ms": 0.000715,
        "max_ms": 0.023657
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.145618994,
        "median_ms": 0.1368415,
        "max_ms": 0.57863
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030157644,
        "median_ms": 0.026064499999999997,
        "max_ms": 0.127522
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.34278619,
        "median_ms": 0.311201,
        "max_ms": 2.591604
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.596053546,
        "median_ms": 5.326969500000001,
        "max_ms": 23.658381
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01205606,
        "median_ms": 0.010521500000000001,
        "max_ms": 0.152628
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.96259946,
        "median_ms": 6.637708,
        "max_ms": 30.668951
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041047726,
        "median_ms": 0.036047499999999996,
        "max_ms": 0.372923
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.751432012,
        "median_ms": 0.678014,
        "max_ms": 4.1931069999999995
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.169612716,
        "median_ms": 5.8838535,
        "max_ms": 26.515217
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
    "wall_seconds": 3.453175877,
    "goodput_successful_per_second": 289.5884934968228,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.827345,
        "p95_ms": 10.831904,
        "p99_ms": 12.089294,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.827345,
            "p95_ms": 10.831904,
            "p99_ms": 12.089294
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
        "p50_ms": 106.152507,
        "p95_ms": 115.127239,
        "p99_ms": 203.516687,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 106.152507,
            "p95_ms": 115.127239,
            "p99_ms": 203.516687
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.009935,
    "sql_cumulative_exec_ms": 1678.3308390000002,
    "max_statement_exec_ms": 9.756582,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.5949197368421052,
        "median_ms": 0.48490900000000003,
        "max_ms": 3.1475869999999997
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.49442831578947366,
        "median_ms": 0.3929895,
        "max_ms": 3.0262539999999998
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.09931228947368421,
        "median_ms": 0.0911855,
        "max_ms": 0.201736
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.0003874736842105263,
        "median_ms": 0.000352,
        "max_ms": 0.000665
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.050198508,
        "median_ms": 4.7366475,
        "max_ms": 22.520068000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.43708538,
        "median_ms": 0.394652,
        "max_ms": 4.42586
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.018294862,
        "median_ms": 0.9714075,
        "max_ms": 2.669035
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.724877442,
        "median_ms": 0.663292,
        "max_ms": 4.049255
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.98800717,
        "median_ms": 0.9102969999999999,
        "max_ms": 7.041961000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.87920408,
        "median_ms": 1.7556469999999997,
        "max_ms": 10.982539
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000939008,
        "median_ms": 0.000725,
        "max_ms": 0.024699
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.501277734,
        "median_ms": 5.158386,
        "max_ms": 24.899258
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.00461183,
        "median_ms": 0.003793,
        "max_ms": 0.043425
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.160946092,
        "median_ms": 0.135673,
        "max_ms": 2.294034
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.099496294,
        "median_ms": 4.789607999999999,
        "max_ms": 22.56583
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.230748762,
        "median_ms": 0.19625550000000003,
        "max_ms": 3.694595
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.004238104,
        "median_ms": 0.0026750000000000003,
        "max_ms": 0.591983
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.029898286,
        "median_ms": 5.668544499999999,
        "max_ms": 25.797948
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000869364,
        "median_ms": 0.0006644999999999999,
        "max_ms": 0.022209
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14081470199999999,
        "median_ms": 0.13197299999999998,
        "max_ms": 1.218539
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.02936627,
        "median_ms": 0.0244285,
        "max_ms": 0.179783
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.260783518,
        "median_ms": 0.2192695,
        "max_ms": 2.787233
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.583967598,
        "median_ms": 5.23231,
        "max_ms": 25.027858
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012951260000000001,
        "median_ms": 0.010533500000000001,
        "max_ms": 0.477323
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.713471438,
        "median_ms": 6.31338,
        "max_ms": 29.066737
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04174041,
        "median_ms": 0.0355975,
        "max_ms": 0.252317
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.60645247,
        "median_ms": 0.550583,
        "max_ms": 4.260114
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.06486062,
        "median_ms": 5.6936420000000005,
        "max_ms": 25.824977
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.419461514,
    "goodput_successful_per_second": 292.44370667889905,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.051967,
        "p95_ms": 10.183042,
        "p99_ms": 12.352399,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.051967,
            "p95_ms": 10.183042,
            "p99_ms": 12.352399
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
        "p50_ms": 104.545832,
        "p95_ms": 117.55212800000001,
        "p99_ms": 204.56971900000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 104.545832,
            "p95_ms": 117.55212800000001,
            "p99_ms": 204.56971900000002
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 4.827249,
    "sql_cumulative_exec_ms": 1671.6299049999998,
    "max_statement_exec_ms": 9.768696,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "passport-compute:total": {
        "count": 38,
        "mean_ms": 0.6387116842105264,
        "median_ms": 0.5874064999999999,
        "max_ms": 2.229594
      },
      "passport-compute:decode": {
        "count": 38,
        "mean_ms": 0.507141552631579,
        "median_ms": 0.450037,
        "max_ms": 2.140242
      },
      "passport-compute:serialize": {
        "count": 38,
        "mean_ms": 0.13026281578947368,
        "median_ms": 0.1036475,
        "max_ms": 0.598671
      },
      "passport-compute:finish": {
        "count": 38,
        "mean_ms": 0.00040789473684210524,
        "median_ms": 0.0003685,
        "max_ms": 0.0006940000000000001
      },
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.026954722,
        "median_ms": 4.688579000000001,
        "max_ms": 22.666249999999998
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.424665106,
        "median_ms": 0.39012650000000004,
        "max_ms": 2.389521
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.024291938,
        "median_ms": 0.957953,
        "max_ms": 5.593275
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.716002534,
        "median_ms": 0.659527,
        "max_ms": 3.803331
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 0.994792128,
        "median_ms": 0.891505,
        "max_ms": 7.345728
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.864892058,
        "median_ms": 1.7421735,
        "max_ms": 11.823893
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000999536,
        "median_ms": 0.0007080000000000001,
        "max_ms": 0.031745999999999996
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 5.462729108,
        "median_ms": 5.0682755,
        "max_ms": 24.46442
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.004342956,
        "median_ms": 0.003669,
        "max_ms": 0.051131
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.145567936,
        "median_ms": 0.13067600000000001,
        "max_ms": 1.375237
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.074882716,
        "median_ms": 4.724807,
        "max_ms": 22.705185
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.233628034,
        "median_ms": 0.187228,
        "max_ms": 3.248849
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.003083258,
        "median_ms": 0.0027565000000000003,
        "max_ms": 0.080388
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 5.967698802,
        "median_ms": 5.563058,
        "max_ms": 24.906496999999998
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000824016,
        "median_ms": 0.0007080000000000001,
        "max_ms": 0.027452
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.140398372,
        "median_ms": 0.131953,
        "max_ms": 1.0185540000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.029011616,
        "median_ms": 0.025480000000000003,
        "max_ms": 0.125109
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.240918494,
        "median_ms": 0.213727,
        "max_ms": 1.9873500000000002
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 5.54313022,
        "median_ms": 5.1473215,
        "max_ms": 24.529713
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012245364,
        "median_ms": 0.010484,
        "max_ms": 0.10312
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 6.643821482,
        "median_ms": 6.228352000000001,
        "max_ms": 26.613431
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.039358064,
        "median_ms": 0.034415,
        "max_ms": 0.341389
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.603049698,
        "median_ms": 0.5417105,
        "max_ms": 3.535723
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.001016918,
        "median_ms": 5.6070554999999995,
        "max_ms": 24.925245
      }
    },
    "profile_dropped": 0
  }
]
```
