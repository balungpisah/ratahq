# write-stall-observation

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 226.238 → 238.363 (+5.36%) | 12.024 → 10.592 (-11.91%) | 80.274 → 71.109 (-11.42%) |
| write/8 | 134.849 → 136.505 (+1.23%) | — | 69.742 → 69.371 (-0.53%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9791126695851977,
    "p99_ratio": {
      "read": 0.8348469832475612,
      "write": 0.961303042643901
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.128923829504479,
    "p99_ratio": {
      "read": 0.08293268669021499,
      "write": 0.6636776701501492
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1595105358816185,
    "p99_ratio": {
      "read": 0.9363979434202766,
      "write": 0.7379323957322115
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.998106905905428,
    "p99_ratio": {
      "read": 1.153598870657496,
      "write": 1.0053689575744293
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
    "wall_seconds": 4.200127778,
    "goodput_successful_per_second": 238.08799466481375,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.4938519999999995,
        "p95_ms": 8.838825,
        "p99_ms": 11.306115,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.4938519999999995,
            "p95_ms": 8.838825,
            "p99_ms": 11.306115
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
        "p50_ms": 29.961125000000003,
        "p95_ms": 64.32951700000001,
        "p99_ms": 73.846762,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.961125000000003,
            "p95_ms": 64.32951700000001,
            "p99_ms": 73.846762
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
    "cgroup_cpu_seconds": 6.382309,
    "sql_cumulative_exec_ms": 2042.6792140000002,
    "max_statement_exec_ms": 10.947754,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.9762436,
        "median_ms": 5.3482325,
        "max_ms": 27.673492
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.406116498,
        "median_ms": 0.35143,
        "max_ms": 3.472148
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.272484216,
        "median_ms": 0.213072,
        "max_ms": 4.890322
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.970864984,
        "median_ms": 0.889507,
        "max_ms": 3.450539
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.19541824,
        "median_ms": 0.1462305,
        "max_ms": 2.98023
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.748918666,
        "median_ms": 0.6645435,
        "max_ms": 3.890844
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.357814626,
        "median_ms": 1.1265885,
        "max_ms": 9.420214
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.022951548,
        "median_ms": 1.824263,
        "max_ms": 10.849345999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000362104,
        "median_ms": 0.00028050000000000004,
        "max_ms": 0.019993999999999998
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.635138878,
        "median_ms": 5.8447665,
        "max_ms": 33.711452
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.145069562,
        "median_ms": 0.11642050000000001,
        "max_ms": 1.9614960000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.125001434,
        "median_ms": 0.1033935,
        "max_ms": 2.162632
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.030456462,
        "median_ms": 5.390371,
        "max_ms": 27.784243
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.32971903,
        "median_ms": 0.20144800000000002,
        "max_ms": 28.411124
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.002837782,
        "median_ms": 0.002566,
        "max_ms": 0.062599
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.28982441,
        "median_ms": 6.4148315,
        "max_ms": 34.305758
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000982144,
        "median_ms": 0.000817,
        "max_ms": 0.022407
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14178939,
        "median_ms": 0.134065,
        "max_ms": 0.829022
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040869304,
        "median_ms": 0.031967999999999996,
        "max_ms": 1.820893
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.372688054,
        "median_ms": 0.3164005,
        "max_ms": 3.308685
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.716947548,
        "median_ms": 5.9162865,
        "max_ms": 33.786625
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.015310918,
        "median_ms": 0.010762500000000001,
        "max_ms": 0.356308
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.200179904,
        "median_ms": 7.2171375,
        "max_ms": 35.055438
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041991038,
        "median_ms": 0.036403500000000005,
        "max_ms": 0.7938
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.831704532,
        "median_ms": 0.7274499999999999,
        "max_ms": 4.446595
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.32608867,
        "median_ms": 6.4450065,
        "max_ms": 34.334706
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.581085106,
    "goodput_successful_per_second": 179.1766262307916,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.79717,
        "p95_ms": 16.428876,
        "p99_ms": 105.268988,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.79717,
            "p95_ms": 16.428876,
            "p99_ms": 105.268988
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
        "p50_ms": 34.228683000000004,
        "p95_ms": 84.374903,
        "p99_ms": 253.80368599999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 34.228683000000004,
            "p95_ms": 84.374903,
            "p99_ms": 253.80368599999997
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
    "cgroup_cpu_seconds": 9.086406,
    "sql_cumulative_exec_ms": 2657.083939999999,
    "max_statement_exec_ms": 98.680774,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 7.913408512,
        "median_ms": 5.8862375,
        "max_ms": 227.482577
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.7024260840000001,
        "median_ms": 0.38883599999999996,
        "max_ms": 84.646465
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.3735395,
        "median_ms": 0.2287895,
        "max_ms": 6.2778979999999995
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.179361594,
        "median_ms": 1.0049125,
        "max_ms": 6.4027270000000005
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.242830614,
        "median_ms": 0.1618895,
        "max_ms": 4.18652
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 1.109013268,
        "median_ms": 0.7059625,
        "max_ms": 101.33485300000001
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.775226788,
        "median_ms": 1.1981605,
        "max_ms": 120.53017000000001
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.528204304,
        "median_ms": 2.0030815,
        "max_ms": 20.32768
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000694978,
        "median_ms": 0.000297,
        "max_ms": 0.073979
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 8.661968562,
        "median_ms": 6.4835835,
        "max_ms": 228.308648
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.178719944,
        "median_ms": 0.118741,
        "max_ms": 6.553864000000001
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.156012814,
        "median_ms": 0.104827,
        "max_ms": 3.536053
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 7.978879208,
        "median_ms": 5.936275999999999,
        "max_ms": 227.630057
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.341223866,
        "median_ms": 0.2415825,
        "max_ms": 3.365214
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.005628698,
        "median_ms": 0.0029975,
        "max_ms": 0.228794
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 9.720370206,
        "median_ms": 7.1968225,
        "max_ms": 229.76972600000002
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000988342,
        "median_ms": 0.0008165,
        "max_ms": 0.031599
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.175827268,
        "median_ms": 0.1363765,
        "max_ms": 2.728705
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.049611348,
        "median_ms": 0.033579,
        "max_ms": 3.012159
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.696071434,
        "median_ms": 0.32759649999999996,
        "max_ms": 123.18849
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 8.758779796,
        "median_ms": 6.575851,
        "max_ms": 228.43350800000002
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.037600048000000004,
        "median_ms": 0.011111,
        "max_ms": 5.3086210000000005
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 10.937570586,
        "median_ms": 8.123286,
        "max_ms": 230.929687
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.053408398,
        "median_ms": 0.036587499999999995,
        "max_ms": 0.722588
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.130587972,
        "median_ms": 0.7814300000000001,
        "max_ms": 21.250718
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 9.752890916,
        "median_ms": 7.232933,
        "max_ms": 229.811792
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.664445024,
    "goodput_successful_per_second": 214.38777707845057,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.6167609999999994,
        "p95_ms": 8.965232,
        "p99_ms": 12.741349000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.6167609999999994,
            "p95_ms": 8.965232,
            "p99_ms": 12.741349000000001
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
        "p50_ms": 31.893651000000002,
        "p95_ms": 64.59967499999999,
        "p99_ms": 86.700266,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.893651000000002,
            "p95_ms": 64.59967499999999,
            "p99_ms": 86.700266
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
    "cgroup_cpu_seconds": 6.955622,
    "sql_cumulative_exec_ms": 2181.67484,
    "max_statement_exec_ms": 31.571140999999997,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.4129598,
        "median_ms": 5.511487499999999,
        "max_ms": 38.056543
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.407001664,
        "median_ms": 0.357586,
        "max_ms": 4.022973
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.281103372,
        "median_ms": 0.217441,
        "max_ms": 3.743409
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.006215208,
        "median_ms": 0.91399,
        "max_ms": 12.51347
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.213393002,
        "median_ms": 0.150715,
        "max_ms": 3.161849
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.817233064,
        "median_ms": 0.6749685000000001,
        "max_ms": 22.593877
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.481463138,
        "median_ms": 1.14655,
        "max_ms": 29.565562
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.204625022,
        "median_ms": 1.874588,
        "max_ms": 32.037818
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000390524,
        "median_ms": 0.000308,
        "max_ms": 0.025973
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 7.159997624,
        "median_ms": 6.0527555,
        "max_ms": 43.774249000000005
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.151436032,
        "median_ms": 0.11577599999999999,
        "max_ms": 3.938874
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.16101200400000001,
        "median_ms": 0.10278699999999999,
        "max_ms": 19.82534
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.486148038,
        "median_ms": 5.564406,
        "max_ms": 38.119097
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.345889842,
        "median_ms": 0.20301999999999998,
        "max_ms": 31.062321999999998
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.011509494,
        "median_ms": 0.0029725,
        "max_ms": 3.973878
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.960696774,
        "median_ms": 6.698696,
        "max_ms": 51.125691
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001012194,
        "median_ms": 0.0008825,
        "max_ms": 0.040061
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146941786,
        "median_ms": 0.1346635,
        "max_ms": 1.5746099999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.040220394,
        "median_ms": 0.032719,
        "max_ms": 0.461023
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.492898638,
        "median_ms": 0.330345,
        "max_ms": 11.320329000000001
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.263239944,
        "median_ms": 6.132467999999999,
        "max_ms": 50.345456
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.015325314,
        "median_ms": 0.011603,
        "max_ms": 0.6443409999999999
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 9.115294546,
        "median_ms": 7.615577,
        "max_ms": 51.861347
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.04273747,
        "median_ms": 0.0359935,
        "max_ms": 0.355373
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.075316632,
        "median_ms": 0.7659025,
        "max_ms": 35.763783000000004
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.996739836,
        "median_ms": 6.726934,
        "max_ms": 51.150579
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.0971491,
    "goodput_successful_per_second": 244.07215251209675,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.590322,
        "p95_ms": 9.126718,
        "p99_ms": 10.180791,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.590322,
            "p95_ms": 9.126718,
            "p99_ms": 10.180791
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
        "p50_ms": 29.871705,
        "p95_ms": 58.897276999999995,
        "p99_ms": 70.84913499999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.871705,
            "p95_ms": 58.897276999999995,
            "p99_ms": 70.84913499999999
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
    "cgroup_cpu_seconds": 6.340405,
    "sql_cumulative_exec_ms": 2016.6332380000003,
    "max_statement_exec_ms": 9.467253999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.847092212,
        "median_ms": 5.3114335,
        "max_ms": 26.276745000000002
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.401584348,
        "median_ms": 0.3474875,
        "max_ms": 3.6645060000000003
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.275373708,
        "median_ms": 0.21266049999999997,
        "max_ms": 3.088191
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.975731048,
        "median_ms": 0.895689,
        "max_ms": 3.596325
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.202447444,
        "median_ms": 0.149209,
        "max_ms": 2.267271
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.733752438,
        "median_ms": 0.6616420000000001,
        "max_ms": 3.171984
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.279397868,
        "median_ms": 1.1126129999999999,
        "max_ms": 7.704123999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.977011906,
        "median_ms": 1.8145195,
        "max_ms": 10.167482
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000333718,
        "median_ms": 0.000307,
        "max_ms": 0.000762
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.436740522,
        "median_ms": 5.8113695,
        "max_ms": 27.693429
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.156631444,
        "median_ms": 0.10940449999999999,
        "max_ms": 2.7016
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.133086376,
        "median_ms": 0.09916050000000001,
        "max_ms": 2.411789
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.910891122,
        "median_ms": 5.360250499999999,
        "max_ms": 26.442982
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.23194489,
        "median_ms": 0.185304,
        "max_ms": 2.52698
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.00300417,
        "median_ms": 0.002624,
        "max_ms": 0.06144500000000001
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.094663306,
        "median_ms": 6.4033935,
        "max_ms": 28.404297
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000936506,
        "median_ms": 0.0008500000000000001,
        "max_ms": 0.027365
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.14157121,
        "median_ms": 0.133977,
        "max_ms": 0.360545
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.037207448,
        "median_ms": 0.032219,
        "max_ms": 0.230798
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.378466788,
        "median_ms": 0.3118925,
        "max_ms": 3.9109979999999998
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.520396916,
        "median_ms": 5.8856885000000005,
        "max_ms": 27.767388
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.01490319,
        "median_ms": 0.0107925,
        "max_ms": 0.638267
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.995111578,
        "median_ms": 7.2140085,
        "max_ms": 29.821446
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.041037088,
        "median_ms": 0.035803,
        "max_ms": 0.272571
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.821443854,
        "median_ms": 0.7105365,
        "max_ms": 5.3694049999999995
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.13213831,
        "median_ms": 6.440519500000001,
        "max_ms": 28.465395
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
    "wall_seconds": 4.28972876,
    "goodput_successful_per_second": 233.1149720524521,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.2220260000000005,
        "p95_ms": 7.812803,
        "p99_ms": 9.438876,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.2220260000000005,
            "p95_ms": 7.812803,
            "p99_ms": 9.438876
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
        "p50_ms": 30.412512,
        "p95_ms": 57.935171000000004,
        "p99_ms": 70.98911700000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.412512,
            "p95_ms": 57.935171000000004,
            "p99_ms": 70.98911700000001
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
    "cgroup_cpu_seconds": 6.3273,
    "sql_cumulative_exec_ms": 2043.0289680000003,
    "max_statement_exec_ms": 11.180308,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.025452982,
        "median_ms": 5.335221,
        "max_ms": 28.233436
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.41538187,
        "median_ms": 0.3506095,
        "max_ms": 2.311854
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.298919086,
        "median_ms": 0.21426800000000001,
        "max_ms": 3.929861
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.00406573,
        "median_ms": 0.9115705000000001,
        "max_ms": 5.0282
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.203059624,
        "median_ms": 0.14870499999999998,
        "max_ms": 3.292606
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.736846668,
        "median_ms": 0.6513405000000001,
        "max_ms": 3.483529
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.300277644,
        "median_ms": 1.1059775,
        "max_ms": 7.246271
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.064804906,
        "median_ms": 1.8303595,
        "max_ms": 11.752827
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000427822,
        "median_ms": 0.000292,
        "max_ms": 0.008099
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.673627364,
        "median_ms": 5.877349,
        "max_ms": 31.843080000000004
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.139045452,
        "median_ms": 0.108648,
        "max_ms": 2.555266
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.129691094,
        "median_ms": 0.099714,
        "max_ms": 2.974747
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 6.089598106,
        "median_ms": 5.382861,
        "max_ms": 28.288458
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.309431632,
        "median_ms": 0.244068,
        "max_ms": 3.082957
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.004454286,
        "median_ms": 0.002765,
        "max_ms": 0.077212
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.357249632,
        "median_ms": 6.443346,
        "max_ms": 33.549106
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001050578,
        "median_ms": 0.0007305,
        "max_ms": 0.081502
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.163070504,
        "median_ms": 0.1353795,
        "max_ms": 1.9016359999999999
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.033049644,
        "median_ms": 0.026509,
        "max_ms": 0.5640890000000001
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.374656752,
        "median_ms": 0.308369,
        "max_ms": 4.602322
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.765547862,
        "median_ms": 5.9470279999999995,
        "max_ms": 32.306648
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.017751952,
        "median_ms": 0.011175000000000001,
        "max_ms": 0.417888
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.370049586,
        "median_ms": 7.3340515,
        "max_ms": 36.959523000000004
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.053922892,
        "median_ms": 0.036112,
        "max_ms": 2.094719
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.921335464,
        "median_ms": 0.7240614999999999,
        "max_ms": 5.03139
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.394303966,
        "median_ms": 6.4873165,
        "max_ms": 33.663897
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.943721587,
    "goodput_successful_per_second": 202.27676304215794,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.044333,
        "p95_ms": 7.736857,
        "p99_ms": 8.73024,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.044333,
            "p95_ms": 7.736857,
            "p99_ms": 8.73024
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
        "p50_ms": 32.366325,
        "p95_ms": 63.66165899999999,
        "p99_ms": 168.44383900000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.366325,
            "p95_ms": 63.66165899999999,
            "p99_ms": 168.44383900000003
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
    "cgroup_cpu_seconds": 7.673864,
    "sql_cumulative_exec_ms": 2215.6965429999996,
    "max_statement_exec_ms": 10.959352,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 6.971524336,
        "median_ms": 5.6994115,
        "max_ms": 147.64913299999998
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.501964372,
        "median_ms": 0.384,
        "max_ms": 5.013028
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.32568885,
        "median_ms": 0.23775449999999998,
        "max_ms": 2.998989
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 1.080727574,
        "median_ms": 0.95919,
        "max_ms": 4.966761
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.241823332,
        "median_ms": 0.175602,
        "max_ms": 4.1839759999999995
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.853964518,
        "median_ms": 0.7077795,
        "max_ms": 9.174497
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.701543766,
        "median_ms": 1.228392,
        "max_ms": 141.220155
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 2.262926198,
        "median_ms": 1.8723085,
        "max_ms": 18.081858999999998
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000603606,
        "median_ms": 0.000406,
        "max_ms": 0.041947
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 7.687866738,
        "median_ms": 6.2969845,
        "max_ms": 152.041768
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.155360906,
        "median_ms": 0.121476,
        "max_ms": 1.7280069999999998
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.138463646,
        "median_ms": 0.107353,
        "max_ms": 2.370284
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 7.041533228,
        "median_ms": 5.758506000000001,
        "max_ms": 147.76755699999998
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.343774422,
        "median_ms": 0.229066,
        "max_ms": 5.611159
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0057605,
        "median_ms": 0.003004,
        "max_ms": 0.175012
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 8.449634128,
        "median_ms": 6.9184494999999995,
        "max_ms": 154.04713
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.001327054,
        "median_ms": 0.0008139999999999999,
        "max_ms": 0.139391
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.171690196,
        "median_ms": 0.1370745,
        "max_ms": 1.9521849999999998
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031186544,
        "median_ms": 0.0259875,
        "max_ms": 0.135958
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.43182188,
        "median_ms": 0.3423165,
        "max_ms": 3.87989
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 7.787576164,
        "median_ms": 6.365934,
        "max_ms": 152.718302
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.024302206,
        "median_ms": 0.011640999999999999,
        "max_ms": 0.771234
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 9.646162308,
        "median_ms": 7.8465275000000005,
        "max_ms": 155.09743
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.059509448,
        "median_ms": 0.036790500000000004,
        "max_ms": 1.0379429999999998
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 1.099992716,
        "median_ms": 0.7839039999999999,
        "max_ms": 47.171045
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 8.486128556,
        "median_ms": 6.9682055,
        "max_ms": 154.16101500000002
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.022770712,
    "goodput_successful_per_second": 248.58488628670318,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.170905,
        "p95_ms": 8.459467,
        "p99_ms": 11.930973,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.170905,
            "p95_ms": 8.459467,
            "p99_ms": 11.930973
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
        "p50_ms": 29.67993,
        "p95_ms": 53.957978,
        "p99_ms": 63.978935,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.67993,
            "p95_ms": 53.957978,
            "p99_ms": 63.978935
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
    "cgroup_cpu_seconds": 6.073404,
    "sql_cumulative_exec_ms": 1959.4686749999996,
    "max_statement_exec_ms": 9.123985,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.683535872,
        "median_ms": 5.217677999999999,
        "max_ms": 23.460452999999998
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.385848772,
        "median_ms": 0.3495285,
        "max_ms": 3.334585
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.281927072,
        "median_ms": 0.2155555,
        "max_ms": 5.280936
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.944543948,
        "median_ms": 0.8850435,
        "max_ms": 3.290801
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.190635034,
        "median_ms": 0.15307300000000001,
        "max_ms": 2.287913
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.706449922,
        "median_ms": 0.6587265,
        "max_ms": 2.822746
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.221287474,
        "median_ms": 1.092963,
        "max_ms": 5.958971
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.950986566,
        "median_ms": 1.779486,
        "max_ms": 10.354538999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000392498,
        "median_ms": 0.0003065,
        "max_ms": 0.018146
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.263870016,
        "median_ms": 5.72129,
        "max_ms": 24.702204
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.133412562,
        "median_ms": 0.1079345,
        "max_ms": 2.088529
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.127649708,
        "median_ms": 0.1013625,
        "max_ms": 3.36029
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.749422058,
        "median_ms": 5.270139500000001,
        "max_ms": 23.502628
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.245726398,
        "median_ms": 0.1926795,
        "max_ms": 3.4576160000000002
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.0053700779999999995,
        "median_ms": 0.0027069999999999998,
        "max_ms": 1.045402
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 6.923685286,
        "median_ms": 6.3481885,
        "max_ms": 28.774137000000003
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000903648,
        "median_ms": 0.0007785,
        "max_ms": 0.036733999999999996
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.148239482,
        "median_ms": 0.136962,
        "max_ms": 0.614213
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.031197892,
        "median_ms": 0.0257075,
        "max_ms": 0.14735700000000002
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.375674798,
        "median_ms": 0.313092,
        "max_ms": 3.856128
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.35319017,
        "median_ms": 5.832772,
        "max_ms": 25.025026
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.013337142,
        "median_ms": 0.011605999999999998,
        "max_ms": 0.208483
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 7.838614408,
        "median_ms": 7.15929,
        "max_ms": 29.673805
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.040069828,
        "median_ms": 0.036377,
        "max_ms": 0.210103
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.83524324,
        "median_ms": 0.7023085,
        "max_ms": 5.634329
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 6.96287389,
        "median_ms": 6.398773500000001,
        "max_ms": 28.792905
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.1049201,
    "goodput_successful_per_second": 243.61010096152663,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.173711999999999,
        "p95_ms": 8.313009,
        "p99_ms": 11.744549,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.173711999999999,
            "p95_ms": 8.313009,
            "p99_ms": 11.744549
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
        "p50_ms": 30.178518,
        "p95_ms": 56.425185000000006,
        "p99_ms": 71.229521,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.178518,
            "p95_ms": 56.425185000000006,
            "p99_ms": 71.229521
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
    "cgroup_cpu_seconds": 6.096155,
    "sql_cumulative_exec_ms": 1991.022544,
    "max_statement_exec_ms": 8.945675999999999,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 500,
        "mean_ms": 5.88900996,
        "median_ms": 5.3695865000000005,
        "max_ms": 21.470001
      },
      "pg-operation:disposition": {
        "count": 500,
        "mean_ms": 0.410834874,
        "median_ms": 0.363679,
        "max_ms": 3.036742
      },
      "pg-operation:purge-auxiliary": {
        "count": 500,
        "mean_ms": 0.265260454,
        "median_ms": 0.21505449999999998,
        "max_ms": 3.877437
      },
      "pg-operation:snapshot-replace": {
        "count": 500,
        "mean_ms": 0.998240766,
        "median_ms": 0.9085110000000001,
        "max_ms": 3.901247
      },
      "pg-operation:release-operation-id": {
        "count": 500,
        "mean_ms": 0.19314876,
        "median_ms": 0.151181,
        "max_ms": 2.62028
      },
      "pg-operation:insert-ledger": {
        "count": 500,
        "mean_ms": 0.745801766,
        "median_ms": 0.6815985,
        "max_ms": 6.03223
      },
      "pg-operation:append-history": {
        "count": 500,
        "mean_ms": 1.283772738,
        "median_ms": 1.1347635,
        "max_ms": 6.781912999999999
      },
      "pg-operation:append-journal": {
        "count": 500,
        "mean_ms": 1.989885896,
        "median_ms": 1.8044989999999999,
        "max_ms": 9.881404999999999
      },
      "pg-operation:finish": {
        "count": 500,
        "mean_ms": 0.000414682,
        "median_ms": 0.000335,
        "max_ms": 0.030442
      },
      "pg-transaction:total": {
        "count": 500,
        "mean_ms": 6.450783808,
        "median_ms": 5.8493005,
        "max_ms": 22.025328000000002
      },
      "pg-transaction:acquire": {
        "count": 500,
        "mean_ms": 0.144536456,
        "median_ms": 0.1086165,
        "max_ms": 3.25602
      },
      "pg-transaction:begin": {
        "count": 500,
        "mean_ms": 0.125070538,
        "median_ms": 0.09988749999999999,
        "max_ms": 2.359632
      },
      "pg-transaction:attempt": {
        "count": 500,
        "mean_ms": 5.954617336,
        "median_ms": 5.447643000000001,
        "max_ms": 21.519217
      },
      "pg-transaction:commit": {
        "count": 500,
        "mean_ms": 0.21825744,
        "median_ms": 0.19029449999999998,
        "max_ms": 2.284099
      },
      "pg-transaction:finish": {
        "count": 500,
        "mean_ms": 0.006917354,
        "median_ms": 0.002796,
        "max_ms": 1.7830579999999998
      },
      "persist-command:total": {
        "count": 500,
        "mean_ms": 7.087842714,
        "median_ms": 6.4641945,
        "max_ms": 24.911427
      },
      "persist-command:capacity": {
        "count": 500,
        "mean_ms": 0.000833766,
        "median_ms": 0.000755,
        "max_ms": 0.021172
      },
      "persist-command:stage": {
        "count": 500,
        "mean_ms": 0.146785824,
        "median_ms": 0.1328855,
        "max_ms": 1.375394
      },
      "persist-command:serialize-preflight": {
        "count": 500,
        "mean_ms": 0.030727228,
        "median_ms": 0.024827000000000002,
        "max_ms": 0.21776900000000002
      },
      "persist-command:history-probe": {
        "count": 500,
        "mean_ms": 0.354501226,
        "median_ms": 0.311879,
        "max_ms": 4.53084
      },
      "persist-command:store-commit": {
        "count": 500,
        "mean_ms": 6.53710857,
        "median_ms": 5.9286025,
        "max_ms": 22.128383000000003
      },
      "persist-command:finish": {
        "count": 500,
        "mean_ms": 0.016677232,
        "median_ms": 0.010737,
        "max_ms": 2.095947
      },
      "typed-claim:total": {
        "count": 500,
        "mean_ms": 8.002012574,
        "median_ms": 7.274432000000001,
        "max_ms": 28.838814
      },
      "typed-claim:prepare": {
        "count": 500,
        "mean_ms": 0.043429452,
        "median_ms": 0.034645499999999996,
        "max_ms": 1.6504480000000001
      },
      "typed-claim:pre-read": {
        "count": 500,
        "mean_ms": 0.832106512,
        "median_ms": 0.7081299999999999,
        "max_ms": 6.892341
      },
      "typed-claim:finish": {
        "count": 500,
        "mean_ms": 7.126038596,
        "median_ms": 6.5134115,
        "max_ms": 24.937033
      }
    },
    "profile_dropped": 0
  }
]
```

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0108076307844325,
    "p99_ratio": {
      "write": 0.9182508049170405
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.00254860942756,
    "p99_ratio": {
      "write": 1.039585495976556
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0064765589578817,
    "p99_ratio": {
      "write": 1.0532826170079812
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0645435206559704,
    "p99_ratio": {
      "write": 0.7492606447418769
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
    "wall_seconds": 7.463050585,
    "goodput_successful_per_second": 133.99346401455483,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.008753999999996,
        "p95_ms": 65.92142199999999,
        "p99_ms": 72.806882,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.008753999999996,
            "p95_ms": 65.92142199999999,
            "p99_ms": 72.806882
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.63728,
    "sql_cumulative_exec_ms": 3219.793403999998,
    "max_statement_exec_ms": 8.850212999999998,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.361305104,
        "median_ms": 5.170113000000001,
        "max_ms": 15.789364
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.365749263,
        "median_ms": 0.3459105,
        "max_ms": 3.11951
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.229374951,
        "median_ms": 0.2094285,
        "max_ms": 2.79244
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.90941599,
        "median_ms": 0.87464,
        "max_ms": 3.523605
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.161020172,
        "median_ms": 0.142059,
        "max_ms": 1.668782
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.679626561,
        "median_ms": 0.652593,
        "max_ms": 1.944191
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.143500369,
        "median_ms": 1.0845500000000001,
        "max_ms": 3.35716
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.870939348,
        "median_ms": 1.7869265,
        "max_ms": 9.875303
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000357007,
        "median_ms": 0.0002655,
        "max_ms": 0.036808
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.852437059,
        "median_ms": 5.6772155,
        "max_ms": 17.066055
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.120463721,
        "median_ms": 0.1075945,
        "max_ms": 1.822123
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.105328663,
        "median_ms": 0.097856,
        "max_ms": 0.414665
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.414495604,
        "median_ms": 5.2230170000000005,
        "max_ms": 15.839450000000001
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.208149792,
        "median_ms": 0.18799749999999998,
        "max_ms": 4.770312
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002883249,
        "median_ms": 0.002531,
        "max_ms": 0.101581
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.446782155,
        "median_ms": 6.2461225,
        "max_ms": 17.721103
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000773436,
        "median_ms": 0.0007700000000000001,
        "max_ms": 0.01796
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.140096011,
        "median_ms": 0.1337605,
        "max_ms": 0.640046
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036982947,
        "median_ms": 0.031855499999999995,
        "max_ms": 0.23037200000000002
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.325494269,
        "median_ms": 0.30688499999999996,
        "max_ms": 2.96057
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.929879138,
        "median_ms": 5.7440739999999995,
        "max_ms": 17.159437999999998
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012439713,
        "median_ms": 0.01121,
        "max_ms": 0.07400499999999999
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.269288101,
        "median_ms": 7.062957,
        "max_ms": 19.611483999999997
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040808231,
        "median_ms": 0.036140000000000005,
        "max_ms": 0.35478499999999996
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.747436217,
        "median_ms": 0.6988945,
        "max_ms": 3.239833
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.480627663,
        "median_ms": 6.283777000000001,
        "max_ms": 17.744911
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.342801159,
    "goodput_successful_per_second": 136.18780875937375,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.486189,
        "p95_ms": 63.4965,
        "p99_ms": 65.904113,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.486189,
            "p95_ms": 63.4965,
            "p99_ms": 65.904113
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.71681,
    "sql_cumulative_exec_ms": 3182.3354280000003,
    "max_statement_exec_ms": 6.939415,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.272142158,
        "median_ms": 5.0764295,
        "max_ms": 15.964004000000001
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.36285678,
        "median_ms": 0.34208249999999996,
        "max_ms": 1.7389180000000002
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.218848453,
        "median_ms": 0.1963565,
        "max_ms": 1.8191240000000002
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.909753267,
        "median_ms": 0.8686784999999999,
        "max_ms": 2.9104389999999998
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.158800856,
        "median_ms": 0.140188,
        "max_ms": 1.7442469999999999
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.676486006,
        "median_ms": 0.6456785,
        "max_ms": 2.46238
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.111196883,
        "median_ms": 1.0458159999999999,
        "max_ms": 3.834772
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.832413802,
        "median_ms": 1.745791,
        "max_ms": 7.562398
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000351081,
        "median_ms": 0.00028550000000000005,
        "max_ms": 0.030332
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.744016457,
        "median_ms": 5.560912500000001,
        "max_ms": 16.695355
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.115358473,
        "median_ms": 0.1060255,
        "max_ms": 1.3894179999999998
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.102831428,
        "median_ms": 0.09644,
        "max_ms": 0.7335
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.32739917,
        "median_ms": 5.1404255,
        "max_ms": 16.016160000000003
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.194537994,
        "median_ms": 0.1827955,
        "max_ms": 1.31428
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002712046,
        "median_ms": 0.0025795,
        "max_ms": 0.07299
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.333800682,
        "median_ms": 6.135725,
        "max_ms": 17.425475
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000957688,
        "median_ms": 0.000791,
        "max_ms": 0.047243999999999994
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138811807,
        "median_ms": 0.1320245,
        "max_ms": 1.118038
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.035717861,
        "median_ms": 0.0321245,
        "max_ms": 0.148195
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.319697254,
        "median_ms": 0.296303,
        "max_ms": 3.8028250000000003
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.825139866,
        "median_ms": 5.640502,
        "max_ms": 16.785541000000002
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012417345,
        "median_ms": 0.010814500000000001,
        "max_ms": 0.116359
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.142831262,
        "median_ms": 6.945848,
        "max_ms": 18.217977
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.041950652,
        "median_ms": 0.0357675,
        "max_ms": 0.367766
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.730716961,
        "median_ms": 0.6989810000000001,
        "max_ms": 3.4712620000000003
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.369779814,
        "median_ms": 6.177477,
        "max_ms": 17.475548
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.368997629,
    "goodput_successful_per_second": 135.70366694984318,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.726548,
        "p95_ms": 63.928155000000004,
        "p99_ms": 66.676755,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.726548,
            "p95_ms": 63.928155000000004,
            "p99_ms": 66.676755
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.518569,
    "sql_cumulative_exec_ms": 3156.0583430000024,
    "max_statement_exec_ms": 6.295501,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.263896827,
        "median_ms": 5.0842575,
        "max_ms": 15.071760999999999
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.367403677,
        "median_ms": 0.3422085,
        "max_ms": 1.947233
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.22070125300000001,
        "median_ms": 0.1996785,
        "max_ms": 1.538386
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.898667582,
        "median_ms": 0.866003,
        "max_ms": 2.1203939999999997
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.161923432,
        "median_ms": 0.138766,
        "max_ms": 1.90762
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.668707656,
        "median_ms": 0.6378820000000001,
        "max_ms": 3.530211
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.123257944,
        "median_ms": 1.0540055,
        "max_ms": 3.839859
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.821405187,
        "median_ms": 1.755859,
        "max_ms": 6.885923
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000319996,
        "median_ms": 0.00026849999999999997,
        "max_ms": 0.011764
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.758000449,
        "median_ms": 5.5966155,
        "max_ms": 16.545483
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.119189937,
        "median_ms": 0.10491,
        "max_ms": 1.336684
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.10566568,
        "median_ms": 0.096945,
        "max_ms": 1.1492570000000002
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.322360064,
        "median_ms": 5.146182,
        "max_ms": 15.134006
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.206820458,
        "median_ms": 0.1897945,
        "max_ms": 2.964077
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002796621,
        "median_ms": 0.002554,
        "max_ms": 0.061529
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.349870815,
        "median_ms": 6.181615,
        "max_ms": 17.754169
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000935478,
        "median_ms": 0.0007985,
        "max_ms": 0.028954
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.136012834,
        "median_ms": 0.13086199999999998,
        "max_ms": 0.360042
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.03689174,
        "median_ms": 0.0316605,
        "max_ms": 0.32224
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.32086255,
        "median_ms": 0.2992645,
        "max_ms": 2.2867740000000003
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.841908931,
        "median_ms": 5.6807235,
        "max_ms": 16.626053
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.01219593,
        "median_ms": 0.010689500000000001,
        "max_ms": 0.158725
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.174445603,
        "median_ms": 7.0112950000000005,
        "max_ms": 20.825041
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040191557,
        "median_ms": 0.0349295,
        "max_ms": 0.27738799999999997
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.746994236,
        "median_ms": 0.7026840000000001,
        "max_ms": 3.743896
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.386836473,
        "median_ms": 6.2248635,
        "max_ms": 17.779741
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.800273646,
    "goodput_successful_per_second": 128.20063056541645,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.957695,
        "p95_ms": 82.03205399999999,
        "p99_ms": 103.022531,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.957695,
            "p95_ms": 82.03205399999999,
            "p99_ms": 103.022531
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.878344,
    "sql_cumulative_exec_ms": 3201.1812849999988,
    "max_statement_exec_ms": 6.454436,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.539072894,
        "median_ms": 5.292707,
        "max_ms": 18.133189
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.372200177,
        "median_ms": 0.351498,
        "max_ms": 2.399826
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.242683883,
        "median_ms": 0.213203,
        "max_ms": 3.272013
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.91946383,
        "median_ms": 0.8855325000000001,
        "max_ms": 3.515431
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.19597841,
        "median_ms": 0.148634,
        "max_ms": 4.443508
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.707069902,
        "median_ms": 0.661712,
        "max_ms": 4.462942999999999
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.231430124,
        "median_ms": 1.12384,
        "max_ms": 6.7575009999999995
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.868475016,
        "median_ms": 1.775193,
        "max_ms": 7.032629
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000337107,
        "median_ms": 0.000275,
        "max_ms": 0.013524
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 6.120436369,
        "median_ms": 5.787065500000001,
        "max_ms": 26.959164
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.12975093099999999,
        "median_ms": 0.11439450000000001,
        "max_ms": 1.96081
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.11672993599999999,
        "median_ms": 0.10078000000000001,
        "max_ms": 2.0449029999999997
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.594635068,
        "median_ms": 5.34774,
        "max_ms": 18.175839999999997
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.275403769,
        "median_ms": 0.1936615,
        "max_ms": 12.010737
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002818584,
        "median_ms": 0.0026680000000000002,
        "max_ms": 0.074113
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.736978014,
        "median_ms": 6.363361,
        "max_ms": 27.531019
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.00074755,
        "median_ms": 0.000735,
        "max_ms": 0.016253
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.14030904,
        "median_ms": 0.1324395,
        "max_ms": 0.6391600000000001
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.036367603,
        "median_ms": 0.0314845,
        "max_ms": 0.184422
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.345053386,
        "median_ms": 0.3181035,
        "max_ms": 2.182017
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 6.200192592,
        "median_ms": 5.862427,
        "max_ms": 27.047151
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.013139016,
        "median_ms": 0.011122,
        "max_ms": 0.21232299999999998
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.607768414,
        "median_ms": 7.2289895,
        "max_ms": 28.255947
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.03920016,
        "median_ms": 0.035268,
        "max_ms": 0.34255800000000003
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.79473045,
        "median_ms": 0.725927,
        "max_ms": 3.738654
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.773352767,
        "median_ms": 6.4050495000000005,
        "max_ms": 27.552771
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
    "wall_seconds": 7.38325509,
    "goodput_successful_per_second": 135.44161590115127,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.663497,
        "p95_ms": 63.637362,
        "p99_ms": 66.85497799999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.663497,
            "p95_ms": 63.637362,
            "p99_ms": 66.85497799999999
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.688889,
    "sql_cumulative_exec_ms": 3200.507995999998,
    "max_statement_exec_ms": 6.132169,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.312069791,
        "median_ms": 5.146167,
        "max_ms": 15.832752
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.363307538,
        "median_ms": 0.34348,
        "max_ms": 2.209965
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.225733471,
        "median_ms": 0.20459699999999997,
        "max_ms": 1.569659
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.911232761,
        "median_ms": 0.868751,
        "max_ms": 3.2480909999999996
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.159623563,
        "median_ms": 0.1442,
        "max_ms": 1.4884570000000001
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.673357222,
        "median_ms": 0.649195,
        "max_ms": 2.717356
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.126069185,
        "median_ms": 1.0850330000000001,
        "max_ms": 4.1159609999999995
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.851002311,
        "median_ms": 1.768704,
        "max_ms": 6.814045
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.0003302,
        "median_ms": 0.0002885,
        "max_ms": 0.000744
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.80459236,
        "median_ms": 5.6439455,
        "max_ms": 16.688609
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.124713622,
        "median_ms": 0.108822,
        "max_ms": 2.075842
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.110904271,
        "median_ms": 0.09991649999999999,
        "max_ms": 1.523063
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.365265824,
        "median_ms": 5.198511,
        "max_ms": 15.948761
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.199951406,
        "median_ms": 0.186108,
        "max_ms": 1.9399339999999998
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002588277,
        "median_ms": 0.002535,
        "max_ms": 0.024668000000000002
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.3816082,
        "median_ms": 6.2170595,
        "max_ms": 17.798182999999998
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000854275,
        "median_ms": 0.0007305,
        "max_ms": 0.047375
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.136028594,
        "median_ms": 0.128604,
        "max_ms": 0.453171
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.028519835,
        "median_ms": 0.024217,
        "max_ms": 0.47573899999999997
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.319157089,
        "median_ms": 0.29730999999999996,
        "max_ms": 1.903198
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.883953552,
        "median_ms": 5.732752,
        "max_ms": 16.811487
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.011912703,
        "median_ms": 0.010676999999999999,
        "max_ms": 0.09360399999999999
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.193073458,
        "median_ms": 7.044905,
        "max_ms": 20.795278
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040393471,
        "median_ms": 0.034744,
        "max_ms": 0.663524
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.737160293,
        "median_ms": 0.7038059999999999,
        "max_ms": 2.8967
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.415117288,
        "median_ms": 6.2547485,
        "max_ms": 17.863357999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.3241348,
    "goodput_successful_per_second": 136.53489829269662,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.023103,
        "p95_ms": 63.704893,
        "p99_ms": 68.51295999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.023103,
            "p95_ms": 63.704893,
            "p99_ms": 68.51295999999999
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.519892,
    "sql_cumulative_exec_ms": 3176.4527420000004,
    "max_statement_exec_ms": 6.2096089999999995,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.266928844,
        "median_ms": 5.1119,
        "max_ms": 13.902994
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.359205106,
        "median_ms": 0.341236,
        "max_ms": 1.996579
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.226207064,
        "median_ms": 0.2041045,
        "max_ms": 3.094042
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.895685317,
        "median_ms": 0.8636855,
        "max_ms": 2.751858
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.153582729,
        "median_ms": 0.14146399999999998,
        "max_ms": 1.690081
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.676142697,
        "median_ms": 0.646407,
        "max_ms": 2.3919010000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.132104868,
        "median_ms": 1.057592,
        "max_ms": 4.847478
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.822340143,
        "median_ms": 1.753786,
        "max_ms": 6.737493
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000317346,
        "median_ms": 0.000277,
        "max_ms": 0.000825
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.756858662,
        "median_ms": 5.5830385,
        "max_ms": 14.502888
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.121506671,
        "median_ms": 0.1052,
        "max_ms": 3.234715
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.106313972,
        "median_ms": 0.097241,
        "max_ms": 0.9916
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.324231533,
        "median_ms": 5.170979,
        "max_ms": 13.952935
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.20092416,
        "median_ms": 0.1849535,
        "max_ms": 3.1354349999999998
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002756427,
        "median_ms": 0.002472,
        "max_ms": 0.07507499999999999
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.335552126,
        "median_ms": 6.1631015,
        "max_ms": 15.822533
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000937844,
        "median_ms": 0.0007655,
        "max_ms": 0.047083
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.141126684,
        "median_ms": 0.1320555,
        "max_ms": 0.734465
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029704429,
        "median_ms": 0.025536,
        "max_ms": 0.18159999999999998
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.314293541,
        "median_ms": 0.29665050000000004,
        "max_ms": 1.71901
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.835730802,
        "median_ms": 5.6699955,
        "max_ms": 14.583867
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012573358,
        "median_ms": 0.0107225,
        "max_ms": 0.096567
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.128385545,
        "median_ms": 6.94801,
        "max_ms": 19.478118
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039745997,
        "median_ms": 0.035184499999999994,
        "max_ms": 0.273101
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.716388195,
        "median_ms": 0.6800415,
        "max_ms": 3.586122
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.371861304,
        "median_ms": 6.2055180000000005,
        "max_ms": 15.857383999999998
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.321578991,
    "goodput_successful_per_second": 136.5825597496446,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.004357999999996,
        "p95_ms": 65.476372,
        "p99_ms": 70.229467,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.004357999999996,
            "p95_ms": 65.476372,
            "p99_ms": 70.229467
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.509334,
    "sql_cumulative_exec_ms": 3177.617006999998,
    "max_statement_exec_ms": 6.972478,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.264918861,
        "median_ms": 5.1159345,
        "max_ms": 15.826784
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.361849125,
        "median_ms": 0.34326900000000005,
        "max_ms": 1.602905
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.227972388,
        "median_ms": 0.2055615,
        "max_ms": 1.650598
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.900081064,
        "median_ms": 0.8666,
        "max_ms": 2.894723
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.158128609,
        "median_ms": 0.14077699999999999,
        "max_ms": 2.273501
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.672454356,
        "median_ms": 0.640363,
        "max_ms": 2.4204980000000003
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.10891052,
        "median_ms": 1.049588,
        "max_ms": 4.599837
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.833754959,
        "median_ms": 1.7626849999999998,
        "max_ms": 7.638359
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.000365993,
        "median_ms": 0.0002815,
        "max_ms": 0.040791
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.750831176,
        "median_ms": 5.587694000000001,
        "max_ms": 16.412872
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.118084023,
        "median_ms": 0.1087925,
        "max_ms": 0.996547
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.109158322,
        "median_ms": 0.09740650000000001,
        "max_ms": 1.5778269999999999
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.320194488,
        "median_ms": 5.1663995,
        "max_ms": 15.876888
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.199596424,
        "median_ms": 0.183843,
        "max_ms": 1.5185870000000001
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002560227,
        "median_ms": 0.002508,
        "max_ms": 0.031943
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.331628203,
        "median_ms": 6.1696025,
        "max_ms": 17.755262000000002
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000839353,
        "median_ms": 0.0007065,
        "max_ms": 0.04054
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.138841066,
        "median_ms": 0.13315549999999998,
        "max_ms": 0.5672649999999999
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029910056,
        "median_ms": 0.0259565,
        "max_ms": 0.118558
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.319331776,
        "median_ms": 0.3006565,
        "max_ms": 2.337404
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.829911372,
        "median_ms": 5.6625395,
        "max_ms": 16.522611
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.011692561,
        "median_ms": 0.0106435,
        "max_ms": 0.08158399999999999
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.127719508,
        "median_ms": 6.9674025,
        "max_ms": 20.200967
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.040703981,
        "median_ms": 0.03526749999999999,
        "max_ms": 0.485236
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.719055072,
        "median_ms": 0.6754895,
        "max_ms": 3.741718
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.367563762,
        "median_ms": 6.203682000000001,
        "max_ms": 17.806802
      }
    },
    "profile_dropped": 0
  },
  {
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.327341245,
    "goodput_successful_per_second": 136.47515061242382,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.005987000000005,
        "p95_ms": 65.22666100000001,
        "p99_ms": 77.19072800000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.005987000000005,
            "p95_ms": 65.22666100000001,
            "p99_ms": 77.19072800000001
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
      "largest_encoded_bytes": 27772,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    },
    "cpu_throttled_ms": 0.0,
    "cgroup_cpu_seconds": 9.57199,
    "sql_cumulative_exec_ms": 3161.455755999999,
    "max_statement_exec_ms": 6.387181,
    "sampling_errors": [],
    "pressure_available": false,
    "phase_timings": {
      "pg-operation:total": {
        "count": 1000,
        "mean_ms": 5.269481766,
        "median_ms": 5.0564555,
        "max_ms": 14.137618
      },
      "pg-operation:disposition": {
        "count": 1000,
        "mean_ms": 0.358045677,
        "median_ms": 0.336585,
        "max_ms": 1.6467159999999998
      },
      "pg-operation:purge-auxiliary": {
        "count": 1000,
        "mean_ms": 0.225045174,
        "median_ms": 0.19832650000000002,
        "max_ms": 1.940346
      },
      "pg-operation:snapshot-replace": {
        "count": 1000,
        "mean_ms": 0.900791091,
        "median_ms": 0.860262,
        "max_ms": 2.466411
      },
      "pg-operation:release-operation-id": {
        "count": 1000,
        "mean_ms": 0.157430888,
        "median_ms": 0.13825549999999998,
        "max_ms": 1.6576950000000001
      },
      "pg-operation:insert-ledger": {
        "count": 1000,
        "mean_ms": 0.677462975,
        "median_ms": 0.6303890000000001,
        "max_ms": 3.81651
      },
      "pg-operation:append-history": {
        "count": 1000,
        "mean_ms": 1.120102978,
        "median_ms": 1.0449694999999999,
        "max_ms": 3.8020549999999997
      },
      "pg-operation:append-journal": {
        "count": 1000,
        "mean_ms": 1.828881214,
        "median_ms": 1.7418355,
        "max_ms": 7.168146
      },
      "pg-operation:finish": {
        "count": 1000,
        "mean_ms": 0.00032121,
        "median_ms": 0.00028700000000000004,
        "max_ms": 0.000895
      },
      "pg-transaction:total": {
        "count": 1000,
        "mean_ms": 5.757103779,
        "median_ms": 5.5301945,
        "max_ms": 14.728672999999999
      },
      "pg-transaction:acquire": {
        "count": 1000,
        "mean_ms": 0.124328836,
        "median_ms": 0.107561,
        "max_ms": 2.300057
      },
      "pg-transaction:begin": {
        "count": 1000,
        "mean_ms": 0.105624182,
        "median_ms": 0.0961995,
        "max_ms": 1.0293100000000002
      },
      "pg-transaction:attempt": {
        "count": 1000,
        "mean_ms": 5.323413862,
        "median_ms": 5.1062685000000005,
        "max_ms": 14.179307
      },
      "pg-transaction:commit": {
        "count": 1000,
        "mean_ms": 0.199905431,
        "median_ms": 0.175922,
        "max_ms": 3.517882
      },
      "pg-transaction:finish": {
        "count": 1000,
        "mean_ms": 0.002690173,
        "median_ms": 0.0024925,
        "max_ms": 0.070448
      },
      "persist-command:total": {
        "count": 1000,
        "mean_ms": 6.341160488,
        "median_ms": 6.131288,
        "max_ms": 15.873644999999998
      },
      "persist-command:capacity": {
        "count": 1000,
        "mean_ms": 0.000852292,
        "median_ms": 0.000699,
        "max_ms": 0.082612
      },
      "persist-command:stage": {
        "count": 1000,
        "mean_ms": 0.142227271,
        "median_ms": 0.132363,
        "max_ms": 2.24471
      },
      "persist-command:serialize-preflight": {
        "count": 1000,
        "mean_ms": 0.029274978,
        "median_ms": 0.025533,
        "max_ms": 0.318294
      },
      "persist-command:history-probe": {
        "count": 1000,
        "mean_ms": 0.318292501,
        "median_ms": 0.28942749999999995,
        "max_ms": 5.1159930000000005
      },
      "persist-command:store-commit": {
        "count": 1000,
        "mean_ms": 5.83671425,
        "median_ms": 5.62184,
        "max_ms": 14.794536
      },
      "persist-command:finish": {
        "count": 1000,
        "mean_ms": 0.012568548,
        "median_ms": 0.010794999999999999,
        "max_ms": 0.406885
      },
      "typed-claim:total": {
        "count": 1000,
        "mean_ms": 7.131580985,
        "median_ms": 6.889738,
        "max_ms": 19.143678
      },
      "typed-claim:prepare": {
        "count": 1000,
        "mean_ms": 0.039249601,
        "median_ms": 0.034758,
        "max_ms": 0.371318
      },
      "typed-claim:pre-read": {
        "count": 1000,
        "mean_ms": 0.718399669,
        "median_ms": 0.684703,
        "max_ms": 4.82507
      },
      "typed-claim:finish": {
        "count": 1000,
        "mean_ms": 6.373548681,
        "median_ms": 6.162069499999999,
        "max_ms": 15.892622
      }
    },
    "profile_dropped": 0
  }
]
```
