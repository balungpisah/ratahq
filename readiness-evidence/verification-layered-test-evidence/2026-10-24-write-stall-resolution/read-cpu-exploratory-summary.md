# read-cpu-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1425.347 → 1831.076 (+28.47%) | 9.342 → 7.928 (-15.13%) | — |
| read/32 | 1980.921 → 3374.116 (+70.33%) | 22.233 → 12.609 (-43.29%) | — |
| write/32 | 135.207 → 137.251 (+1.51%) | — | 269.429 → 258.809 (-3.94%) |
| mix/8 | 252.941 → 266.441 (+5.34%) | 10.420 → 7.936 (-23.83%) | 68.646 → 57.027 (-16.93%) |
| mix/32 | 266.098 → 272.694 (+2.48%) | 17.160 → 8.999 (-47.55%) | 305.404 → 199.503 (-34.68%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1532757547982442,
    "p99_ratio": {
      "read": 1.3476439641634337
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2949792334492074,
    "p99_ratio": {
      "read": 0.7476020201487941
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2782682289307352,
    "p99_ratio": {
      "read": 0.9271324409246771
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3135229048898667,
    "p99_ratio": {
      "read": 0.698107540599318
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
    "wall_seconds": 0.655278125,
    "goodput_successful_per_second": 1526.0695601581388,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.105246,
        "p95_ms": 7.02025,
        "p99_ms": 8.295884,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.105246,
            "p95_ms": 7.02025,
            "p99_ms": 8.295884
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
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.708916225,
    "goodput_successful_per_second": 1410.6039116258062,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.509449,
        "p95_ms": 8.061296,
        "p99_ms": 9.716512,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.509449,
            "p95_ms": 8.061296,
            "p99_ms": 9.716512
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
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.696433807,
    "goodput_successful_per_second": 1435.8866412698428,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.246716999999999,
        "p95_ms": 7.892727000000001,
        "p99_ms": 9.267279,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.246716999999999,
            "p95_ms": 7.892727000000001,
            "p99_ms": 9.267279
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
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.706810131,
    "goodput_successful_per_second": 1414.8071117560141,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.4212,
        "p95_ms": 8.034806999999999,
        "p99_ms": 9.415737,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.4212,
            "p95_ms": 8.034806999999999,
            "p99_ms": 9.415737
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
    "trial": 1,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.56818859,
    "goodput_successful_per_second": 1759.979023866002,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.3240229999999995,
        "p95_ms": 5.884359,
        "p99_ms": 11.179898000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.3240229999999995,
            "p95_ms": 5.884359,
            "p99_ms": 11.179898000000001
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
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.547434435,
    "goodput_successful_per_second": 1826.7027721776399,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.212523999999999,
        "p95_ms": 5.68166,
        "p99_ms": 7.2640839999999995,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.212523999999999,
            "p95_ms": 5.68166,
            "p99_ms": 7.2640839999999995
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
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.544826032,
    "goodput_successful_per_second": 1835.4482738813037,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.209375,
        "p95_ms": 5.343605,
        "p99_ms": 8.591995,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.209375,
            "p95_ms": 5.343605,
            "p99_ms": 8.591995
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
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.538102631,
    "goodput_successful_per_second": 1858.381547292602,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.208471,
        "p95_ms": 5.524752,
        "p99_ms": 6.573197,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.208471,
            "p95_ms": 5.524752,
            "p99_ms": 6.573197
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

## read/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.6480477383289756,
    "p99_ratio": {
      "read": 0.5160454144617257
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.677034361472373,
    "p99_ratio": {
      "read": 0.2952117469498178
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.7310951677139799,
    "p99_ratio": {
      "read": 0.5688576720801471
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.687513401723082,
    "p99_ratio": {
      "read": 0.6019071874305356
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
    "wall_seconds": 0.480516564,
    "goodput_successful_per_second": 2081.093712307491,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.905168,
        "p95_ms": 19.933934999999998,
        "p99_ms": 22.332798,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.905168,
            "p95_ms": 19.933934999999998,
            "p99_ms": 22.332798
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
    "trial": 11,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.52518483,
    "goodput_successful_per_second": 1904.0915557290562,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.615927,
        "p95_ms": 20.941963,
        "p99_ms": 43.221024,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.615927,
            "p95_ms": 20.941963,
            "p99_ms": 43.221024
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
    "trial": 12,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.501166272,
    "goodput_successful_per_second": 1995.3457682004587,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.749052999999998,
        "p95_ms": 20.359586999999998,
        "p99_ms": 21.90273,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.749052999999998,
            "p95_ms": 20.359586999999998,
            "p99_ms": 21.90273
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
    "trial": 15,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.508518407,
    "goodput_successful_per_second": 1966.497153759864,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.905024000000001,
        "p95_ms": 20.400714,
        "p99_ms": 22.13364,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.905024000000001,
            "p95_ms": 20.400714,
            "p99_ms": 22.13364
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
    "trial": 9,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.291567139,
    "goodput_successful_per_second": 3429.741785819012,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.16204,
        "p95_ms": 10.717516999999999,
        "p99_ms": 11.524738,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.16204,
            "p95_ms": 10.717516999999999,
            "p99_ms": 11.524738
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
    "trial": 10,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.313162832,
    "goodput_successful_per_second": 3193.226966347015,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.978757,
        "p95_ms": 12.010662,
        "p99_ms": 12.759354,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.978757,
            "p95_ms": 12.010662,
            "p99_ms": 12.759354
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
    "trial": 13,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.289508215,
    "goodput_successful_per_second": 3454.133417250353,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.318343,
        "p95_ms": 11.295542000000001,
        "p99_ms": 12.459536,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.318343,
            "p95_ms": 11.295542000000001,
            "p99_ms": 12.459536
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
    "trial": 14,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.301341848,
    "goodput_successful_per_second": 3318.4903014200668,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.39123,
        "p95_ms": 11.856667,
        "p99_ms": 13.322397,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.39123,
            "p95_ms": 11.856667,
            "p99_ms": 13.322397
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

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0101776344986981,
    "p99_ratio": {
      "write": 0.9236182485785107
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0427671237245293,
    "p99_ratio": {
      "write": 1.0952070406892875
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9972630293598564,
    "p99_ratio": {
      "write": 0.9307464586365212
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.015180443761346,
    "p99_ratio": {
      "write": 1.0511967230235055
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
    "wall_seconds": 7.375688695,
    "goodput_successful_per_second": 135.58055950461994,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.740532,
        "p95_ms": 246.871929,
        "p99_ms": 269.760913,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.740532,
            "p95_ms": 246.871929,
            "p99_ms": 269.760913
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
    "wall_seconds": 7.581279301,
    "goodput_successful_per_second": 131.90385953306009,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 240.155041,
        "p95_ms": 264.22321900000003,
        "p99_ms": 269.09638,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 240.155041,
            "p95_ms": 264.22321900000003,
            "p99_ms": 269.09638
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
    "wall_seconds": 7.41134956,
    "goodput_successful_per_second": 134.9281924842849,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 234.762876,
        "p95_ms": 258.161216,
        "p99_ms": 273.157078,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 234.762876,
            "p95_ms": 258.161216,
            "p99_ms": 273.157078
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
    "wall_seconds": 7.380887381,
    "goodput_successful_per_second": 135.4850641095292,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 234.206818,
        "p95_ms": 247.8257,
        "p99_ms": 250.55095799999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 234.206818,
            "p95_ms": 247.8257,
            "p99_ms": 250.55095799999998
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
    "wall_seconds": 7.301377939,
    "goodput_successful_per_second": 136.96044888438695,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 231.974926,
        "p95_ms": 244.55506,
        "p99_ms": 249.156102,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 231.974926,
            "p95_ms": 244.55506,
            "p99_ms": 249.156102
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
    "wall_seconds": 7.270347452,
    "goodput_successful_per_second": 137.5450082134534,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.156091,
        "p95_ms": 248.87599899999998,
        "p99_ms": 294.71625,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.156091,
            "p95_ms": 248.87599899999998,
            "p99_ms": 294.71625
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
    "wall_seconds": 7.431689877,
    "goodput_successful_per_second": 134.55889798292776,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 235.85893299999998,
        "p95_ms": 249.92938,
        "p99_ms": 254.239983,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 235.85893299999998,
            "p95_ms": 249.92938,
            "p99_ms": 254.239983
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
    "wall_seconds": 7.270517696,
    "goodput_successful_per_second": 137.54178750574627,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.32083,
        "p95_ms": 247.77888000000002,
        "p99_ms": 263.37834599999996,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.32083,
            "p95_ms": 247.77888000000002,
            "p99_ms": 263.37834599999996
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
    "goodput_ratio": 1.0531036456751297,
    "p99_ratio": {
      "read": 0.7428921383091163,
      "write": 0.826860269492964
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0711412973978685,
    "p99_ratio": {
      "read": 0.8261847428013578,
      "write": 0.8259264000115774
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0433715286997522,
    "p99_ratio": {
      "read": 0.7529914979930116,
      "write": 0.8732132809819622
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0378118154781308,
    "p99_ratio": {
      "read": 0.7589053294805603,
      "write": 0.8018219548730554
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
    "wall_seconds": 4.005727083,
    "goodput_successful_per_second": 249.64256907164835,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.451376,
        "p95_ms": 8.404231,
        "p99_ms": 10.541778,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.451376,
            "p95_ms": 8.404231,
            "p99_ms": 10.541778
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
        "p50_ms": 29.117147,
        "p95_ms": 55.897025000000006,
        "p99_ms": 68.192875,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.117147,
            "p95_ms": 55.897025000000006,
            "p99_ms": 68.192875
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
    "trial": 27,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.0180525,
    "goodput_successful_per_second": 248.87678794639945,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.548166,
        "p95_ms": 8.160998,
        "p99_ms": 9.733294,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.548166,
            "p95_ms": 8.160998,
            "p99_ms": 9.733294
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
        "p50_ms": 29.316748999999998,
        "p95_ms": 57.776188999999995,
        "p99_ms": 69.09987500000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.316748999999998,
            "p95_ms": 57.776188999999995,
            "p99_ms": 69.09987500000001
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
    "trial": 28,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.902609787,
    "goodput_successful_per_second": 256.23878752395495,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.399036000000001,
        "p95_ms": 8.737846000000001,
        "p99_ms": 10.692887,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.399036000000001,
            "p95_ms": 8.737846000000001,
            "p99_ms": 10.692887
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
        "p50_ms": 28.126708,
        "p95_ms": 54.665446,
        "p99_ms": 65.257253,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.126708,
            "p95_ms": 54.665446,
            "p99_ms": 65.257253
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
    "trial": 31,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.897155455,
    "goodput_successful_per_second": 256.5974109955026,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.4984150000000005,
        "p95_ms": 8.629076,
        "p99_ms": 10.297345,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.4984150000000005,
            "p95_ms": 8.629076,
            "p99_ms": 10.297345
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
        "p50_ms": 28.011802,
        "p95_ms": 56.380399999999995,
        "p99_ms": 72.498283,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.011802,
            "p95_ms": 56.380399999999995,
            "p99_ms": 72.498283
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
    "trial": 25,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.803734893,
    "goodput_successful_per_second": 262.8994996050583,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.500105,
        "p95_ms": 7.0259290000000005,
        "p99_ms": 7.831404,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.500105,
            "p95_ms": 7.0259290000000005,
            "p99_ms": 7.831404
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
        "p50_ms": 28.249072,
        "p95_ms": 48.30506,
        "p99_ms": 56.385979000000006,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.249072,
            "p95_ms": 48.30506,
            "p99_ms": 56.385979000000006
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
    "trial": 26,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.751188111,
    "goodput_successful_per_second": 266.5822055331205,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.568053,
        "p95_ms": 6.905101999999999,
        "p99_ms": 8.041499,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.568053,
            "p95_ms": 6.905101999999999,
            "p99_ms": 8.041499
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
        "p50_ms": 28.195849,
        "p95_ms": 45.838893,
        "p99_ms": 57.071411000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.195849,
            "p95_ms": 45.838893,
            "p99_ms": 57.071411000000005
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
    "trial": 29,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.740383631,
    "goodput_successful_per_second": 267.35225545103987,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.812779,
        "p95_ms": 7.165233,
        "p99_ms": 8.051653,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.812779,
            "p95_ms": 7.165233,
            "p99_ms": 8.051653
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
        "p50_ms": 28.023493,
        "p95_ms": 44.044976999999996,
        "p99_ms": 56.9835,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.023493,
            "p95_ms": 44.044976999999996,
            "p99_ms": 56.9835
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
    "trial": 30,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.755165818,
    "goodput_successful_per_second": 266.29982495223067,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.895639999999999,
        "p95_ms": 7.203115,
        "p99_ms": 7.814710000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.895639999999999,
            "p95_ms": 7.203115,
            "p99_ms": 7.814710000000001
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
        "p50_ms": 27.87386,
        "p95_ms": 43.767656,
        "p99_ms": 58.130715,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.87386,
            "p95_ms": 43.767656,
            "p99_ms": 58.130715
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
    "goodput_ratio": 1.0168594603633558,
    "p99_ratio": {
      "read": 0.426571930051261,
      "write": 0.6667644167569121
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0427768028644386,
    "p99_ratio": {
      "read": 0.5604300705961446,
      "write": 0.6156704519463752
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9996797175418058,
    "p99_ratio": {
      "read": 0.5396105927081429,
      "write": 0.6717124469825665
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0116379791758559,
    "p99_ratio": {
      "read": 0.7217630721709583,
      "write": 0.6310204198176926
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
    "wall_seconds": 3.728240638,
    "goodput_successful_per_second": 268.2230298676338,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.812487,
        "p95_ms": 14.979198,
        "p99_ms": 19.579195000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.812487,
            "p95_ms": 14.979198,
            "p99_ms": 19.579195000000002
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
        "p50_ms": 111.349961,
        "p95_ms": 126.12519599999999,
        "p99_ms": 301.445587,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.349961,
            "p95_ms": 126.12519599999999,
            "p99_ms": 301.445587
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
    "wall_seconds": 3.788255236,
    "goodput_successful_per_second": 263.9737656789713,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.785773,
        "p95_ms": 13.188045,
        "p99_ms": 16.409678,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.785773,
            "p95_ms": 13.188045,
            "p99_ms": 16.409678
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
        "p50_ms": 113.959485,
        "p95_ms": 133.63672,
        "p99_ms": 308.986149,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.959485,
            "p95_ms": 133.63672,
            "p99_ms": 308.986149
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
    "wall_seconds": 3.666619025,
    "goodput_successful_per_second": 272.73081636835724,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.115065,
        "p95_ms": 13.251114,
        "p99_ms": 16.312278,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.115065,
            "p95_ms": 13.251114,
            "p99_ms": 16.312278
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
        "p50_ms": 110.41031799999999,
        "p95_ms": 120.31591399999999,
        "p99_ms": 301.821239,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.41031799999999,
            "p95_ms": 120.31591399999999,
            "p99_ms": 301.821239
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
    "wall_seconds": 3.846259173,
    "goodput_successful_per_second": 259.9928801001783,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.911798000000001,
        "p95_ms": 14.090864999999999,
        "p99_ms": 17.909419999999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.911798000000001,
            "p95_ms": 14.090864999999999,
            "p99_ms": 17.909419999999997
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
        "p50_ms": 115.240386,
        "p95_ms": 132.360652,
        "p99_ms": 313.79859,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.240386,
            "p95_ms": 132.360652,
            "p99_ms": 313.79859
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
    "wall_seconds": 3.666426663,
    "goodput_successful_per_second": 272.7451254082264,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.474399,
        "p95_ms": 7.800641,
        "p99_ms": 8.351935,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.474399,
            "p95_ms": 7.800641,
            "p99_ms": 8.351935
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
        "p50_ms": 113.308828,
        "p95_ms": 128.31710800000002,
        "p99_ms": 200.993191,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.308828,
            "p95_ms": 128.31710800000002,
            "p99_ms": 200.993191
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
    "wall_seconds": 3.632853383,
    "goodput_successful_per_second": 275.26571941480415,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.859794,
        "p95_ms": 8.262346,
        "p99_ms": 9.196477,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.859794,
            "p95_ms": 8.262346,
            "p99_ms": 9.196477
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
        "p50_ms": 111.718721,
        "p95_ms": 136.18393500000002,
        "p99_ms": 190.233642,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.718721,
            "p95_ms": 136.18393500000002,
            "p99_ms": 190.233642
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
    "wall_seconds": 3.667793755,
    "goodput_successful_per_second": 272.6434654720655,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.521826,
        "p95_ms": 8.105545000000001,
        "p99_ms": 8.802278,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.521826,
            "p95_ms": 8.105545000000001,
            "p99_ms": 8.802278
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
        "p50_ms": 113.338007,
        "p95_ms": 127.66905200000001,
        "p99_ms": 202.737083,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.338007,
            "p95_ms": 127.66905200000001,
            "p99_ms": 202.737083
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
    "wall_seconds": 3.802011443,
    "goodput_successful_per_second": 263.018671824655,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.681571,
        "p95_ms": 8.380839,
        "p99_ms": 12.926358,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.681571,
            "p95_ms": 8.380839,
            "p99_ms": 12.926358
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
        "p50_ms": 114.562547,
        "p95_ms": 153.797714,
        "p99_ms": 198.013318,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.562547,
            "p95_ms": 153.797714,
            "p99_ms": 198.013318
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
