# writer-reuse-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1405.970 → 1855.639 (+31.98%) | 9.391 → 6.754 (-28.08%) | — |
| read/32 | 2087.999 → 3471.120 (+66.24%) | 21.394 → 12.018 (-43.83%) | — |
| write/32 | 144.754 → 159.359 (+10.09%) | — | 240.105 → 227.738 (-5.15%) |
| mix/8 | 266.519 → 293.130 (+9.98%) | 9.753 → 8.294 (-14.96%) | 66.701 → 55.306 (-17.08%) |
| mix/32 | 272.189 → 310.388 (+14.03%) | 14.763 → 10.554 (-28.51%) | 291.750 → 184.107 (-36.90%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2844605977195265,
    "p99_ratio": {
      "read": 0.9966681664451131
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2796512917974225,
    "p99_ratio": {
      "read": 0.6557262143629118
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3432426669111082,
    "p99_ratio": {
      "read": 0.701220645324443
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3720704689592744,
    "p99_ratio": {
      "read": 0.6681245416616812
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
    "wall_seconds": 0.709274667,
    "goodput_successful_per_second": 1409.8910429575515,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.430864,
        "p95_ms": 7.913765,
        "p99_ms": 9.374718000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.430864,
            "p95_ms": 7.913765,
            "p99_ms": 9.374718000000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.693246725,
    "goodput_successful_per_second": 1442.4878819297705,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.314317,
        "p95_ms": 8.039948,
        "p99_ms": 10.551788,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.314317,
            "p95_ms": 8.039948,
            "p99_ms": 10.551788
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.720083964,
    "goodput_successful_per_second": 1388.7269401822148,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.4764,
        "p95_ms": 8.096317,
        "p99_ms": 9.395522,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.4764,
            "p95_ms": 8.096317,
            "p99_ms": 9.395522
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.713241696,
    "goodput_successful_per_second": 1402.0492711071115,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.477225,
        "p95_ms": 8.050616999999999,
        "p99_ms": 9.385807,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.477225,
            "p95_ms": 8.050616999999999,
            "p99_ms": 9.385807
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.552196516,
    "goodput_successful_per_second": 1810.949491756663,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.239788000000001,
        "p95_ms": 5.823892,
        "p99_ms": 9.343482999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.239788000000001,
            "p95_ms": 5.823892,
            "p99_ms": 9.343482999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.541746591,
    "goodput_successful_per_second": 1845.8814815135588,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.256314,
        "p95_ms": 5.234947999999999,
        "p99_ms": 6.919084,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.256314,
            "p95_ms": 5.234947999999999,
            "p99_ms": 6.919084
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.536078835,
    "goodput_successful_per_second": 1865.3972787416612,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.214285,
        "p95_ms": 5.128966,
        "p99_ms": 6.588334000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.214285,
            "p95_ms": 5.128966,
            "p99_ms": 6.588334000000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.519828764,
    "goodput_successful_per_second": 1923.7104009119435,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.116144,
        "p95_ms": 5.0763370000000005,
        "p99_ms": 6.270887999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.116144,
            "p95_ms": 5.0763370000000005,
            "p99_ms": 6.270887999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "goodput_ratio": 1.6831977334188815,
    "p99_ratio": {
      "read": 0.5165554212350835
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.6055150071196147,
    "p99_ratio": {
      "read": 0.591682590178585
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.66736956849699,
    "p99_ratio": {
      "read": 0.5820810717506277
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.7328772282305882,
    "p99_ratio": {
      "read": 0.5444263082273839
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
    "wall_seconds": 0.481946612,
    "goodput_successful_per_second": 2074.918621899141,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.022928,
        "p95_ms": 19.672981999999998,
        "p99_ms": 21.865617,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.022928,
            "p95_ms": 19.672981999999998,
            "p99_ms": 21.865617
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.472159724,
    "goodput_successful_per_second": 2117.9273647660807,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.766685,
        "p95_ms": 18.687131,
        "p99_ms": 20.087695999999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.766685,
            "p95_ms": 18.687131,
            "p99_ms": 20.087695999999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.475945913,
    "goodput_successful_per_second": 2101.079077865724,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.997205,
        "p95_ms": 19.022856,
        "p99_ms": 20.922479,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.997205,
            "p95_ms": 19.022856,
            "p99_ms": 20.922479
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.502320826,
    "goodput_successful_per_second": 1990.7595867824916,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.647296,
        "p95_ms": 20.334875,
        "p99_ms": 22.316304,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.647296,
            "p95_ms": 20.334875,
            "p99_ms": 22.316304
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.286327983,
    "goodput_successful_per_second": 3492.498321409263,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.095061999999999,
        "p95_ms": 10.48028,
        "p99_ms": 11.294803000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.095061999999999,
            "p95_ms": 10.48028,
            "p99_ms": 11.294803000000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.294086148,
    "goodput_successful_per_second": 3400.3641681212407,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.090133999999999,
        "p95_ms": 10.480575,
        "p99_ms": 11.88554,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.090133999999999,
            "p95_ms": 10.480575,
            "p99_ms": 11.88554
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.285447163,
    "goodput_successful_per_second": 3503.2753154390257,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.133732,
        "p95_ms": 11.074167,
        "p99_ms": 12.178579000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.133732,
            "p95_ms": 11.074167,
            "p99_ms": 12.178579000000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 0.289876754,
    "goodput_successful_per_second": 3449.741954817115,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.100868,
        "p95_ms": 10.797743,
        "p99_ms": 12.149583,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.100868,
            "p95_ms": 10.797743,
            "p99_ms": 12.149583
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27799,
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "goodput_ratio": 1.1000554433401593,
    "p99_ratio": {
      "write": 1.0519959346694567
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3474092069541366,
    "p99_ratio": {
      "write": 0.4177228026251832
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0830801230943197,
    "p99_ratio": {
      "write": 1.023406909497552
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0903580878477757,
    "p99_ratio": {
      "write": 0.9104565864132478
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
    "wall_seconds": 6.904574884,
    "goodput_successful_per_second": 144.831509079191,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 218.980564,
        "p95_ms": 237.42878100000001,
        "p99_ms": 242.786654,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 218.980564,
            "p95_ms": 237.42878100000001,
            "p99_ms": 242.786654
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 8.361479415,
    "goodput_successful_per_second": 119.59606074088505,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.561347,
        "p95_ms": 454.36217600000003,
        "p99_ms": 507.81309200000004,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.561347,
            "p95_ms": 454.36217600000003,
            "p99_ms": 507.81309200000004
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.912000644,
    "goodput_successful_per_second": 144.67591244628363,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 221.290085,
        "p95_ms": 232.464163,
        "p99_ms": 237.423313,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 221.290085,
            "p95_ms": 232.464163,
            "p99_ms": 237.423313
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.840564431,
    "goodput_successful_per_second": 146.1867672012868,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 217.35260300000002,
        "p95_ms": 229.174189,
        "p99_ms": 233.39321299999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 217.35260300000002,
            "p95_ms": 229.174189,
            "p99_ms": 233.39321299999997
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.2765699,
    "goodput_successful_per_second": 159.32268992973374,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 197.70307,
        "p95_ms": 216.987478,
        "p99_ms": 255.41057299999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 197.70307,
            "p95_ms": 216.987478,
            "p99_ms": 255.41057299999997
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.205597655,
    "goodput_successful_per_second": 161.14483335771467,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 197.110088,
        "p95_ms": 206.433038,
        "p99_ms": 212.125108,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 197.110088,
            "p95_ms": 206.433038,
            "p99_ms": 212.125108
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.381799921,
    "goodput_successful_per_second": 156.6956050611039,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 201.713625,
        "p95_ms": 218.336758,
        "p99_ms": 242.98065899999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 201.713625,
            "p95_ms": 218.336758,
            "p99_ms": 242.98065899999997
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "wall_seconds": 6.273686147,
    "goodput_successful_per_second": 159.39592395424302,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 199.174009,
        "p95_ms": 208.90946799999998,
        "p99_ms": 212.49438800000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 199.174009,
            "p95_ms": 208.90946799999998,
            "p99_ms": 212.49438800000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27800,
      "largest_authority_bytes": 20412,
      "largest_ordinary_authority_bytes": 20364,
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
    "goodput_ratio": 0.9952623169149565,
    "p99_ratio": {
      "read": 2.414781190722789,
      "write": 1.1589513300131788
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.121829501016364,
    "p99_ratio": {
      "read": 0.8437855401783266,
      "write": 0.7740565764688527
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0853776797936538,
    "p99_ratio": {
      "read": 0.7408125171773858,
      "write": 0.9321528045720119
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1168198605365045,
    "p99_ratio": {
      "read": 0.8748679627597042,
      "write": 0.6890548144189528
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
    "wall_seconds": 3.763991451,
    "goodput_successful_per_second": 265.6754174439808,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.098474,
        "p95_ms": 7.965135,
        "p99_ms": 9.624272,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.098474,
            "p95_ms": 7.965135,
            "p99_ms": 9.624272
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
        "p50_ms": 27.310732,
        "p95_ms": 54.652512,
        "p99_ms": 67.530797,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.310732,
            "p95_ms": 54.652512,
            "p99_ms": 67.530797
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.794762661,
    "goodput_successful_per_second": 263.52109191895516,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.464811,
        "p95_ms": 8.636631000000001,
        "p99_ms": 9.881422,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.464811,
            "p95_ms": 8.636631000000001,
            "p99_ms": 9.881422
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
        "p50_ms": 27.286484,
        "p95_ms": 55.057056,
        "p99_ms": 65.870813,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.286484,
            "p95_ms": 55.057056,
            "p99_ms": 65.870813
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.734522764,
    "goodput_successful_per_second": 267.7718314210817,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.2290339999999995,
        "p95_ms": 8.346411999999999,
        "p99_ms": 11.137463,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.2290339999999995,
            "p95_ms": 8.346411999999999,
            "p99_ms": 11.137463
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
        "p50_ms": 26.746926000000002,
        "p95_ms": 55.124876,
        "p99_ms": 63.964839999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.746926000000002,
            "p95_ms": 55.124876,
            "p99_ms": 63.964839999999995
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.740244876,
    "goodput_successful_per_second": 267.3621736418094,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.108671,
        "p95_ms": 8.004055,
        "p99_ms": 9.104439000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.108671,
            "p95_ms": 8.004055,
            "p99_ms": 9.104439000000001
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
        "p50_ms": 27.309108,
        "p95_ms": 51.446666,
        "p99_ms": 70.656865,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.309108,
            "p95_ms": 51.446666,
            "p99_ms": 70.656865
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.781908937,
    "goodput_successful_per_second": 264.41673151264456,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.615951999999999,
        "p95_ms": 14.687439,
        "p99_ms": 23.240510999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.615951999999999,
            "p95_ms": 14.687439,
            "p99_ms": 23.240510999999998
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
        "p50_ms": 25.808266,
        "p95_ms": 63.343522,
        "p99_ms": 78.264907,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.808266,
            "p95_ms": 63.343522,
            "p99_ms": 78.264907
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.382655437,
    "goodput_successful_per_second": 295.62573505472886,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.701713,
        "p95_ms": 6.95172,
        "p99_ms": 8.337801,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.701713,
            "p95_ms": 6.95172,
            "p99_ms": 8.337801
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
        "p50_ms": 25.290119,
        "p95_ms": 37.820078,
        "p99_ms": 50.987736,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.290119,
            "p95_ms": 37.820078,
            "p99_ms": 50.987736
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.440758764,
    "goodput_successful_per_second": 290.63356910191106,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.838427,
        "p95_ms": 7.201027,
        "p99_ms": 8.250772,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.838427,
            "p95_ms": 7.201027,
            "p99_ms": 8.250772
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
        "p50_ms": 25.12258,
        "p95_ms": 41.009539999999994,
        "p99_ms": 59.625005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.12258,
            "p95_ms": 41.009539999999994,
            "p99_ms": 59.625005
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.349013577,
    "goodput_successful_per_second": 298.5953854793823,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.715027,
        "p95_ms": 6.987118,
        "p99_ms": 7.9651819999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.715027,
            "p95_ms": 6.987118,
            "p99_ms": 7.9651819999999995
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
        "p50_ms": 24.988925,
        "p95_ms": 39.967334,
        "p99_ms": 48.686453,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.988925,
            "p95_ms": 39.967334,
            "p99_ms": 48.686453
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "goodput_ratio": 1.124007352346162,
    "p99_ratio": {
      "read": 0.7005636874691198,
      "write": 0.6348001362881676
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1994159775844595,
    "p99_ratio": {
      "read": 0.7479080556928708,
      "write": 0.5845797624023689
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1173112525754842,
    "p99_ratio": {
      "read": 0.8653267549392596,
      "write": 0.6305851839334651
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1394503109688467,
    "p99_ratio": {
      "read": 0.6167413251735652,
      "write": 0.6215832813293816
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
    "wall_seconds": 3.624392864,
    "goodput_successful_per_second": 275.9082796825637,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.501797999999999,
        "p95_ms": 12.814171,
        "p99_ms": 15.388137,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.501797999999999,
            "p95_ms": 12.814171,
            "p99_ms": 15.388137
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
        "p50_ms": 109.724416,
        "p95_ms": 116.516448,
        "p99_ms": 284.822965,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.724416,
            "p95_ms": 116.516448,
            "p99_ms": 284.822965
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.85327989,
    "goodput_successful_per_second": 259.51917030350995,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.167947999999999,
        "p95_ms": 12.349141,
        "p99_ms": 13.808446,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.167947999999999,
            "p95_ms": 12.349141,
            "p99_ms": 13.808446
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
        "p50_ms": 113.176029,
        "p95_ms": 174.93483300000003,
        "p99_ms": 282.915952,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.176029,
            "p95_ms": 174.93483300000003,
            "p99_ms": 282.915952
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.596659895,
    "goodput_successful_per_second": 278.0357412693312,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.814244,
        "p95_ms": 12.469918,
        "p99_ms": 14.137797,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.814244,
            "p95_ms": 12.469918,
            "p99_ms": 14.137797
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
        "p50_ms": 107.275918,
        "p95_ms": 119.35739099999999,
        "p99_ms": 298.676399,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.275918,
            "p95_ms": 119.35739099999999,
            "p99_ms": 298.676399
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.724806968,
    "goodput_successful_per_second": 268.47028814943945,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.64767,
        "p95_ms": 13.228629,
        "p99_ms": 15.458609,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.64767,
            "p95_ms": 13.228629,
            "p99_ms": 15.458609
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
        "p50_ms": 111.780153,
        "p95_ms": 126.591947,
        "p99_ms": 301.502728,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.780153,
            "p95_ms": 126.591947,
            "p99_ms": 301.502728
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.224527719,
    "goodput_successful_per_second": 310.1229349363828,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.902584,
        "p95_ms": 8.958628999999998,
        "p99_ms": 10.78037,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.902584,
            "p95_ms": 8.958628999999998,
            "p99_ms": 10.78037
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
        "p50_ms": 98.979212,
        "p95_ms": 110.479992,
        "p99_ms": 180.805657,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 98.979212,
            "p95_ms": 110.479992,
            "p99_ms": 180.805657
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.212630115,
    "goodput_successful_per_second": 311.27143935149223,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.790709,
        "p95_ms": 9.519309999999999,
        "p99_ms": 10.327447999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.790709,
            "p95_ms": 9.519309999999999,
            "p99_ms": 10.327447999999999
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
        "p50_ms": 99.399259,
        "p95_ms": 108.73256,
        "p99_ms": 165.38694,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.399259,
            "p95_ms": 108.73256,
            "p99_ms": 165.38694
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.219031301,
    "goodput_successful_per_second": 310.6524623383897,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.336912,
        "p95_ms": 9.426829,
        "p99_ms": 12.233814,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.336912,
            "p95_ms": 9.426829,
            "p99_ms": 12.233814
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
        "p50_ms": 99.491619,
        "p95_ms": 106.82247699999999,
        "p99_ms": 188.340912,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.491619,
            "p95_ms": 106.82247699999999,
            "p99_ms": 188.340912
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
    "wall_seconds": 3.268950767,
    "goodput_successful_per_second": 305.9085533177747,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.520167000000001,
        "p95_ms": 8.245429,
        "p99_ms": 9.533963,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.520167000000001,
            "p95_ms": 8.245429,
            "p99_ms": 9.533963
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
        "p50_ms": 100.74772899999999,
        "p95_ms": 109.92131400000001,
        "p99_ms": 187.409055,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 100.74772899999999,
            "p95_ms": 109.92131400000001,
            "p99_ms": 187.409055
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20411,
      "largest_ordinary_authority_bytes": 20363,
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
