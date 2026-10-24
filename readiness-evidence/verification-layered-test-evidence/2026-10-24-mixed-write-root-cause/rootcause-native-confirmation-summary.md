# rootcause-native-confirmation

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1403.930 → 1681.865 (+19.80%) | 9.633 → 7.406 (-23.12%) | — |
| read/32 | 2048.329 → 2819.534 (+37.65%) | 21.588 → 15.415 (-28.60%) | — |
| write/8 | 139.968 → 142.353 (+1.70%) | — | 69.429 → 64.917 (-6.50%) |
| write/32 | 138.107 → 138.830 (+0.52%) | — | 249.710 → 266.282 (+6.64%) |
| mix/8 | 257.724 → 257.728 (+0.00%) | 9.814 → 8.632 (-12.05%) | 70.182 → 64.350 (-8.31%) |
| mix/32 | 262.841 → 266.836 (+1.52%) | 15.856 → 11.664 (-26.44%) | 311.254 → 236.851 (-23.90%) |
| slow-body/32 | 1244.945 → 1292.896 (+3.85%) | 24.846 → 21.510 (-13.43%) | — |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1806175721999375,
    "p99_ratio": {
      "read": 0.7854294975533891
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2820961852991226,
    "p99_ratio": {
      "read": 0.7571284001111416
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1784204559530473,
    "p99_ratio": {
      "read": 0.8393667083139451
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.196849707494929,
    "p99_ratio": {
      "read": 0.7571415446412946
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2048138706899616,
    "p99_ratio": {
      "read": 0.8092230678010501
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2392123756831896,
    "p99_ratio": {
      "read": 0.6983802542060432
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2703930575427527,
    "p99_ratio": {
      "read": 0.6725280167401982
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.110598722034388,
    "p99_ratio": {
      "read": 1.2412259962030936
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
    "wall_seconds": 0.708922874,
    "goodput_successful_per_second": 1410.5906815471158,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.476586,
        "p95_ms": 7.9965910000000004,
        "p99_ms": 9.415269,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.476586,
            "p95_ms": 7.9965910000000004,
            "p99_ms": 9.415269
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.741034015,
    "goodput_successful_per_second": 1349.4657191950898,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.626037999999999,
        "p95_ms": 8.243488000000001,
        "p99_ms": 9.796518,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.626037999999999,
            "p95_ms": 8.243488000000001,
            "p99_ms": 9.796518
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.706710785,
    "goodput_successful_per_second": 1415.0059985288042,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.43542,
        "p95_ms": 7.973506,
        "p99_ms": 9.062617,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.43542,
            "p95_ms": 7.973506,
            "p99_ms": 9.062617
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.711848905,
    "goodput_successful_per_second": 1404.7924959581135,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.450127,
        "p95_ms": 8.445723000000001,
        "p99_ms": 9.741484999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.450127,
            "p95_ms": 8.445723000000001,
            "p99_ms": 9.741484999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.712724162,
    "goodput_successful_per_second": 1403.0673482345053,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.422064,
        "p95_ms": 8.009722,
        "p99_ms": 9.524704999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.422064,
            "p95_ms": 8.009722,
            "p99_ms": 9.524704999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.736571766,
    "goodput_successful_per_second": 1357.640960677279,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.6744259999999995,
        "p95_ms": 8.574831,
        "p99_ms": 10.192834,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.6744259999999995,
            "p95_ms": 8.574831,
            "p99_ms": 10.192834
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.741128433,
    "goodput_successful_per_second": 1349.2938004714226,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.673413,
        "p95_ms": 8.683952999999999,
        "p99_ms": 9.821628,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.673413,
            "p95_ms": 8.683952999999999,
            "p99_ms": 9.821628
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.696995752,
    "goodput_successful_per_second": 1434.7289737857686,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.36077,
        "p95_ms": 7.797466,
        "p99_ms": 8.869326000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.36077,
            "p95_ms": 7.797466,
            "p99_ms": 8.869326000000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.600467832,
    "goodput_successful_per_second": 1665.368145816011,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.711346,
        "p95_ms": 6.259925,
        "p99_ms": 7.39503,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.711346,
            "p95_ms": 6.259925,
            "p99_ms": 7.39503
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.577986288,
    "goodput_successful_per_second": 1730.1448507719617,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.51062,
        "p95_ms": 5.990044,
        "p99_ms": 7.417222000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.51062,
            "p95_ms": 5.990044,
            "p99_ms": 7.417222000000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.599710215,
    "goodput_successful_per_second": 1667.4720139626104,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.652819,
        "p95_ms": 6.46443,
        "p99_ms": 7.606859,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.652819,
            "p95_ms": 6.46443,
            "p99_ms": 7.606859
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.594768834,
    "goodput_successful_per_second": 1681.3254878785392,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.6043840000000005,
        "p95_ms": 6.093221000000001,
        "p99_ms": 7.375683,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.6043840000000005,
            "p95_ms": 6.093221000000001,
            "p99_ms": 7.375683
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.591563709,
    "goodput_successful_per_second": 1690.4350026651146,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.583588000000001,
        "p95_ms": 6.244213,
        "p99_ms": 7.707611,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.583588000000001,
            "p95_ms": 6.244213,
            "p99_ms": 7.707611
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.594387032,
    "goodput_successful_per_second": 1682.4054802056987,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.600771,
        "p95_ms": 6.273991,
        "p99_ms": 7.118474,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.600771,
            "p95_ms": 6.273991,
            "p99_ms": 7.118474
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.583385141,
    "goodput_successful_per_second": 1714.1334767043713,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.580519,
        "p95_ms": 6.025464,
        "p99_ms": 6.60532,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.580519,
            "p95_ms": 6.025464,
            "p99_ms": 6.60532
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.627585588,
    "goodput_successful_per_second": 1593.4081647521837,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.6902740000000005,
        "p95_ms": 7.213112,
        "p99_ms": 11.008838,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.6902740000000005,
            "p95_ms": 7.213112,
            "p99_ms": 11.008838
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "goodput_ratio": 1.3630829405328,
    "p99_ratio": {
      "read": 0.7927770485366633
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.346611651486017,
    "p99_ratio": {
      "read": 0.745303176181661
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3642531103968314,
    "p99_ratio": {
      "read": 0.7239957404533907
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.4107276158245992,
    "p99_ratio": {
      "read": 0.7130774171850713
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.385735193877662,
    "p99_ratio": {
      "read": 0.6883353502193575
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3951497025774728,
    "p99_ratio": {
      "read": 0.6614267868083302
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.390312728913223,
    "p99_ratio": {
      "read": 0.6958698220352145
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.4177018995451711,
    "p99_ratio": {
      "read": 0.673930151868779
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
    "wall_seconds": 0.485084921,
    "goodput_successful_per_second": 2061.494713005107,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.123167,
        "p95_ms": 19.575759,
        "p99_ms": 21.561989,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.123167,
            "p95_ms": 19.575759,
            "p99_ms": 21.561989
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.480422333,
    "goodput_successful_per_second": 2081.5019022023694,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.091854999999999,
        "p95_ms": 19.401808,
        "p99_ms": 21.233924000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.091854999999999,
            "p95_ms": 19.401808,
            "p99_ms": 21.233924000000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.497683476,
    "goodput_successful_per_second": 2009.3092260913238,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.660574,
        "p95_ms": 20.209113000000002,
        "p99_ms": 21.614507000000003,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.660574,
            "p95_ms": 20.209113000000002,
            "p99_ms": 21.614507000000003
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.477462185,
    "goodput_successful_per_second": 2094.4067015485216,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.842532,
        "p95_ms": 19.458962,
        "p99_ms": 21.560213,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.842532,
            "p95_ms": 19.458962,
            "p99_ms": 21.560213
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.504822314,
    "goodput_successful_per_second": 1980.8950045738272,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.698967000000001,
        "p95_ms": 20.353388,
        "p99_ms": 22.453756,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.698967000000001,
            "p95_ms": 20.353388,
            "p99_ms": 22.453756
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.479844252,
    "goodput_successful_per_second": 2084.0095423295807,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.091603000000001,
        "p95_ms": 19.899167,
        "p99_ms": 22.046307000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.091603000000001,
            "p95_ms": 19.899167,
            "p99_ms": 22.046307000000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.491436379,
    "goodput_successful_per_second": 2034.8513922287386,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.384142,
        "p95_ms": 19.674305,
        "p99_ms": 21.486217,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.384142,
            "p95_ms": 19.674305,
            "p99_ms": 21.486217
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.491361032,
    "goodput_successful_per_second": 2035.1634233786779,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.262911,
        "p95_ms": 19.721789,
        "p99_ms": 21.986414999999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.262911,
            "p95_ms": 19.721789,
            "p99_ms": 21.986414999999997
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.355873371,
    "goodput_successful_per_second": 2809.9882752958215,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.925407,
        "p95_ms": 15.266352000000001,
        "p99_ms": 17.09385,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.925407,
            "p95_ms": 15.266352000000001,
            "p99_ms": 17.09385
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.356763832,
    "goodput_successful_per_second": 2802.9747140960185,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.093054,
        "p95_ms": 14.378311,
        "p99_ms": 15.825711,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.093054,
            "p95_ms": 14.378311,
            "p99_ms": 15.825711
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.364802889,
    "goodput_successful_per_second": 2741.2063614441386,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.513034,
        "p95_ms": 14.333539,
        "p99_ms": 15.648810999999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.513034,
            "p95_ms": 14.333539,
            "p99_ms": 15.648810999999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.338451009,
    "goodput_successful_per_second": 2954.6373726426086,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.550215,
        "p95_ms": 13.422476,
        "p99_ms": 15.374101,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.550215,
            "p95_ms": 13.422476,
            "p99_ms": 15.374101
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.364299266,
    "goodput_successful_per_second": 2744.9959232144047,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.297781,
        "p95_ms": 13.970056,
        "p99_ms": 15.455714,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.297781,
            "p95_ms": 13.970056,
            "p99_ms": 15.455714
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.343937465,
    "goodput_successful_per_second": 2907.50529314973,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.832517,
        "p95_ms": 13.383407,
        "p99_ms": 14.582018,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.832517,
            "p95_ms": 13.383407,
            "p99_ms": 14.582018
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.353471826,
    "goodput_successful_per_second": 2829.079792062409,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.171159999999999,
        "p95_ms": 13.495808,
        "p99_ms": 14.95161,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.171159999999999,
            "p95_ms": 13.495808,
            "p99_ms": 14.95161
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.34658981,
    "goodput_successful_per_second": 2885.255051208805,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 10.966142999999999,
        "p95_ms": 13.235261999999999,
        "p99_ms": 14.817307999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 10.966142999999999,
            "p95_ms": 13.235261999999999,
            "p99_ms": 14.817307999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "goodput_ratio": 1.06352718826116,
    "p99_ratio": {
      "write": 0.6608930482325922
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9927294619694016,
    "p99_ratio": {
      "write": 1.0225771583408128
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0092208244802976,
    "p99_ratio": {
      "write": 0.8779364250742335
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.020286818986159,
    "p99_ratio": {
      "write": 1.0203768972124543
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0257331694521186,
    "p99_ratio": {
      "write": 1.026746260000508
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0407081667557747,
    "p99_ratio": {
      "write": 0.8852567146310273
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.9962879831974739,
    "p99_ratio": {
      "write": 0.9801317580023553
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0202278473377266,
    "p99_ratio": {
      "write": 0.867743218045198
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
    "wall_seconds": 7.396402191,
    "goodput_successful_per_second": 135.2008685002024,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.114608999999994,
        "p95_ms": 75.78720299999999,
        "p99_ms": 94.89744999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.114608999999994,
            "p95_ms": 75.78720299999999,
            "p99_ms": 94.89744999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 6.975066958,
    "goodput_successful_per_second": 143.36779933747553,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.123901000000004,
        "p95_ms": 61.707154,
        "p99_ms": 64.501873,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.123901000000004,
            "p95_ms": 61.707154,
            "p99_ms": 64.501873
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.077768407,
    "goodput_successful_per_second": 141.28747120504644,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.947543,
        "p95_ms": 61.422464000000005,
        "p99_ms": 73.75788399999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.947543,
            "p95_ms": 61.422464000000005,
            "p99_ms": 73.75788399999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.212524937,
    "goodput_successful_per_second": 138.64770087241362,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.568437,
        "p95_ms": 62.383974,
        "p99_ms": 64.89270599999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.568437,
            "p95_ms": 62.383974,
            "p99_ms": 64.89270599999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.070444585,
    "goodput_successful_per_second": 141.4338218733101,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.212831,
        "p95_ms": 60.908111,
        "p99_ms": 63.383030000000005,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.212831,
            "p95_ms": 60.908111,
            "p99_ms": 63.383030000000005
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.309366534,
    "goodput_successful_per_second": 136.8107612812183,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.854093,
        "p95_ms": 63.10295300000001,
        "p99_ms": 72.999618,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.854093,
            "p95_ms": 63.10295300000001,
            "p99_ms": 72.999618
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.072410519,
    "goodput_successful_per_second": 141.39450719291597,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.433015000000005,
        "p95_ms": 61.801251,
        "p99_ms": 65.858922,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.433015000000005,
            "p95_ms": 61.801251,
            "p99_ms": 65.858922
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.220391364,
    "goodput_successful_per_second": 138.4966478390464,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.772642,
        "p95_ms": 65.240603,
        "p99_ms": 79.74717700000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.772642,
            "p95_ms": 65.240603,
            "p99_ms": 79.74717700000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 6.954596246,
    "goodput_successful_per_second": 143.78979952648712,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.154178,
        "p95_ms": 60.227908,
        "p99_ms": 62.717065000000005,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.154178,
            "p95_ms": 60.227908,
            "p99_ms": 62.717065000000005
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.026150855,
    "goodput_successful_per_second": 142.32543830002922,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.599382000000006,
        "p95_ms": 61.163205,
        "p99_ms": 65.958142,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.599382000000006,
            "p95_ms": 61.163205,
            "p99_ms": 65.958142
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.013101826,
    "goodput_successful_per_second": 142.59025817829328,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.517540999999994,
        "p95_ms": 61.186474,
        "p99_ms": 64.754733,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.517540999999994,
            "p95_ms": 61.186474,
            "p99_ms": 64.754733
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.069115079,
    "goodput_successful_per_second": 141.4604216828594,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.319343,
        "p95_ms": 60.827632,
        "p99_ms": 66.215018,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.319343,
            "p95_ms": 60.827632,
            "p99_ms": 66.215018
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 6.893064196,
    "goodput_successful_per_second": 145.07336237783676,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 54.493578,
        "p95_ms": 60.491917,
        "p99_ms": 65.078289,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 54.493578,
            "p95_ms": 60.491917,
            "p99_ms": 65.078289
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.023454574,
    "goodput_successful_per_second": 142.38007656543863,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.870823,
        "p95_ms": 60.24417,
        "p99_ms": 64.623402,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.870823,
            "p95_ms": 60.24417,
            "p99_ms": 64.623402
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.09876124,
    "goodput_successful_per_second": 140.86964840643097,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.460367999999995,
        "p95_ms": 61.641819,
        "p99_ms": 64.550421,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.460367999999995,
            "p95_ms": 61.641819,
            "p99_ms": 64.550421
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.077234152,
    "goodput_successful_per_second": 141.29813688832152,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.301038999999996,
        "p95_ms": 62.388399,
        "p99_ms": 69.200072,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.301038999999996,
            "p95_ms": 62.388399,
            "p99_ms": 69.200072
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "goodput_ratio": 1.025955898643375,
    "p99_ratio": {
      "write": 1.0050724528864867
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9860249438496019,
    "p99_ratio": {
      "write": 1.1637527554503906
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9635777769134558,
    "p99_ratio": {
      "write": 1.2420128303379132
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.998916535005325,
    "p99_ratio": {
      "write": 0.9844899442458939
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.03011616878675,
    "p99_ratio": {
      "write": 0.5123599661050596
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0150908150019,
    "p99_ratio": {
      "write": 0.941441873044873
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 0.9950342061886042,
    "p99_ratio": {
      "write": 0.9772875041513507
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 0.9899986177740346,
    "p99_ratio": {
      "write": 1.1493892890231094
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
    "wall_seconds": 7.247433537,
    "goodput_successful_per_second": 137.97987865562953,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.30842900000002,
        "p95_ms": 243.241562,
        "p99_ms": 245.72727,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.30842900000002,
            "p95_ms": 243.241562,
            "p99_ms": 245.72727
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.174694222,
    "goodput_successful_per_second": 139.37876222427252,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 228.513567,
        "p95_ms": 238.155687,
        "p99_ms": 246.15758,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 228.513567,
            "p95_ms": 238.155687,
            "p99_ms": 246.15758
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.487984344,
    "goodput_successful_per_second": 133.5472877692758,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.034184,
        "p95_ms": 293.09461799999997,
        "p99_ms": 317.222822,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.034184,
            "p95_ms": 293.09461799999997,
            "p99_ms": 317.222822
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.240807835,
    "goodput_successful_per_second": 138.1061371586586,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.863359,
        "p95_ms": 242.72195299999998,
        "p99_ms": 251.451256,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.863359,
            "p95_ms": 242.72195299999998,
            "p99_ms": 251.451256
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.597764509,
    "goodput_successful_per_second": 131.61766185506815,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 227.015024,
        "p95_ms": 305.043893,
        "p99_ms": 589.416584,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 227.015024,
            "p95_ms": 305.043893,
            "p99_ms": 589.416584
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.240721322,
    "goodput_successful_per_second": 138.10778726722,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 227.008383,
        "p95_ms": 247.34653,
        "p99_ms": 255.312367,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 227.008383,
            "p95_ms": 247.34653,
            "p99_ms": 255.312367
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.023113188,
    "goodput_successful_per_second": 142.38699750826228,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 224.025459,
        "p95_ms": 236.161654,
        "p99_ms": 242.63489299999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 224.025459,
            "p95_ms": 236.161654,
            "p99_ms": 242.63489299999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.086429114,
    "goodput_successful_per_second": 141.11479617066834,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 225.870194,
        "p95_ms": 241.276406,
        "p99_ms": 247.96901599999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 225.870194,
            "p95_ms": 241.276406,
            "p99_ms": 247.96901599999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.064079018,
    "goodput_successful_per_second": 141.56127040084024,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 222.96582800000002,
        "p95_ms": 242.757816,
        "p99_ms": 246.97371,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 222.96582800000002,
            "p95_ms": 242.757816,
            "p99_ms": 246.97371
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.27638207,
    "goodput_successful_per_second": 137.43093619601532,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 228.252631,
        "p95_ms": 265.942269,
        "p99_ms": 286.46656199999995,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 228.252631,
            "p95_ms": 265.942269,
            "p99_ms": 286.46656199999995
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.77102225,
    "goodput_successful_per_second": 128.68319866154033,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 238.477651,
        "p95_ms": 302.741512,
        "p99_ms": 393.994815,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 238.477651,
            "p95_ms": 302.741512,
            "p99_ms": 393.994815
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.248661506,
    "goodput_successful_per_second": 137.95650399349742,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.74059699999998,
        "p95_ms": 242.407982,
        "p99_ms": 247.551233,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.74059699999998,
            "p95_ms": 242.407982,
            "p99_ms": 247.551233
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.375638534,
    "goodput_successful_per_second": 135.58148157481276,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.396914,
        "p95_ms": 254.50043100000002,
        "p99_ms": 301.993461,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.396914,
            "p95_ms": 254.50043100000002,
            "p99_ms": 301.993461
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.133077371,
    "goodput_successful_per_second": 140.19194633519137,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 227.21333399999997,
        "p95_ms": 235.69216500000002,
        "p99_ms": 240.36175300000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 227.21333399999997,
            "p95_ms": 235.69216500000002,
            "p99_ms": 240.36175300000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.058162568,
    "goodput_successful_per_second": 141.67993303721252,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 225.311444,
        "p95_ms": 233.66608399999998,
        "p99_ms": 237.124049,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 225.311444,
            "p95_ms": 233.66608399999998,
            "p99_ms": 237.124049
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "wall_seconds": 7.1580192,
    "goodput_successful_per_second": 139.7034531564263,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 226.657593,
        "p95_ms": 249.062623,
        "p99_ms": 285.01293100000004,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 226.657593,
            "p95_ms": 249.062623,
            "p99_ms": 285.01293100000004
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27776,
      "largest_authority_bytes": 20394,
      "largest_ordinary_authority_bytes": 20346,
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
    "goodput_ratio": 1.0220988275082392,
    "p99_ratio": {
      "read": 0.8492072367330621,
      "write": 0.9304233387189015
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0211600117962578,
    "p99_ratio": {
      "read": 0.842608731536791,
      "write": 0.8505417829468329
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.7617522033250131,
    "p99_ratio": {
      "read": 0.8919605342257831,
      "write": 2.120565491072146
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.7723444727701709,
    "p99_ratio": {
      "read": 0.9794807966787389,
      "write": 2.037297071172195
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 0.9895574781791604,
    "p99_ratio": {
      "read": 1.0003841974883314,
      "write": 0.9248513785048444
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.008205351732919,
    "p99_ratio": {
      "read": 0.9577720859219165,
      "write": 0.8537821671045588
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.0443046896319117,
    "p99_ratio": {
      "read": 0.9002271089379685,
      "write": 0.8175278752120226
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 0.9870563673950788,
    "p99_ratio": {
      "read": 0.8068258131150817,
      "write": 0.9159182797877268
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
    "wall_seconds": 3.880388549,
    "goodput_successful_per_second": 257.70615168362616,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.463693,
        "p95_ms": 8.342431000000001,
        "p99_ms": 10.015348,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.463693,
            "p95_ms": 8.342431000000001,
            "p99_ms": 10.015348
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
        "p50_ms": 28.233807,
        "p95_ms": 54.580022,
        "p99_ms": 69.210277,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.233807,
            "p95_ms": 54.580022,
            "p99_ms": 69.210277
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.880298988,
    "goodput_successful_per_second": 257.7120997872961,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.243358,
        "p95_ms": 8.54649,
        "p99_ms": 10.226011999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.243358,
            "p95_ms": 8.54649,
            "p99_ms": 10.226011999999999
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
        "p50_ms": 28.130048000000002,
        "p95_ms": 58.390766,
        "p99_ms": 80.461558,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.130048000000002,
            "p95_ms": 58.390766,
            "p99_ms": 80.461558
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.870458661,
    "goodput_successful_per_second": 258.36731188381503,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.146732,
        "p95_ms": 8.103403,
        "p99_ms": 9.613089,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.146732,
            "p95_ms": 8.103403,
            "p99_ms": 9.613089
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
        "p50_ms": 27.970295,
        "p95_ms": 58.936159,
        "p99_ms": 79.794151,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.970295,
            "p95_ms": 58.936159,
            "p99_ms": 79.794151
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.83203821,
    "goodput_successful_per_second": 260.957731942866,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.106172,
        "p95_ms": 7.991661000000001,
        "p99_ms": 9.209032,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.106172,
            "p95_ms": 7.991661000000001,
            "p99_ms": 9.209032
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
        "p50_ms": 27.79189,
        "p95_ms": 55.136818999999996,
        "p99_ms": 64.797903,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.79189,
            "p95_ms": 55.136818999999996,
            "p99_ms": 64.797903
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.861425544,
    "goodput_successful_per_second": 258.9717161719796,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.341984999999999,
        "p95_ms": 7.811398,
        "p99_ms": 8.870438,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.341984999999999,
            "p95_ms": 7.811398,
            "p99_ms": 8.870438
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
        "p50_ms": 28.010717,
        "p95_ms": 55.157849,
        "p99_ms": 69.530151,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.010717,
            "p95_ms": 55.157849,
            "p99_ms": 69.530151
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.88985997,
    "goodput_successful_per_second": 257.0786629113541,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.0779060000000005,
        "p95_ms": 7.666678,
        "p99_ms": 9.028104,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.0779060000000005,
            "p95_ms": 7.666678,
            "p99_ms": 9.028104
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
        "p50_ms": 28.174201,
        "p95_ms": 56.58721,
        "p99_ms": 71.615437,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.174201,
            "p95_ms": 56.58721,
            "p99_ms": 71.615437
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 4.005540688,
    "goodput_successful_per_second": 249.6541860118536,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.249815,
        "p95_ms": 8.520133,
        "p99_ms": 10.158561,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.249815,
            "p95_ms": 8.520133,
            "p99_ms": 10.158561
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
        "p50_ms": 29.078834,
        "p95_ms": 58.750793,
        "p99_ms": 70.833811,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.078834,
            "p95_ms": 58.750793,
            "p99_ms": 70.833811
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.879938705,
    "goodput_successful_per_second": 257.73603039432555,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.1850179999999995,
        "p95_ms": 8.206487000000001,
        "p99_ms": 10.017063,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.1850179999999995,
            "p95_ms": 8.206487000000001,
            "p99_ms": 10.017063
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
        "p50_ms": 28.26053,
        "p95_ms": 55.798457000000006,
        "p99_ms": 67.704621,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.26053,
            "p95_ms": 55.798457000000006,
            "p99_ms": 67.704621
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.796490559,
    "goodput_successful_per_second": 263.40115547749474,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.6852,
        "p95_ms": 7.615663,
        "p99_ms": 8.505106,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.6852,
            "p95_ms": 7.615663,
            "p99_ms": 8.505106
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
        "p50_ms": 27.817518,
        "p95_ms": 51.42108,
        "p99_ms": 64.394857,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.817518,
            "p95_ms": 51.42108,
            "p99_ms": 64.394857
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.799893203,
    "goodput_successful_per_second": 263.16529085883366,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.638153,
        "p95_ms": 7.067018,
        "p99_ms": 8.616527000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.638153,
            "p95_ms": 7.067018,
            "p99_ms": 8.616527000000001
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
        "p50_ms": 27.908713000000002,
        "p95_ms": 52.540565,
        "p99_ms": 68.435917,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.908713000000002,
            "p95_ms": 52.540565,
            "p99_ms": 68.435917
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 5.080994376,
    "goodput_successful_per_second": 196.81186909465694,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.669249000000001,
        "p95_ms": 6.727343,
        "p99_ms": 8.574496,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.669249000000001,
            "p95_ms": 6.727343,
            "p99_ms": 8.574496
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
        "p50_ms": 32.715979,
        "p95_ms": 70.927366,
        "p99_ms": 169.208723,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.715979,
            "p95_ms": 70.927366,
            "p99_ms": 169.208723
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 4.961566173,
    "goodput_successful_per_second": 201.54926189271245,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.875031,
        "p95_ms": 7.750883,
        "p99_ms": 9.02007,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.875031,
            "p95_ms": 7.750883,
            "p99_ms": 9.02007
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
        "p50_ms": 32.009195,
        "p95_ms": 70.60015,
        "p99_ms": 132.012578,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.009195,
            "p95_ms": 70.60015,
            "p99_ms": 132.012578
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.902174082,
    "goodput_successful_per_second": 256.26739837487344,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.8244810000000005,
        "p95_ms": 7.3006649999999995,
        "p99_ms": 8.873846,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.8244810000000005,
            "p95_ms": 7.3006649999999995,
            "p99_ms": 8.873846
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
        "p50_ms": 28.542523,
        "p95_ms": 55.112480999999995,
        "p99_ms": 64.305056,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.542523,
            "p95_ms": 55.112480999999995,
            "p99_ms": 64.305056
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.858202065,
    "goodput_successful_per_second": 259.1880837635703,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.665967,
        "p95_ms": 7.36606,
        "p99_ms": 8.646866,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.665967,
            "p95_ms": 7.36606,
            "p99_ms": 8.646866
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
        "p50_ms": 28.349505,
        "p95_ms": 54.553696,
        "p99_ms": 61.143983,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.349505,
            "p95_ms": 54.553696,
            "p99_ms": 61.143983
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.835605382,
    "goodput_successful_per_second": 260.7150372384163,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.869797,
        "p95_ms": 7.288638,
        "p99_ms": 9.145012,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.869797,
            "p95_ms": 7.288638,
            "p99_ms": 9.145012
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
        "p50_ms": 28.213808,
        "p95_ms": 53.675584,
        "p99_ms": 57.908615,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.213808,
            "p95_ms": 53.675584,
            "p99_ms": 57.908615
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.930817766,
    "goodput_successful_per_second": 254.39998990785062,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.813603,
        "p95_ms": 7.2798419999999995,
        "p99_ms": 8.082025,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.813603,
            "p95_ms": 7.2798419999999995,
            "p99_ms": 8.082025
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
        "p50_ms": 28.749861000000003,
        "p95_ms": 48.219426000000006,
        "p99_ms": 62.011900000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.749861000000003,
            "p95_ms": 48.219426000000006,
            "p99_ms": 62.011900000000004
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "goodput_ratio": 0.9611423348447767,
    "p99_ratio": {
      "read": 0.7679415469661202,
      "write": 0.7764267570207515
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0793853517273608,
    "p99_ratio": {
      "read": 0.3606571112711809,
      "write": 0.5785868929638499
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0192824852557203,
    "p99_ratio": {
      "read": 0.734487128179533,
      "write": 0.7301334017330839
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.027056320894801,
    "p99_ratio": {
      "read": 0.7596341725556046,
      "write": 0.7867468763086906
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0074312072358032,
    "p99_ratio": {
      "read": 0.7275341538985108,
      "write": 0.76184048262515
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 0.9969944441099788,
    "p99_ratio": {
      "read": 1.094484533979105,
      "write": 1.0181790395163532
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.0080159372705526,
    "p99_ratio": {
      "read": 0.7310224253757149,
      "write": 0.733482615708763
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0529116391994295,
    "p99_ratio": {
      "read": 0.679447470583769,
      "write": 0.7474442769805634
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
    "wall_seconds": 3.802041835,
    "goodput_successful_per_second": 263.0165693587114,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.542005,
        "p95_ms": 13.990995000000002,
        "p99_ms": 16.180238,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.542005,
            "p95_ms": 13.990995000000002,
            "p99_ms": 16.180238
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
        "p50_ms": 114.19684600000001,
        "p95_ms": 132.875079,
        "p99_ms": 313.19742499999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.19684600000001,
            "p95_ms": 132.875079,
            "p99_ms": 313.19742499999995
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 4.036084804,
    "goodput_successful_per_second": 247.7648633668303,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.463291,
        "p95_ms": 23.551176,
        "p99_ms": 32.451125,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.463291,
            "p95_ms": 23.551176,
            "p99_ms": 32.451125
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
        "p50_ms": 118.82782399999999,
        "p95_ms": 134.73217300000002,
        "p99_ms": 408.40549599999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.82782399999999,
            "p95_ms": 134.73217300000002,
            "p99_ms": 408.40549599999997
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.828472292,
    "goodput_successful_per_second": 261.2007933529012,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.685917,
        "p95_ms": 13.065733,
        "p99_ms": 15.772128,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.685917,
            "p95_ms": 13.065733,
            "p99_ms": 15.772128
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
        "p50_ms": 114.616861,
        "p95_ms": 130.270107,
        "p99_ms": 302.89389100000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.616861,
            "p95_ms": 130.270107,
            "p99_ms": 302.89389100000005
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.755048598,
    "goodput_successful_per_second": 266.3081379379793,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.916274,
        "p95_ms": 13.744001,
        "p99_ms": 15.510154,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.916274,
            "p95_ms": 13.744001,
            "p99_ms": 15.510154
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
        "p50_ms": 113.613198,
        "p95_ms": 125.96506499999998,
        "p99_ms": 295.433642,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.613198,
            "p95_ms": 125.96506499999998,
            "p99_ms": 295.433642
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.738694469,
    "goodput_successful_per_second": 267.47304661872334,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.702823,
        "p95_ms": 13.28829,
        "p99_ms": 15.855656999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.702823,
            "p95_ms": 13.28829,
            "p99_ms": 15.855656999999999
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
        "p50_ms": 111.678328,
        "p95_ms": 120.355227,
        "p99_ms": 313.775111,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.678328,
            "p95_ms": 120.355227,
            "p99_ms": 313.775111
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.807134355,
    "goodput_successful_per_second": 262.6647516882813,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.413188,
        "p95_ms": 14.116857,
        "p99_ms": 15.855759,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.413188,
            "p95_ms": 14.116857,
            "p99_ms": 15.855759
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
        "p50_ms": 115.05865,
        "p95_ms": 126.525672,
        "p99_ms": 309.311336,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.05865,
            "p95_ms": 126.525672,
            "p99_ms": 309.311336
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.733209699,
    "goodput_successful_per_second": 267.8660135989323,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.811352999999999,
        "p95_ms": 12.944957,
        "p99_ms": 15.023560999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.811352999999999,
            "p95_ms": 12.944957,
            "p99_ms": 15.023560999999999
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
        "p50_ms": 111.958813,
        "p95_ms": 120.659464,
        "p99_ms": 306.59346,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.958813,
            "p95_ms": 120.659464,
            "p99_ms": 306.59346
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.980814248,
    "goodput_successful_per_second": 251.20488867382088,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.839746,
        "p95_ms": 14.150070000000001,
        "p99_ms": 17.108157,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.839746,
            "p95_ms": 14.150070000000001,
            "p99_ms": 17.108157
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
        "p50_ms": 120.932375,
        "p95_ms": 131.14056,
        "p99_ms": 317.622056,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.932375,
            "p95_ms": 131.14056,
            "p99_ms": 317.622056
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.955753167,
    "goodput_successful_per_second": 252.79635957629506,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.751093,
        "p95_ms": 10.427589,
        "p99_ms": 12.425477,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.751093,
            "p95_ms": 10.427589,
            "p99_ms": 12.425477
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
        "p50_ms": 119.114817,
        "p95_ms": 152.840183,
        "p99_ms": 243.174861,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.114817,
            "p95_ms": 152.840183,
            "p99_ms": 243.174861
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.739243633,
    "goodput_successful_per_second": 267.43376419088764,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.611286,
        "p95_ms": 10.312512,
        "p99_ms": 11.703729,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.611286,
            "p95_ms": 10.312512,
            "p99_ms": 11.703729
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
        "p50_ms": 114.803536,
        "p95_ms": 124.88687499999999,
        "p99_ms": 236.298067,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.803536,
            "p95_ms": 124.88687499999999,
            "p99_ms": 236.298067
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.756046383,
    "goodput_successful_per_second": 266.237393799511,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.609283,
        "p95_ms": 10.007848999999998,
        "p99_ms": 11.584425000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.609283,
            "p95_ms": 10.007848999999998,
            "p99_ms": 11.584425000000001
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
        "p50_ms": 115.656977,
        "p95_ms": 128.90037500000003,
        "p99_ms": 221.15294699999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.656977,
            "p95_ms": 128.90037500000003,
            "p99_ms": 221.15294699999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.656127246,
    "goodput_successful_per_second": 273.5134563749262,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.66862,
        "p95_ms": 9.588996,
        "p99_ms": 11.782043000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.66862,
            "p95_ms": 9.588996,
            "p99_ms": 11.782043000000002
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
        "p50_ms": 112.09958400000001,
        "p95_ms": 126.61937900000001,
        "p99_ms": 232.43149499999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.09958400000001,
            "p95_ms": 126.61937900000001,
            "p99_ms": 232.43149499999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.711116394,
    "goodput_successful_per_second": 269.4606942581387,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.729301,
        "p95_ms": 9.819908,
        "p99_ms": 11.535532,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.729301,
            "p95_ms": 9.819908,
            "p99_ms": 11.535532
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
        "p50_ms": 114.07248799999999,
        "p95_ms": 125.546956,
        "p99_ms": 239.046582,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.07248799999999,
            "p95_ms": 125.546956,
            "p99_ms": 239.046582
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.818611405,
    "goodput_successful_per_second": 261.8752980967436,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.412984,
        "p95_ms": 15.143359,
        "p99_ms": 17.353883,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.412984,
            "p95_ms": 15.143359,
            "p99_ms": 17.353883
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
        "p50_ms": 115.12013,
        "p95_ms": 122.944346,
        "p99_ms": 314.934319,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.12013,
            "p95_ms": 122.944346,
            "p99_ms": 314.934319
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.703522495,
    "goodput_successful_per_second": 270.0132107608543,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.372867,
        "p95_ms": 9.657531,
        "p99_ms": 10.982560000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.372867,
            "p95_ms": 9.657531,
            "p99_ms": 10.982560000000001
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
        "p50_ms": 113.780347,
        "p95_ms": 123.666696,
        "p99_ms": 224.880973,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.780347,
            "p95_ms": 123.666696,
            "p99_ms": 224.880973
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 3.780767635,
    "goodput_successful_per_second": 264.49655110846294,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.247217,
        "p95_ms": 9.464085,
        "p99_ms": 11.624094,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.247217,
            "p95_ms": 9.464085,
            "p99_ms": 11.624094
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
        "p50_ms": 115.95201300000001,
        "p95_ms": 122.71739099999999,
        "p99_ms": 237.404788,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.95201300000001,
            "p95_ms": 122.71739099999999,
            "p99_ms": 237.404788
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "goodput_ratio": 1.2185506490083273,
    "p99_ratio": {
      "read": 0.8784060519371305
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0469910607833872,
    "p99_ratio": {
      "read": 0.6709133358775499
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0249777202723889,
    "p99_ratio": {
      "read": 0.8495158335850295
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1901200988299971,
    "p99_ratio": {
      "read": 0.700983027201304
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.021034892733572,
    "p99_ratio": {
      "read": 0.8668747670528679
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0093298536409139,
    "p99_ratio": {
      "read": 0.9845553442816719
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.0140688422248596,
    "p99_ratio": {
      "read": 0.9724586032684287
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.061792300905919,
    "p99_ratio": {
      "read": 1.2071421796213084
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
    "wall_seconds": 0.055225700001756195,
    "goodput_successful_per_second": 1158.8807384598979,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 12.880264002887998,
        "p95_ms": 18.495684998924844,
        "p99_ms": 21.699648998037446,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 12.880264002887998,
            "p95_ms": 18.495684998924844,
            "p99_ms": 21.699648998037446
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.05013340799632715,
    "goodput_successful_per_second": 1276.5938434643967,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 15.795368999533821,
        "p95_ms": 26.408634999825153,
        "p99_ms": 33.560263000254054,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 15.795368999533821,
            "p95_ms": 26.408634999825153,
            "p99_ms": 33.560263000254054
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.058169798998278566,
    "goodput_successful_per_second": 1100.2272846411927,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 13.909589004470035,
        "p95_ms": 22.122909998870455,
        "p99_ms": 23.856974999944214,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 13.909589004470035,
            "p95_ms": 22.122909998870455,
            "p99_ms": 23.856974999944214
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.05861869899672456,
    "goodput_successful_per_second": 1091.8017816051517,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 18.595116001961287,
        "p95_ms": 25.17302100022789,
        "p99_ms": 29.422681000141893,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 18.595116001961287,
            "p95_ms": 25.17302100022789,
            "p99_ms": 29.422681000141893
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.05079712100268807,
    "goodput_successful_per_second": 1259.9139230078267,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 13.711292995139956,
        "p95_ms": 24.592547000793274,
        "p99_ms": 25.834027997916564,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 13.711292995139956,
            "p95_ms": 24.592547000793274,
            "p99_ms": 25.834027997916564
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.052033556006790604,
    "goodput_successful_per_second": 1229.9755179455296,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 15.029984002467245,
        "p95_ms": 21.95952500187559,
        "p99_ms": 27.633766003418714,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 15.029984002467245,
            "p95_ms": 21.95952500187559,
            "p99_ms": 27.633766003418714
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.05061845300224377,
    "goodput_successful_per_second": 1264.3610423487867,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.8833640042576,
        "p95_ms": 17.445767000026535,
        "p99_ms": 19.46524400409544,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.8833640042576,
            "p95_ms": 17.445767000026535,
            "p99_ms": 19.46524400409544
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.048552447005931754,
    "goodput_successful_per_second": 1318.1621925704587,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 12.859684997238219,
        "p95_ms": 18.483886000467464,
        "p99_ms": 20.662908995291218,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 12.859684997238219,
            "p95_ms": 18.483886000467464,
            "p99_ms": 20.662908995291218
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.04532080799981486,
    "goodput_successful_per_second": 1412.1548759735583,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.355646998505108,
        "p95_ms": 14.5228399996995,
        "p99_ms": 19.061103004787583,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.355646998505108,
            "p95_ms": 14.5228399996995,
            "p99_ms": 19.061103004787583
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.047883319995889906,
    "goodput_successful_per_second": 1336.5823423583302,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.122592000698205,
        "p95_ms": 17.347993998555467,
        "p99_ms": 22.516028002428357,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.122592000698205,
            "p95_ms": 17.347993998555467,
            "p99_ms": 22.516028002428357
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.056752256998152006,
    "goodput_successful_per_second": 1127.7084539930104,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 11.378534996765666,
        "p95_ms": 19.037778001802508,
        "p99_ms": 20.266878003894817,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 11.378534996765666,
            "p95_ms": 19.037778001802508,
            "p99_ms": 20.266878003894817
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.04925443999673007,
    "goodput_successful_per_second": 1299.3752442266903,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.661891002906486,
        "p95_ms": 17.628968998906203,
        "p99_ms": 20.624799995857757,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.661891002906486,
            "p95_ms": 17.628968998906203,
            "p99_ms": 20.624799995857757
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.0497506220053765,
    "goodput_successful_per_second": 1286.41607723183,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.73590899957344,
        "p95_ms": 16.42805800656788,
        "p99_ms": 22.39486700273119,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.73590899957344,
            "p95_ms": 16.42805800656788,
            "p99_ms": 22.39486700273119
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.05155257799924584,
    "goodput_successful_per_second": 1241.4510095098688,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 14.039608002349269,
        "p95_ms": 21.41289100109134,
        "p99_ms": 27.20697200129507,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 14.039608002349269,
            "p95_ms": 21.41289100109134,
            "p99_ms": 27.20697200129507
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.04991619000065839,
    "goodput_successful_per_second": 1282.1491383688508,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.666258003562689,
        "p95_ms": 16.32823199906852,
        "p99_ms": 18.929143996501807,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.666258003562689,
            "p95_ms": 16.32823199906852,
            "p99_ms": 18.929143996501807
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
    "wall_seconds": 0.04572687800100539,
    "goodput_successful_per_second": 1399.6144674165782,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 9.6445870003663,
        "p95_ms": 15.318941994337365,
        "p99_ms": 24.94306900189258,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 9.6445870003663,
            "p95_ms": 15.318941994337365,
            "p99_ms": 24.94306900189258
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27775,
      "largest_authority_bytes": 20393,
      "largest_ordinary_authority_bytes": 20345,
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
