# rootcause-native-http

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/32 | 1984.202 → 2816.341 (+41.94%) | 22.298 → 19.510 (-12.50%) | — |
| mix/8 | 244.295 → 250.567 (+2.57%) | 9.339 → 9.196 (-1.53%) | 72.574 → 63.224 (-12.88%) |
| mix/32 | 254.851 → 265.295 (+4.10%) | 15.240 → 11.232 (-26.30%) | 310.220 → 235.309 (-24.15%) |

## read/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.471999143996062,
    "p99_ratio": {
      "read": 0.6422220863575865
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3683296201042408,
    "p99_ratio": {
      "read": 1.1216582040694005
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
    "wall_seconds": 0.511703068,
    "goodput_successful_per_second": 1954.2583629770224,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.122584,
        "p95_ms": 20.654907,
        "p99_ms": 22.947677,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.122584,
            "p95_ms": 20.654907,
            "p99_ms": 22.947677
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 0.496488511,
    "goodput_successful_per_second": 2014.1452981174825,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.327668,
        "p95_ms": 19.934086999999998,
        "p99_ms": 21.648988,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.327668,
            "p95_ms": 19.934086999999998,
            "p99_ms": 21.648988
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 0.347624569,
    "goodput_successful_per_second": 2876.6666374493225,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.977751,
        "p95_ms": 13.240518,
        "p99_ms": 14.737505,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.977751,
            "p95_ms": 13.240518,
            "p99_ms": 14.737505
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 0.362842771,
    "goodput_successful_per_second": 2756.0146706078376,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.068575000000001,
        "p95_ms": 15.160444,
        "p99_ms": 24.282765,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.068575000000001,
            "p95_ms": 15.160444,
            "p99_ms": 24.282765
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
      "largest_encoded_bytes": 27783,
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "goodput_ratio": 1.0363256738026696,
    "p99_ratio": {
      "read": 0.9103668858662303,
      "write": 0.8952211024253294
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0151987175915826,
    "p99_ratio": {
      "read": 1.0538486798434863,
      "write": 0.8482543992884622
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
    "wall_seconds": 4.128763495,
    "goodput_successful_per_second": 242.2032652659849,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.4247879999999995,
        "p95_ms": 8.079245,
        "p99_ms": 9.006860999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.4247879999999995,
            "p95_ms": 8.079245,
            "p99_ms": 9.006860999999999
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
        "p50_ms": 30.058365,
        "p95_ms": 59.136394,
        "p99_ms": 70.82097800000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.058365,
            "p95_ms": 59.136394,
            "p99_ms": 70.82097800000001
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.058656136,
    "goodput_successful_per_second": 246.3869730500372,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.2063880000000005,
        "p95_ms": 8.474247,
        "p99_ms": 9.671732,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.2063880000000005,
            "p95_ms": 8.474247,
            "p99_ms": 9.671732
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
        "p50_ms": 29.523225,
        "p95_ms": 59.477548,
        "p99_ms": 74.326906,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.523225,
            "p95_ms": 59.477548,
            "p99_ms": 74.326906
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "trial": 5,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.984040538,
    "goodput_successful_per_second": 251.00146207397853,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.0009310000000005,
        "p95_ms": 7.311968,
        "p99_ms": 8.199548,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.0009310000000005,
            "p95_ms": 7.311968,
            "p99_ms": 8.199548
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
        "p50_ms": 29.678029000000002,
        "p95_ms": 50.283877999999994,
        "p99_ms": 63.400434000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.678029000000002,
            "p95_ms": 50.283877999999994,
            "p99_ms": 63.400434000000004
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.997893285,
    "goodput_successful_per_second": 250.13173907166959,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.727535,
        "p95_ms": 7.889419999999999,
        "p99_ms": 10.192542000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.727535,
            "p95_ms": 7.889419999999999,
            "p99_ms": 10.192542000000001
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
        "p50_ms": 29.757928999999997,
        "p95_ms": 50.641826,
        "p99_ms": 63.048125,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.757928999999997,
            "p95_ms": 50.641826,
            "p99_ms": 63.048125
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "goodput_ratio": 1.0405199654273554,
    "p99_ratio": {
      "read": 0.8094977156938509,
      "write": 0.7932513128965691
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0414391750207037,
    "p99_ratio": {
      "read": 0.6633727476695492,
      "write": 0.7248629277859299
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
    "wall_seconds": 3.941455372,
    "goodput_successful_per_second": 253.71338899432297,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.051794000000001,
        "p95_ms": 13.36088,
        "p99_ms": 15.358493000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.051794000000001,
            "p95_ms": 13.36088,
            "p99_ms": 15.358493000000001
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
        "p50_ms": 118.357732,
        "p95_ms": 132.391052,
        "p99_ms": 305.37649300000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.357732,
            "p95_ms": 132.391052,
            "p99_ms": 305.37649300000004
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 3.906419283,
    "goodput_successful_per_second": 255.98890635007137,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.831624999999999,
        "p95_ms": 13.133731,
        "p99_ms": 15.120894,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.831624999999999,
            "p95_ms": 13.133731,
            "p99_ms": 15.120894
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
        "p50_ms": 118.202508,
        "p95_ms": 126.02317,
        "p99_ms": 315.06257700000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.202508,
            "p95_ms": 126.02317,
            "p99_ms": 315.06257700000003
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 3.787967077,
    "goodput_successful_per_second": 263.9938467448301,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.716461,
        "p95_ms": 10.538227000000001,
        "p99_ms": 12.432665,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.716461,
            "p95_ms": 10.538227000000001,
            "p99_ms": 12.432665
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
        "p50_ms": 116.039699,
        "p95_ms": 125.93992300000001,
        "p99_ms": 242.24030399999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.039699,
            "p95_ms": 125.93992300000001,
            "p99_ms": 242.24030399999998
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
    "wall_seconds": 3.750981696,
    "goodput_successful_per_second": 266.5968754436705,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.481092,
        "p95_ms": 9.140865,
        "p99_ms": 10.030789,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.481092,
            "p95_ms": 9.140865,
            "p99_ms": 10.030789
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
        "p50_ms": 115.471038,
        "p95_ms": 124.519242,
        "p99_ms": 228.377182,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.471038,
            "p95_ms": 124.519242,
            "p99_ms": 228.377182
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
      "largest_authority_bytes": 20400,
      "largest_ordinary_authority_bytes": 20352,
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
