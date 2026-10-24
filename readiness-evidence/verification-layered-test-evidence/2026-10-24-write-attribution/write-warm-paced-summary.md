# write-warm-paced

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 80.030 → 80.030 (+0.00%) | — | 13.936 → 13.084 (-6.12%) |
| write/32 | 80.028 → 80.025 (-0.00%) | — | 11.490 → 12.196 (+6.15%) |
| mix/8 | 80.032 → 80.030 (-0.00%) | 6.459 → 6.263 (-3.03%) | 12.265 → 11.490 (-6.32%) |
| mix/32 | 80.029 → 80.026 (-0.00%) | 6.638 → 6.412 (-3.40%) | 12.575 → 13.089 (+4.09%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.999995103389578,
    "p99_ratio": {
      "write": 0.9064803091229732
    },
    "scheduled_p99_ratio": {
      "write": 0.9120730514957609
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9999421775608048,
    "p99_ratio": {
      "write": 0.8774870544506409
    },
    "scheduled_p99_ratio": {
      "write": 0.8796189019880278
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9999865276874943,
    "p99_ratio": {
      "write": 1.2840643580206923
    },
    "scheduled_p99_ratio": {
      "write": 1.282027858253504
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0000606494471695,
    "p99_ratio": {
      "write": 0.5464520035309748
    },
    "scheduled_p99_ratio": {
      "write": 0.5538932364151458
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0000307313346943,
    "p99_ratio": {
      "write": 0.331628855104167
    },
    "scheduled_p99_ratio": {
      "write": 0.33493271411983316
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0000480601938857,
    "p99_ratio": {
      "write": 1.1711030122643369
    },
    "scheduled_p99_ratio": {
      "write": 1.1732424744736796
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.9999127473555859,
    "p99_ratio": {
      "write": 0.9866004689722176
    },
    "scheduled_p99_ratio": {
      "write": 0.9837403566757715
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0001558900844754,
    "p99_ratio": {
      "write": 1.3813654227550953
    },
    "scheduled_p99_ratio": {
      "write": 1.3831357722953375
    }
  }
]
```

Scheduled-arrival p99 medians (includes backlog):

```json
{
  "before": {
    "write": {
      "p50_scheduled_ms": 7.947152000269853,
      "p95_scheduled_ms": 9.899967501041829,
      "p99_scheduled_ms": 14.049726498342352,
      "max_start_delay_ms": 1.7205455005750991
    }
  },
  "after": {
    "write": {
      "p50_scheduled_ms": 7.841301499865949,
      "p95_scheduled_ms": 9.889641498375568,
      "p99_scheduled_ms": 13.219958000263432,
      "max_start_delay_ms": 1.6011930019885767
    }
  }
}
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 0,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495929585002159,
    "goodput_successful_per_second": 80.02605914170788,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.347877999563934,
        "p95_ms": 8.968832000391558,
        "p99_ms": 12.11306400000467,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.347877999563934,
            "p95_ms": 8.968832000391558,
            "p99_ms": 12.11306400000467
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.473036002920708,
          "p95_scheduled_ms": 9.139502999460092,
          "p99_scheduled_ms": 12.2380909997446,
          "max_start_delay_ms": 2.460217001498677
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49458221399982,
    "goodput_successful_per_second": 80.03468886534908,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.092899002804188,
        "p95_ms": 10.33393900070223,
        "p99_ms": 14.53737799965893,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.092899002804188,
            "p95_ms": 10.33393900070223,
            "p99_ms": 14.53737799965893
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.224378998420434,
          "p95_scheduled_ms": 10.570271999313263,
          "p99_scheduled_ms": 14.639897995948559,
          "max_start_delay_ms": 4.337729998951545
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495384932000889,
    "goodput_successful_per_second": 80.02954734423454,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.827909001207445,
        "p95_ms": 9.837337998760631,
        "p99_ms": 15.131570999074029,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.827909001207445,
            "p95_ms": 9.837337998760631,
            "p99_ms": 15.131570999074029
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.957199999509612,
          "p95_scheduled_ms": 9.969840000849217,
          "p99_scheduled_ms": 15.259371997672133,
          "max_start_delay_ms": 1.3476740023179445
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495199829001649,
    "goodput_successful_per_second": 80.03073289624203,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.968276000610786,
        "p95_ms": 9.819138998864219,
        "p99_ms": 19.881446001818404,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.968276000610786,
            "p95_ms": 9.819138998864219,
            "p99_ms": 19.881446001818404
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.093862001260277,
          "p95_scheduled_ms": 10.031688001618022,
          "p99_scheduled_ms": 20.01888499944471,
          "max_start_delay_ms": 2.284092999616405
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 8,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494634719001624,
    "goodput_successful_per_second": 80.03435254327341,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.873505001043668,
        "p95_ms": 22.323971999867354,
        "p99_ms": 49.45560300257057,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.873505001043668,
            "p95_ms": 22.323971999867354,
            "p99_ms": 49.45560300257057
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.013637001567986,
          "p95_scheduled_ms": 22.87207800327451,
          "p99_scheduled_ms": 49.58231400451041,
          "max_start_delay_ms": 1.776125001924811
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 11,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495868463000079,
    "goodput_successful_per_second": 80.02645057932327,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.578564000141341,
        "p95_ms": 9.323137997853337,
        "p99_ms": 11.451767997641582,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.578564000141341,
            "p95_ms": 9.323137997853337,
            "p99_ms": 11.451767997641582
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.698493998759659,
          "p95_scheduled_ms": 9.514542998658726,
          "p99_scheduled_ms": 11.55974599896581,
          "max_start_delay_ms": 1.6649659992253873
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 12,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49528732500039,
    "goodput_successful_per_second": 80.0301724954507,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.33171600222704,
        "p95_ms": 9.14411600024323,
        "p99_ms": 11.075537000579061,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.33171600222704,
            "p95_ms": 9.14411600024323,
            "p99_ms": 11.075537000579061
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.461291999788955,
          "p95_scheduled_ms": 9.328362997621298,
          "p99_scheduled_ms": 11.227982999116648,
          "max_start_delay_ms": 1.5132840017031413
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 15,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496642414000235,
    "goodput_successful_per_second": 80.02149432392179,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.80891700196662,
        "p95_ms": 9.71096100329305,
        "p99_ms": 13.335210001969244,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.80891700196662,
            "p95_ms": 9.71096100329305,
            "p99_ms": 13.335210001969244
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.937104001030093,
          "p95_scheduled_ms": 9.83009500123444,
          "p99_scheduled_ms": 13.459555000736145,
          "max_start_delay_ms": 0.784064999606926
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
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
    "wall_seconds": 12.495990773000813,
    "goodput_successful_per_second": 80.02566728527265,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.6531580016308,
        "p95_ms": 9.473264999542153,
        "p99_ms": 10.980253999150591,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.6531580016308,
            "p95_ms": 9.473264999542153,
            "p99_ms": 10.980253999150591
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.782235999911791,
          "p95_scheduled_ms": 9.588644999894314,
          "p99_scheduled_ms": 11.162033002619864,
          "max_start_delay_ms": 1.0964380016957875
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495304722997389,
    "goodput_successful_per_second": 80.03006106441866,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.740352000837447,
        "p95_ms": 9.712655999464914,
        "p99_ms": 12.756361000356264,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.740352000837447,
            "p95_ms": 9.712655999464914,
            "p99_ms": 12.756361000356264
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.871489000535803,
          "p95_scheduled_ms": 9.838885998760816,
          "p99_scheduled_ms": 12.877531000413,
          "max_start_delay_ms": 1.2997319972782861
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495553275999555,
    "goodput_successful_per_second": 80.02846916116303,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.908143001259305,
        "p95_ms": 9.816146000957815,
        "p99_ms": 19.429911000770517,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.908143001259305,
            "p95_ms": 9.816146000957815,
            "p99_ms": 19.429911000770517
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.032570000068517,
          "p95_scheduled_ms": 9.94039699799032,
          "p99_scheduled_ms": 19.562940000469098,
          "max_start_delay_ms": 1.5860590028751176
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494442047998746,
    "goodput_successful_per_second": 80.03558671594875,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.473808000213467,
        "p95_ms": 9.163143000478158,
        "p99_ms": 10.864256000786554,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.473808000213467,
            "p95_ms": 9.163143000478158,
            "p99_ms": 10.864256000786554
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.609535001392942,
          "p95_scheduled_ms": 9.30892600081279,
          "p99_scheduled_ms": 11.088325001765043,
          "max_start_delay_ms": 0.9080039999389555
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 9,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49425075399995,
    "goodput_successful_per_second": 80.03681210574847,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.782232998579275,
        "p95_ms": 9.912304001773009,
        "p99_ms": 16.400905002228683,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.782232998579275,
            "p95_ms": 9.912304001773009,
            "p99_ms": 16.400905002228683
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.905800997832557,
          "p95_scheduled_ms": 10.041995999927167,
          "p99_scheduled_ms": 16.606739001872484,
          "max_start_delay_ms": 21.936534001724795
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 10,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495267938000325,
    "goodput_successful_per_second": 80.0302966660541,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.781512998917606,
        "p95_ms": 10.09866200183751,
        "p99_ms": 13.41119999779039,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.781512998917606,
            "p95_ms": 10.09866200183751,
            "p99_ms": 13.41119999779039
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.909070001915097,
          "p95_scheduled_ms": 10.212542001681868,
          "p99_scheduled_ms": 13.562385000113863,
          "max_start_delay_ms": 2.3160210002970416
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 13,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496377666997432,
    "goodput_successful_per_second": 80.02318965126756,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.686510001803981,
        "p95_ms": 9.29986999835819,
        "p99_ms": 10.92712999889045,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.686510001803981,
            "p95_ms": 9.29986999835819,
            "p99_ms": 10.92712999889045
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.811113999196095,
          "p95_scheduled_ms": 9.47882199761807,
          "p99_scheduled_ms": 11.04542000030051,
          "max_start_delay_ms": 1.9209409983886871
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 14,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494694615001208,
    "goodput_successful_per_second": 80.03396888143179,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.65524300004472,
        "p95_ms": 10.417000001325505,
        "p99_ms": 18.42079800189822,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.65524300004472,
            "p95_ms": 10.417000001325505,
            "p99_ms": 18.42079800189822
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.780088002618868,
          "p95_scheduled_ms": 10.62653900225996,
          "p99_scheduled_ms": 18.61639200069476,
          "max_start_delay_ms": 1.6163270011020359
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9998741845517097,
    "p99_ratio": {
      "write": 0.9910903014144264
    },
    "scheduled_p99_ratio": {
      "write": 0.9902541909890459
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9999820403466194,
    "p99_ratio": {
      "write": 0.5585061236177612
    },
    "scheduled_p99_ratio": {
      "write": 0.5527327180101838
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0000399055319782,
    "p99_ratio": {
      "write": 1.1525762269250914
    },
    "scheduled_p99_ratio": {
      "write": 1.1332913922959054
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9999316952415553,
    "p99_ratio": {
      "write": 1.1740874931848069
    },
    "scheduled_p99_ratio": {
      "write": 1.1879618343220335
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 0.9999452476478907,
    "p99_ratio": {
      "write": 0.9510835087392041
    },
    "scheduled_p99_ratio": {
      "write": 0.9488471076783173
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.000073474654189,
    "p99_ratio": {
      "write": 1.0217866201782517
    },
    "scheduled_p99_ratio": {
      "write": 1.0199805904011172
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.9999790945411441,
    "p99_ratio": {
      "write": 28.36264214364222
    },
    "scheduled_p99_ratio": {
      "write": 28.882864410788724
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 0.9999880055458888,
    "p99_ratio": {
      "write": 1.326638714548494
    },
    "scheduled_p99_ratio": {
      "write": 1.316124854582926
    }
  }
]
```

Scheduled-arrival p99 medians (includes backlog):

```json
{
  "before": {
    "write": {
      "p50_scheduled_ms": 7.82795399936731,
      "p95_scheduled_ms": 9.611036002752371,
      "p99_scheduled_ms": 11.648112998955185,
      "max_start_delay_ms": 1.7159639992314624
    }
  },
  "after": {
    "write": {
      "p50_scheduled_ms": 7.788649001668091,
      "p95_scheduled_ms": 9.630509999624337,
      "p99_scheduled_ms": 12.305111498790211,
      "max_start_delay_ms": 1.7223684990312904
    }
  }
}
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 16,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49450853000235,
    "goodput_successful_per_second": 80.03516085476728,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.985412998095853,
        "p95_ms": 9.812742999201873,
        "p99_ms": 11.408916001528269,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.985412998095853,
            "p95_ms": 9.812742999201873,
            "p99_ms": 11.408916001528269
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.128745001158677,
          "p95_scheduled_ms": 10.041705001640366,
          "p99_scheduled_ms": 11.540857998625142,
          "max_start_delay_ms": 1.5475689979211893
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496007854999334,
    "goodput_successful_per_second": 80.02555789046863,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.673558000533376,
        "p95_ms": 9.262748000764987,
        "p99_ms": 19.152884000504855,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.673558000533376,
            "p95_ms": 9.262748000764987,
            "p99_ms": 19.152884000504855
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.820501003152458,
          "p95_scheduled_ms": 9.410571001353674,
          "p99_scheduled_ms": 19.674569000926567,
          "max_start_delay_ms": 2.3291750003409106
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495909052999195,
    "goodput_successful_per_second": 80.02619063236426,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.713563001743751,
        "p95_ms": 9.346315000584582,
        "p99_ms": 11.083437002525898,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.713563001743751,
            "p95_ms": 9.346315000584582,
            "p99_ms": 11.083437002525898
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.8354069955821615,
          "p95_scheduled_ms": 9.501936998276506,
          "p99_scheduled_ms": 11.376240996469278,
          "max_start_delay_ms": 2.9520659991248976
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495464725998318,
    "goodput_successful_per_second": 80.02903628861276,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.01942099860753,
        "p95_ms": 9.69842099948437,
        "p99_ms": 11.843940999824554,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.01942099860753,
            "p95_ms": 9.69842099948437,
            "p99_ms": 11.843940999824554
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.146143998601474,
          "p95_scheduled_ms": 9.826082998188213,
          "p99_scheduled_ms": 11.971158997766906,
          "max_start_delay_ms": 1.4570159983122721
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 24,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.497080178000033,
    "goodput_successful_per_second": 80.01869122680421,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.19465699896682,
        "p95_ms": 10.03543700062437,
        "p99_ms": 12.214346999826375,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.19465699896682,
            "p95_ms": 10.03543700062437,
            "p99_ms": 12.214346999826375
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.329058000526857,
          "p95_scheduled_ms": 10.16129900017404,
          "p99_scheduled_ms": 12.349330998404184,
          "max_start_delay_ms": 0.8668109985592309
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 27,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495444353000494,
    "goodput_successful_per_second": 80.02916677067775,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.68170000083046,
        "p95_ms": 9.555679000186501,
        "p99_ms": 11.02020400139736,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.68170000083046,
            "p95_ms": 9.555679000186501,
            "p99_ms": 11.02020400139736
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.805586999893421,
          "p95_scheduled_ms": 9.693576001154725,
          "p99_scheduled_ms": 11.1419630011369,
          "max_start_delay_ms": 1.860279000538867
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 28,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494561561998125,
    "goodput_successful_per_second": 80.03482115302654,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.531056999141583,
        "p95_ms": 9.24058699820307,
        "p99_ms": 11.070800999732455,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.531056999141583,
            "p95_ms": 9.24058699820307,
            "p99_ms": 11.070800999732455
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.6659919977828395,
          "p95_scheduled_ms": 9.368703002110124,
          "p99_scheduled_ms": 11.195052000402939,
          "max_start_delay_ms": 1.5716489979240578
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 31,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496792332000041,
    "goodput_successful_per_second": 80.02053434458854,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.667767000384629,
        "p95_ms": 9.400636001373641,
        "p99_ms": 11.57013799820561,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.667767000384629,
            "p95_ms": 9.400636001373641,
            "p99_ms": 11.57013799820561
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.795446999807609,
          "p95_scheduled_ms": 9.528496004350018,
          "p99_scheduled_ms": 11.755367999285227,
          "max_start_delay_ms": 1.8622310017235577
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

after — every trial, extremes and correctness:

```json
[
  {
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496080730001268,
    "goodput_successful_per_second": 80.02509119512536,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.657492002181243,
        "p95_ms": 9.503277000476373,
        "p99_ms": 11.307265998766525,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.657492002181243,
            "p95_ms": 9.503277000476373,
            "p99_ms": 11.307265998766525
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.7763330009474885,
          "p95_scheduled_ms": 9.635166999942157,
          "p99_scheduled_ms": 11.428383000748,
          "max_start_delay_ms": 0.6213220003701281
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.4962322829997,
    "goodput_successful_per_second": 80.02412065918733,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.641759999387432,
        "p95_ms": 9.476645001996076,
        "p99_ms": 10.697002999222605,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.641759999387432,
            "p95_ms": 9.476645001996076,
            "p99_ms": 10.697002999222605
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.7698870009044185,
          "p95_scheduled_ms": 9.606442999938736,
          "p99_scheduled_ms": 10.874777999561047,
          "max_start_delay_ms": 1.7227899988938589
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49541041699922,
    "goodput_successful_per_second": 80.02938412007363,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.724469000095269,
        "p95_ms": 9.496889000729425,
        "p99_ms": 12.774506001733243,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.724469000095269,
            "p95_ms": 9.496889000729425,
            "p99_ms": 12.774506001733243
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.8490470004908275,
          "p95_scheduled_ms": 9.625852999306517,
          "p99_scheduled_ms": 12.892595997982426,
          "max_start_delay_ms": 0.9310800014645793
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496318284000154,
    "goodput_successful_per_second": 80.0235699246205,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.682405997911701,
        "p95_ms": 9.526109999569599,
        "p99_ms": 13.905822997912765,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.682405997911701,
            "p95_ms": 9.526109999569599,
            "p99_ms": 13.905822997912765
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.800965002388693,
          "p95_scheduled_ms": 9.682597003120463,
          "p99_scheduled_ms": 14.221280001947889,
          "max_start_delay_ms": 1.8095740015269257
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 25,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.497764460000326,
    "goodput_successful_per_second": 80.01431001524683,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.802936001098715,
        "p95_ms": 9.536093999486184,
        "p99_ms": 11.61686400155304,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.802936001098715,
            "p95_ms": 9.536093999486184,
            "p99_ms": 11.61686400155304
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.932146003440721,
          "p95_scheduled_ms": 9.643427001719829,
          "p99_scheduled_ms": 11.717626999597996,
          "max_start_delay_ms": 1.288179999392014
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 26,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494526321999729,
    "goodput_successful_per_second": 80.03504688603125,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.44270999712171,
        "p95_ms": 9.333904999948572,
        "p99_ms": 11.260297000262653,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.44270999712171,
            "p95_ms": 9.333904999948572,
            "p99_ms": 11.260297000262653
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.576590000098804,
          "p95_scheduled_ms": 9.554175998346182,
          "p99_scheduled_ms": 11.36458600012702,
          "max_start_delay_ms": 3.1616999985999428
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 29,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494822772001498,
    "goodput_successful_per_second": 80.03314798836588,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.966537999891443,
        "p95_ms": 219.23388200229965,
        "p99_ms": 313.99716699888813,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.966537999891443,
            "p95_ms": 219.23388200229965,
            "p99_ms": 313.99716699888813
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 8.095060002233367,
          "p95_scheduled_ms": 231.76817700368701,
          "p99_scheduled_ms": 323.34516899936716,
          "max_start_delay_ms": 98.73769299883861
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 30,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496942226000101,
    "goodput_successful_per_second": 80.01957454196139,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.643201002792921,
        "p95_ms": 9.42271599706146,
        "p99_ms": 15.349393001088174,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.643201002792921,
            "p95_ms": 9.42271599706146,
            "p99_ms": 15.349393001088174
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "write": {
          "p50_scheduled_ms": 7.772466997266747,
          "p95_scheduled_ms": 9.606506002455717,
          "p99_scheduled_ms": 15.471531998628052,
          "max_start_delay_ms": 1.721946999168722
        }
      }
    },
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
      "largest_encoded_bytes": 27792,
      "largest_authority_bytes": 20406,
      "largest_ordinary_authority_bytes": 20358,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.999924270265639,
    "p99_ratio": {
      "read": 0.021373783604803194,
      "write": 0.04937730199394863
    },
    "scheduled_p99_ratio": {
      "read": 0.011766513472972563,
      "write": 0.035056395971815854
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9999983924945596,
    "p99_ratio": {
      "read": 1.0399390343490256,
      "write": 0.9274332957080413
    },
    "scheduled_p99_ratio": {
      "read": 1.0262402368882555,
      "write": 0.8731631703084285
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0001048488487134,
    "p99_ratio": {
      "read": 0.8520440129096563,
      "write": 0.8979200610744273
    },
    "scheduled_p99_ratio": {
      "read": 0.8547005431399511,
      "write": 0.8995530253479171
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9999576232556949,
    "p99_ratio": {
      "read": 0.9416384866788222,
      "write": 1.0492532349268617
    },
    "scheduled_p99_ratio": {
      "read": 0.8959814000544256,
      "write": 1.0479582385098252
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 0.9999610661074415,
    "p99_ratio": {
      "read": 1.0617678534495882,
      "write": 0.8103379510510129
    },
    "scheduled_p99_ratio": {
      "read": 1.0588362319717568,
      "write": 0.7996923573715493
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.000060230958921,
    "p99_ratio": {
      "read": 0.9403676407268216,
      "write": 0.9101518462458299
    },
    "scheduled_p99_ratio": {
      "read": 0.9560502510544012,
      "write": 0.9127298004989255
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.999890341173227,
    "p99_ratio": {
      "read": 0.9329451950854908,
      "write": 1.2624322068857041
    },
    "scheduled_p99_ratio": {
      "read": 0.9364364331186231,
      "write": 1.2991924765989675
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 0.9998739484778526,
    "p99_ratio": {
      "read": 1.0913987183884417,
      "write": 1.2430538622688492
    },
    "scheduled_p99_ratio": {
      "read": 1.1036673236592265,
      "write": 1.2407725368637004
    }
  }
]
```

Scheduled-arrival p99 medians (includes backlog):

```json
{
  "before": {
    "read": {
      "p50_scheduled_ms": 4.075273502166965,
      "p95_scheduled_ms": 5.066756499218172,
      "p99_scheduled_ms": 6.667307998213801,
      "max_start_delay_ms": 2.205586999480147
    },
    "write": {
      "p50_scheduled_ms": 7.898069501607097,
      "p95_scheduled_ms": 9.9507420000009,
      "p99_scheduled_ms": 12.780490998920868,
      "max_start_delay_ms": 1.2026829990645638
    }
  },
  "after": {
    "read": {
      "p50_scheduled_ms": 4.184066499874461,
      "p95_scheduled_ms": 5.20697700085293,
      "p99_scheduled_ms": 6.449804999647313,
      "max_start_delay_ms": 1.327982001384953
    },
    "write": {
      "p50_scheduled_ms": 7.721526999375783,
      "p95_scheduled_ms": 9.681507501227316,
      "p99_scheduled_ms": 11.612115002208157,
      "max_start_delay_ms": 1.049127498845337
    }
  }
}
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 32,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494343805003155,
    "goodput_successful_per_second": 80.03621603557654,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.4701320002786815,
        "p95_ms": 153.52979799718014,
        "p99_ms": 289.7030359999917,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.4701320002786815,
            "p95_ms": 153.52979799718014,
            "p99_ms": 289.7030359999917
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
        "p50_ms": 9.119020996877225,
        "p95_ms": 92.53720099877683,
        "p99_ms": 219.9893789984344,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.119020996877225,
            "p95_ms": 92.53720099877683,
            "p99_ms": 219.9893789984344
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.59320200025104,
          "p95_scheduled_ms": 425.8690730021044,
          "p99_scheduled_ms": 538.2997279994015,
          "max_start_delay_ms": 469.81444400080363
        },
        "write": {
          "p50_scheduled_ms": 9.24327300162986,
          "p95_scheduled_ms": 257.6378539997677,
          "p99_scheduled_ms": 313.05414300004486,
          "max_start_delay_ms": 274.64947000407847
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 35,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494494933998794,
    "goodput_successful_per_second": 80.03524794578915,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.080015998624731,
        "p95_ms": 5.091355000331532,
        "p99_ms": 6.090658000175608,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.080015998624731,
            "p95_ms": 5.091355000331532,
            "p99_ms": 6.090658000175608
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
        "p50_ms": 7.686630997341126,
        "p95_ms": 9.60693700108095,
        "p99_ms": 12.3761579998245,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.686630997341126,
            "p95_ms": 9.60693700108095,
            "p99_ms": 12.3761579998245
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.171593998762546,
          "p95_scheduled_ms": 5.274357998132473,
          "p99_scheduled_ms": 6.467090999649372,
          "max_start_delay_ms": 2.3957129997143056
        },
        "write": {
          "p50_scheduled_ms": 7.80403999669943,
          "p95_scheduled_ms": 9.861780996288871,
          "p99_scheduled_ms": 13.281441995786736,
          "max_start_delay_ms": 1.054486998327775
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 36,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496106293001503,
    "goodput_successful_per_second": 80.02492748961764,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.955356998631032,
        "p95_ms": 5.016732000513002,
        "p99_ms": 6.799102997320006,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.955356998631032,
            "p95_ms": 5.016732000513002,
            "p99_ms": 6.799102997320006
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
        "p50_ms": 7.747349001874682,
        "p95_ms": 10.025159001088468,
        "p99_ms": 13.691123000171501,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.747349001874682,
            "p95_ms": 10.025159001088468,
            "p99_ms": 13.691123000171501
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.045166999276262,
          "p95_scheduled_ms": 5.102529998112004,
          "p99_scheduled_ms": 6.888608000735985,
          "max_start_delay_ms": 5.044156001531519
        },
        "write": {
          "p50_scheduled_ms": 7.86918800076819,
          "p95_scheduled_ms": 10.257859001285397,
          "p99_scheduled_ms": 13.810182001179783,
          "max_start_delay_ms": 1.7224170005647466
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 39,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49467287600055,
    "goodput_successful_per_second": 80.03410812945528,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9782880012353417,
        "p95_ms": 4.78735999786295,
        "p99_ms": 5.909134000830818,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9782880012353417,
            "p95_ms": 4.78735999786295,
            "p99_ms": 5.909134000830818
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
        "p50_ms": 7.7546799984702375,
        "p95_ms": 9.376341000461252,
        "p99_ms": 10.899345001234906,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.7546799984702375,
            "p95_ms": 9.376341000461252,
            "p99_ms": 10.899345001234906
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.068115002155537,
          "p95_scheduled_ms": 4.915048004477285,
          "p99_scheduled_ms": 6.323148001683876,
          "max_start_delay_ms": 3.0123030010145158
        },
        "write": {
          "p50_scheduled_ms": 7.873060003475985,
          "p95_scheduled_ms": 9.59749900357565,
          "p99_scheduled_ms": 11.073259003751446,
          "max_start_delay_ms": 1.4567530015483499
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 40,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495489756001916,
    "goodput_successful_per_second": 80.02887598060519,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9582859972142614,
        "p95_ms": 4.917457001283765,
        "p99_ms": 6.187199000123655,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9582859972142614,
            "p95_ms": 4.917457001283765,
            "p99_ms": 6.187199000123655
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
        "p50_ms": 7.913049001217587,
        "p95_ms": 9.913193000102183,
        "p99_ms": 14.193450999300694,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.913049001217587,
            "p95_ms": 9.913193000102183,
            "p99_ms": 14.193450999300694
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.04484200043953,
          "p95_scheduled_ms": 5.0309830003243405,
          "p99_scheduled_ms": 6.321478998870589,
          "max_start_delay_ms": 1.6278130024147686
        },
        "write": {
          "p50_scheduled_ms": 8.038585001486354,
          "p95_scheduled_ms": 10.029184999439167,
          "p99_scheduled_ms": 14.53048400071566,
          "max_start_delay_ms": 1.3508789998013526
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 43,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495323642997391,
    "goodput_successful_per_second": 80.02993988558418,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.051400002936134,
        "p95_ms": 4.9726469987945165,
        "p99_ms": 6.775583002308849,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.051400002936134,
            "p95_ms": 4.9726469987945165,
            "p99_ms": 6.775583002308849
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
        "p50_ms": 7.6464779995149,
        "p95_ms": 9.419788999366574,
        "p99_ms": 12.061294000886846,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.6464779995149,
            "p95_ms": 9.419788999366574,
            "p99_ms": 12.061294000886846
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.148389998590574,
          "p95_scheduled_ms": 5.142009998962749,
          "p99_scheduled_ms": 6.867524996778229,
          "max_start_delay_ms": 2.015460999245988
        },
        "write": {
          "p50_scheduled_ms": 7.773209996230435,
          "p95_scheduled_ms": 9.607285999663873,
          "p99_scheduled_ms": 12.185304996819468,
          "max_start_delay_ms": 0.9682759991846979
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 44,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495161261002067,
    "goodput_successful_per_second": 80.03097992188727,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9975269974092953,
        "p95_ms": 4.754655998112867,
        "p99_ms": 6.122901999333408,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9975269974092953,
            "p95_ms": 4.754655998112867,
            "p99_ms": 6.122901999333408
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
        "p50_ms": 7.803946999047184,
        "p95_ms": 9.762335001141764,
        "p99_ms": 11.233765999349998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.803946999047184,
            "p95_ms": 9.762335001141764,
            "p99_ms": 11.233765999349998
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.082432002178393,
          "p95_scheduled_ms": 4.900354000710649,
          "p99_scheduled_ms": 6.208006001543254,
          "max_start_delay_ms": 1.3425770011963323
        },
        "write": {
          "p50_scheduled_ms": 7.923078999738209,
          "p95_scheduled_ms": 9.872299000562634,
          "p99_scheduled_ms": 11.353600999427726,
          "max_start_delay_ms": 0.9005620013340376
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 47,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494711844999983,
    "goodput_successful_per_second": 80.03385851592653,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9810109992686193,
        "p95_ms": 4.77095200039912,
        "p99_ms": 6.730542998411693,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9810109992686193,
            "p95_ms": 4.77095200039912,
            "p99_ms": 6.730542998411693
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
        "p50_ms": 7.9498280028929,
        "p95_ms": 10.01269200060051,
        "p99_ms": 12.154129002738046,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.9498280028929,
            "p95_ms": 10.01269200060051,
            "p99_ms": 12.154129002738046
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.067265002959175,
          "p95_scheduled_ms": 4.8496429990336765,
          "p99_scheduled_ms": 6.904818001203239,
          "max_start_delay_ms": 0.8664810047775973
        },
        "write": {
          "p50_scheduled_ms": 8.077315000264207,
          "p95_scheduled_ms": 10.22028200168279,
          "p99_scheduled_ms": 12.279540002055,
          "max_start_delay_ms": 0.8858569999574684
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

after — every trial, extremes and correctness:

```json
[
  {
    "trial": 33,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49529007000092,
    "goodput_successful_per_second": 80.03015491419691,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.10049399943091,
        "p95_ms": 5.129432000103407,
        "p99_ms": 6.192050001118332,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.10049399943091,
            "p95_ms": 5.129432000103407,
            "p99_ms": 6.192050001118332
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
        "p50_ms": 7.551579998107627,
        "p95_ms": 9.30395399700501,
        "p99_ms": 10.862482002266916,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.551579998107627,
            "p95_ms": 9.30395399700501,
            "p99_ms": 10.862482002266916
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.1901820004568435,
          "p95_scheduled_ms": 5.226301000220701,
          "p99_scheduled_ms": 6.333911002002424,
          "max_start_delay_ms": 0.7480830026906915
        },
        "write": {
          "p50_scheduled_ms": 7.666659003007226,
          "p95_scheduled_ms": 9.454261002247222,
          "p99_scheduled_ms": 10.974549997627037,
          "max_start_delay_ms": 1.5453900014108513
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 34,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494515018999664,
    "goodput_successful_per_second": 80.03511928869266,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.087646000698442,
        "p95_ms": 5.038153998611961,
        "p99_ms": 6.333912999252789,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.087646000698442,
            "p95_ms": 5.038153998611961,
            "p99_ms": 6.333912999252789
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
        "p50_ms": 7.589348999317735,
        "p95_ms": 9.680307000962785,
        "p99_ms": 11.478061001980677,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.589348999317735,
            "p95_ms": 9.680307000962785,
            "p99_ms": 11.478061001980677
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.177950999292079,
          "p95_scheduled_ms": 5.1487679993442725,
          "p99_scheduled_ms": 6.636788999458076,
          "max_start_delay_ms": 2.2343400014506187
        },
        "write": {
          "p50_scheduled_ms": 7.721828998910496,
          "p95_scheduled_ms": 9.789310999622103,
          "p99_scheduled_ms": 11.596865999308648,
          "max_start_delay_ms": 1.0001279988500755
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 37,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494796228002087,
    "goodput_successful_per_second": 80.0333180111333,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.004698002972873,
        "p95_ms": 5.016939001507126,
        "p99_ms": 5.793135002022609,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.004698002972873,
            "p95_ms": 5.016939001507126,
            "p99_ms": 5.793135002022609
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
        "p50_ms": 7.707135999226011,
        "p95_ms": 9.73413899919251,
        "p99_ms": 12.29353400049149,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.707135999226011,
            "p95_ms": 9.73413899919251,
            "p99_ms": 12.29353400049149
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.085498003405519,
          "p95_scheduled_ms": 5.146837000211235,
          "p99_scheduled_ms": 5.887696999707259,
          "max_start_delay_ms": 2.072387000225717
        },
        "write": {
          "p50_scheduled_ms": 7.841612001357134,
          "p95_scheduled_ms": 9.877551998215495,
          "p99_scheduled_ms": 12.422990999766625,
          "max_start_delay_ms": 1.558898002258502
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 38,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495202381996933,
    "goodput_successful_per_second": 80.0307165445194,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.075614000612404,
        "p95_ms": 4.863204001594568,
        "p99_ms": 5.564267998124706,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.075614000612404,
            "p95_ms": 4.863204001594568,
            "p99_ms": 5.564267998124706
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
        "p50_ms": 7.589887998619815,
        "p95_ms": 9.4573610003863,
        "p99_ms": 11.436173001129646,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.589887998619815,
            "p95_ms": 9.4573610003863,
            "p99_ms": 11.436173001129646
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.174384997895686,
          "p95_scheduled_ms": 4.964962998201372,
          "p99_scheduled_ms": 5.665422999300063,
          "max_start_delay_ms": 0.4492980006034486
        },
        "write": {
          "p50_scheduled_ms": 7.72122499984107,
          "p95_scheduled_ms": 9.620814995287219,
          "p99_scheduled_ms": 11.604313000134425,
          "max_start_delay_ms": 0.9676019981270656
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 41,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495976272999542,
    "goodput_successful_per_second": 80.02576014494619,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.200036997644929,
        "p95_ms": 5.0446310015104245,
        "p99_ms": 6.5693690012267325,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.200036997644929,
            "p95_ms": 5.0446310015104245,
            "p99_ms": 6.5693690012267325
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
        "p50_ms": 7.925551999505842,
        "p95_ms": 9.533840002404759,
        "p99_ms": 11.501492001116276,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.925551999505842,
            "p95_ms": 9.533840002404759,
            "p99_ms": 11.501492001116276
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.3118579997099005,
          "p95_scheduled_ms": 5.18765300148516,
          "p99_scheduled_ms": 6.693411003652727,
          "max_start_delay_ms": 1.2959830019099172
        },
        "write": {
          "p50_scheduled_ms": 8.05436700102291,
          "p95_scheduled_ms": 9.68992400157731,
          "p99_scheduled_ms": 11.619917004281888,
          "max_start_delay_ms": 1.6237279996857978
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 42,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494571082999755,
    "goodput_successful_per_second": 80.03476016560589,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.104894000192871,
        "p95_ms": 5.094051997730276,
        "p99_ms": 6.371539002429927,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.104894000192871,
            "p95_ms": 5.094051997730276,
            "p99_ms": 6.371539002429927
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
        "p50_ms": 7.515322002291214,
        "p95_ms": 9.165744999336312,
        "p99_ms": 10.977609003020916,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.515322002291214,
            "p95_ms": 9.165744999336312,
            "p99_ms": 10.977609003020916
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.204114997264696,
          "p95_scheduled_ms": 5.255022999335779,
          "p99_scheduled_ms": 6.565698997292202,
          "max_start_delay_ms": 1.7188139972859062
        },
        "write": {
          "p50_scheduled_ms": 7.643203000043286,
          "p95_scheduled_ms": 9.29912100036745,
          "p99_scheduled_ms": 11.121890998765593,
          "max_start_delay_ms": 0.9045659971889108
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 45,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49653161599781,
    "goodput_successful_per_second": 80.02220381852354,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.0198910028266255,
        "p95_ms": 5.099544003314804,
        "p99_ms": 5.712332000257447,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.0198910028266255,
            "p95_ms": 5.099544003314804,
            "p99_ms": 5.712332000257447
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
        "p50_ms": 7.687735000217799,
        "p95_ms": 9.977672998502385,
        "p99_ms": 14.181868002197007,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.687735000217799,
            "p95_ms": 9.977672998502385,
            "p99_ms": 14.181868002197007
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.107840999495238,
          "p95_scheduled_ms": 5.235599997831741,
          "p99_scheduled_ms": 5.81340299686417,
          "max_start_delay_ms": 1.0960169965983368
        },
        "write": {
          "p50_scheduled_ms": 7.8194609995989595,
          "p95_scheduled_ms": 10.104816996317822,
          "p99_scheduled_ms": 14.750513000763021,
          "max_start_delay_ms": 1.0981269988405984
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 46,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496287021000171,
    "goodput_successful_per_second": 80.02377012623727,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.1507629975967575,
        "p95_ms": 5.170937001821585,
        "p99_ms": 7.345706002524821,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.1507629975967575,
            "p95_ms": 5.170937001821585,
            "p99_ms": 7.345706002524821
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
        "p50_ms": 7.571546000690432,
        "p95_ms": 9.484211001108633,
        "p99_ms": 15.108236999367364,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.571546000690432,
            "p95_ms": 9.484211001108633,
            "p99_ms": 15.108236999367364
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.247156000928953,
          "p95_scheduled_ms": 5.31042800139403,
          "p99_scheduled_ms": 7.620622003742028,
          "max_start_delay_ms": 1.3599810008599889
        },
        "write": {
          "p50_scheduled_ms": 7.713465001870645,
          "p95_scheduled_ms": 9.67309100087732,
          "p99_scheduled_ms": 15.236115999869071,
          "max_start_delay_ms": 0.983024001470767
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

## mix/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0000190828229565,
    "p99_ratio": {
      "read": 0.02169287298726651,
      "write": 0.0793834561940809
    },
    "scheduled_p99_ratio": {
      "read": 0.015975752753695775,
      "write": 0.05690078047310894
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0000143120739813,
    "p99_ratio": {
      "read": 0.9565649700280718,
      "write": 1.1086572762611393
    },
    "scheduled_p99_ratio": {
      "read": 0.923234252977696,
      "write": 1.1097011071511533
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.00001385379715,
    "p99_ratio": {
      "read": 0.9210895231898004,
      "write": 1.1171073559478466
    },
    "scheduled_p99_ratio": {
      "read": 0.9212521274334294,
      "write": 1.122327595468937
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9994904432663472,
    "p99_ratio": {
      "read": 2.276038155428495,
      "write": 5.659566706942299
    },
    "scheduled_p99_ratio": {
      "read": 2.107077596774805,
      "write": 5.695951388729838
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 0.999885916525674,
    "p99_ratio": {
      "read": 0.8881800026359802,
      "write": 0.9214062077259253
    },
    "scheduled_p99_ratio": {
      "read": 0.9372945995544206,
      "write": 0.9224345905106565
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 0.99995558178014,
    "p99_ratio": {
      "read": 0.9127376056816937,
      "write": 0.8675748908895209
    },
    "scheduled_p99_ratio": {
      "read": 0.8880487178728625,
      "write": 0.9667923869183896
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.0003037072560368,
    "p99_ratio": {
      "read": 0.26385201721774876,
      "write": 0.8161067428022958
    },
    "scheduled_p99_ratio": {
      "read": 0.26843549792533805,
      "write": 0.6682272551002213
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0000433765314891,
    "p99_ratio": {
      "read": 1.1661002941621514,
      "write": 0.9253771938105768
    },
    "scheduled_p99_ratio": {
      "read": 1.1647445381802821,
      "write": 0.9163221651121259
    }
  }
]
```

Scheduled-arrival p99 medians (includes backlog):

```json
{
  "before": {
    "read": {
      "p50_scheduled_ms": 4.073517500728485,
      "p95_scheduled_ms": 5.117834001794108,
      "p99_scheduled_ms": 7.237723000798724,
      "max_start_delay_ms": 1.659125500736991
    },
    "write": {
      "p50_scheduled_ms": 7.942296500914381,
      "p95_scheduled_ms": 9.813001001020893,
      "p99_scheduled_ms": 12.761259500621236,
      "max_start_delay_ms": 1.2969365016033407
    }
  },
  "after": {
    "read": {
      "p50_scheduled_ms": 4.195513500235393,
      "p95_scheduled_ms": 5.240510998191894,
      "p99_scheduled_ms": 6.640132998654735,
      "max_start_delay_ms": 2.0498624980973545
    },
    "write": {
      "p50_scheduled_ms": 7.867720996728167,
      "p95_scheduled_ms": 9.828725498664426,
      "p99_scheduled_ms": 13.361594999878434,
      "max_start_delay_ms": 0.9483884987275815
    }
  }
}
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 48,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495245269001316,
    "goodput_successful_per_second": 80.03044185781918,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.2056659985973965,
        "p95_ms": 99.1912780009443,
        "p99_ms": 316.845306999312,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.2056659985973965,
            "p95_ms": 99.1912780009443,
            "p99_ms": 316.845306999312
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
        "p50_ms": 7.995873002073495,
        "p95_ms": 52.77563299750909,
        "p99_ms": 202.7294699983031,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.995873002073495,
            "p95_ms": 52.77563299750909,
            "p99_ms": 202.7294699983031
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.297422001400264,
          "p95_scheduled_ms": 100.26133299834328,
          "p99_scheduled_ms": 437.4035519977042,
          "max_start_delay_ms": 275.2795240012347
        },
        "write": {
          "p50_scheduled_ms": 8.122045001073275,
          "p95_scheduled_ms": 67.05522599804681,
          "p99_scheduled_ms": 284.9755989991536,
          "max_start_delay_ms": 233.14395099805552
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 51,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49487420800142,
    "goodput_successful_per_second": 80.03281852646614,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9428340023732744,
        "p95_ms": 4.760854000778636,
        "p99_ms": 6.3723219973326195,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9428340023732744,
            "p95_ms": 4.760854000778636,
            "p99_ms": 6.3723219973326195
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
        "p50_ms": 8.079826999164652,
        "p95_ms": 10.096638998220442,
        "p99_ms": 12.366268001642311,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.079826999164652,
            "p95_ms": 10.096638998220442,
            "p99_ms": 12.366268001642311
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.032946002553217,
          "p95_scheduled_ms": 4.887717997917207,
          "p99_scheduled_ms": 6.695902997307712,
          "max_start_delay_ms": 1.0822859985637479
        },
        "write": {
          "p50_scheduled_ms": 8.197727001970634,
          "p95_scheduled_ms": 10.214185000222642,
          "p99_scheduled_ms": 12.46403099867166,
          "max_start_delay_ms": 1.3376579991017934
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 52,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495953020999877,
    "goodput_successful_per_second": 80.02590905387254,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9842189980845433,
        "p95_ms": 4.912284999591066,
        "p99_ms": 6.04341799771646,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9842189980845433,
            "p95_ms": 4.912284999591066,
            "p99_ms": 6.04341799771646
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
        "p50_ms": 7.586816002003616,
        "p95_ms": 9.351398999569938,
        "p99_ms": 11.161262998939492,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.586816002003616,
            "p95_ms": 9.351398999569938,
            "p99_ms": 11.161262998939492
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.0887590002967045,
          "p95_scheduled_ms": 5.02094400144415,
          "p99_scheduled_ms": 6.142058002296835,
          "max_start_delay_ms": 0.8557200017094146
        },
        "write": {
          "p50_scheduled_ms": 7.706747001066105,
          "p95_scheduled_ms": 9.465225000894861,
          "p99_scheduled_ms": 11.282441999355797,
          "max_start_delay_ms": 0.5661379982484505
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 55,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494854168002348,
    "goodput_successful_per_second": 80.03294688791698,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.987231000792235,
        "p95_ms": 4.996880001272075,
        "p99_ms": 6.476466998719843,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.987231000792235,
            "p95_ms": 4.996880001272075,
            "p99_ms": 6.476466998719843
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
        "p50_ms": 7.818359998054802,
        "p95_ms": 9.57033099984983,
        "p99_ms": 11.650628999632318,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.818359998054802,
            "p95_ms": 9.57033099984983,
            "p99_ms": 11.650628999632318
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.0767460013739765,
          "p95_scheduled_ms": 5.198423001274932,
          "p99_scheduled_ms": 7.097451001754962,
          "max_start_delay_ms": 1.6132230011862703
        },
        "write": {
          "p50_scheduled_ms": 7.955938999657519,
          "p95_scheduled_ms": 9.696731001895387,
          "p99_scheduled_ms": 11.88254400040023,
          "max_start_delay_ms": 0.3715089987963438
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 56,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495607749002374,
    "goodput_successful_per_second": 80.0281202872936,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9300329990510363,
        "p95_ms": 5.029601001297124,
        "p99_ms": 7.451288001902867,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9300329990510363,
            "p95_ms": 5.029601001297124,
            "p99_ms": 7.451288001902867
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
        "p50_ms": 7.794998000463238,
        "p95_ms": 9.652562002884224,
        "p99_ms": 11.781643002905184,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.794998000463238,
            "p95_ms": 9.652562002884224,
            "p99_ms": 11.781643002905184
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.0245119998871814,
          "p95_scheduled_ms": 5.119886001921259,
          "p99_scheduled_ms": 7.794863002345664,
          "max_start_delay_ms": 1.276281000173185
        },
        "write": {
          "p50_scheduled_ms": 7.928654002171243,
          "p95_scheduled_ms": 9.81264200163423,
          "p99_scheduled_ms": 12.005171003693249,
          "max_start_delay_ms": 1.256215004104888
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 59,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49569089599754,
    "goodput_successful_per_second": 80.02758777590338,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.9836399992054794,
        "p95_ms": 5.100652000692207,
        "p99_ms": 6.799802002205979,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.9836399992054794,
            "p95_ms": 5.100652000692207,
            "p99_ms": 6.799802002205979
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
        "p50_ms": 7.6899690029677,
        "p95_ms": 9.567252000124427,
        "p99_ms": 13.206136001826962,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.6899690029677,
            "p95_ms": 9.567252000124427,
            "p99_ms": 13.206136001826962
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.070289000082994,
          "p95_scheduled_ms": 5.1924289982707705,
          "p99_scheduled_ms": 7.377994999842485,
          "max_start_delay_ms": 2.3035999984131195
        },
        "write": {
          "p50_scheduled_ms": 7.830388996808324,
          "p95_scheduled_ms": 9.696281998913037,
          "p99_scheduled_ms": 13.334652998310048,
          "max_start_delay_ms": 1.8716649974521715
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 60,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.500075508000009,
    "goodput_successful_per_second": 79.99951675171907,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.017707000457449,
        "p95_ms": 5.003754999052035,
        "p99_ms": 21.803448998980457,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.017707000457449,
            "p95_ms": 5.003754999052035,
            "p99_ms": 21.803448998980457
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
        "p50_ms": 7.962697000039043,
        "p95_ms": 10.240034000162268,
        "p99_ms": 18.91926900134422,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.962697000039043,
            "p95_ms": 10.240034000162268,
            "p99_ms": 18.91926900134422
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.117451000638539,
          "p95_scheduled_ms": 5.1157820016669575,
          "p99_scheduled_ms": 21.895964000577806,
          "max_start_delay_ms": 39.4886520007276
        },
        "write": {
          "p50_scheduled_ms": 8.107106001261855,
          "p95_scheduled_ms": 10.413568001240492,
          "p99_scheduled_ms": 23.29185599955963,
          "max_start_delay_ms": 40.80600700035575
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 63,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495201708999957,
    "goodput_successful_per_second": 80.03072085500844,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 3.944416999729583,
        "p95_ms": 4.752283999550855,
        "p99_ms": 5.686774999048794,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 3.944416999729583,
            "p95_ms": 4.752283999550855,
            "p99_ms": 5.686774999048794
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
        "p50_ms": 7.756924998830073,
        "p95_ms": 9.69542500024545,
        "p99_ms": 12.783477999619208,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.756924998830073,
            "p95_ms": 9.69542500024545,
            "p99_ms": 12.783477999619208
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.038394003146095,
          "p95_scheduled_ms": 4.86900200121454,
          "p99_scheduled_ms": 5.776586003776174,
          "max_start_delay_ms": 1.7050280002877116
        },
        "write": {
          "p50_scheduled_ms": 7.8778360002615955,
          "p95_scheduled_ms": 9.813360000407556,
          "p99_scheduled_ms": 13.058488002570812,
          "max_start_delay_ms": 0.9619340016797651
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```

after — every trial, extremes and correctness:

```json
[
  {
    "trial": 49,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495006828998157,
    "goodput_successful_per_second": 80.0319690645723,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.058995000377763,
        "p95_ms": 4.953143001330318,
        "p99_ms": 6.87328500134754,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.058995000377763,
            "p95_ms": 4.953143001330318,
            "p99_ms": 6.87328500134754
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
        "p50_ms": 7.762512999761384,
        "p95_ms": 9.95950200012885,
        "p99_ms": 16.093366000859533,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.762512999761384,
            "p95_ms": 9.95950200012885,
            "p99_ms": 16.093366000859533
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.1459569983999245,
          "p95_scheduled_ms": 5.103389998112107,
          "p99_scheduled_ms": 6.987851000303635,
          "max_start_delay_ms": 1.2013569976261351
        },
        "write": {
          "p50_scheduled_ms": 7.887499996286351,
          "p95_scheduled_ms": 10.086018995934865,
          "p99_scheduled_ms": 16.215333998843562,
          "max_start_delay_ms": 0.7154539998737164
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 50,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.494695382996724,
    "goodput_successful_per_second": 80.03396396208582,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.014994003227912,
        "p95_ms": 5.087069999717642,
        "p99_ms": 6.0955400003877,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.014994003227912,
            "p95_ms": 5.087069999717642,
            "p99_ms": 6.0955400003877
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
        "p50_ms": 7.696977001614869,
        "p95_ms": 9.550938000757014,
        "p99_ms": 13.709953000216046,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.696977001614869,
            "p95_ms": 9.550938000757014,
            "p99_ms": 13.709953000216046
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.114925995963858,
          "p95_scheduled_ms": 5.236339999100892,
          "p99_scheduled_ms": 6.181887001730502,
          "max_start_delay_ms": 1.0394679993623868
        },
        "write": {
          "p50_scheduled_ms": 7.847941997169983,
          "p95_scheduled_ms": 9.671282998169772,
          "p99_scheduled_ms": 13.831348998792237,
          "max_start_delay_ms": 0.3573659996618517
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 53,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.495779906999815,
    "goodput_successful_per_second": 80.02701771658332,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.112824000912951,
        "p95_ms": 5.006283001421252,
        "p99_ms": 5.566529001953313,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.112824000912951,
            "p95_ms": 5.006283001421252,
            "p99_ms": 5.566529001953313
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
        "p50_ms": 7.878704000177095,
        "p95_ms": 9.865585998340975,
        "p99_ms": 12.468328997783829,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.878704000177095,
            "p95_ms": 9.865585998340975,
            "p99_ms": 12.468328997783829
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.205717003060272,
          "p95_scheduled_ms": 5.18093500068062,
          "p99_scheduled_ms": 5.658384001435479,
          "max_start_delay_ms": 0.8988930021587294
        },
        "write": {
          "p50_scheduled_ms": 7.99347100473824,
          "p95_scheduled_ms": 10.016320000431733,
          "p99_scheduled_ms": 12.662596000154736,
          "max_start_delay_ms": 1.2497190036810935
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 54,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.501224250998348,
    "goodput_successful_per_second": 79.99216556091616,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.104522999114124,
        "p95_ms": 8.980743001302471,
        "p99_ms": 14.740686001459835,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.104522999114124,
            "p95_ms": 8.980743001302471,
            "p99_ms": 14.740686001459835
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
        "p50_ms": 8.010647998162312,
        "p95_ms": 23.086039000190794,
        "p99_ms": 65.93751200125553,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.010647998162312,
            "p95_ms": 23.086039000190794,
            "p99_ms": 65.93751200125553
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.187051999906544,
          "p95_scheduled_ms": 9.192557001370005,
          "p99_scheduled_ms": 14.954880000004778,
          "max_start_delay_ms": 3.067883000767324
        },
        "write": {
          "p50_scheduled_ms": 8.139911999023752,
          "p95_scheduled_ms": 23.85828600017703,
          "p99_scheduled_ms": 67.6823930007231,
          "max_start_delay_ms": 2.9976240002724808
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 57,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.497033453997574,
    "goodput_successful_per_second": 80.01899040128745,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.1401560010854155,
        "p95_ms": 5.329119998350507,
        "p99_ms": 6.618084997171536,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.1401560010854155,
            "p95_ms": 5.329119998350507,
            "p99_ms": 6.618084997171536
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
        "p50_ms": 7.521079998696223,
        "p95_ms": 9.460250999836717,
        "p99_ms": 10.855679000087548,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.521079998696223,
            "p95_ms": 9.460250999836717,
            "p99_ms": 10.855679000087548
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.229974998452235,
          "p95_scheduled_ms": 5.494968998391414,
          "p99_scheduled_ms": 7.306082996365149,
          "max_start_delay_ms": 3.412276997551089
        },
        "write": {
          "p50_scheduled_ms": 7.670028997381451,
          "p95_scheduled_ms": 9.79957299932721,
          "p99_scheduled_ms": 11.073984998802189,
          "max_start_delay_ms": 1.1813229975814465
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 58,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.496245956997882,
    "goodput_successful_per_second": 80.02403309291469,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.151730001467513,
        "p95_ms": 5.200432999117766,
        "p99_ms": 6.206434998603072,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.151730001467513,
            "p95_ms": 5.200432999117766,
            "p99_ms": 6.206434998603072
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
        "p50_ms": 7.574073999421671,
        "p95_ms": 9.187142000882886,
        "p99_ms": 11.4573120008572,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.574073999421671,
            "p95_ms": 9.187142000882886,
            "p99_ms": 11.4573120008572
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.245219999575056,
          "p95_scheduled_ms": 5.505267999978969,
          "p99_scheduled_ms": 6.55201900008251,
          "max_start_delay_ms": 7.7196710008138325
        },
        "write": {
          "p50_scheduled_ms": 7.694416995946085,
          "p95_scheduled_ms": 9.35078499969677,
          "p99_scheduled_ms": 12.891841000964632,
          "max_start_delay_ms": 3.0863769970892463
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 61,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49628029700034,
    "goodput_successful_per_second": 80.02381318543601,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.1172479977831244,
        "p95_ms": 4.979339999408694,
        "p99_ms": 5.752884000685299,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.1172479977831244,
            "p95_ms": 4.979339999408694,
            "p99_ms": 5.752884000685299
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
        "p50_ms": 7.807550999132218,
        "p95_ms": 9.733339000376873,
        "p99_ms": 15.440143000887474,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.807550999132218,
            "p95_ms": 9.733339000376873,
            "p99_ms": 15.440143000887474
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.203975000564242,
          "p95_scheduled_ms": 5.079055998066906,
          "p99_scheduled_ms": 5.877653999050381,
          "max_start_delay_ms": 0.7317359995795414
        },
        "write": {
          "p50_scheduled_ms": 7.938407001347514,
          "p95_scheduled_ms": 9.85787799800164,
          "p99_scheduled_ms": 15.564253000775352,
          "max_start_delay_ms": 0.6559510002261959
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 62,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 12.49465973399856,
    "goodput_successful_per_second": 80.0341923100917,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.077794001204893,
        "p95_ms": 5.139717002748512,
        "p99_ms": 6.631349999224767,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.077794001204893,
            "p95_ms": 5.139717002748512,
            "p99_ms": 6.631349999224767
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
        "p50_ms": 7.479630003217608,
        "p95_ms": 9.628367999539478,
        "p99_ms": 11.82953899842687,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.479630003217608,
            "p95_ms": 9.628367999539478,
            "p99_ms": 11.82953899842687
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
    "paced": {
      "arrival_rate_per_second": 80.0,
      "per_kind": {
        "read": {
          "p50_scheduled_ms": 4.168510997260455,
          "p95_scheduled_ms": 5.244681997282896,
          "p99_scheduled_ms": 6.728246997226961,
          "max_start_delay_ms": 2.898367998568574
        },
        "write": {
          "p50_scheduled_ms": 7.602364996273536,
          "p95_scheduled_ms": 9.750450997671578,
          "p99_scheduled_ms": 11.965781999606406,
          "max_start_delay_ms": 0.6620009990001563
        }
      }
    },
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
      "largest_encoded_bytes": 27791,
      "largest_authority_bytes": 20405,
      "largest_ordinary_authority_bytes": 20357,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  }
]
```
