# direct-ordinary-confirmation

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1421.927 → 1903.013 (+33.83%) | 9.355 → 5.804 (-37.96%) | — |
| read/32 | 2065.475 → 3452.320 (+67.14%) | 21.599 → 11.923 (-44.80%) | — |
| write/8 | 146.867 → 182.456 (+24.23%) | — | 63.239 → 51.309 (-18.87%) |
| write/32 | 145.486 → 181.794 (+24.96%) | — | 232.126 → 185.237 (-20.20%) |
| mix/8 | 266.545 → 337.054 (+26.45%) | 9.871 → 7.976 (-19.20%) | 69.472 → 41.821 (-39.80%) |
| mix/32 | 271.825 → 350.552 (+28.96%) | 14.668 → 9.076 (-38.12%) | 295.068 → 159.322 (-46.00%) |
| slow-body/32 | 1238.875 → 1460.810 (+17.91%) | 26.638 → 20.177 (-24.25%) | — |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.3578325885872857,
    "p99_ratio": {
      "read": 0.6148093012007761
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3461428352220886,
    "p99_ratio": {
      "read": 0.5840835269019597
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2919043993143373,
    "p99_ratio": {
      "read": 1.041924122342025
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3210451902624734,
    "p99_ratio": {
      "read": 0.746541664733257
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.3284847967179612,
    "p99_ratio": {
      "read": 0.6151795097998274
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3271897419562273,
    "p99_ratio": {
      "read": 0.6029170757872516
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.316126165694394,
    "p99_ratio": {
      "read": 0.6554890279869003
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.3583064584145417,
    "p99_ratio": {
      "read": 0.5860635620018512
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
    "wall_seconds": 0.701022132,
    "goodput_successful_per_second": 1426.4884863863329,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.429411,
        "p95_ms": 7.936508,
        "p99_ms": 9.130262,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.429411,
            "p95_ms": 7.936508,
            "p99_ms": 9.130262
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.704410518,
    "goodput_successful_per_second": 1419.6267296508483,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.452537,
        "p95_ms": 8.105591,
        "p99_ms": 9.499215,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.452537,
            "p95_ms": 8.105591,
            "p99_ms": 9.499215
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.70668253,
    "goodput_successful_per_second": 1415.0625741377814,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.411302,
        "p95_ms": 7.996306999999999,
        "p99_ms": 9.211618,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.411302,
            "p95_ms": 7.996306999999999,
            "p99_ms": 9.211618
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.711604937,
    "goodput_successful_per_second": 1405.2741177089388,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.530646,
        "p95_ms": 7.864772000000001,
        "p99_ms": 9.116019,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.530646,
            "p95_ms": 7.864772000000001,
            "p99_ms": 9.116019
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.702135012,
    "goodput_successful_per_second": 1424.227510249838,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.441415,
        "p95_ms": 7.817691999999999,
        "p99_ms": 9.195264,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.441415,
            "p95_ms": 7.817691999999999,
            "p99_ms": 9.195264
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.699769385,
    "goodput_successful_per_second": 1429.0422265329598,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.363042,
        "p95_ms": 8.134004000000001,
        "p99_ms": 9.869747,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.363042,
            "p95_ms": 8.134004000000001,
            "p99_ms": 9.869747
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.689281914,
    "goodput_successful_per_second": 1450.7852007850593,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.270735,
        "p95_ms": 7.775554,
        "p99_ms": 9.531888,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.270735,
            "p95_ms": 7.775554,
            "p99_ms": 9.531888
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.705756267,
    "goodput_successful_per_second": 1416.919759353692,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.439501,
        "p95_ms": 7.804509,
        "p99_ms": 9.550360000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.439501,
            "p95_ms": 7.804509,
            "p99_ms": 9.550360000000001
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.516280238,
    "goodput_successful_per_second": 1936.9325540599134,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.065488,
        "p95_ms": 5.029018,
        "p99_ms": 5.613370000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.065488,
            "p95_ms": 5.029018,
            "p99_ms": 5.613370000000001
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.523280665,
    "goodput_successful_per_second": 1911.0203508092543,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.162725,
        "p95_ms": 4.945218000000001,
        "p99_ms": 5.548335,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.162725,
            "p95_ms": 4.945218000000001,
            "p99_ms": 5.548335
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.547008378,
    "goodput_successful_per_second": 1828.1255648336705,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.134828,
        "p95_ms": 5.6294830000000005,
        "p99_ms": 9.597807,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.134828,
            "p95_ms": 5.6294830000000005,
            "p99_ms": 9.597807
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.538668126,
    "goodput_successful_per_second": 1856.4306141997345,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.224508,
        "p95_ms": 5.2659389999999995,
        "p99_ms": 6.805488,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.224508,
            "p95_ms": 5.2659389999999995,
            "p99_ms": 6.805488
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.528523182,
    "goodput_successful_per_second": 1892.0645944343837,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.189306,
        "p95_ms": 5.044026,
        "p99_ms": 5.656738,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.189306,
            "p95_ms": 5.044026,
            "p99_ms": 5.656738
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.527256475,
    "goodput_successful_per_second": 1896.6101838768316,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.165138,
        "p95_ms": 5.098208,
        "p99_ms": 5.950639,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.165138,
            "p95_ms": 5.098208,
            "p99_ms": 5.950639
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.523720242,
    "goodput_successful_per_second": 1909.4163635554114,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.103095000000001,
        "p95_ms": 4.851598,
        "p99_ms": 6.248048,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.103095000000001,
            "p95_ms": 4.851598,
            "p99_ms": 6.248048
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.519585446,
    "goodput_successful_per_second": 1924.6112601852979,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.1159040000000005,
        "p95_ms": 4.888597,
        "p99_ms": 5.597118,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.1159040000000005,
            "p95_ms": 4.888597,
            "p99_ms": 5.597118
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "goodput_ratio": 1.838512694110176,
    "p99_ratio": {
      "read": 0.4504192675863819
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.7868759815608188,
    "p99_ratio": {
      "read": 0.5363094415194997
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.5886202291859441,
    "p99_ratio": {
      "read": 0.5678942220917043
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.6395499433894196,
    "p99_ratio": {
      "read": 0.5932302165419875
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.5749159104927168,
    "p99_ratio": {
      "read": 0.6737114435492445
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.6457474001792947,
    "p99_ratio": {
      "read": 0.5481311615888774
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.7108971302967801,
    "p99_ratio": {
      "read": 0.5143118732239887
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.6730860425552685,
    "p99_ratio": {
      "read": 0.5123839164045791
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
    "wall_seconds": 0.49869434,
    "goodput_successful_per_second": 2005.2363136906667,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.344187999999999,
        "p95_ms": 21.316207,
        "p99_ms": 24.563907,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.344187999999999,
            "p95_ms": 21.316207,
            "p99_ms": 24.563907
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.49535177,
    "goodput_successful_per_second": 2018.7673902931647,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.497013,
        "p95_ms": 19.895851999999998,
        "p99_ms": 21.902788,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.497013,
            "p95_ms": 19.895851999999998,
            "p99_ms": 21.902788
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.467414737,
    "goodput_successful_per_second": 2139.4276235667767,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.587663000000001,
        "p95_ms": 18.836304000000002,
        "p99_ms": 20.962638,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.587663000000001,
            "p95_ms": 18.836304000000002,
            "p99_ms": 20.962638
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.46630396,
    "goodput_successful_per_second": 2144.5239281261947,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.531550000000001,
        "p95_ms": 18.560548,
        "p99_ms": 20.767843000000003,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.531550000000001,
            "p95_ms": 18.560548,
            "p99_ms": 20.767843000000003
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.476648031,
    "goodput_successful_per_second": 2097.98412027847,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.975482999999999,
        "p95_ms": 18.977392,
        "p99_ms": 20.59999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.975482999999999,
            "p95_ms": 18.977392,
            "p99_ms": 20.59999
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.469768739,
    "goodput_successful_per_second": 2128.7069934212886,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.70436,
        "p95_ms": 18.955804,
        "p99_ms": 21.294832,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.70436,
            "p95_ms": 18.955804,
            "p99_ms": 21.294832
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.507218098,
    "goodput_successful_per_second": 1971.5384840231,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.721629,
        "p95_ms": 21.002164,
        "p99_ms": 23.775539,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.721629,
            "p95_ms": 21.002164,
            "p99_ms": 23.775539
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.491892289,
    "goodput_successful_per_second": 2032.9653917384342,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.32027,
        "p95_ms": 20.61476,
        "p99_ms": 23.306157000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.32027,
            "p95_ms": 20.61476,
            "p99_ms": 23.306157000000002
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.271248788,
    "goodput_successful_per_second": 3686.6524174109854,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.824669,
        "p95_ms": 10.21371,
        "p99_ms": 11.064057,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.824669,
            "p95_ms": 10.21371,
            "p99_ms": 11.064057
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.277216648,
    "goodput_successful_per_second": 3607.286962073071,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.969218,
        "p95_ms": 10.748743999999999,
        "p99_ms": 11.746672,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.969218,
            "p95_ms": 10.748743999999999,
            "p99_ms": 11.746672
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.294226857,
    "goodput_successful_per_second": 3398.7380016773927,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.410676,
        "p95_ms": 11.06185,
        "p99_ms": 11.904561,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.410676,
            "p95_ms": 11.06185,
            "p99_ms": 11.904561
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.284409732,
    "goodput_successful_per_second": 3516.054084956558,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.235235,
        "p95_ms": 11.296992000000001,
        "p99_ms": 12.320112,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.235235,
            "p95_ms": 11.296992000000001,
            "p99_ms": 12.320112
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.302649829,
    "goodput_successful_per_second": 3304.1485709876283,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.355105,
        "p95_ms": 11.532988,
        "p99_ms": 13.878449,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.355105,
            "p95_ms": 11.532988,
            "p99_ms": 13.878449
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.285444011,
    "goodput_successful_per_second": 3503.314000166569,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.084774,
        "p95_ms": 10.625345,
        "p99_ms": 11.672360999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.084774,
            "p95_ms": 10.625345,
            "p99_ms": 11.672360999999999
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.296463235,
    "goodput_successful_per_second": 3373.099534584786,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.321665999999999,
        "p95_ms": 11.417713,
        "p99_ms": 12.228042,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.321665999999999,
            "p95_ms": 11.417713,
            "p99_ms": 12.228042
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "wall_seconds": 0.294002984,
    "goodput_successful_per_second": 3401.326021915478,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.350775,
        "p95_ms": 10.747135,
        "p99_ms": 11.941699999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.350775,
            "p95_ms": 10.747135,
            "p99_ms": 11.941699999999999
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2451262054605527,
    "p99_ratio": {
      "write": 0.7835713399033871
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.25858701726062,
    "p99_ratio": {
      "write": 0.8330737883680219
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2543768068783843,
    "p99_ratio": {
      "write": 0.8104804587844617
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.21654780633707,
    "p99_ratio": {
      "write": 0.8163007367535429
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.236314523833262,
    "p99_ratio": {
      "write": 0.76945694456402
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2615439090984064,
    "p99_ratio": {
      "write": 0.7454769726090889
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2458977135298541,
    "p99_ratio": {
      "write": 0.7452335381306715
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.213784731151554,
    "p99_ratio": {
      "write": 0.8920489071416142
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
    "wall_seconds": 6.817491376,
    "goodput_successful_per_second": 146.68152034931154,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.284744,
        "p95_ms": 58.580845,
        "p99_ms": 63.229417,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.284744,
            "p95_ms": 58.580845,
            "p99_ms": 63.229417
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.894774329,
    "goodput_successful_per_second": 145.03737936627107,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.789556000000005,
        "p95_ms": 59.048973,
        "p99_ms": 63.249156,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.789556000000005,
            "p95_ms": 59.048973,
            "p99_ms": 63.249156
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.878235858,
    "goodput_successful_per_second": 145.38611653406898,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.818625000000004,
        "p95_ms": 59.875086,
        "p99_ms": 63.291943,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.818625000000004,
            "p95_ms": 59.875086,
            "p99_ms": 63.291943
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.686225846,
    "goodput_successful_per_second": 149.5612058330702,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.165244,
        "p95_ms": 57.333015,
        "p99_ms": 62.869735,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.165244,
            "p95_ms": 57.333015,
            "p99_ms": 62.869735
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.798783172,
    "goodput_successful_per_second": 147.08514372371573,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.891083,
        "p95_ms": 58.725097,
        "p99_ms": 62.896065,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.891083,
            "p95_ms": 58.725097,
            "p99_ms": 62.896065
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.869973571,
    "goodput_successful_per_second": 145.560967544514,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.183435,
        "p95_ms": 60.636720999999994,
        "p99_ms": 69.989019,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.183435,
            "p95_ms": 60.636720999999994,
            "p99_ms": 69.989019
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.800329285,
    "goodput_successful_per_second": 147.05170265883677,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.698991,
        "p95_ms": 59.813514,
        "p99_ms": 64.48326,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.698991,
            "p95_ms": 59.813514,
            "p99_ms": 64.48326
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.728191829,
    "goodput_successful_per_second": 148.6283425644581,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 53.478149,
        "p95_ms": 58.293788,
        "p99_ms": 60.871519,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 53.478149,
            "p95_ms": 58.293788,
            "p99_ms": 60.871519
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.475341653,
    "goodput_successful_per_second": 182.63700484372313,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.506997,
        "p95_ms": 47.051429999999996,
        "p99_ms": 49.544759,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.506997,
            "p95_ms": 47.051429999999996,
            "p99_ms": 49.544759
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.478186438,
    "goodput_successful_per_second": 182.54216268789207,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.415865999999994,
        "p95_ms": 46.883767,
        "p99_ms": 52.691214,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.415865999999994,
            "p95_ms": 46.883767,
            "p99_ms": 52.691214
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.483388899,
    "goodput_successful_per_second": 182.36897262245412,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.528141999999995,
        "p95_ms": 46.829060999999996,
        "p99_ms": 51.296883,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.528141999999995,
            "p95_ms": 46.829060999999996,
            "p99_ms": 51.296883
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.496065022,
    "goodput_successful_per_second": 181.94835686934857,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.567616,
        "p95_ms": 47.468616,
        "p99_ms": 51.320611,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.567616,
            "p95_ms": 47.468616,
            "p99_ms": 51.320611
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.499234249,
    "goodput_successful_per_second": 181.84349942573252,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.79568,
        "p95_ms": 46.776824000000005,
        "p99_ms": 48.395814,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.79568,
            "p95_ms": 46.776824000000005,
            "p99_ms": 48.395814
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.445687242,
    "goodput_successful_per_second": 183.63155200825247,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.173855999999994,
        "p95_ms": 46.464377,
        "p99_ms": 52.175202,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.173855999999994,
            "p95_ms": 46.464377,
            "p99_ms": 52.175202
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.45817623,
    "goodput_successful_per_second": 183.2113801133167,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.311876999999996,
        "p95_ms": 46.053444999999996,
        "p99_ms": 48.055088000000005,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.311876999999996,
            "p95_ms": 46.053444999999996,
            "p99_ms": 48.055088000000005
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.543150821,
    "goodput_successful_per_second": 180.40281282110183,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.914114999999995,
        "p95_ms": 47.601409,
        "p99_ms": 54.300372,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.914114999999995,
            "p95_ms": 47.601409,
            "p99_ms": 54.300372
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "goodput_ratio": 1.2392162923660526,
    "p99_ratio": {
      "write": 0.8119547927587767
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.269336508870203,
    "p99_ratio": {
      "write": 0.7899832827690644
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2653889190661622,
    "p99_ratio": {
      "write": 0.7853426177991801
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.258952638029463,
    "p99_ratio": {
      "write": 0.7875825651292774
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2652478285415603,
    "p99_ratio": {
      "write": 0.784116804761034
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.244674447865292,
    "p99_ratio": {
      "write": 0.8195493375003116
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2455290973257032,
    "p99_ratio": {
      "write": 0.8000520721537374
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.2545513313370085,
    "p99_ratio": {
      "write": 0.7989727594646026
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 48,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 6.871909053,
    "goodput_successful_per_second": 145.5199701112808,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 218.188351,
        "p95_ms": 228.868749,
        "p99_ms": 232.06565400000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 218.188351,
            "p95_ms": 228.868749,
            "p99_ms": 232.06565400000002
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.991793926,
    "goodput_successful_per_second": 143.02481031103548,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 223.023818,
        "p95_ms": 231.459269,
        "p99_ms": 234.235563,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 223.023818,
            "p95_ms": 231.459269,
            "p99_ms": 234.235563
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.972283689,
    "goodput_successful_per_second": 143.42503039250616,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 220.855139,
        "p95_ms": 232.54903800000002,
        "p99_ms": 238.150193,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 220.855139,
            "p95_ms": 232.54903800000002,
            "p99_ms": 238.150193
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.8865212,
    "goodput_successful_per_second": 145.21119894323422,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 219.168057,
        "p95_ms": 228.310449,
        "p99_ms": 232.186247,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 219.168057,
            "p95_ms": 228.310449,
            "p99_ms": 232.186247
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.875139852,
    "goodput_successful_per_second": 145.4515866625021,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 218.26058,
        "p95_ms": 226.438087,
        "p99_ms": 230.708541,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 218.26058,
            "p95_ms": 226.438087,
            "p99_ms": 230.708541
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.857964615,
    "goodput_successful_per_second": 145.81585880638144,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 217.370455,
        "p95_ms": 229.917677,
        "p99_ms": 235.152337,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 217.370455,
            "p95_ms": 229.917677,
            "p99_ms": 235.152337
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.842043982,
    "goodput_successful_per_second": 146.1551551891208,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 216.947837,
        "p95_ms": 229.12627,
        "p99_ms": 231.77455,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 216.947837,
            "p95_ms": 229.12627,
            "p99_ms": 231.77455
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 6.836178116,
    "goodput_successful_per_second": 146.28056540240092,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 217.461385,
        "p95_ms": 226.865722,
        "p99_ms": 228.141698,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 217.461385,
            "p95_ms": 226.865722,
            "p99_ms": 228.141698
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.545366935,
    "goodput_successful_per_second": 180.33071782652019,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 176.496015,
        "p95_ms": 183.858456,
        "p99_ms": 188.42682,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 176.496015,
            "p95_ms": 183.858456,
            "p99_ms": 188.42682
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.508227233,
    "goodput_successful_per_second": 181.54661340203282,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 174.84857300000002,
        "p95_ms": 182.00588000000002,
        "p99_ms": 185.042179,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 174.84857300000002,
            "p95_ms": 182.00588000000002,
            "p99_ms": 185.042179
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.509992686,
    "goodput_successful_per_second": 181.48844417540482,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 174.81989000000002,
        "p95_ms": 182.849041,
        "p99_ms": 187.029496,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 174.81989000000002,
            "p95_ms": 182.849041,
            "p99_ms": 187.029496
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.47003993,
    "goodput_successful_per_second": 182.81402198100588,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 173.442879,
        "p95_ms": 180.461184,
        "p99_ms": 182.86584,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 173.442879,
            "p95_ms": 180.461184,
            "p99_ms": 182.86584
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.433828612,
    "goodput_successful_per_second": 184.03230418265537,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 173.56696,
        "p95_ms": 178.668712,
        "p99_ms": 180.902444,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 173.56696,
            "p95_ms": 178.668712,
            "p99_ms": 180.902444
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.50984607,
    "goodput_successful_per_second": 181.4932735498362,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 175.18636600000002,
        "p95_ms": 184.024041,
        "p99_ms": 192.718942,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 175.18636600000002,
            "p95_ms": 184.024041,
            "p99_ms": 192.718942
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.493283133,
    "goodput_successful_per_second": 182.04049851220367,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 174.82108699999998,
        "p95_ms": 183.09650299999998,
        "p99_ms": 185.431709,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 174.82108699999998,
            "p95_ms": 183.09650299999998,
            "p99_ms": 185.431709
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "wall_seconds": 5.449101958,
    "goodput_successful_per_second": 183.51647807431243,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 173.41967,
        "p95_ms": 180.15427300000002,
        "p99_ms": 182.279002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 173.41967,
            "p95_ms": 180.15427300000002,
            "p99_ms": 182.279002
          },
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
      "largest_authority_bytes": 20391,
      "largest_ordinary_authority_bytes": 20343,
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
    "goodput_ratio": 1.273472396346392,
    "p99_ratio": {
      "read": 0.7844985107983211,
      "write": 0.5634569464498885
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2723116160506485,
    "p99_ratio": {
      "read": 0.91186457378901,
      "write": 0.5832648317899359
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2679010467426348,
    "p99_ratio": {
      "read": 0.853171950472282,
      "write": 0.6421000948622676
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2878418411622832,
    "p99_ratio": {
      "read": 0.939389707887723,
      "write": 0.5490232678695056
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2303289534088775,
    "p99_ratio": {
      "read": 0.7008195028802342,
      "write": 0.6630975457102609
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2776435052495771,
    "p99_ratio": {
      "read": 0.8092784186150466,
      "write": 0.7144469052423219
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.6906952795226439,
    "p99_ratio": {
      "read": 1.2629306312954256,
      "write": 1.1882233769123332
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.277775576853479,
    "p99_ratio": {
      "read": 0.752035011327862,
      "write": 0.6761067561023515
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 64,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.738400306,
    "goodput_successful_per_second": 267.49409323421986,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.417847,
        "p95_ms": 8.236919,
        "p99_ms": 9.788466,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.417847,
            "p95_ms": 8.236919,
            "p99_ms": 9.788466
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
        "p50_ms": 27.040687000000002,
        "p95_ms": 51.6171,
        "p99_ms": 70.352944,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.040687000000002,
            "p95_ms": 51.6171,
            "p99_ms": 70.352944
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 67,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.756332329,
    "goodput_successful_per_second": 266.21712681801426,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.178300999999999,
        "p95_ms": 7.926211,
        "p99_ms": 9.580302000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.178300999999999,
            "p95_ms": 7.926211,
            "p99_ms": 9.580302000000001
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
        "p50_ms": 26.988505999999997,
        "p95_ms": 56.306369000000004,
        "p99_ms": 71.115186,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.988505999999997,
            "p95_ms": 56.306369000000004,
            "p99_ms": 71.115186
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 68,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.793965877,
    "goodput_successful_per_second": 263.57643490213184,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.281063,
        "p95_ms": 8.083926,
        "p99_ms": 9.147605,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.281063,
            "p95_ms": 8.083926,
            "p99_ms": 9.147605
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
        "p50_ms": 27.377854,
        "p95_ms": 55.470101,
        "p99_ms": 73.005845,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.377854,
            "p95_ms": 55.470101,
            "p99_ms": 73.005845
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 71,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.818507066,
    "goodput_successful_per_second": 261.8824537222946,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.184009,
        "p95_ms": 7.976845999999999,
        "p99_ms": 9.008899000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.184009,
            "p95_ms": 7.976845999999999,
            "p99_ms": 9.008899000000001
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
        "p50_ms": 27.672929,
        "p95_ms": 56.412315,
        "p99_ms": 71.49846699999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.672929,
            "p95_ms": 56.412315,
            "p99_ms": 71.49846699999999
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 72,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.74710889,
    "goodput_successful_per_second": 266.8724153356536,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.166378,
        "p95_ms": 7.994638999999999,
        "p99_ms": 10.121746,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.166378,
            "p95_ms": 7.994638999999999,
            "p99_ms": 10.121746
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
        "p50_ms": 27.180567999999997,
        "p95_ms": 54.324023,
        "p99_ms": 62.048705000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.180567999999997,
            "p95_ms": 54.324023,
            "p99_ms": 62.048705000000005
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 75,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.735444396,
    "goodput_successful_per_second": 267.70576509472954,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.423924,
        "p95_ms": 8.660624,
        "p99_ms": 10.067124999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.423924,
            "p95_ms": 8.660624,
            "p99_ms": 10.067124999999999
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
        "p50_ms": 26.842335,
        "p95_ms": 51.933611,
        "p99_ms": 59.015186,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.842335,
            "p95_ms": 51.933611,
            "p99_ms": 59.015186
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 76,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.706054875,
    "goodput_successful_per_second": 269.82870835122213,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.422581999999999,
        "p95_ms": 8.398548,
        "p99_ms": 10.006472,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.422581999999999,
            "p95_ms": 8.398548,
            "p99_ms": 10.006472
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
        "p50_ms": 26.753231,
        "p95_ms": 54.640902,
        "p99_ms": 60.962773,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.753231,
            "p95_ms": 54.640902,
            "p99_ms": 60.962773
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 79,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.793367467,
    "goodput_successful_per_second": 263.6180145212386,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.268903,
        "p95_ms": 8.279167000000001,
        "p99_ms": 9.952893000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.268903,
            "p95_ms": 8.279167000000001,
            "p99_ms": 9.952893000000001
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
        "p50_ms": 27.425957,
        "p95_ms": 53.065319,
        "p99_ms": 68.591264,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.425957,
            "p95_ms": 53.065319,
            "p99_ms": 68.591264
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "trial": 65,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.935595869,
    "goodput_successful_per_second": 340.6463439194872,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.64404,
        "p95_ms": 6.656239,
        "p99_ms": 7.679036999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.64404,
            "p95_ms": 6.656239,
            "p99_ms": 7.679036999999999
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
        "p50_ms": 21.922037,
        "p95_ms": 34.160806,
        "p99_ms": 39.640855,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.922037,
            "p95_ms": 34.160806,
            "p99_ms": 39.640855
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 66,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.952368179,
    "goodput_successful_per_second": 338.71114284218817,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.758001,
        "p95_ms": 6.853827,
        "p99_ms": 8.735938,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.758001,
            "p95_ms": 6.853827,
            "p99_ms": 8.735938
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
        "p50_ms": 21.940248,
        "p95_ms": 33.803996000000005,
        "p99_ms": 41.478987000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.940248,
            "p95_ms": 33.803996000000005,
            "p99_ms": 41.478987000000004
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 69,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.992320171,
    "goodput_successful_per_second": 334.1888377091049,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.967404,
        "p95_ms": 6.701792,
        "p99_ms": 7.80448,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.967404,
            "p95_ms": 6.701792,
            "p99_ms": 7.80448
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
        "p50_ms": 21.838683,
        "p95_ms": 37.128811,
        "p99_ms": 46.87706,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.838683,
            "p95_ms": 37.128811,
            "p99_ms": 46.87706
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 70,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.965043489,
    "goodput_successful_per_second": 337.2631813698163,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.741853,
        "p95_ms": 7.051321,
        "p99_ms": 8.462867000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.741853,
            "p95_ms": 7.051321,
            "p99_ms": 8.462867000000001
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
        "p50_ms": 21.785855,
        "p95_ms": 35.887417,
        "p99_ms": 39.254322,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.785855,
            "p95_ms": 35.887417,
            "p99_ms": 39.254322
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 73,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.045615467,
    "goodput_successful_per_second": 328.340859453614,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.657489,
        "p95_ms": 6.205757999999999,
        "p99_ms": 7.093516999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.657489,
            "p95_ms": 6.205757999999999,
            "p99_ms": 7.093516999999999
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
        "p50_ms": 22.333699,
        "p95_ms": 34.521153999999996,
        "p99_ms": 41.144344,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.333699,
            "p95_ms": 34.521153999999996,
            "p99_ms": 41.144344
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 74,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.923698497,
    "goodput_successful_per_second": 342.03253209115013,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.801999,
        "p95_ms": 6.602361999999999,
        "p99_ms": 8.147107,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.801999,
            "p95_ms": 6.602361999999999,
            "p99_ms": 8.147107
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
        "p50_ms": 21.701901,
        "p95_ms": 32.818782,
        "p99_ms": 42.163217,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.701901,
            "p95_ms": 32.818782,
            "p99_ms": 42.163217
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 77,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.365687279,
    "goodput_successful_per_second": 186.36941513788133,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.909409,
        "p95_ms": 10.784435,
        "p99_ms": 12.63748,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.909409,
            "p95_ms": 10.784435,
            "p99_ms": 12.63748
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
        "p50_ms": 40.116208,
        "p95_ms": 58.467382,
        "p99_ms": 72.437392,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 40.116208,
            "p95_ms": 58.467382,
            "p99_ms": 72.437392
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 78,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.968727479,
    "goodput_successful_per_second": 336.84466057384446,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.6978599999999995,
        "p95_ms": 6.545198,
        "p99_ms": 7.4849239999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.6978599999999995,
            "p95_ms": 6.545198,
            "p99_ms": 7.4849239999999995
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
        "p50_ms": 21.800635,
        "p95_ms": 37.270902,
        "p99_ms": 46.375017,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.800635,
            "p95_ms": 37.270902,
            "p99_ms": 46.375017
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "goodput_ratio": 1.1483434044470335,
    "p99_ratio": {
      "read": 0.7727548755638401,
      "write": 0.5376110259491371
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2784233210350897,
    "p99_ratio": {
      "read": 0.5523190278930055,
      "write": 0.564600348709114
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.287421068956368,
    "p99_ratio": {
      "read": 0.6019119399406148,
      "write": 0.5380503838979508
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.265754505107282,
    "p99_ratio": {
      "read": 0.5942602695617933,
      "write": 0.5297913133518932
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.3073496333318915,
    "p99_ratio": {
      "read": 0.7096660221476594,
      "write": 0.49498011012146437
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2912221227282563,
    "p99_ratio": {
      "read": 0.6144163001191003,
      "write": 0.5365997960499169
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2817238450525696,
    "p99_ratio": {
      "read": 0.6212236343551654,
      "write": 0.5435576983357854
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.3040668396813588,
    "p99_ratio": {
      "read": 0.6715464252250043,
      "write": 0.52822945960962
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 80,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.577979942,
    "goodput_successful_per_second": 279.48731301188496,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.464514,
        "p95_ms": 12.557515,
        "p99_ms": 14.62959,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.464514,
            "p95_ms": 12.557515,
            "p99_ms": 14.62959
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
        "p50_ms": 107.61585699999999,
        "p95_ms": 116.142954,
        "p99_ms": 291.233268,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.61585699999999,
            "p95_ms": 116.142954,
            "p99_ms": 291.233268
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 83,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.66872719,
    "goodput_successful_per_second": 272.5740967400741,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.462710999999999,
        "p95_ms": 12.847245000000001,
        "p99_ms": 16.749432000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.462710999999999,
            "p95_ms": 12.847245000000001,
            "p99_ms": 16.749432000000002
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
        "p50_ms": 111.06567700000001,
        "p95_ms": 121.36290299999999,
        "p99_ms": 294.562992,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.06567700000001,
            "p95_ms": 121.36290299999999,
            "p99_ms": 294.562992
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 84,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.606664353,
    "goodput_successful_per_second": 277.26450318788505,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.658299,
        "p95_ms": 12.88681,
        "p99_ms": 14.704646,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.658299,
            "p95_ms": 12.88681,
            "p99_ms": 14.704646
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
        "p50_ms": 108.99434,
        "p95_ms": 116.323049,
        "p99_ms": 295.572169,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 108.99434,
            "p95_ms": 116.323049,
            "p99_ms": 295.572169
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 87,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.604990405,
    "goodput_successful_per_second": 277.3932487068575,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.382031999999999,
        "p95_ms": 12.949039,
        "p99_ms": 14.630931,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.382031999999999,
            "p95_ms": 12.949039,
            "p99_ms": 14.630931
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
        "p50_ms": 108.27016,
        "p95_ms": 116.626392,
        "p99_ms": 294.50072900000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 108.27016,
            "p95_ms": 116.626392,
            "p99_ms": 294.50072900000004
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 88,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.72372691,
    "goodput_successful_per_second": 268.5481573083457,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.094332,
        "p95_ms": 13.185611,
        "p99_ms": 15.258407,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.094332,
            "p95_ms": 13.185611,
            "p99_ms": 15.258407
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
        "p50_ms": 111.331473,
        "p95_ms": 123.793776,
        "p99_ms": 303.483251,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.331473,
            "p95_ms": 123.793776,
            "p99_ms": 303.483251
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 91,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.689013887,
    "goodput_successful_per_second": 271.0751519597085,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.709345,
        "p95_ms": 12.943579999999999,
        "p99_ms": 14.36603,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.709345,
            "p95_ms": 12.943579999999999,
            "p99_ms": 14.36603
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
        "p50_ms": 110.29871,
        "p95_ms": 124.074903,
        "p99_ms": 303.163397,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.29871,
            "p95_ms": 124.074903,
            "p99_ms": 303.163397
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 92,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.703025341,
    "goodput_successful_per_second": 270.0494617004027,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.883099999999999,
        "p95_ms": 12.568716,
        "p99_ms": 14.327499000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.883099999999999,
            "p95_ms": 12.568716,
            "p99_ms": 14.327499000000001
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
        "p50_ms": 111.775518,
        "p95_ms": 116.618553,
        "p99_ms": 293.641147,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.775518,
            "p95_ms": 116.618553,
            "p99_ms": 293.641147
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 95,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.710274677,
    "goodput_successful_per_second": 269.52182440804233,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.755047,
        "p95_ms": 13.270504,
        "p99_ms": 14.845270000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.755047,
            "p95_ms": 13.270504,
            "p99_ms": 14.845270000000001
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
        "p50_ms": 111.276043,
        "p95_ms": 127.83745499999999,
        "p99_ms": 309.895376,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.276043,
            "p95_ms": 127.83745499999999,
            "p99_ms": 309.895376
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "trial": 81,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.115775236,
    "goodput_successful_per_second": 320.9474125238217,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.7743899999999995,
        "p95_ms": 9.307001,
        "p99_ms": 11.305087,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.7743899999999995,
            "p95_ms": 9.307001,
            "p99_ms": 11.305087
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
        "p50_ms": 93.00881299999999,
        "p95_ms": 122.911127,
        "p99_ms": 156.57021600000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 93.00881299999999,
            "p95_ms": 122.911127,
            "p99_ms": 156.57021600000002
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 82,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.869727992,
    "goodput_successful_per_second": 348.46508198258533,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.686407,
        "p95_ms": 8.217712,
        "p99_ms": 9.25103,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.686407,
            "p95_ms": 8.217712,
            "p99_ms": 9.25103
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
        "p50_ms": 88.483146,
        "p95_ms": 93.96722100000001,
        "p99_ms": 166.31036799999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 88.483146,
            "p95_ms": 93.96722100000001,
            "p99_ms": 166.31036799999998
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 85,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.801464447,
    "goodput_successful_per_second": 356.9561630778033,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.624421,
        "p95_ms": 7.670738,
        "p99_ms": 8.850902000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.624421,
            "p95_ms": 7.670738,
            "p99_ms": 8.850902000000001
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
        "p50_ms": 86.371303,
        "p95_ms": 92.90754199999999,
        "p99_ms": 159.032719,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 86.371303,
            "p95_ms": 92.90754199999999,
            "p99_ms": 159.032719
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 86,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.848096049,
    "goodput_successful_per_second": 351.1117542370496,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.83651,
        "p95_ms": 7.690116000000001,
        "p99_ms": 8.694581,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.83651,
            "p95_ms": 7.690116000000001,
            "p99_ms": 8.694581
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
        "p50_ms": 87.69503900000001,
        "p95_ms": 95.151589,
        "p99_ms": 156.023928,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.69503900000001,
            "p95_ms": 95.151589,
            "p99_ms": 156.023928
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 89,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.848302256,
    "goodput_successful_per_second": 351.0863349890209,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.198014,
        "p95_ms": 9.096219,
        "p99_ms": 10.828373000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.198014,
            "p95_ms": 9.096219,
            "p99_ms": 10.828373000000001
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
        "p50_ms": 88.633045,
        "p95_ms": 97.440977,
        "p99_ms": 150.218173,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 88.633045,
            "p95_ms": 97.440977,
            "p99_ms": 150.218173
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 90,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.856994023,
    "goodput_successful_per_second": 350.01823313229943,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.635403,
        "p95_ms": 7.846410999999999,
        "p99_ms": 8.826723,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.635403,
            "p95_ms": 7.846410999999999,
            "p99_ms": 8.826723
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
        "p50_ms": 87.913207,
        "p95_ms": 95.55331,
        "p99_ms": 162.677417,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.913207,
            "p95_ms": 95.55331,
            "p99_ms": 162.677417
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 93,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.889097644,
    "goodput_successful_per_second": 346.12883440501673,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.455381,
        "p95_ms": 8.079111,
        "p99_ms": 8.900580999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.455381,
            "p95_ms": 8.079111,
            "p99_ms": 8.900580999999999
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
        "p50_ms": 88.125756,
        "p95_ms": 104.952398,
        "p99_ms": 159.610906,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 88.125756,
            "p95_ms": 104.952398,
            "p99_ms": 159.610906
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 94,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 2.845156831,
    "goodput_successful_per_second": 351.4744737809499,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.757871000000001,
        "p95_ms": 8.567192,
        "p99_ms": 9.969288,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.757871000000001,
            "p95_ms": 8.567192,
            "p99_ms": 9.969288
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
        "p50_ms": 87.461759,
        "p95_ms": 95.60203,
        "p99_ms": 163.695867,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.461759,
            "p95_ms": 95.60203,
            "p99_ms": 163.695867
          },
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
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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

## slow-body/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2648454143727184,
    "p99_ratio": {
      "read": 0.7465430114822592
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3332083699309483,
    "p99_ratio": {
      "read": 0.3951801704085584
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1262751241996871,
    "p99_ratio": {
      "read": 0.5562080162887985
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.046981074065174,
    "p99_ratio": {
      "read": 0.9633479605515829
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 0.9536093047600478,
    "p99_ratio": {
      "read": 1.191634204337743
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.208323820536472,
    "p99_ratio": {
      "read": 0.833665182167275
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.0776707230815223,
    "p99_ratio": {
      "read": 0.974660676285491
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.5304577306860179,
    "p99_ratio": {
      "read": 0.6287793673406747
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 96,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.053498720000789035,
    "goodput_successful_per_second": 1196.2903037503718,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 14.954311998735648,
        "p95_ms": 20.456935999391135,
        "p99_ms": 29.007110999373253,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 14.954311998735648,
            "p95_ms": 20.456935999391135,
            "p99_ms": 29.007110999373253
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 99,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04964549599390011,
    "goodput_successful_per_second": 1289.1401066445908,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 15.844727000512648,
        "p95_ms": 22.09372200013604,
        "p99_ms": 31.062801004736684,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 15.844727000512648,
            "p95_ms": 22.09372200013604,
            "p99_ms": 31.062801004736684
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 100,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.052371220001077745,
    "goodput_successful_per_second": 1222.045237798221,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 17.783627001335844,
        "p95_ms": 30.189652999979444,
        "p99_ms": 31.351222001831047,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 17.783627001335844,
            "p95_ms": 30.189652999979444,
            "p99_ms": 31.351222001831047
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 103,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.05112101400300162,
    "goodput_successful_per_second": 1251.9313485495843,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 13.231392003945075,
        "p95_ms": 20.233992996509187,
        "p99_ms": 23.647878995689098,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 13.231392003945075,
            "p95_ms": 20.233992996509187,
            "p99_ms": 23.647878995689098
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 104,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.05220999500306789,
    "goodput_successful_per_second": 1225.8189259784324,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 11.869273002957925,
        "p95_ms": 21.32312899630051,
        "p99_ms": 23.87495499715442,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 11.869273002957925,
            "p95_ms": 21.32312899630051,
            "p99_ms": 23.87495499715442
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 107,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.050480339996283874,
    "goodput_successful_per_second": 1267.8203039977818,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 12.888224002381321,
        "p95_ms": 18.522688995290082,
        "p99_ms": 22.430397002608515,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 12.888224002381321,
            "p95_ms": 18.522688995290082,
            "p99_ms": 22.430397002608515
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 108,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04896773899963591,
    "goodput_successful_per_second": 1306.9829505600792,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 14.619147004850674,
        "p95_ms": 22.21248899877537,
        "p99_ms": 24.94277300138492,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 14.619147004850674,
            "p95_ms": 22.21248899877537,
            "p99_ms": 24.94277300138492
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 111,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.05659633300092537,
    "goodput_successful_per_second": 1130.8153126979726,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 12.54082600644324,
        "p95_ms": 20.772135998413432,
        "p99_ms": 28.33291600109078,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 12.54082600644324,
            "p95_ms": 20.772135998413432,
            "p99_ms": 28.33291600109078
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
    "trial": 97,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04229664699960267,
    "goodput_successful_per_second": 1513.122304957204,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.545818000333384,
        "p95_ms": 18.1117850006558,
        "p99_ms": 21.655055999872275,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.545818000333384,
            "p95_ms": 18.1117850006558,
            "p99_ms": 21.655055999872275
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 98,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.0372376119994442,
    "goodput_successful_per_second": 1718.6923801922437,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 7.802895997883752,
        "p95_ms": 10.932202996627893,
        "p99_ms": 12.275402994418982,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 7.802895997883752,
            "p95_ms": 10.932202996627893,
            "p99_ms": 12.275402994418982
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 101,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04649949099984951,
    "goodput_successful_per_second": 1376.3591519788276,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 8.026520001294557,
        "p95_ms": 13.593649004178587,
        "p99_ms": 17.43780099786818,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 8.026520001294557,
            "p95_ms": 13.593649004178587,
            "p99_ms": 17.43780099786818
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 102,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04882706599892117,
    "goodput_successful_per_second": 1310.7484279603054,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 11.596891999943182,
        "p95_ms": 19.553630001610145,
        "p99_ms": 22.781136001867708,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 11.596891999943182,
            "p95_ms": 19.553630001610145,
            "p99_ms": 22.781136001867708
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 105,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.05474988000059966,
    "goodput_successful_per_second": 1168.9523337640014,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 12.531760999991093,
        "p95_ms": 25.260872003855184,
        "p99_ms": 28.45021300163353,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 12.531760999991093,
            "p95_ms": 25.260872003855184,
            "p99_ms": 28.45021300163353
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 106,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04177716199774295,
    "goodput_successful_per_second": 1531.937473480311,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.117915997398086,
        "p95_ms": 16.487207998579834,
        "p99_ms": 18.699441003263928,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.117915997398086,
            "p95_ms": 16.487207998579834,
            "p99_ms": 18.699441003263928
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 109,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04543849800393218,
    "goodput_successful_per_second": 1408.4972613853022,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.226991001924034,
        "p95_ms": 13.936839000962209,
        "p99_ms": 24.310740001965314,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.226991001924034,
            "p95_ms": 13.936839000962209,
            "p99_ms": 24.310740001965314
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 110,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.036980003998905886,
    "goodput_successful_per_second": 1730.6650372967388,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.636283000872936,
        "p95_ms": 14.823615994828288,
        "p99_ms": 17.81515299808234,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.636283000872936,
            "p95_ms": 14.823615994828288,
            "p99_ms": 17.81515299808234
          },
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20390,
      "largest_ordinary_authority_bytes": 20342,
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
