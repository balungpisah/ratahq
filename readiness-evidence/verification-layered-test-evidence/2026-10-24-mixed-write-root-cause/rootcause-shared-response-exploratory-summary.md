# rootcause-shared-response-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1223.190 → 1289.653 (+5.43%) | 11.884 → 11.421 (-3.90%) | — |
| read/32 | 1721.108 → 1726.172 (+0.29%) | 31.632 → 40.590 (+28.32%) | — |
| write/32 | 106.716 → 121.554 (+13.90%) | — | 531.152 → 316.557 (-40.40%) |
| mix/8 | 233.655 → 238.232 (+1.96%) | 12.582 → 11.285 (-10.31%) | 69.831 → 62.495 (-10.51%) |
| mix/32 | 249.560 → 249.608 (+0.02%) | 21.268 → 20.648 (-2.91%) | 350.368 → 273.635 (-21.90%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0863441877256543,
    "p99_ratio": {
      "read": 0.8622720394250607
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1091361504051307,
    "p99_ratio": {
      "read": 0.880208810865764
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.7294934933693289,
    "p99_ratio": {
      "read": 2.265588339247807
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0344719272587088,
    "p99_ratio": {
      "read": 1.0427004243282736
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
    "wall_seconds": 0.8174307299996144,
    "goodput_successful_per_second": 1223.34524908364,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.273804996453691,
        "p95_ms": 9.515439000097103,
        "p99_ms": 12.278733993298374,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.273804996453691,
            "p95_ms": 9.515439000097103,
            "p99_ms": 12.278733993298374
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.8176376179981162,
    "goodput_successful_per_second": 1223.0357043116185,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.271264996030368,
        "p95_ms": 9.526942994853016,
        "p99_ms": 11.649947002297267,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.271264996030368,
            "p95_ms": 9.526942994853016,
            "p99_ms": 11.649947002297267
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.8078316250030184,
    "goodput_successful_per_second": 1237.8817182309044,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.0835969998151995,
        "p95_ms": 9.92457100073807,
        "p99_ms": 12.017059998470359,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.0835969998151995,
            "p95_ms": 9.92457100073807,
            "p99_ms": 12.017059998470359
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.8273573410042445,
    "goodput_successful_per_second": 1208.6675858658632,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.236437999177724,
        "p95_ms": 10.175969000556506,
        "p99_ms": 11.751592996006366,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.236437999177724,
            "p95_ms": 10.175969000556506,
            "p99_ms": 11.751592996006366
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.7524601679979241,
    "goodput_successful_per_second": 1328.9740009238053,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.697029999282677,
        "p95_ms": 8.829423000861425,
        "p99_ms": 10.587609001959208,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.697029999282677,
            "p95_ms": 8.829423000861425,
            "p99_ms": 10.587609001959208
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.737184174999129,
    "goodput_successful_per_second": 1356.5131128882163,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.642265998176299,
        "p95_ms": 8.55594000313431,
        "p99_ms": 10.254385997541249,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.642265998176299,
            "p95_ms": 8.55594000313431,
            "p99_ms": 10.254385997541249
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 1.1073870190011803,
    "goodput_successful_per_second": 903.0266590102897,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 7.16436199581949,
        "p95_ms": 20.180781997623853,
        "p99_ms": 27.225711004575714,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 7.16436199581949,
            "p95_ms": 20.180781997623853,
            "p99_ms": 27.225711004575714
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.7997871369952918,
    "goodput_successful_per_second": 1250.3326869657906,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.0465749993454665,
        "p95_ms": 9.382153002661653,
        "p99_ms": 12.253391003469005,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.0465749993454665,
            "p95_ms": 9.382153002661653,
            "p99_ms": 12.253391003469005
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 0.8045845528734678,
    "p99_ratio": {
      "read": 2.0541680460682623
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.8855777755548354,
    "p99_ratio": {
      "read": 1.3825641428825297
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0372702899077308,
    "p99_ratio": {
      "read": 1.1358914151442492
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1750185688699832,
    "p99_ratio": {
      "read": 0.9378690385388705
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
    "wall_seconds": 0.5853444199965452,
    "goodput_successful_per_second": 1708.395887682507,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.749995000485796,
        "p95_ms": 26.35572900180705,
        "p99_ms": 31.256563997885678,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.749995000485796,
            "p95_ms": 26.35572900180705,
            "p99_ms": 31.256563997885678
          },
          "non_success": {
            "count": 0,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.5796280069989734,
    "goodput_successful_per_second": 1725.2444463087704,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.68269699823577,
        "p95_ms": 26.594710994686466,
        "p99_ms": 35.31860800285358,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.68269699823577,
            "p95_ms": 26.594710994686466,
            "p99_ms": 35.31860800285358
          },
          "non_success": {
            "count": 0,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.5389799299955484,
    "goodput_successful_per_second": 1855.3566549467978,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.566935999435373,
        "p95_ms": 24.454106998746283,
        "p99_ms": 28.479908003646415,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.566935999435373,
            "p95_ms": 24.454106998746283,
            "p99_ms": 28.479908003646415
          },
          "non_success": {
            "count": 0,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.5824211450017174,
    "goodput_successful_per_second": 1716.970629555442,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.731448999256827,
        "p95_ms": 26.767814997583628,
        "p99_ms": 32.006635003199335,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.731448999256827,
            "p95_ms": 26.767814997583628,
            "p99_ms": 32.006635003199335
          },
          "non_success": {
            "count": 0,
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
    "trial": 9,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.7275113819996477,
    "goodput_successful_per_second": 1374.548941421901,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 21.3742780033499,
        "p95_ms": 36.14570799982175,
        "p99_ms": 64.20623499434441,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 21.3742780033499,
            "p95_ms": 36.14570799982175,
            "p99_ms": 64.20623499434441
          },
          "non_success": {
            "count": 0,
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
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.654519595002057,
    "goodput_successful_per_second": 1527.8381390504546,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.881608997413423,
        "p95_ms": 37.393434002297,
        "p99_ms": 48.830241001269314,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.881608997413423,
            "p95_ms": 37.393434002297,
            "p99_ms": 48.830241001269314
          },
          "non_success": {
            "count": 0,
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
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.5196137739985716,
    "goodput_successful_per_second": 1924.5063353589026,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.385373000754043,
        "p95_ms": 25.62616000068374,
        "p99_ms": 32.350083005439956,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.385373000754043,
            "p95_ms": 25.62616000068374,
            "p99_ms": 32.350083005439956
          },
          "non_success": {
            "count": 0,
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
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.49566973699984374,
    "goodput_successful_per_second": 2017.4723719320295,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.480994999757968,
        "p95_ms": 24.911691994930152,
        "p99_ms": 30.01803199731512,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.480994999757968,
            "p95_ms": 24.911691994930152,
            "p99_ms": 30.01803199731512
          },
          "non_success": {
            "count": 0,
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

## write/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.083338317184624,
    "p99_ratio": {
      "write": 0.6608463845216253
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3484356652245533,
    "p99_ratio": {
      "write": 0.37452598807015036
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1962294780687408,
    "p99_ratio": {
      "write": 0.5561638963496018
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.8155819769555352,
    "p99_ratio": {
      "write": 1.7060829102434047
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
    "wall_seconds": 8.200200505001703,
    "goodput_successful_per_second": 121.94823765468308,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 244.6349599995301,
        "p95_ms": 343.70771999965655,
        "p99_ms": 404.06792599969776,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 244.6349599995301,
            "p95_ms": 343.70771999965655,
            "p99_ms": 404.06792599969776
          },
          "non_success": {
            "count": 0,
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
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 10.338678574000369,
    "goodput_successful_per_second": 96.72415994388224,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 293.82940999494167,
        "p95_ms": 572.885805995611,
        "p99_ms": 712.184875003004,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 293.82940999494167,
            "p95_ms": 572.885805995611,
            "p99_ms": 712.184875003004
          },
          "non_success": {
            "count": 0,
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
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 10.616026486997725,
    "goodput_successful_per_second": 94.19720280698036,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 298.4467369969934,
        "p95_ms": 543.2248249999247,
        "p99_ms": 658.2353949997923,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 298.4467369969934,
            "p95_ms": 543.2248249999247,
            "p99_ms": 658.2353949997923
          },
          "non_success": {
            "count": 0,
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
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.568372031004401,
    "goodput_successful_per_second": 116.7082844187355,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 263.74771700648125,
        "p95_ms": 309.4204089939012,
        "p99_ms": 331.2613399975817,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 263.74771700648125,
            "p95_ms": 309.4204089939012,
            "p99_ms": 331.2613399975817
          },
          "non_success": {
            "count": 0,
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
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.569381027999043,
    "goodput_successful_per_second": 132.11119856445498,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 240.43080399860628,
        "p95_ms": 255.66096200054744,
        "p99_ms": 267.0268279980519,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 240.43080399860628,
            "p95_ms": 255.66096200054744,
            "p99_ms": 267.0268279980519
          },
          "non_success": {
            "count": 0,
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
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.667164878999756,
    "goodput_successful_per_second": 130.42630695721493,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 242.66845900274348,
        "p95_ms": 261.51123099407414,
        "p99_ms": 266.7317439991166,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 242.66845900274348,
            "p95_ms": 261.51123099407414,
            "p99_ms": 266.7317439991166
          },
          "non_success": {
            "count": 0,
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
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 8.874573551001959,
    "goodput_successful_per_second": 112.68147074932945,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 274.1601379966596,
        "p95_ms": 329.1828040019027,
        "p99_ms": 366.0867619983037,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 274.1601379966596,
            "p95_ms": 329.1828040019027,
            "p99_ms": 366.0867619983037
          },
          "non_success": {
            "count": 0,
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
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 10.505837883996719,
    "goodput_successful_per_second": 95.18517333332119,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 302.6801770029124,
        "p95_ms": 520.2471099983086,
        "p99_ms": 565.1593109942041,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 302.6801770029124,
            "p95_ms": 520.2471099983086,
            "p99_ms": 565.1593109942041
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.044042884166574,
    "p99_ratio": {
      "read": 1.012063534003593,
      "write": 1.0279750691141756
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.074142863488257,
    "p99_ratio": {
      "read": 0.7785274928874851,
      "write": 0.8185063692896525
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.8834215490851317,
    "p99_ratio": {
      "read": 1.0286864354911471,
      "write": 1.2985279189428696
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0400755431543447,
    "p99_ratio": {
      "read": 0.8016552625291916,
      "write": 0.5432947224743895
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
    "wall_seconds": 4.3510288129982655,
    "goodput_successful_per_second": 229.8307005029706,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.291083998803515,
        "p95_ms": 10.314349994587246,
        "p99_ms": 11.575546996027697,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.291083998803515,
            "p95_ms": 10.314349994587246,
            "p99_ms": 11.575546996027697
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
        "p50_ms": 31.74733700143406,
        "p95_ms": 54.08877699665027,
        "p99_ms": 64.44234299851814,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.74733700143406,
            "p95_ms": 54.08877699665027,
            "p99_ms": 64.44234299851814
          },
          "non_success": {
            "count": 0,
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
    "trial": 27,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.2108814460007125,
    "goodput_successful_per_second": 237.4799701259105,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.0917649971088395,
        "p95_ms": 10.288346995366737,
        "p99_ms": 14.042821996554267,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.0917649971088395,
            "p95_ms": 10.288346995366737,
            "p99_ms": 14.042821996554267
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
        "p50_ms": 30.50044400151819,
        "p95_ms": 59.22390100022312,
        "p99_ms": 71.77046899596462,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.50044400151819,
            "p95_ms": 59.22390100022312,
            "p99_ms": 71.77046899596462
          },
          "non_success": {
            "count": 0,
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
    "trial": 28,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.112309176998679,
    "goodput_successful_per_second": 243.172377600713,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.975341999146622,
        "p95_ms": 9.405288998095784,
        "p99_ms": 11.312872993585188,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.975341999146622,
            "p95_ms": 9.405288998095784,
            "p99_ms": 11.312872993585188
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
        "p50_ms": 29.71524200256681,
        "p95_ms": 58.61655300395796,
        "p99_ms": 67.89069200021913,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.71524200256681,
            "p95_ms": 58.61655300395796,
            "p99_ms": 67.89069200021913
          },
          "non_success": {
            "count": 0,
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
    "trial": 31,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.397581190998608,
    "goodput_successful_per_second": 227.39773447432788,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.529088997922372,
        "p95_ms": 10.73882600030629,
        "p99_ms": 13.58793799590785,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.529088997922372,
            "p95_ms": 10.73882600030629,
            "p99_ms": 13.58793799590785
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
        "p50_ms": 29.68083599989768,
        "p95_ms": 62.74033400404733,
        "p99_ms": 103.35796700383071,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.68083599989768,
            "p95_ms": 62.74033400404733,
            "p99_ms": 103.35796700383071
          },
          "non_success": {
            "count": 0,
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
    "trial": 25,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.1674809329997515,
    "goodput_successful_per_second": 239.9531074231455,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.903537996346131,
        "p95_ms": 9.989921003580093,
        "p99_ms": 11.715189000824466,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.903537996346131,
            "p95_ms": 9.989921003580093,
            "p99_ms": 11.715189000824466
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
        "p50_ms": 30.295343000034336,
        "p95_ms": 53.32687000191072,
        "p99_ms": 66.2451219977811,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.295343000034336,
            "p95_ms": 53.32687000191072,
            "p99_ms": 66.2451219977811
          },
          "non_success": {
            "count": 0,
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
    "trial": 26,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9202247569992323,
    "goodput_successful_per_second": 255.08741513215128,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.385702999774367,
        "p95_ms": 8.264044001407456,
        "p99_ms": 10.932723002042621,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.385702999774367,
            "p95_ms": 8.264044001407456,
            "p99_ms": 10.932723002042621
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
        "p50_ms": 28.6462889998802,
        "p95_ms": 51.5274219942512,
        "p99_ms": 58.74458600010257,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.6462889998802,
            "p95_ms": 51.5274219942512,
            "p99_ms": 58.74458600010257
          },
          "non_success": {
            "count": 0,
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
    "trial": 29,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.654979473001731,
    "goodput_successful_per_second": 214.82371851473644,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.857833006302826,
        "p95_ms": 9.48903300013626,
        "p99_ms": 11.63739899493521,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.857833006302826,
            "p95_ms": 9.48903300013626,
            "p99_ms": 11.63739899493521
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
        "p50_ms": 33.473503004643135,
        "p95_ms": 53.76155100384494,
        "p99_ms": 88.15795899863588,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.473503004643135,
            "p95_ms": 53.76155100384494,
            "p99_ms": 88.15795899863588
          },
          "non_success": {
            "count": 0,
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
    "trial": 30,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.228136331003043,
    "goodput_successful_per_second": 236.510822195454,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.96797500475077,
        "p95_ms": 9.25745299900882,
        "p99_ms": 10.892842001339886,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.96797500475077,
            "p95_ms": 9.25745299900882,
            "p99_ms": 10.892842001339886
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
        "p50_ms": 30.921621997549664,
        "p95_ms": 48.98236299777636,
        "p99_ms": 56.15383799886331,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.921621997549664,
            "p95_ms": 48.98236299777636,
            "p99_ms": 56.15383799886331
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.0101904199529823,
    "p99_ratio": {
      "read": 1.0507309832325982,
      "write": 0.7970561986186405
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.977008764907929,
    "p99_ratio": {
      "read": 0.8548492544654018,
      "write": 0.7761887813223856
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0199864107681884,
    "p99_ratio": {
      "read": 0.9224786049640737,
      "write": 0.7685772651603892
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0091398145579822,
    "p99_ratio": {
      "read": 1.1096246799803964,
      "write": 0.8452752713443036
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
    "wall_seconds": 4.0685158089982,
    "goodput_successful_per_second": 245.7898769345651,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.977656001865398,
        "p95_ms": 18.22066200111294,
        "p99_ms": 21.806042997923214,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.977656001865398,
            "p95_ms": 18.22066200111294,
            "p99_ms": 21.806042997923214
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
        "p50_ms": 121.89775399747305,
        "p95_ms": 135.46928200230468,
        "p99_ms": 344.4428729999345,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.89775399747305,
            "p95_ms": 135.46928200230468,
            "p99_ms": 344.4428729999345
          },
          "non_success": {
            "count": 0,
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
    "trial": 35,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.947330401002546,
    "goodput_successful_per_second": 253.33577339916093,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.53389399748994,
        "p95_ms": 17.869570998300333,
        "p99_ms": 22.331804000714328,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.53389399748994,
            "p95_ms": 17.869570998300333,
            "p99_ms": 22.331804000714328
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
        "p50_ms": 118.07141800090903,
        "p95_ms": 132.87578699964797,
        "p99_ms": 351.37124700122513,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.07141800090903,
            "p95_ms": 132.87578699964797,
            "p99_ms": 351.37124700122513
          },
          "non_success": {
            "count": 0,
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
    "trial": 36,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9924691850028466,
    "goodput_successful_per_second": 250.4715637521663,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.905234997859225,
        "p95_ms": 16.8030139975599,
        "p99_ms": 20.729903000756167,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.905234997859225,
            "p95_ms": 16.8030139975599,
            "p99_ms": 20.729903000756167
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
        "p50_ms": 118.96158799936529,
        "p95_ms": 132.67387299856637,
        "p99_ms": 349.3653639961849,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.96158799936529,
            "p95_ms": 132.67387299856637,
            "p99_ms": 349.3653639961849
          },
          "non_success": {
            "count": 0,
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
    "trial": 39,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.0217287720006425,
    "goodput_successful_per_second": 248.64928907240596,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.763783000584226,
        "p95_ms": 17.62061800400261,
        "p99_ms": 19.983136997325346,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.763783000584226,
            "p95_ms": 17.62061800400261,
            "p99_ms": 19.983136997325346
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
        "p50_ms": 119.36281600355869,
        "p95_ms": 129.52938299713423,
        "p99_ms": 356.33041000255616,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.36281600355869,
            "p95_ms": 129.52938299713423,
            "p99_ms": 356.33041000255616
          },
          "non_success": {
            "count": 0,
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
    "trial": 33,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.027474155998789,
    "goodput_successful_per_second": 248.29457900072015,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.327760002634022,
        "p95_ms": 18.750327995803673,
        "p99_ms": 22.91228499962017,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.327760002634022,
            "p95_ms": 18.750327995803673,
            "p99_ms": 22.91228499962017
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
        "p50_ms": 121.56810199667234,
        "p95_ms": 138.15596999484114,
        "p99_ms": 274.54032699461095,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.56810199667234,
            "p95_ms": 138.15596999484114,
            "p99_ms": 274.54032699461095
          },
          "non_success": {
            "count": 0,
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
    "trial": 34,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.040220049995696,
    "goodput_successful_per_second": 247.51127107570917,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.814748002099805,
        "p95_ms": 16.752204996009823,
        "p99_ms": 19.09032600087812,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.814748002099805,
            "p95_ms": 16.752204996009823,
            "p99_ms": 19.09032600087812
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
        "p50_ms": 122.68873400171287,
        "p95_ms": 136.61380700068548,
        "p99_ms": 272.73042000160785,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 122.68873400171287,
            "p95_ms": 136.61380700068548,
            "p99_ms": 272.73042000160785
          },
          "non_success": {
            "count": 0,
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
    "trial": 37,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9142376240051817,
    "goodput_successful_per_second": 255.47759131106758,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.491643999353983,
        "p95_ms": 16.239482996752486,
        "p99_ms": 19.122892001178116,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.491643999353983,
            "p95_ms": 16.239482996752486,
            "p99_ms": 19.122892001178116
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
        "p50_ms": 119.51696000323864,
        "p95_ms": 127.07901599787874,
        "p99_ms": 268.51427600195166,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.51696000323864,
            "p95_ms": 127.07901599787874,
            "p99_ms": 268.51427600195166
          },
          "non_success": {
            "count": 0,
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
    "trial": 38,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9853038340006606,
    "goodput_successful_per_second": 250.92189746450188,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.098530998220667,
        "p95_ms": 17.742823001754005,
        "p99_ms": 22.173781995661557,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.098530998220667,
            "p95_ms": 17.742823001754005,
            "p99_ms": 22.173781995661557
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
        "p50_ms": 119.62706899794284,
        "p95_ms": 137.4299959934433,
        "p99_ms": 301.1972840031376,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.62706899794284,
            "p95_ms": 137.4299959934433,
            "p99_ms": 301.1972840031376
          },
          "non_success": {
            "count": 0,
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
