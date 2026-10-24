# write-attribution-diagnostic-supported

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/32 | 110.984 → 108.158 (-2.55%) | — | 354.035 → 364.886 (+3.06%) |
| mix/32 | 122.270 → 215.343 (+76.12%) | 598.562 → 26.199 (-95.62%) | 276.002 → 381.704 (+38.30%) |

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9680440675648266,
    "p99_ratio": {
      "write": 1.0970595262360456
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9548782143734273,
    "p99_ratio": {
      "write": 0.9954699923886828
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9931820112465762,
    "p99_ratio": {
      "write": 1.0400143055227
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9842280856540448,
    "p99_ratio": {
      "write": 1.0260080008579997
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
    "wall_seconds": 19.128424637001444,
    "goodput_successful_per_second": 104.55644089640612,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 307.5057450005261,
        "p95_ms": 356.1553589970572,
        "p99_ms": 362.3131120002654,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 307.5057450005261,
            "p95_ms": 356.1553589970572,
            "p99_ms": 362.3131120002654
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
    "cgroup_cpu_seconds": 22.84474,
    "sql_cumulative_exec_ms": 11128.718123000002,
    "max_statement_exec_ms": 10.795193999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 18.50883180499659,
    "goodput_successful_per_second": 108.05652247918131,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 287.46665099970414,
        "p95_ms": 353.73079700002563,
        "p99_ms": 371.86361299973214,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 287.46665099970414,
            "p95_ms": 353.73079700002563,
            "p99_ms": 371.86361299973214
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
    "cgroup_cpu_seconds": 22.320251,
    "sql_cumulative_exec_ms": 10488.088954000004,
    "max_statement_exec_ms": 12.39007,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.55758446300024,
    "goodput_successful_per_second": 113.91088587468712,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 277.64190300149494,
        "p95_ms": 336.86458600277547,
        "p99_ms": 345.75749400028144,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 277.64190300149494,
            "p95_ms": 336.86458600277547,
            "p99_ms": 345.75749400028144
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
    "cgroup_cpu_seconds": 21.409687,
    "sql_cumulative_exec_ms": 9607.929215999993,
    "max_statement_exec_ms": 10.224929000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 16.905486643001495,
    "goodput_successful_per_second": 118.30478721107721,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 258.0792670014489,
        "p95_ms": 321.65456100119627,
        "p99_ms": 340.10561000104644,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 258.0792670014489,
            "p95_ms": 321.65456100119627,
            "p99_ms": 340.10561000104644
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
    "cgroup_cpu_seconds": 20.472039,
    "sql_cumulative_exec_ms": 8603.885354999997,
    "max_statement_exec_ms": 12.234863,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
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
    "wall_seconds": 19.75986969799851,
    "goodput_successful_per_second": 101.21524233545837,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 321.2500789995829,
        "p95_ms": 375.05516699820873,
        "p99_ms": 397.4790510001185,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 321.2500789995829,
            "p95_ms": 375.05516699820873,
            "p99_ms": 397.4790510001185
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
    "cgroup_cpu_seconds": 23.614755,
    "sql_cumulative_exec_ms": 11897.743612999999,
    "max_statement_exec_ms": 9.397485000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 19.383447570999124,
    "goodput_successful_per_second": 103.18081923632276,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 319.33240400030627,
        "p95_ms": 362.299296000856,
        "p99_ms": 370.17906800247147,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 319.33240400030627,
            "p95_ms": 362.299296000856,
            "p99_ms": 370.17906800247147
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
    "cgroup_cpu_seconds": 23.107647,
    "sql_cumulative_exec_ms": 11687.239827999994,
    "max_statement_exec_ms": 12.653379,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.67811364299996,
    "goodput_successful_per_second": 113.13424273590097,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 271.674138999515,
        "p95_ms": 346.50470899941865,
        "p99_ms": 359.59274000197183,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 271.674138999515,
            "p95_ms": 346.50470899941865,
            "p99_ms": 359.59274000197183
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
    "cgroup_cpu_seconds": 21.397678,
    "sql_cumulative_exec_ms": 9483.018078000006,
    "max_statement_exec_ms": 8.61096,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.17639121400134,
    "goodput_successful_per_second": 116.43889424046765,
    "per_kind": {
      "write": {
        "offered": 2000,
        "statuses": {
          "200": 2000
        },
        "p50_ms": 263.72843199715135,
        "p95_ms": 338.33363000303507,
        "p99_ms": 348.9510769977642,
        "by_outcome": {
          "success": {
            "count": 2000,
            "p50_ms": 263.72843199715135,
            "p95_ms": 338.33363000303507,
            "p99_ms": 348.9510769977642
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
    "cgroup_cpu_seconds": 21.00792,
    "sql_cumulative_exec_ms": 8972.821446,
    "max_statement_exec_ms": 10.640343999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  }
]
```

## mix/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 2.129914381550167,
    "p99_ratio": {
      "read": 0.02613039989821781,
      "write": 0.7012609762363691
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.912603266302947,
    "p99_ratio": {
      "read": 0.04213325994369239,
      "write": 1.3716267584894404
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.6433098578325283,
    "p99_ratio": {
      "read": 0.04498732722154829,
      "write": 1.2881710193502391
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2475719233053666,
    "p99_ratio": {
      "read": 0.06417331183177483,
      "write": 1.5527722967022841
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
    "wall_seconds": 17.236683215000085,
    "goodput_successful_per_second": 116.03160393755546,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 291.6866910018143,
        "p95_ms": 799.9849369989533,
        "p99_ms": 981.0803930013208,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 291.6866910018143,
            "p95_ms": 799.9849369989533,
            "p99_ms": 981.0803930013208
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
        "p50_ms": 190.50508400323451,
        "p95_ms": 473.32074800215196,
        "p99_ms": 574.9534989990934,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 190.50508400323451,
            "p95_ms": 473.32074800215196,
            "p99_ms": 574.9534989990934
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
    "cpu_throttled_ms": 1219.229,
    "cgroup_cpu_seconds": 33.907222,
    "sql_cumulative_exec_ms": 22465.945060000024,
    "max_statement_exec_ms": 148.009233,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 17.534447293000994,
    "goodput_successful_per_second": 114.06119432109588,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 344.54806199937593,
        "p95_ms": 544.3917039992812,
        "p99_ms": 635.1664940011688,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 344.54806199937593,
            "p95_ms": 544.3917039992812,
            "p99_ms": 635.1664940011688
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
        "p50_ms": 198.46375399720273,
        "p95_ms": 265.55068099696655,
        "p99_ms": 285.6527969997842,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 198.46375399720273,
            "p95_ms": 265.55068099696655,
            "p99_ms": 285.6527969997842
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
    "cpu_throttled_ms": 4136.547,
    "cgroup_cpu_seconds": 50.908793,
    "sql_cumulative_exec_ms": 87174.039587,
    "max_statement_exec_ms": 630.765304,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 15.563085423000302,
    "goodput_successful_per_second": 128.50922202381855,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 299.99427900111186,
        "p95_ms": 515.7148500002222,
        "p99_ms": 561.9568789988989,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 299.99427900111186,
            "p95_ms": 515.7148500002222,
            "p99_ms": 561.9568789988989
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
        "p50_ms": 197.05766700280947,
        "p95_ms": 247.13375499777612,
        "p99_ms": 266.3502880022861,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 197.05766700280947,
            "p95_ms": 247.13375499777612,
            "p99_ms": 266.3502880022861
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
    "cpu_throttled_ms": 2310.718,
    "cgroup_cpu_seconds": 42.405428,
    "sql_cumulative_exec_ms": 56336.55499199991,
    "max_statement_exec_ms": 549.655695,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 11.740122092996899,
    "goodput_successful_per_second": 170.3559796190723,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 194.04010099970037,
        "p95_ms": 352.4095410029986,
        "p99_ms": 443.38959899687325,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 194.04010099970037,
            "p95_ms": 352.4095410029986,
            "p99_ms": 443.38959899687325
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
        "p50_ms": 159.579428996949,
        "p95_ms": 197.01767500009737,
        "p99_ms": 239.31330999766942,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 159.579428996949,
            "p95_ms": 197.01767500009737,
            "p99_ms": 239.31330999766942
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
    "cpu_throttled_ms": 724.093,
    "cgroup_cpu_seconds": 22.714147,
    "sql_cumulative_exec_ms": 16610.36623600001,
    "max_statement_exec_ms": 56.290456000000006,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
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
    "wall_seconds": 8.092664833999152,
    "goodput_successful_per_second": 247.13738194093233,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.866868998069549,
        "p95_ms": 22.60069600015413,
        "p99_ms": 25.6360230014252,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.866868998069549,
            "p95_ms": 22.60069600015413,
            "p99_ms": 25.6360230014252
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
        "p50_ms": 116.86895100137917,
        "p95_ms": 169.3275489997177,
        "p99_ms": 403.1924519986205,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 116.86895100137917,
            "p95_ms": 169.3275489997177,
            "p99_ms": 403.1924519986205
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
    "cgroup_cpu_seconds": 11.764063,
    "sql_cumulative_exec_ms": 3882.327936999997,
    "max_statement_exec_ms": 9.716615,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 9.167843432001973,
    "goodput_successful_per_second": 218.15381281694314,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.078452001034748,
        "p95_ms": 23.362253999948734,
        "p99_ms": 26.761634999274975,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.078452001034748,
            "p95_ms": 23.362253999948734,
            "p99_ms": 26.761634999274975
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
        "p50_ms": 135.1502880024782,
        "p95_ms": 171.19986900070217,
        "p99_ms": 391.80902000225615,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 135.1502880024782,
            "p95_ms": 171.19986900070217,
            "p99_ms": 391.80902000225615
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
    "cgroup_cpu_seconds": 13.149257,
    "sql_cumulative_exec_ms": 5274.681575999998,
    "max_statement_exec_ms": 10.976245,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 9.470572666999942,
    "goodput_successful_per_second": 211.18047137413006,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.031725997687317,
        "p95_ms": 22.70844599843258,
        "p99_ms": 25.28093799992348,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.031725997687317,
            "p95_ms": 22.70844599843258,
            "p99_ms": 25.28093799992348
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
        "p50_ms": 142.48835800026427,
        "p95_ms": 172.93870499997865,
        "p99_ms": 343.10472200013464,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 142.48835800026427,
            "p95_ms": 172.93870499997865,
            "p99_ms": 343.10472200013464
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
    "cgroup_cpu_seconds": 13.3723,
    "sql_cumulative_exec_ms": 5383.148963000003,
    "max_statement_exec_ms": 10.801846000000001,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 9.410376968000492,
    "goodput_successful_per_second": 212.53133713993586,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.7968889978074,
        "p95_ms": 23.633116998098558,
        "p99_ms": 28.453778999391943,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.7968889978074,
            "p95_ms": 23.633116998098558,
            "p99_ms": 28.453778999391943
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
        "p50_ms": 140.63220800017007,
        "p95_ms": 172.161745998892,
        "p99_ms": 371.5990779965068,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 140.63220800017007,
            "p95_ms": 172.161745998892,
            "p99_ms": 371.5990779965068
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
    "cgroup_cpu_seconds": 13.323016,
    "sql_cumulative_exec_ms": 5425.497461000002,
    "max_statement_exec_ms": 11.812092999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {},
    "profile_dropped": null
  }
]
```
