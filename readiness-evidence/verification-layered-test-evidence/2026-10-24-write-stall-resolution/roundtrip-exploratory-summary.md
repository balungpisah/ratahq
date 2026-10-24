# roundtrip-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1434.026 → 1413.294 (-1.45%) | 9.439 → 9.597 (+1.68%) | — |
| read/32 | 2110.270 → 2062.743 (-2.25%) | 21.105 → 22.240 (+5.38%) | — |
| write/32 | 142.407 → 148.726 (+4.44%) | — | 241.388 → 232.614 (-3.63%) |
| mix/8 | 262.272 → 270.963 (+3.31%) | 9.383 → 9.540 (+1.68%) | 65.553 → 66.398 (+1.29%) |
| mix/32 | 267.728 → 276.667 (+3.34%) | 16.086 → 15.763 (-2.01%) | 299.541 → 307.048 (+2.51%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0224661570565836,
    "p99_ratio": {
      "read": 1.0008304530459087
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0279718146768813,
    "p99_ratio": {
      "read": 0.6690201451500253
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.990196169919006,
    "p99_ratio": {
      "read": 1.0220189605097802
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9467080933844002,
    "p99_ratio": {
      "read": 1.2545434584510786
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
    "wall_seconds": 0.692812918,
    "goodput_successful_per_second": 1443.3911002796863,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.395104000000001,
        "p95_ms": 7.640597,
        "p99_ms": 8.986661,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.395104000000001,
            "p95_ms": 7.640597,
            "p99_ms": 8.986661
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.72602273,
    "goodput_successful_per_second": 1377.3673449590208,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.508147,
        "p95_ms": 8.510418000000001,
        "p99_ms": 13.614741,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.508147,
            "p95_ms": 8.510418000000001,
            "p99_ms": 13.614741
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.701921467,
    "goodput_successful_per_second": 1424.6608018329778,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.376818,
        "p95_ms": 8.32384,
        "p99_ms": 9.868722,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.376818,
            "p95_ms": 8.32384,
            "p99_ms": 9.868722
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.677493581,
    "goodput_successful_per_second": 1476.0287448391337,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.254663,
        "p95_ms": 7.560201,
        "p99_ms": 9.008501,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.254663,
            "p95_ms": 7.560201,
            "p99_ms": 9.008501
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.677590073,
    "goodput_successful_per_second": 1475.8185514326449,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.260245,
        "p95_ms": 7.71424,
        "p99_ms": 8.994124,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.260245,
            "p95_ms": 7.71424,
            "p99_ms": 8.994124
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.706267156,
    "goodput_successful_per_second": 1415.8948090742024,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.37207,
        "p95_ms": 7.873151999999999,
        "p99_ms": 9.108536,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.37207,
            "p95_ms": 7.873151999999999,
            "p99_ms": 9.108536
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.708871119,
    "goodput_successful_per_second": 1410.6936694087547,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.454535,
        "p95_ms": 8.435877,
        "p99_ms": 10.086021,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.454535,
            "p95_ms": 8.435877,
            "p99_ms": 10.086021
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 0.715630917,
    "goodput_successful_per_second": 1397.3683588072256,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.498322,
        "p95_ms": 8.130933,
        "p99_ms": 11.301556000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.498322,
            "p95_ms": 8.130933,
            "p99_ms": 11.301556000000001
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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

## read/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9774277184969689,
    "p99_ratio": {
      "read": 0.9947309692166162
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0180239671891345,
    "p99_ratio": {
      "read": 1.007841159744397
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9552780388556319,
    "p99_ratio": {
      "read": 1.1068256339527198
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9655564548128456,
    "p99_ratio": {
      "read": 1.0904158047258787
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
    "wall_seconds": 0.464113544,
    "goodput_successful_per_second": 2154.645157263499,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.593157000000001,
        "p95_ms": 18.607760000000003,
        "p99_ms": 20.663193,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.593157000000001,
            "p95_ms": 18.607760000000003,
            "p99_ms": 20.663193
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.473485255,
    "goodput_successful_per_second": 2111.9981867228366,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.782544999999999,
        "p95_ms": 18.659338,
        "p99_ms": 20.758919000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.782544999999999,
            "p95_ms": 18.659338,
            "p99_ms": 20.758919000000002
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.47426144,
    "goodput_successful_per_second": 2108.5416516257364,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.821613000000001,
        "p95_ms": 19.31022,
        "p99_ms": 21.450535,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.821613000000001,
            "p95_ms": 19.31022,
            "p99_ms": 21.450535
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.478122095,
    "goodput_successful_per_second": 2091.515975642163,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.96877,
        "p95_ms": 19.187576,
        "p99_ms": 21.604829,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.96877,
            "p95_ms": 19.187576,
            "p99_ms": 21.604829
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "trial": 9,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.474831576,
    "goodput_successful_per_second": 2106.0099002346046,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.038017,
        "p95_ms": 19.117971,
        "p99_ms": 20.554318,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.038017,
            "p95_ms": 19.117971,
            "p99_ms": 20.554318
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.465102267,
    "goodput_successful_per_second": 2150.0647727438404,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.641214,
        "p95_ms": 18.721965,
        "p99_ms": 20.921693,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.641214,
            "p95_ms": 18.721965,
            "p99_ms": 20.921693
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.496464297,
    "goodput_successful_per_second": 2014.2435338104485,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.478757,
        "p95_ms": 21.020155,
        "p99_ms": 23.742002000000003,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.478757,
            "p95_ms": 21.020155,
            "p99_ms": 23.742002000000003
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.495177773,
    "goodput_successful_per_second": 2019.4767506254768,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.483839,
        "p95_ms": 20.070997,
        "p99_ms": 23.558247,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.483839,
            "p95_ms": 20.070997,
            "p99_ms": 23.558247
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "goodput_ratio": 1.1417544341611316,
    "p99_ratio": {
      "write": 0.7685598980965312
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0315335781964141,
    "p99_ratio": {
      "write": 1.010992124191422
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0352148996537083,
    "p99_ratio": {
      "write": 0.966126659104343
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0456948939037498,
    "p99_ratio": {
      "write": 0.9611837329994455
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 16,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.464635744,
    "goodput_successful_per_second": 133.96500971983664,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 231.286621,
        "p95_ms": 274.039509,
        "p99_ms": 297.73275,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 231.286621,
            "p95_ms": 274.039509,
            "p99_ms": 297.73275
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
      "largest_encoded_bytes": 27792,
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
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.921874229,
    "goodput_successful_per_second": 144.469542051253,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 220.266731,
        "p95_ms": 231.041638,
        "p99_ms": 233.528657,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 220.266731,
            "p95_ms": 231.041638,
            "p99_ms": 233.528657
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
      "largest_encoded_bytes": 27792,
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
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.999263891,
    "goodput_successful_per_second": 142.8721670697185,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 222.653782,
        "p95_ms": 235.799214,
        "p99_ms": 240.885392,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 222.653782,
            "p95_ms": 235.799214,
            "p99_ms": 240.885392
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
      "largest_encoded_bytes": 27792,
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
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.045165479,
    "goodput_successful_per_second": 141.9413075506555,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 224.165055,
        "p95_ms": 238.466001,
        "p99_ms": 241.89049400000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 224.165055,
            "p95_ms": 238.466001,
            "p99_ms": 241.89049400000002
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
      "largest_encoded_bytes": 27792,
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
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.537864466,
    "goodput_successful_per_second": 152.95514387006259,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 205.379123,
        "p95_ms": 223.179265,
        "p99_ms": 228.825452,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 205.379123,
            "p95_ms": 223.179265,
            "p99_ms": 228.825452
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
      "largest_encoded_bytes": 27792,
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
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.71027524,
    "goodput_successful_per_second": 149.02518365252632,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 212.43635,
        "p95_ms": 227.301075,
        "p99_ms": 236.095633,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 212.43635,
            "p95_ms": 227.301075,
            "p99_ms": 236.095633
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
      "largest_encoded_bytes": 27792,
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
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.761169969,
    "goodput_successful_per_second": 147.90339609638647,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 215.058685,
        "p95_ms": 228.952733,
        "p99_ms": 232.72579900000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 215.058685,
            "p95_ms": 228.952733,
            "p99_ms": 232.72579900000002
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
      "largest_encoded_bytes": 27792,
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
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.73730504,
    "goodput_successful_per_second": 148.42730053974222,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 213.664579,
        "p95_ms": 225.77129100000002,
        "p99_ms": 232.501208,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 213.664579,
            "p95_ms": 225.77129100000002,
            "p99_ms": 232.501208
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
      "largest_encoded_bytes": 27792,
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

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0029321009566519,
    "p99_ratio": {
      "read": 0.9566730550254691,
      "write": 0.8720080543400253
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0337994465546536,
    "p99_ratio": {
      "read": 1.0579194476674185,
      "write": 1.0746766502696272
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.033695897086912,
    "p99_ratio": {
      "read": 1.1176921705537144,
      "write": 0.9835273545812071
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.044070437594276,
    "p99_ratio": {
      "read": 1.0461595154881305,
      "write": 1.114340494795041
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 24,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.809546092,
    "goodput_successful_per_second": 262.49846460710575,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.263149,
        "p95_ms": 8.288778,
        "p99_ms": 9.760461999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.263149,
            "p95_ms": 8.288778,
            "p99_ms": 9.760461999999999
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
        "p50_ms": 27.433628000000002,
        "p95_ms": 55.074555999999994,
        "p99_ms": 76.876814,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.433628000000002,
            "p95_ms": 55.074555999999994,
            "p99_ms": 76.876814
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.770111583,
    "goodput_successful_per_second": 265.24413879662086,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.001356,
        "p95_ms": 7.24059,
        "p99_ms": 8.874653,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.001356,
            "p95_ms": 7.24059,
            "p99_ms": 8.874653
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
        "p50_ms": 27.512452,
        "p95_ms": 53.482013,
        "p99_ms": 59.953506,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.512452,
            "p95_ms": 53.482013,
            "p99_ms": 59.953506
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.816128665,
    "goodput_successful_per_second": 262.04567187988147,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.147936,
        "p95_ms": 8.156112,
        "p99_ms": 9.501898,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.147936,
            "p95_ms": 8.156112,
            "p99_ms": 9.501898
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
        "p50_ms": 27.784104,
        "p95_ms": 54.473158,
        "p99_ms": 66.860117,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.784104,
            "p95_ms": 54.473158,
            "p99_ms": 66.860117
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.851932102,
    "goodput_successful_per_second": 259.6099758562151,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.145194,
        "p95_ms": 7.720251,
        "p99_ms": 9.264417,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.145194,
            "p95_ms": 7.720251,
            "p99_ms": 9.264417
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
        "p50_ms": 27.97514,
        "p95_ms": 55.856375,
        "p99_ms": 64.246521,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.97514,
            "p95_ms": 55.856375,
            "p99_ms": 64.246521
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "trial": 25,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.798408774,
    "goodput_successful_per_second": 263.2681366062999,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.2306610000000004,
        "p95_ms": 7.894395,
        "p99_ms": 9.337570999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.2306610000000004,
            "p95_ms": 7.894395,
            "p99_ms": 9.337570999999999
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
        "p50_ms": 27.392091,
        "p95_ms": 54.414961999999996,
        "p99_ms": 67.03720100000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.392091,
            "p95_ms": 54.414961999999996,
            "p99_ms": 67.03720100000001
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.646850069,
    "goodput_successful_per_second": 274.20924388981234,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.047846,
        "p95_ms": 8.187906,
        "p99_ms": 9.388668,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.047846,
            "p95_ms": 8.187906,
            "p99_ms": 9.388668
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
        "p50_ms": 26.264783,
        "p95_ms": 56.512759,
        "p99_ms": 64.430633,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.264783,
            "p95_ms": 56.512759,
            "p99_ms": 64.430633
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.691732429,
    "goodput_successful_per_second": 270.87553587161665,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.169576999999999,
        "p95_ms": 8.711490000000001,
        "p99_ms": 10.620197,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.169576999999999,
            "p95_ms": 8.711490000000001,
            "p99_ms": 10.620197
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
        "p50_ms": 26.637026000000002,
        "p95_ms": 49.779285,
        "p99_ms": 65.758754,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.637026000000002,
            "p95_ms": 49.779285,
            "p99_ms": 65.758754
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.68934122,
    "goodput_successful_per_second": 271.05110109603794,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.151613,
        "p95_ms": 8.386013,
        "p99_ms": 9.692058,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.151613,
            "p95_ms": 8.386013,
            "p99_ms": 9.692058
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
        "p50_ms": 26.464933,
        "p95_ms": 57.139848,
        "p99_ms": 71.5925,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.464933,
            "p95_ms": 57.139848,
            "p99_ms": 71.5925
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "goodput_ratio": 0.9981469014497344,
    "p99_ratio": {
      "read": 0.9214583826659958,
      "write": 1.0441710417612993
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0672311103981997,
    "p99_ratio": {
      "read": 1.0386686263135982,
      "write": 1.0032111946441364
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0539767867990135,
    "p99_ratio": {
      "read": 1.1220660505911093,
      "write": 1.0664618371484977
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0170832097972973,
    "p99_ratio": {
      "read": 0.9625172182477597,
      "write": 1.0168860278249194
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 32,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.609393803,
    "goodput_successful_per_second": 277.0548337421191,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.345249,
        "p95_ms": 13.272184,
        "p99_ms": 16.672524000000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.345249,
            "p95_ms": 13.272184,
            "p99_ms": 16.672524000000003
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
        "p50_ms": 109.17113,
        "p95_ms": 116.41405300000001,
        "p99_ms": 290.589524,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.17113,
            "p95_ms": 116.41405300000001,
            "p99_ms": 290.589524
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.858504541,
    "goodput_successful_per_second": 259.16776548378306,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.226405,
        "p95_ms": 12.943813,
        "p99_ms": 15.455165,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.226405,
            "p95_ms": 12.943813,
            "p99_ms": 15.455165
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
        "p50_ms": 117.315822,
        "p95_ms": 124.418819,
        "p99_ms": 296.806362,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 117.315822,
            "p95_ms": 124.418819,
            "p99_ms": 296.806362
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.797062862,
    "goodput_successful_per_second": 263.361454983465,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.231943,
        "p95_ms": 14.31148,
        "p99_ms": 16.095753000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.231943,
            "p95_ms": 14.31148,
            "p99_ms": 16.095753000000002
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
        "p50_ms": 114.21219,
        "p95_ms": 129.62204499999999,
        "p99_ms": 302.274792,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.21219,
            "p95_ms": 129.62204499999999,
            "p99_ms": 302.274792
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.675206447,
    "goodput_successful_per_second": 272.0935583948708,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.419424,
        "p95_ms": 13.218855999999999,
        "p99_ms": 16.075968,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.419424,
            "p95_ms": 13.218855999999999,
            "p99_ms": 16.075968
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
        "p50_ms": 110.029925,
        "p95_ms": 119.77924700000001,
        "p99_ms": 305.512762,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.029925,
            "p95_ms": 119.77924700000001,
            "p99_ms": 305.512762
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.616094783,
    "goodput_successful_per_second": 276.5414238313675,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.505075000000001,
        "p95_ms": 12.866818,
        "p99_ms": 15.363037,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.505075000000001,
            "p95_ms": 12.866818,
            "p99_ms": 15.363037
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
        "p50_ms": 107.885143,
        "p95_ms": 117.793449,
        "p99_ms": 303.42516600000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.885143,
            "p95_ms": 117.793449,
            "p99_ms": 303.42516600000005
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.615434842,
    "goodput_successful_per_second": 276.591902136678,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.031589,
        "p95_ms": 13.411099,
        "p99_ms": 16.052795000000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.031589,
            "p95_ms": 13.411099,
            "p99_ms": 16.052795000000003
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
        "p50_ms": 108.721738,
        "p95_ms": 117.032419,
        "p99_ms": 297.759465,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 108.721738,
            "p95_ms": 117.032419,
            "p99_ms": 297.759465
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.602605778,
    "goodput_successful_per_second": 277.5768600901855,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.369703999999999,
        "p95_ms": 14.421584,
        "p99_ms": 18.060498000000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.369703999999999,
            "p95_ms": 14.421584,
            "p99_ms": 18.060498000000003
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
        "p50_ms": 106.207664,
        "p95_ms": 121.288474,
        "p99_ms": 322.36453,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 106.207664,
            "p95_ms": 121.288474,
            "p99_ms": 322.36453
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 3.613476667,
    "goodput_successful_per_second": 276.7417897374235,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.161306,
        "p95_ms": 13.634462,
        "p99_ms": 15.473396000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.161306,
            "p95_ms": 13.634462,
            "p99_ms": 15.473396000000001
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
        "p50_ms": 107.94630500000001,
        "p95_ms": 117.731832,
        "p99_ms": 310.671659,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.94630500000001,
            "p95_ms": 117.731832,
            "p99_ms": 310.671659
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
