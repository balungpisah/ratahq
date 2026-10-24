# rootcause-diagnostic

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 134.381 → 133.756 (-0.46%) | — | 263.962 → 257.429 (-2.47%) |
| mix/8 | 184.394 → 237.436 (+28.77%) | 141.868 → 11.742 (-91.72%) | 87.087 → 79.959 (-8.18%) |
| mix/32 | 205.076 → 241.923 (+17.97%) | 319.018 → 25.304 (-92.07%) | 212.491 → 381.100 (+79.35%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0134109802904547,
    "p99_ratio": {
      "write": 0.9308125840509824
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9781677945670977,
    "p99_ratio": {
      "write": 1.0234157861700044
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
    "wall_seconds": 7.631283423997957,
    "goodput_successful_per_second": 131.03955710193102,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 241.96142900109407,
        "p95_ms": 259.5151960013027,
        "p99_ms": 274.5831989996077,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 241.96142900109407,
            "p95_ms": 259.5151960013027,
            "p99_ms": 274.5831989996077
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
    "cgroup_cpu_seconds": 9.682949,
    "sql_cumulative_exec_ms": 3292.565763,
    "max_statement_exec_ms": 10.768174,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.544180394,
        "median_ms": 6.404365,
        "max_ms": 23.114831
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000771846,
        "median_ms": 0.0006525,
        "max_ms": 0.038425
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.139821992,
        "median_ms": 0.13133699999999998,
        "max_ms": 0.6471709999999999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037818524,
        "median_ms": 0.0322505,
        "max_ms": 0.246022
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.384320689,
        "median_ms": 0.3574935,
        "max_ms": 2.462189
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.96944257,
        "median_ms": 5.8144855,
        "max_ms": 22.514526
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.010698465,
        "median_ms": 0.010059,
        "max_ms": 0.076585
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.441840476,
        "median_ms": 7.2667805,
        "max_ms": 24.170827999999997
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042096137,
        "median_ms": 0.0332655,
        "max_ms": 0.529296
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.811752313,
        "median_ms": 0.768003,
        "max_ms": 3.035831
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.587394032,
        "median_ms": 6.45172,
        "max_ms": 23.153857
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.2610312110009545,
    "goodput_successful_per_second": 137.72148486084623,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 229.74590199737577,
        "p95_ms": 248.7115919975622,
        "p99_ms": 253.34020200170926,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 229.74590199737577,
            "p95_ms": 248.7115919975622,
            "p99_ms": 253.34020200170926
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
    "cgroup_cpu_seconds": 9.307389,
    "sql_cumulative_exec_ms": 3105.8585529999987,
    "max_statement_exec_ms": 7.273517,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.196688723,
        "median_ms": 6.0346285,
        "max_ms": 18.23009
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000713209,
        "median_ms": 0.000627,
        "max_ms": 0.026289
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.144021109,
        "median_ms": 0.1330865,
        "max_ms": 1.1887880000000002
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037824534,
        "median_ms": 0.0325395,
        "max_ms": 0.21631999999999998
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.377850303,
        "median_ms": 0.348238,
        "max_ms": 2.4511860000000003
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.624359157,
        "median_ms": 5.465738,
        "max_ms": 16.581966
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.010650297,
        "median_ms": 0.009935,
        "max_ms": 0.128601
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.071004561,
        "median_ms": 6.917914,
        "max_ms": 21.916451
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041862376,
        "median_ms": 0.034375,
        "max_ms": 0.546078
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.788073642,
        "median_ms": 0.759706,
        "max_ms": 3.585191
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.240518861,
        "median_ms": 6.08364,
        "max_ms": 18.275769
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
    "wall_seconds": 7.530294789001346,
    "goodput_successful_per_second": 132.79692601949495,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 238.9435789991694,
        "p95_ms": 252.18398500146577,
        "p99_ms": 255.58549699780997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 238.9435789991694,
            "p95_ms": 252.18398500146577,
            "p99_ms": 255.58549699780997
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
    "cgroup_cpu_seconds": 9.515295,
    "sql_cumulative_exec_ms": 3239.4686959999985,
    "max_statement_exec_ms": 6.018425,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.42396042,
        "median_ms": 6.2356929999999995,
        "max_ms": 16.984525
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000975618,
        "median_ms": 0.000803,
        "max_ms": 0.058358
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.147333007,
        "median_ms": 0.1338085,
        "max_ms": 2.806948
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037668217,
        "median_ms": 0.032447000000000004,
        "max_ms": 0.333433
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.354357462,
        "median_ms": 0.3293915,
        "max_ms": 2.108095
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.870499389,
        "median_ms": 5.709751000000001,
        "max_ms": 15.369435000000001
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.011892947,
        "median_ms": 0.010833,
        "max_ms": 0.098898
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.337609738,
        "median_ms": 7.1361705,
        "max_ms": 21.887851
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.042137118,
        "median_ms": 0.034819,
        "max_ms": 0.5585479999999999
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.827711514,
        "median_ms": 0.792126,
        "max_ms": 4.680905
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.467169376,
        "median_ms": 6.274719,
        "max_ms": 17.031494000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.423093718000018,
    "goodput_successful_per_second": 134.7147211108399,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 236.15628900006413,
        "p95_ms": 252.9649559983227,
        "p99_ms": 259.272362000047,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 236.15628900006413,
            "p95_ms": 252.9649559983227,
            "p99_ms": 259.272362000047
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
    "cgroup_cpu_seconds": 9.382871,
    "sql_cumulative_exec_ms": 3228.5851879999987,
    "max_statement_exec_ms": 7.423132,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.326425751,
        "median_ms": 6.156670500000001,
        "max_ms": 17.419871999999998
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000922929,
        "median_ms": 0.0007285,
        "max_ms": 0.057969
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.141923305,
        "median_ms": 0.13260149999999998,
        "max_ms": 0.600168
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.037737682,
        "median_ms": 0.032304,
        "max_ms": 0.949369
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.341220329,
        "median_ms": 0.3184885,
        "max_ms": 2.07884
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.79098804,
        "median_ms": 5.608554,
        "max_ms": 15.874303999999999
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.01244341,
        "median_ms": 0.010935,
        "max_ms": 0.45208200000000004
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.230506149,
        "median_ms": 7.0420370000000005,
        "max_ms": 20.976892
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.044279556,
        "median_ms": 0.035106,
        "max_ms": 1.044894
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.817497573,
        "median_ms": 0.7760785,
        "max_ms": 3.4843159999999997
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.36816009,
        "median_ms": 6.196286499999999,
        "max_ms": 17.452089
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
    "goodput_ratio": 1.4274740402185748,
    "p99_ratio": {
      "read": 0.05892734590291908,
      "write": 0.5759474386207059
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1727337378089426,
    "p99_ratio": {
      "read": 0.13918129428425022,
      "write": 1.8030872516825067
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
    "wall_seconds": 6.010569435999059,
    "goodput_successful_per_second": 166.37358750249308,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 57.78008699780912,
        "p95_ms": 130.89700400087168,
        "p99_ms": 199.4531710006413,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 57.78008699780912,
            "p95_ms": 130.89700400087168,
            "p99_ms": 199.4531710006413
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
        "p50_ms": 35.54770899791038,
        "p95_ms": 87.25387800222961,
        "p99_ms": 125.60132600265206,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 35.54770899791038,
            "p95_ms": 87.25387800222961,
            "p99_ms": 125.60132600265206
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.893798,
    "sql_cumulative_exec_ms": 3480.397333999998,
    "max_statement_exec_ms": 97.722927,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 8.753359676,
        "median_ms": 6.962484,
        "max_ms": 113.981484
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.002575148,
        "median_ms": 0.0006619999999999999,
        "max_ms": 0.840526
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.17181489,
        "median_ms": 0.1384935,
        "max_ms": 2.542173
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.043160292,
        "median_ms": 0.033340999999999996,
        "max_ms": 0.405556
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.819193126,
        "median_ms": 0.39540000000000003,
        "max_ms": 92.025377
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.695320018,
        "median_ms": 6.294793,
        "max_ms": 63.655618
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.019714492,
        "median_ms": 0.009884500000000001,
        "max_ms": 0.502622
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 10.35398366,
        "median_ms": 8.294558,
        "max_ms": 116.137668
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.048613742,
        "median_ms": 0.0302355,
        "max_ms": 2.040513
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.49686521,
        "median_ms": 0.9266995,
        "max_ms": 22.11007
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 8.807930758,
        "median_ms": 7.0122475,
        "max_ms": 114.033734
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.940381648000766,
    "goodput_successful_per_second": 202.4135120015823,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 57.60365199967055,
        "p95_ms": 75.20598400151357,
        "p99_ms": 84.28261899825884,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 57.60365199967055,
            "p95_ms": 75.20598400151357,
            "p99_ms": 84.28261899825884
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
        "p50_ms": 34.92856899902108,
        "p95_ms": 41.38308500114363,
        "p99_ms": 48.571679999440676,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 34.92856899902108,
            "p95_ms": 41.38308500114363,
            "p99_ms": 48.571679999440676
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 7.732029,
    "sql_cumulative_exec_ms": 2830.155884999999,
    "max_statement_exec_ms": 10.913025999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.114211812,
        "median_ms": 6.8232135,
        "max_ms": 23.896576999999997
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00070462,
        "median_ms": 0.0006375,
        "max_ms": 0.034020999999999996
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.158044836,
        "median_ms": 0.13675500000000002,
        "max_ms": 1.8803839999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.039984316,
        "median_ms": 0.032741,
        "max_ms": 0.27580299999999996
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.578711214,
        "median_ms": 0.39458150000000003,
        "max_ms": 10.121481
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.32433786,
        "median_ms": 6.0870940000000004,
        "max_ms": 22.615158
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011218156,
        "median_ms": 0.009655,
        "max_ms": 0.102707
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.41447394,
        "median_ms": 7.977933999999999,
        "max_ms": 26.111990000000002
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.054742118,
        "median_ms": 0.0292785,
        "max_ms": 2.507178
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.19276735,
        "median_ms": 0.8796455000000001,
        "max_ms": 5.209955
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.1664328600000005,
        "median_ms": 6.8846625,
        "max_ms": 23.939029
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
    "wall_seconds": 4.210633095000958,
    "goodput_successful_per_second": 237.4939771378424,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.275813000684138,
        "p95_ms": 9.912194997014012,
        "p99_ms": 11.75324599898886,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.275813000684138,
            "p95_ms": 9.912194997014012,
            "p99_ms": 11.75324599898886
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
        "p50_ms": 30.438181001954945,
        "p95_ms": 58.295017999626,
        "p99_ms": 72.33976199859171,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.438181001954945,
            "p95_ms": 58.295017999626,
            "p99_ms": 72.33976199859171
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.364694,
    "sql_cumulative_exec_ms": 2041.0124990000002,
    "max_statement_exec_ms": 8.449567,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.145751,
        "median_ms": 6.416879,
        "max_ms": 26.573066
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001014124,
        "median_ms": 0.0007815000000000001,
        "max_ms": 0.061727
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.144423138,
        "median_ms": 0.1326295,
        "max_ms": 0.543715
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.037114486,
        "median_ms": 0.0320545,
        "max_ms": 0.145389
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.394798434,
        "median_ms": 0.331932,
        "max_ms": 3.04148
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.553301018,
        "median_ms": 5.85957,
        "max_ms": 24.171263
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013809626,
        "median_ms": 0.01064,
        "max_ms": 0.554438
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.155405842,
        "median_ms": 7.3633375,
        "max_ms": 27.995247
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042329684,
        "median_ms": 0.034326999999999996,
        "max_ms": 0.719976
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.9241733639999999,
        "median_ms": 0.8173440000000001,
        "max_ms": 5.2023909999999995
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.18816513,
        "median_ms": 6.459612999999999,
        "max_ms": 26.602171000000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.212705312998878,
    "goodput_successful_per_second": 237.3771545126509,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.220192000910174,
        "p95_ms": 10.037118001491763,
        "p99_ms": 11.730563997844001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.220192000910174,
            "p95_ms": 10.037118001491763,
            "p99_ms": 11.730563997844001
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
        "p50_ms": 29.71818600053666,
        "p95_ms": 62.74622899945825,
        "p99_ms": 87.57897699979367,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.71818600053666,
            "p95_ms": 62.74622899945825,
            "p99_ms": 87.57897699979367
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.326615,
    "sql_cumulative_exec_ms": 2032.725759,
    "max_statement_exec_ms": 10.254339,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.215635494,
        "median_ms": 6.3198895,
        "max_ms": 66.96965300000001
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000803628,
        "median_ms": 0.0006995,
        "max_ms": 0.023521
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14412174,
        "median_ms": 0.13022899999999998,
        "max_ms": 1.026313
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.04133236,
        "median_ms": 0.032284499999999994,
        "max_ms": 2.106713
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.408353134,
        "median_ms": 0.32525499999999996,
        "max_ms": 5.371028
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.599724646,
        "median_ms": 5.783664,
        "max_ms": 66.31926
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.020141474,
        "median_ms": 0.0106645,
        "max_ms": 1.76641
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.223263004,
        "median_ms": 7.2289805000000005,
        "max_ms": 67.757476
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041908146,
        "median_ms": 0.033954,
        "max_ms": 0.585792
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.91833197,
        "median_ms": 0.802582,
        "max_ms": 4.583873
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.262387808,
        "median_ms": 6.3597850000000005,
        "max_ms": 67.005764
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
    "goodput_ratio": 1.1621904778079677,
    "p99_ratio": {
      "read": 0.07769712413105,
      "write": 2.013897244944732
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.197245589386537,
    "p99_ratio": {
      "read": 0.08104521356515304,
      "write": 1.6206257109376836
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
    "wall_seconds": 4.863918768998701,
    "goodput_successful_per_second": 205.5955388017022,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 210.532618999423,
        "p95_ms": 293.1322180011193,
        "p99_ms": 328.8226209988352,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 210.532618999423,
            "p95_ms": 293.1322180011193,
            "p99_ms": 328.8226209988352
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
        "p50_ms": 140.3011479997076,
        "p95_ms": 154.00157000112813,
        "p99_ms": 186.79680800050846,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 140.3011479997076,
            "p95_ms": 154.00157000112813,
            "p99_ms": 186.79680800050846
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 195.981,
    "cgroup_cpu_seconds": 8.235816,
    "sql_cumulative_exec_ms": 4088.573277000002,
    "max_statement_exec_ms": 31.445524000000002,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.107203434,
        "median_ms": 6.7812005,
        "max_ms": 24.600753
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.00096496,
        "median_ms": 0.0006320000000000001,
        "max_ms": 0.087295
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.159129284,
        "median_ms": 0.13865299999999997,
        "max_ms": 1.8506760000000002
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.038952066,
        "median_ms": 0.0331275,
        "max_ms": 0.153169
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.541902966,
        "median_ms": 0.38580499999999995,
        "max_ms": 5.651823
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.353614222,
        "median_ms": 6.1049565,
        "max_ms": 22.994378
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011349716,
        "median_ms": 0.010151499999999999,
        "max_ms": 0.085605
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.385758284,
        "median_ms": 7.8683125,
        "max_ms": 42.525509
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041498424,
        "median_ms": 0.030169500000000002,
        "max_ms": 2.5932630000000003
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.190584102,
        "median_ms": 0.8543244999999999,
        "max_ms": 17.849187999999998
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.1530798,
        "median_ms": 6.8244685,
        "max_ms": 24.640516
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.888602571001684,
    "goodput_successful_per_second": 204.55743445618205,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 210.73985799739603,
        "p95_ms": 288.72974299883936,
        "p99_ms": 309.212979998847,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 210.73985799739603,
            "p95_ms": 288.72974299883936,
            "p99_ms": 309.212979998847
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
        "p50_ms": 140.65581899922108,
        "p95_ms": 171.1334749998059,
        "p99_ms": 238.18596199998865,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 140.65581899922108,
            "p95_ms": 171.1334749998059,
            "p99_ms": 238.18596199998865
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 126.418,
    "cgroup_cpu_seconds": 8.342428,
    "sql_cumulative_exec_ms": 3878.1741660000002,
    "max_statement_exec_ms": 26.021262999999998,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.203434462,
        "median_ms": 6.7741875,
        "max_ms": 18.302142
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000887118,
        "median_ms": 0.0007145000000000001,
        "max_ms": 0.019475
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.15483872,
        "median_ms": 0.138888,
        "max_ms": 1.468059
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040062878,
        "median_ms": 0.033648,
        "max_ms": 0.253253
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.579512122,
        "median_ms": 0.39857549999999997,
        "max_ms": 7.972198
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.41576204,
        "median_ms": 6.069380000000001,
        "max_ms": 16.671707
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01102973,
        "median_ms": 0.010199,
        "max_ms": 0.06913
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.5476414,
        "median_ms": 7.7935075000000005,
        "max_ms": 37.544576000000006
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.044117678,
        "median_ms": 0.030870500000000002,
        "max_ms": 3.478144
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.254830834,
        "median_ms": 0.895354,
        "max_ms": 21.839480000000002
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.248089152,
        "median_ms": 6.814033,
        "max_ms": 18.375931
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
    "wall_seconds": 4.185130460002256,
    "goodput_successful_per_second": 238.9411774751368,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.997879002592526,
        "p95_ms": 20.095731000765227,
        "p99_ms": 25.548572000843706,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.997879002592526,
            "p95_ms": 20.095731000765227,
            "p99_ms": 25.548572000843706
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
        "p50_ms": 123.83643700013636,
        "p95_ms": 143.8267960002122,
        "p99_ms": 376.1895769966941,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 123.83643700013636,
            "p95_ms": 143.8267960002122,
            "p99_ms": 376.1895769966941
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 6.122831,
    "sql_cumulative_exec_ms": 1866.909880000001,
    "max_statement_exec_ms": 10.370315999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.156882942,
        "median_ms": 6.553056,
        "max_ms": 48.145013
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000917254,
        "median_ms": 0.0007379999999999999,
        "max_ms": 0.039782
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14776283,
        "median_ms": 0.13570200000000002,
        "max_ms": 1.367615
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.039278554,
        "median_ms": 0.0330795,
        "max_ms": 0.376629
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.39310892199999997,
        "median_ms": 0.330678,
        "max_ms": 7.579443
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.562399928,
        "median_ms": 6.005839,
        "max_ms": 43.75007
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.012120032,
        "median_ms": 0.0107605,
        "max_ms": 0.165079
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.157798058,
        "median_ms": 7.422079500000001,
        "max_ms": 55.207762
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.042479138,
        "median_ms": 0.0359,
        "max_ms": 0.440757
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.916978108,
        "median_ms": 0.8287015,
        "max_ms": 7.576966
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.197762692,
        "median_ms": 6.588813,
        "max_ms": 48.251109
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.0832078349994845,
    "goodput_successful_per_second": 244.90548617888962,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.115527999209007,
        "p95_ms": 20.145665999734774,
        "p99_ms": 25.06023200112395,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.115527999209007,
            "p95_ms": 20.145665999734774,
            "p99_ms": 25.06023200112395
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
        "p50_ms": 121.00835900128004,
        "p95_ms": 131.6344320002827,
        "p99_ms": 386.0102940016077,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.00835900128004,
            "p95_ms": 131.6344320002827,
            "p99_ms": 386.0102940016077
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20413,
      "largest_ordinary_authority_bytes": 20365,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 5.970586,
    "sql_cumulative_exec_ms": 1803.9070800000004,
    "max_statement_exec_ms": 11.454465,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.00497653,
        "median_ms": 6.332019,
        "max_ms": 49.339526
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001156992,
        "median_ms": 0.0008125000000000001,
        "max_ms": 0.088559
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.145203566,
        "median_ms": 0.131755,
        "max_ms": 1.668099
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.04097551,
        "median_ms": 0.032699000000000006,
        "max_ms": 1.32965
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.36804332,
        "median_ms": 0.3235815,
        "max_ms": 4.188858
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.436422576,
        "median_ms": 5.802436999999999,
        "max_ms": 44.984539
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.011701238,
        "median_ms": 0.0107165,
        "max_ms": 0.07541300000000001
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.971860038,
        "median_ms": 7.224007,
        "max_ms": 56.355673
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040471566,
        "median_ms": 0.035732,
        "max_ms": 0.439411
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.88435325,
        "median_ms": 0.7858935,
        "max_ms": 9.324293
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.046382318,
        "median_ms": 6.368919999999999,
        "max_ms": 49.361419
      }
    },
    "profile_dropped": 0
  }
]
```
