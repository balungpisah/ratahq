# atomic-batch-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1383.319 → 1850.999 (+33.81%) | 9.666 → 6.740 (-30.27%) | — |
| read/32 | 1993.340 → 3404.214 (+70.78%) | 22.282 → 12.495 (-43.92%) | — |
| write/32 | 139.993 → 149.083 (+6.49%) | — | 259.524 → 228.142 (-12.09%) |
| mix/8 | 256.371 → 279.710 (+9.10%) | 9.303 → 8.634 (-7.20%) | 67.582 → 54.456 (-19.42%) |
| mix/32 | 265.362 → 293.438 (+10.58%) | 15.027 → 9.992 (-33.51%) | 296.603 → 205.605 (-30.68%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.28595219778204,
    "p99_ratio": {
      "read": 0.7434389617566217
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.344064993030593,
    "p99_ratio": {
      "read": 0.7311212885533123
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3474505845640252,
    "p99_ratio": {
      "read": 0.6479818695844413
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3957375125759244,
    "p99_ratio": {
      "read": 0.6118209181854539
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
    "wall_seconds": 0.702510637,
    "goodput_successful_per_second": 1423.4659908786548,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.403652999999999,
        "p95_ms": 7.724278,
        "p99_ms": 9.091587,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.403652999999999,
            "p95_ms": 7.724278,
            "p99_ms": 9.091587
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.718179417,
    "goodput_successful_per_second": 1392.4097186984684,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.595498,
        "p95_ms": 7.917183,
        "p99_ms": 9.200085,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.595498,
            "p95_ms": 7.917183,
            "p99_ms": 9.200085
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.742607714,
    "goodput_successful_per_second": 1346.6059955310402,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.577932,
        "p95_ms": 8.494442,
        "p99_ms": 10.421823999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.577932,
            "p95_ms": 8.494442,
            "p99_ms": 10.421823999999999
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.727680713,
    "goodput_successful_per_second": 1374.2290844528677,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.629902,
        "p95_ms": 7.991714000000001,
        "p99_ms": 10.131548,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.629902,
            "p95_ms": 7.991714000000001,
            "p99_ms": 10.131548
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.546296074,
    "goodput_successful_per_second": 1830.5092194383956,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.27124,
        "p95_ms": 5.252388,
        "p99_ms": 6.75904,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.27124,
            "p95_ms": 5.252388,
            "p99_ms": 6.75904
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.534333846,
    "goodput_successful_per_second": 1871.489158858187,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.1904639999999995,
        "p95_ms": 5.232716,
        "p99_ms": 6.7263779999999995,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.1904639999999995,
            "p95_ms": 5.232716,
            "p99_ms": 6.7263779999999995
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.551120555,
    "goodput_successful_per_second": 1814.4850358557212,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.309521,
        "p95_ms": 5.5876399999999995,
        "p99_ms": 6.753152999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.309521,
            "p95_ms": 5.5876399999999995,
            "p99_ms": 6.753152999999999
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.521359286,
    "goodput_successful_per_second": 1918.0630840437354,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.082628,
        "p95_ms": 5.108814,
        "p99_ms": 6.198693,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.082628,
            "p95_ms": 5.108814,
            "p99_ms": 6.198693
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "goodput_ratio": 1.6286420423387695,
    "p99_ratio": {
      "read": 0.589791991996905
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.7411265546978554,
    "p99_ratio": {
      "read": 0.5863240991053632
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.6558970521959595,
    "p99_ratio": {
      "read": 0.5449351791878828
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.8973477610497005,
    "p99_ratio": {
      "read": 0.5380037303027896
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
    "wall_seconds": 0.503353261,
    "goodput_successful_per_second": 1986.6763116093132,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.642993,
        "p95_ms": 20.880992000000003,
        "p99_ms": 25.997942,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.642993,
            "p95_ms": 20.880992000000003,
            "p99_ms": 25.997942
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.501401771,
    "goodput_successful_per_second": 1994.4085917478737,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.749721000000001,
        "p95_ms": 19.993981,
        "p99_ms": 21.501237999999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.749721000000001,
            "p95_ms": 19.993981,
            "p99_ms": 21.501237999999997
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.496385441,
    "goodput_successful_per_second": 2014.5635173856763,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.476595,
        "p95_ms": 20.562942,
        "p99_ms": 22.724722999999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.476595,
            "p95_ms": 20.562942,
            "p99_ms": 22.724722999999997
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.50193962,
    "goodput_successful_per_second": 1992.2715007036104,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.566056999999999,
        "p95_ms": 19.915043,
        "p99_ms": 21.839514,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.566056999999999,
            "p95_ms": 19.915043,
            "p99_ms": 21.839514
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.309063163,
    "goodput_successful_per_second": 3235.5845656054457,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.429936999999999,
        "p95_ms": 13.798184,
        "p99_ms": 15.333378,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.429936999999999,
            "p95_ms": 13.798184,
            "p99_ms": 15.333378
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.287975489,
    "goodput_successful_per_second": 3472.517760009777,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.167225,
        "p95_ms": 11.234563,
        "p99_ms": 12.606694,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.167225,
            "p95_ms": 11.234563,
            "p99_ms": 12.606694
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.299768298,
    "goodput_successful_per_second": 3335.909789900465,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.332859000000001,
        "p95_ms": 11.340648,
        "p99_ms": 12.383501,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.332859000000001,
            "p95_ms": 11.340648,
            "p99_ms": 12.383501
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 0.264548034,
    "goodput_successful_per_second": 3780.031871263122,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.845079,
        "p95_ms": 10.967529,
        "p99_ms": 11.74974,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.845079,
            "p95_ms": 10.967529,
            "p99_ms": 11.74974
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "goodput_ratio": 1.0642526855609218,
    "p99_ratio": {
      "write": 0.8709004107767825
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0659381187488648,
    "p99_ratio": {
      "write": 0.8283039806311024
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.055182710525012,
    "p99_ratio": {
      "write": 0.9460234636935798
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0637444178573534,
    "p99_ratio": {
      "write": 0.9158421135582178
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
    "wall_seconds": 7.169182713,
    "goodput_successful_per_second": 139.48591353191253,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 227.444994,
        "p95_ms": 247.885358,
        "p99_ms": 272.616917,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 227.444994,
            "p95_ms": 247.885358,
            "p99_ms": 272.616917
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 7.117405696,
    "goodput_successful_per_second": 140.5006322123808,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 225.15870099999998,
        "p95_ms": 244.11439800000002,
        "p99_ms": 275.55600400000003,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 225.15870099999998,
            "p95_ms": 244.11439800000002,
            "p99_ms": 275.55600400000003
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 7.193798861,
    "goodput_successful_per_second": 139.00861274024993,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 229.363111,
        "p95_ms": 237.366545,
        "p99_ms": 241.04994299999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 229.363111,
            "p95_ms": 237.366545,
            "p99_ms": 241.04994299999998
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 7.105017757,
    "goodput_successful_per_second": 140.7456017987824,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 225.850581,
        "p95_ms": 240.39365400000003,
        "p99_ms": 246.430761,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 225.850581,
            "p95_ms": 240.39365400000003,
            "p99_ms": 246.430761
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 6.736353885,
    "goodput_successful_per_second": 148.44825807425644,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 213.100856,
        "p95_ms": 226.574841,
        "p99_ms": 237.422185,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 213.100856,
            "p95_ms": 226.574841,
            "p99_ms": 237.422185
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 6.67712841,
    "goodput_successful_per_second": 149.76497958349134,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 212.027723,
        "p95_ms": 225.13583300000002,
        "p99_ms": 228.244135,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 212.027723,
            "p95_ms": 225.13583300000002,
            "p99_ms": 228.244135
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 6.817585987,
    "goodput_successful_per_second": 146.67948477757864,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 217.40542299999998,
        "p95_ms": 224.833783,
        "p99_ms": 228.03890199999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 217.40542299999998,
            "p95_ms": 224.833783,
            "p99_ms": 228.03890199999998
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "wall_seconds": 6.679252683,
    "goodput_successful_per_second": 149.71734825142863,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 212.252021,
        "p95_ms": 222.269456,
        "p99_ms": 225.69166900000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 212.252021,
            "p95_ms": 222.269456,
            "p99_ms": 225.69166900000002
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
      "largest_authority_bytes": 20399,
      "largest_ordinary_authority_bytes": 20351,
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
    "goodput_ratio": 1.0685307801880957,
    "p99_ratio": {
      "read": 0.8901761442521315,
      "write": 0.8459059313839907
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.119220958504806,
    "p99_ratio": {
      "read": 0.8726847026182342,
      "write": 0.7731195958228311
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1061355770125065,
    "p99_ratio": {
      "read": 0.9850240497118289,
      "write": 0.8257097444630721
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0625941343666039,
    "p99_ratio": {
      "read": 0.9824476517954428,
      "write": 0.7354083747988801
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
    "wall_seconds": 3.876242186,
    "goodput_successful_per_second": 257.9818164127478,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.353756000000001,
        "p95_ms": 8.005722,
        "p99_ms": 8.986044,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.353756000000001,
            "p95_ms": 8.005722,
            "p99_ms": 8.986044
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
        "p50_ms": 28.225255,
        "p95_ms": 54.610609,
        "p99_ms": 64.623636,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.225255,
            "p95_ms": 54.610609,
            "p99_ms": 64.623636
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.985659151,
    "goodput_successful_per_second": 250.8995280615254,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.170120000000001,
        "p95_ms": 8.091811000000002,
        "p99_ms": 9.440256,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.170120000000001,
            "p95_ms": 8.091811000000002,
            "p99_ms": 9.440256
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
        "p50_ms": 29.021583,
        "p95_ms": 56.811766,
        "p99_ms": 71.78000700000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.021583,
            "p95_ms": 56.811766,
            "p99_ms": 71.78000700000001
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.925253786,
    "goodput_successful_per_second": 254.76059753553983,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.282509999999999,
        "p95_ms": 8.020275,
        "p99_ms": 9.16643,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.282509999999999,
            "p95_ms": 8.020275,
            "p99_ms": 9.16643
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
        "p50_ms": 28.729644,
        "p95_ms": 55.219952,
        "p99_ms": 65.69618000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.729644,
            "p95_ms": 55.219952,
            "p99_ms": 65.69618000000001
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.813952397,
    "goodput_successful_per_second": 262.1951969790146,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.3270480000000004,
        "p95_ms": 8.134366,
        "p99_ms": 9.459589,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.3270480000000004,
            "p95_ms": 8.134366,
            "p99_ms": 9.459589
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
        "p50_ms": 27.805123000000002,
        "p95_ms": 53.093574999999994,
        "p99_ms": 69.46791300000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.805123000000002,
            "p95_ms": 53.093574999999994,
            "p99_ms": 69.46791300000001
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.627637367,
    "goodput_successful_per_second": 275.66151156585545,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.5527500000000005,
        "p95_ms": 7.23894,
        "p99_ms": 7.999162000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.5527500000000005,
            "p95_ms": 7.23894,
            "p99_ms": 7.999162000000001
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
        "p50_ms": 26.965863,
        "p95_ms": 44.50547400000001,
        "p99_ms": 54.665516999999994,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.965863,
            "p95_ms": 44.50547400000001,
            "p99_ms": 54.665516999999994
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.561101247,
    "goodput_successful_per_second": 280.8120102854239,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.47102,
        "p95_ms": 6.511356,
        "p99_ms": 8.238367,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.47102,
            "p95_ms": 6.511356,
            "p99_ms": 8.238367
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
        "p50_ms": 26.470591000000002,
        "p95_ms": 42.426498,
        "p99_ms": 55.49453,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.470591000000002,
            "p95_ms": 42.426498,
            "p99_ms": 55.49453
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.548619055,
    "goodput_successful_per_second": 281.7997605550253,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.657131,
        "p95_ms": 7.033216,
        "p99_ms": 9.029154,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.657131,
            "p95_ms": 7.033216,
            "p99_ms": 9.029154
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
        "p50_ms": 26.551941999999997,
        "p95_ms": 41.852128,
        "p99_ms": 54.245976,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.551941999999997,
            "p95_ms": 41.852128,
            "p99_ms": 54.245976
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.589284256,
    "goodput_successful_per_second": 278.60707836899724,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.782446,
        "p95_ms": 8.041649,
        "p99_ms": 9.293551,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.782446,
            "p95_ms": 8.041649,
            "p99_ms": 9.293551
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
        "p50_ms": 26.458965,
        "p95_ms": 42.531368,
        "p99_ms": 51.087285,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.458965,
            "p95_ms": 42.531368,
            "p99_ms": 51.087285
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "goodput_ratio": 1.038070719964705,
    "p99_ratio": {
      "read": 0.6760323786703382,
      "write": 0.6995216134233275
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1108172801855374,
    "p99_ratio": {
      "read": 0.7366894940442905,
      "write": 0.704261328678494
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1133455417873779,
    "p99_ratio": {
      "read": 0.8281058558330121,
      "write": 0.6953029090268369
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1008317211008523,
    "p99_ratio": {
      "read": 0.5268861336189964,
      "write": 0.6405986040400807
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
    "wall_seconds": 3.666082358,
    "goodput_successful_per_second": 272.7707406293899,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.44933,
        "p95_ms": 12.219889,
        "p99_ms": 14.000822,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.44933,
            "p95_ms": 12.219889,
            "p99_ms": 14.000822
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
        "p50_ms": 110.665739,
        "p95_ms": 119.39036,
        "p99_ms": 291.290991,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.665739,
            "p95_ms": 119.39036,
            "p99_ms": 291.290991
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.783741392,
    "goodput_successful_per_second": 264.2886752552142,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.601677,
        "p95_ms": 12.366513000000001,
        "p99_ms": 14.279491,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.601677,
            "p95_ms": 12.366513000000001,
            "p99_ms": 14.279491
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
        "p50_ms": 114.62832900000001,
        "p95_ms": 124.571769,
        "p99_ms": 294.559114,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.62832900000001,
            "p95_ms": 124.571769,
            "p99_ms": 294.559114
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.786240849,
    "goodput_successful_per_second": 264.1142071730894,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.804373,
        "p95_ms": 13.445732999999999,
        "p99_ms": 15.77504,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.804373,
            "p95_ms": 13.445732999999999,
            "p99_ms": 15.77504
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
        "p50_ms": 114.80579300000001,
        "p95_ms": 121.67977,
        "p99_ms": 298.645887,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.80579300000001,
            "p95_ms": 121.67977,
            "p99_ms": 298.645887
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.753259026,
    "goodput_successful_per_second": 266.4351149421575,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.149438,
        "p95_ms": 14.026221,
        "p99_ms": 16.283058999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.149438,
            "p95_ms": 14.026221,
            "p99_ms": 16.283058999999998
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
        "p50_ms": 113.055357,
        "p95_ms": 123.02727800000001,
        "p99_ms": 302.453956,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.055357,
            "p95_ms": 123.02727800000001,
            "p99_ms": 302.453956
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.531630637,
    "goodput_successful_per_second": 283.15531911045656,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.620028,
        "p95_ms": 8.697511,
        "p99_ms": 9.465009,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.620028,
            "p95_ms": 8.697511,
            "p99_ms": 9.465009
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
        "p50_ms": 108.88967500000001,
        "p95_ms": 122.850588,
        "p99_ms": 203.764344,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 108.88967500000001,
            "p95_ms": 122.850588,
            "p99_ms": 203.764344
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.406268033,
    "goodput_successful_per_second": 293.57642743083574,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.905844,
        "p95_ms": 9.651656,
        "p99_ms": 10.519551,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.905844,
            "p95_ms": 9.651656,
            "p99_ms": 10.519551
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
        "p50_ms": 104.57992300000001,
        "p95_ms": 114.860457,
        "p99_ms": 207.446593,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 104.57992300000001,
            "p95_ms": 114.860457,
            "p99_ms": 207.446593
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.400777842,
    "goodput_successful_per_second": 294.05037507886703,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.831605,
        "p95_ms": 9.205301,
        "p99_ms": 13.063403,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.831605,
            "p95_ms": 9.205301,
            "p99_ms": 13.063403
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
        "p50_ms": 104.49825,
        "p95_ms": 112.927952,
        "p99_ms": 207.64935400000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 104.49825,
            "p95_ms": 112.927952,
            "p99_ms": 207.64935400000002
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
    "wall_seconds": 3.409475721,
    "goodput_successful_per_second": 293.30022614347865,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.419562999999999,
        "p95_ms": 7.9089350000000005,
        "p99_ms": 8.579318,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.419562999999999,
            "p95_ms": 7.9089350000000005,
            "p99_ms": 8.579318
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
        "p50_ms": 105.34387100000001,
        "p95_ms": 112.848597,
        "p99_ms": 193.751582,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 105.34387100000001,
            "p95_ms": 112.848597,
            "p99_ms": 193.751582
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
      "largest_encoded_bytes": 27779,
      "largest_authority_bytes": 20398,
      "largest_ordinary_authority_bytes": 20350,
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
