# rootcause-shared-decode-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1203.899 → 1233.948 (+2.50%) | 11.822 → 12.306 (+4.09%) | — |
| read/32 | 1736.379 → 1941.002 (+11.78%) | 29.596 → 31.679 (+7.04%) | — |
| write/32 | 134.131 → 133.900 (-0.17%) | — | 273.235 → 256.832 (-6.00%) |
| mix/8 | 238.431 → 241.988 (+1.49%) | 11.478 → 11.037 (-3.84%) | 77.457 → 72.129 (-6.88%) |
| mix/32 | 247.473 → 247.673 (+0.08%) | 19.626 → 24.633 (+25.52%) | 352.261 → 313.538 (-10.99%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0978162754584455,
    "p99_ratio": {
      "read": 0.9441239232957088
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0372036465595706,
    "p99_ratio": {
      "read": 0.9777389257528153
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.03353237882643,
    "p99_ratio": {
      "read": 1.0242421057228845
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9858621967112655,
    "p99_ratio": {
      "read": 1.1088285241063394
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
    "wall_seconds": 0.8355317579989787,
    "goodput_successful_per_second": 1196.842598053852,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.30231799732428,
        "p95_ms": 9.81393000256503,
        "p99_ms": 11.288014997262508,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.30231799732428,
            "p95_ms": 9.81393000256503,
            "p99_ms": 11.288014997262508
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.8257942109994474,
    "goodput_successful_per_second": 1210.9554495298698,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.242426999961026,
        "p95_ms": 9.922377998009324,
        "p99_ms": 12.242985001648776,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.242426999961026,
            "p95_ms": 9.922377998009324,
            "p99_ms": 12.242985001648776
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.8656955510014086,
    "goodput_successful_per_second": 1155.140509666744,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.611769000301138,
        "p95_ms": 10.71420600055717,
        "p99_ms": 12.85911400191253,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.611769000301138,
            "p95_ms": 10.71420600055717,
            "p99_ms": 12.85911400191253
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.8134928119980032,
    "goodput_successful_per_second": 1229.2671616162413,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.250222999369726,
        "p95_ms": 9.677485999418423,
        "p99_ms": 11.400807001336943,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.250222999369726,
            "p95_ms": 9.677485999418423,
            "p99_ms": 11.400807001336943
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.7610852350044297,
    "goodput_successful_per_second": 1313.9132833054891,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.816780998429749,
        "p95_ms": 8.916672995837871,
        "p99_ms": 10.657285005436279,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.816780998429749,
            "p95_ms": 8.916672995837871,
            "p99_ms": 10.657285005436279
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.7961736479992396,
    "goodput_successful_per_second": 1256.007408073565,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.960128000879195,
        "p95_ms": 9.381723000842612,
        "p99_ms": 11.970443003519904,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.960128000879195,
            "p95_ms": 9.381723000842612,
            "p99_ms": 11.970443003519904
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.8376085439958842,
    "goodput_successful_per_second": 1193.8751188346446,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.1439560013241135,
        "p95_ms": 10.496776005311403,
        "p99_ms": 13.170846003049519,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.1439560013241135,
            "p95_ms": 10.496776005311403,
            "p99_ms": 13.170846003049519
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.8251587440026924,
    "goodput_successful_per_second": 1211.88802429601,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.982009999570437,
        "p95_ms": 10.210416003246792,
        "p99_ms": 12.641540000913665,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.982009999570437,
            "p95_ms": 10.210416003246792,
            "p99_ms": 12.641540000913665
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "goodput_ratio": 1.1132837269006106,
    "p99_ratio": {
      "read": 0.9540490862256366
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0979284681631862,
    "p99_ratio": {
      "read": 1.073997644039096
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1006927445473123,
    "p99_ratio": {
      "read": 1.2029520753208323
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.123412583388713,
    "p99_ratio": {
      "read": 1.068547178857087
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
    "wall_seconds": 0.5749175279997871,
    "goodput_successful_per_second": 1739.3799132879633,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.536904000735376,
        "p95_ms": 26.11021599295782,
        "p99_ms": 31.13093700085301,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.536904000735376,
            "p95_ms": 26.11021599295782,
            "p99_ms": 31.13093700085301
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5643191929993918,
    "goodput_successful_per_second": 1772.0467643231084,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.323593005130533,
        "p95_ms": 25.19092700094916,
        "p99_ms": 28.907569001603406,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.323593005130533,
            "p95_ms": 25.19092700094916,
            "p99_ms": 28.907569001603406
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.577623796001717,
    "goodput_successful_per_second": 1731.2306157086152,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.87792799586896,
        "p95_ms": 24.80144199944334,
        "p99_ms": 28.95271700253943,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.87792799586896,
            "p95_ms": 24.80144199944334,
            "p99_ms": 28.95271700253943
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5769084130006377,
    "goodput_successful_per_second": 1733.377391393484,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.791515005228575,
        "p95_ms": 24.7996910038637,
        "p99_ms": 30.23885199945653,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.791515005228575,
            "p95_ms": 24.7996910038637,
            "p99_ms": 30.23885199945653
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5164159990017652,
    "goodput_successful_per_second": 1936.4233523612847,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.0339800020447,
        "p95_ms": 24.99349100253312,
        "p99_ms": 29.700441999011673,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.0339800020447,
            "p95_ms": 24.99349100253312,
            "p99_ms": 29.700441999011673
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5139853910004604,
    "goodput_successful_per_second": 1945.5805894668013,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.7980049951002,
        "p95_ms": 26.425198004289996,
        "p99_ms": 31.046661002619658,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.7980049951002,
            "p95_ms": 26.425198004289996,
            "p99_ms": 31.046661002619658
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5247820509976009,
    "goodput_successful_per_second": 1905.552977848649,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.131691994611174,
        "p95_ms": 27.522855998540763,
        "p99_ms": 34.82873100438155,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.131691994611174,
            "p95_ms": 27.522855998540763,
            "p99_ms": 34.82873100438155
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 0.5135320909976144,
    "goodput_successful_per_second": 1947.297973252942,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.803120000578929,
        "p95_ms": 25.15027100162115,
        "p99_ms": 32.31163999589626,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.803120000578929,
            "p95_ms": 25.15027100162115,
            "p99_ms": 32.31163999589626
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "goodput_ratio": 1.2766140893024958,
    "p99_ratio": {
      "write": 0.3921922924929278
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.945982991087794,
    "p99_ratio": {
      "write": 1.2628382721538223
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0167844095065466,
    "p99_ratio": {
      "write": 0.8605129472597524
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0050335442816398,
    "p99_ratio": {
      "write": 1.0240322296075717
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
    "wall_seconds": 9.631911486001627,
    "goodput_successful_per_second": 103.82155208271305,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 284.6462080051424,
        "p95_ms": 479.1888270046911,
        "p99_ms": 655.4578530049184,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 284.6462080051424,
            "p95_ms": 479.1888270046911,
            "p99_ms": 655.4578530049184
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.305158971998026,
    "goodput_successful_per_second": 136.88956035497353,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 231.46722400269937,
        "p95_ms": 245.5951849988196,
        "p99_ms": 248.19221899815602,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 231.46722400269937,
            "p95_ms": 245.5951849988196,
            "p99_ms": 248.19221899815602
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.4806885220023105,
    "goodput_successful_per_second": 133.67753476953163,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 234.41055999865057,
        "p95_ms": 253.00720099767204,
        "p99_ms": 295.8942510013003,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 234.41055999865057,
            "p95_ms": 253.00720099767204,
            "p99_ms": 295.8942510013003
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.430332419004117,
    "goodput_successful_per_second": 134.58348073934886,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 236.43080399779137,
        "p95_ms": 245.56317899987334,
        "p99_ms": 250.5760849962826,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 236.43080399779137,
            "p95_ms": 245.56317899987334,
            "p99_ms": 250.5760849962826
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.5448889109975426,
    "goodput_successful_per_second": 132.54005616204435,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 239.60830500436714,
        "p95_ms": 251.2668740018853,
        "p99_ms": 257.06551800249144,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 239.60830500436714,
            "p95_ms": 251.2668740018853,
            "p99_ms": 257.06551800249144
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.722294207000232,
    "goodput_successful_per_second": 129.49519575329097,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 244.4566640042467,
        "p95_ms": 258.6105439986568,
        "p99_ms": 313.4266330016544,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 244.4566640042467,
            "p95_ms": 258.6105439986568,
            "p99_ms": 313.4266330016544
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.357202227001835,
    "goodput_successful_per_second": 135.92123325492906,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.57076300453627,
        "p95_ms": 247.00785599998198,
        "p99_ms": 254.62083400634583,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.57076300453627,
            "p95_ms": 247.00785599998198,
            "p99_ms": 254.62083400634583
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "wall_seconds": 7.393118828003935,
    "goodput_successful_per_second": 135.26091264922758,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.5103470031754,
        "p95_ms": 250.63173399394145,
        "p99_ms": 256.59798700507963,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.5103470031754,
            "p95_ms": 250.63173399394145,
            "p99_ms": 256.59798700507963
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27780,
      "largest_authority_bytes": 20397,
      "largest_ordinary_authority_bytes": 20349,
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
    "goodput_ratio": 1.0106143385125856,
    "p99_ratio": {
      "read": 0.9895586859094805,
      "write": 0.9411682498753795
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.03252834379498,
    "p99_ratio": {
      "read": 1.058011908709765,
      "write": 0.808981956947906
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0234188702211775,
    "p99_ratio": {
      "read": 0.9117481910594482,
      "write": 0.9453068079182365
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0110310125652642,
    "p99_ratio": {
      "read": 0.8941646272192587,
      "write": 0.9299367711415425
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
    "wall_seconds": 4.185006173000147,
    "goodput_successful_per_second": 238.94827358955126,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.880533004528843,
        "p95_ms": 9.608296000806149,
        "p99_ms": 11.005989996192511,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.880533004528843,
            "p95_ms": 9.608296000806149,
            "p99_ms": 11.005989996192511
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
        "p50_ms": 30.012814000656363,
        "p95_ms": 60.83226099872263,
        "p99_ms": 78.73127999482676,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.012814000656363,
            "p95_ms": 60.83226099872263,
            "p99_ms": 78.73127999482676
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.288510774000315,
    "goodput_successful_per_second": 233.18117936478956,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.913273002079222,
        "p95_ms": 9.166310999717098,
        "p99_ms": 10.6537780011422,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.913273002079222,
            "p95_ms": 9.166310999717098,
            "p99_ms": 10.6537780011422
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
        "p50_ms": 30.369068001164123,
        "p95_ms": 61.84365000081016,
        "p99_ms": 89.29938099754509,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.369068001164123,
            "p95_ms": 61.84365000081016,
            "p99_ms": 89.29938099754509
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.203192269000283,
    "goodput_successful_per_second": 237.9144079073611,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.218700000317767,
        "p95_ms": 9.750439996423665,
        "p99_ms": 11.950043997785542,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.218700000317767,
            "p95_ms": 9.750439996423665,
            "p99_ms": 11.950043997785542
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
        "p50_ms": 30.30382400174858,
        "p95_ms": 58.63907199818641,
        "p99_ms": 76.18313800048782,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.30382400174858,
            "p95_ms": 58.63907199818641,
            "p99_ms": 76.18313800048782
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.1693357350013684,
    "goodput_successful_per_second": 239.8463600820268,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.2015290022827685,
        "p95_ms": 10.171682995860465,
        "p99_ms": 12.501841003540903,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.2015290022827685,
            "p95_ms": 10.171682995860465,
            "p99_ms": 12.501841003540903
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
        "p50_ms": 30.259892999310978,
        "p95_ms": 57.71328300033929,
        "p99_ms": 70.13582000217866,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.259892999310978,
            "p95_ms": 57.71328300033929,
            "p99_ms": 70.13582000217866
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.141051648999564,
    "goodput_successful_per_second": 241.4845514524287,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.914360001042951,
        "p95_ms": 9.365944999444764,
        "p99_ms": 10.89107299776515,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.914360001042951,
            "p95_ms": 9.365944999444764,
            "p99_ms": 10.89107299776515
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
        "p50_ms": 30.072730995016173,
        "p95_ms": 57.17929499951424,
        "p99_ms": 74.09938100317959,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.072730995016173,
            "p95_ms": 57.17929499951424,
            "p99_ms": 74.09938100317959
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.15340731300239,
    "goodput_successful_per_second": 240.7661769336863,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.8133700003963895,
        "p95_ms": 9.585507999872789,
        "p99_ms": 11.271823997958563,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.8133700003963895,
            "p95_ms": 9.585507999872789,
            "p99_ms": 11.271823997958563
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
        "p50_ms": 30.524302004778292,
        "p95_ms": 52.18850600067526,
        "p99_ms": 72.24158799363067,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.524302004778292,
            "p95_ms": 52.18850600067526,
            "p99_ms": 72.24158799363067
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.107010717998492,
    "goodput_successful_per_second": 243.48609454989187,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.126498003141023,
        "p95_ms": 9.162217000266537,
        "p99_ms": 10.895430998061784,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.126498003141023,
            "p95_ms": 9.162217000266537,
            "p99_ms": 10.895430998061784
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
        "p50_ms": 29.841265997674782,
        "p95_ms": 55.30710900347913,
        "p99_ms": 72.01643900043564,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.841265997674782,
            "p95_ms": 55.30710900347913,
            "p99_ms": 72.01643900043564
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.123845542999334,
    "goodput_successful_per_second": 242.49210829382451,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.985814997984562,
        "p95_ms": 9.532113996101543,
        "p99_ms": 11.178704000485595,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.985814997984562,
            "p95_ms": 9.532113996101543,
            "p99_ms": 11.178704000485595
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
        "p50_ms": 29.972118005389348,
        "p95_ms": 57.24465700041037,
        "p99_ms": 65.22187799419044,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.972118005389348,
            "p95_ms": 57.24465700041037,
            "p99_ms": 65.22187799419044
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "goodput_ratio": 0.4439054048060798,
    "p99_ratio": {
      "read": 1.345304992041737,
      "write": 1.6600952240004636
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.998583171765593,
    "p99_ratio": {
      "read": 1.1550733885679807,
      "write": 0.8410458818638681
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0206475709725693,
    "p99_ratio": {
      "read": 1.2814056434470977,
      "write": 0.9193722283009285
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0165666838928604,
    "p99_ratio": {
      "read": 1.0327201831289834,
      "write": 0.8671193235917065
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
    "wall_seconds": 4.0480342249938985,
    "goodput_successful_per_second": 247.0334845060524,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.387741000158712,
        "p95_ms": 16.485375999764074,
        "p99_ms": 18.979742999363225,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.387741000158712,
            "p95_ms": 16.485375999764074,
            "p99_ms": 18.979742999363225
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
        "p50_ms": 121.18806799844606,
        "p95_ms": 132.72456700360635,
        "p99_ms": 351.02424100477947,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.18806799844606,
            "p95_ms": 132.72456700360635,
            "p99_ms": 351.02424100477947
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 3.984040506002202,
    "goodput_successful_per_second": 251.00146408989528,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.772639994684141,
        "p95_ms": 18.28904900321504,
        "p99_ms": 20.68371000495972,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.772639994684141,
            "p95_ms": 18.28904900321504,
            "p99_ms": 20.68371000495972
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
        "p50_ms": 118.79985099949408,
        "p95_ms": 130.70198400237132,
        "p99_ms": 353.4987370003364,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.79985099949408,
            "p95_ms": 130.70198400237132,
            "p99_ms": 353.4987370003364
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.033695568999974,
    "goodput_successful_per_second": 247.91161923206764,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.981749994040001,
        "p95_ms": 16.680990003806073,
        "p99_ms": 19.802428003458772,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.981749994040001,
            "p95_ms": 16.680990003806073,
            "p99_ms": 19.802428003458772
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
        "p50_ms": 120.55437899834942,
        "p95_ms": 135.00546199793462,
        "p99_ms": 341.3175809982931,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.55437899834942,
            "p95_ms": 135.00546199793462,
            "p99_ms": 341.3175809982931
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.1543274040013785,
    "goodput_successful_per_second": 240.7128525875974,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.527243997785263,
        "p95_ms": 17.33841499662958,
        "p99_ms": 19.44857699709246,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.527243997785263,
            "p95_ms": 17.33841499662958,
            "p99_ms": 19.44857699709246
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
        "p50_ms": 123.3172169959289,
        "p95_ms": 143.98971400078153,
        "p99_ms": 361.28686500160256,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 123.3172169959289,
            "p95_ms": 143.98971400078153,
            "p99_ms": 361.28686500160256
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 9.119137052999577,
    "goodput_successful_per_second": 109.65949894031563,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.757846001069993,
        "p95_ms": 22.479059000033885,
        "p99_ms": 25.533543004712556,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.757846001069993,
            "p95_ms": 22.479059000033885,
            "p99_ms": 25.533543004712556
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
        "p50_ms": 285.2429890044732,
        "p95_ms": 507.19386000128,
        "p99_ms": 582.7336660004221,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 285.2429890044732,
            "p95_ms": 507.19386000128,
            "p99_ms": 582.7336660004221
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 3.9896932159972494,
    "goodput_successful_per_second": 250.6458381286952,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.744203001901042,
        "p95_ms": 17.794161001802422,
        "p99_ms": 23.89120300358627,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.744203001901042,
            "p95_ms": 17.794161001802422,
            "p99_ms": 23.89120300358627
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
        "p50_ms": 120.05141499685124,
        "p95_ms": 131.76602800376713,
        "p99_ms": 297.3086569982115,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.05141499685124,
            "p95_ms": 131.76602800376713,
            "p99_ms": 297.3086569982115
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 3.9520944189935108,
    "goodput_successful_per_second": 253.0303919850863,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.503830002562609,
        "p95_ms": 20.350034996226896,
        "p99_ms": 25.374942997586913,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.503830002562609,
            "p95_ms": 20.350034996226896,
            "p99_ms": 25.374942997586913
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
        "p50_ms": 118.142560000706,
        "p95_ms": 135.46028199925786,
        "p99_ms": 313.7979050006834,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.142560000706,
            "p95_ms": 135.46028199925786,
            "p99_ms": 313.7979050006834
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
    "wall_seconds": 4.086625569994794,
    "goodput_successful_per_second": 244.70066632536484,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.653643006458879,
        "p95_ms": 16.75216200237628,
        "p99_ms": 20.084937998035457,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.653643006458879,
            "p95_ms": 16.75216200237628,
            "p99_ms": 20.084937998035457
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
        "p50_ms": 123.24759700277355,
        "p95_ms": 132.79046100069536,
        "p99_ms": 313.2788220027578,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 123.24759700277355,
            "p95_ms": 132.79046100069536,
            "p99_ms": 313.2788220027578
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20396,
      "largest_ordinary_authority_bytes": 20348,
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
