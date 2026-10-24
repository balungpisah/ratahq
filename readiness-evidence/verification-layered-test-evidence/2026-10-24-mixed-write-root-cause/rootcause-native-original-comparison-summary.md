# rootcause-native-original-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 219.639 → 258.764 (+17.81%) | 77.548 → 8.775 (-88.68%) | 45.753 → 62.863 (+37.40%) |
| mix/32 | 219.742 → 269.060 (+22.44%) | 291.990 → 12.034 (-95.88%) | 165.007 → 233.699 (+41.63%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.161618775958343,
    "p99_ratio": {
      "read": 0.12528487888863238,
      "write": 1.4782551486348634
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1728890680871973,
    "p99_ratio": {
      "read": 0.10340533901729278,
      "write": 1.292504035507141
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1860017071857403,
    "p99_ratio": {
      "read": 0.11377682496120842,
      "write": 1.4278831911318313
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1798403485006888,
    "p99_ratio": {
      "read": 0.12561142966705932,
      "write": 1.5229740105030793
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.208009292692599,
    "p99_ratio": {
      "read": 0.10286206944026723,
      "write": 1.3520943924502855
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.1948810789516031,
    "p99_ratio": {
      "read": 0.116486698721615,
      "write": 1.3512045817603653
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.153508147311795,
    "p99_ratio": {
      "read": 0.11420716239403882,
      "write": 1.4463972619621017
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.1753760033069078,
    "p99_ratio": {
      "read": 0.10582515113075872,
      "write": 1.3081565774723505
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
    "wall_seconds": 4.554497474,
    "goodput_successful_per_second": 219.56319126503922,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.836912,
        "p95_ms": 71.55258500000001,
        "p99_ms": 76.853273,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.836912,
            "p95_ms": 71.55258500000001,
            "p99_ms": 76.853273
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
        "p50_ms": 32.222533,
        "p95_ms": 39.429874,
        "p99_ms": 49.984269,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.222533,
            "p95_ms": 39.429874,
            "p99_ms": 49.984269
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.498650927,
    "goodput_successful_per_second": 222.2888630896433,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.643324,
        "p95_ms": 70.00531,
        "p99_ms": 80.172282,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.643324,
            "p95_ms": 70.00531,
            "p99_ms": 80.172282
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
        "p50_ms": 31.918481,
        "p95_ms": 37.411515,
        "p99_ms": 50.735259,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.918481,
            "p95_ms": 37.411515,
            "p99_ms": 50.735259
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.594554248,
    "goodput_successful_per_second": 217.64897006827115,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.797444,
        "p95_ms": 70.638865,
        "p99_ms": 78.20836100000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.797444,
            "p95_ms": 70.638865,
            "p99_ms": 78.20836100000001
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
        "p50_ms": 32.852983,
        "p95_ms": 37.87402,
        "p99_ms": 43.048889,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.852983,
            "p95_ms": 37.87402,
            "p99_ms": 43.048889
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.551343676,
    "goodput_successful_per_second": 219.71533489619077,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.289404999999995,
        "p95_ms": 70.902131,
        "p99_ms": 75.051355,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.289404999999995,
            "p95_ms": 70.902131,
            "p99_ms": 75.051355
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
        "p50_ms": 32.433977000000006,
        "p95_ms": 38.482181,
        "p99_ms": 42.192198,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.433977000000006,
            "p95_ms": 38.482181,
            "p99_ms": 42.192198
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.580125116,
    "goodput_successful_per_second": 218.33464690880294,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.943061,
        "p95_ms": 70.093534,
        "p99_ms": 79.751594,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.943061,
            "p95_ms": 70.093534,
            "p99_ms": 79.751594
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
        "p50_ms": 32.822851,
        "p95_ms": 38.288381,
        "p99_ms": 44.530001999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.822851,
            "p95_ms": 38.288381,
            "p99_ms": 44.530001999999996
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.526635636,
    "goodput_successful_per_second": 220.91462189867318,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.201188,
        "p95_ms": 71.080657,
        "p99_ms": 76.886933,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.201188,
            "p95_ms": 71.080657,
            "p99_ms": 76.886933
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
        "p50_ms": 32.106777,
        "p95_ms": 38.830838,
        "p99_ms": 48.415103,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.106777,
            "p95_ms": 38.830838,
            "p99_ms": 48.415103
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.465793963,
    "goodput_successful_per_second": 223.92434767147807,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.97272,
        "p95_ms": 68.810864,
        "p99_ms": 75.75556399999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.97272,
            "p95_ms": 68.810864,
            "p99_ms": 75.75556399999999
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
        "p50_ms": 31.467146,
        "p95_ms": 37.590360000000004,
        "p99_ms": 40.873649,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.467146,
            "p95_ms": 37.590360000000004,
            "p99_ms": 40.873649
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.625976836,
    "goodput_successful_per_second": 216.17055931146473,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.010548,
        "p95_ms": 73.003674,
        "p99_ms": 80.309264,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.010548,
            "p95_ms": 73.003674,
            "p99_ms": 80.309264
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
        "p50_ms": 32.767772,
        "p95_ms": 39.415561000000004,
        "p99_ms": 46.975339999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.767772,
            "p95_ms": 39.415561000000004,
            "p99_ms": 46.975339999999996
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.920819436,
    "goodput_successful_per_second": 255.04872548280238,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.891855,
        "p95_ms": 7.376006,
        "p99_ms": 9.628553,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.891855,
            "p95_ms": 7.376006,
            "p99_ms": 9.628553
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
        "p50_ms": 28.788733,
        "p95_ms": 53.83763,
        "p99_ms": 73.88950299999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.788733,
            "p95_ms": 53.83763,
            "p99_ms": 73.88950299999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.835529761,
    "goodput_successful_per_second": 260.7201774753743,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.003067,
        "p95_ms": 7.277212,
        "p99_ms": 8.290242,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.003067,
            "p95_ms": 7.277212,
            "p99_ms": 8.290242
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
        "p50_ms": 28.337580000000003,
        "p95_ms": 49.797898,
        "p99_ms": 65.575527,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.337580000000003,
            "p95_ms": 49.797898,
            "p99_ms": 65.575527
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.873986201,
    "goodput_successful_per_second": 258.13205006818765,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.953011,
        "p95_ms": 7.4401839999999995,
        "p99_ms": 8.898299,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.953011,
            "p95_ms": 7.4401839999999995,
            "p99_ms": 8.898299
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
        "p50_ms": 28.603894,
        "p95_ms": 49.93459,
        "p99_ms": 61.468785,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.603894,
            "p95_ms": 49.93459,
            "p99_ms": 61.468785
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.857592836,
    "goodput_successful_per_second": 259.2290172948673,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.8062759999999995,
        "p95_ms": 7.86597,
        "p99_ms": 9.427308,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.8062759999999995,
            "p95_ms": 7.86597,
            "p99_ms": 9.427308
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
        "p50_ms": 28.454877,
        "p95_ms": 49.239506000000006,
        "p99_ms": 64.257621,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.454877,
            "p95_ms": 49.239506000000006,
            "p99_ms": 64.257621
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.791465135,
    "goodput_successful_per_second": 263.75028238259137,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.843514,
        "p95_ms": 7.159553,
        "p99_ms": 8.203413999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.843514,
            "p95_ms": 7.159553,
            "p99_ms": 8.203413999999999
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
        "p50_ms": 28.099177,
        "p95_ms": 47.675387,
        "p99_ms": 60.208766,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.099177,
            "p95_ms": 47.675387,
            "p99_ms": 60.208766
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.788356612,
    "goodput_successful_per_second": 263.96670177047207,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.91758,
        "p95_ms": 7.202469000000001,
        "p99_ms": 8.956304999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.91758,
            "p95_ms": 7.202469000000001,
            "p99_ms": 8.956304999999999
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
        "p50_ms": 27.79334,
        "p95_ms": 51.052577,
        "p99_ms": 65.418709,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.79334,
            "p95_ms": 51.052577,
            "p99_ms": 65.418709
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.871488878,
    "goodput_successful_per_second": 258.29855942052893,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.856,
        "p95_ms": 7.352507,
        "p99_ms": 8.651828,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.856,
            "p95_ms": 7.352507,
            "p99_ms": 8.651828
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
        "p50_ms": 28.671626,
        "p95_ms": 48.308833,
        "p99_ms": 59.119534,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.671626,
            "p95_ms": 48.308833,
            "p99_ms": 59.119534
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.935742114,
    "goodput_successful_per_second": 254.08168803612827,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.7754069999999995,
        "p95_ms": 7.176543,
        "p99_ms": 8.49874,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.7754069999999995,
            "p95_ms": 7.176543,
            "p99_ms": 8.49874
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
        "p50_ms": 29.171729,
        "p95_ms": 51.852077,
        "p99_ms": 61.451100000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.171729,
            "p95_ms": 51.852077,
            "p99_ms": 61.451100000000004
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "goodput_ratio": 1.230151559356686,
    "p99_ratio": {
      "read": 0.041701399088660794,
      "write": 1.343386790145595
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2387541221656921,
    "p99_ratio": {
      "read": 0.04748790671047459,
      "write": 1.3200691157862832
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.1829689679297621,
    "p99_ratio": {
      "read": 0.03869904060917924,
      "write": 1.5012162161382223
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2436594428326713,
    "p99_ratio": {
      "read": 0.03720702084464012,
      "write": 1.3607248810944772
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.214194360126276,
    "p99_ratio": {
      "read": 0.044327493070673005,
      "write": 1.5117123760537934
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.1746342225813986,
    "p99_ratio": {
      "read": 0.03838733224547862,
      "write": 1.3736027974397549
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2571635451245051,
    "p99_ratio": {
      "read": 0.039499760414514445,
      "write": 1.4032752867409493
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.2616898998605386,
    "p99_ratio": {
      "read": 0.04707961364592818,
      "write": 1.4419248557369377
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
    "wall_seconds": 4.574323948,
    "goodput_successful_per_second": 218.61153940293693,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 224.448171,
        "p95_ms": 276.14711400000004,
        "p99_ms": 323.34941499999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 224.448171,
            "p95_ms": 276.14711400000004,
            "p99_ms": 323.34941499999996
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
        "p50_ms": 132.44212199999998,
        "p95_ms": 159.43903400000002,
        "p99_ms": 181.46362,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.44212199999998,
            "p95_ms": 159.43903400000002,
            "p99_ms": 181.46362
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.577708181,
    "goodput_successful_per_second": 218.44992307516424,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 226.55932,
        "p95_ms": 278.21479300000004,
        "p99_ms": 292.06280000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 226.55932,
            "p95_ms": 278.21479300000004,
            "p99_ms": 292.06280000000004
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
        "p50_ms": 133.778565,
        "p95_ms": 149.41388999999998,
        "p99_ms": 175.25026699999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.778565,
            "p95_ms": 149.41388999999998,
            "p99_ms": 175.25026699999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.509826445,
    "goodput_successful_per_second": 221.73802300278987,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 179.387628,
        "p95_ms": 278.52589,
        "p99_ms": 287.052465,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 179.387628,
            "p95_ms": 278.52589,
            "p99_ms": 287.052465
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
        "p50_ms": 131.76580800000002,
        "p95_ms": 148.314635,
        "p99_ms": 159.402588,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 131.76580800000002,
            "p95_ms": 148.314635,
            "p99_ms": 159.402588
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.63742484,
    "goodput_successful_per_second": 215.63691800986686,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 225.80623799999998,
        "p95_ms": 290.54792699999996,
        "p99_ms": 297.660596,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 225.80623799999998,
            "p95_ms": 290.54792699999996,
            "p99_ms": 297.660596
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
        "p50_ms": 136.54988200000003,
        "p95_ms": 153.729171,
        "p99_ms": 173.477224,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 136.54988200000003,
            "p95_ms": 153.729171,
            "p99_ms": 173.477224
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.510456892,
    "goodput_successful_per_second": 221.70702967445632,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 190.699792,
        "p95_ms": 273.96950599999997,
        "p99_ms": 282.825807,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 190.699792,
            "p95_ms": 273.96950599999997,
            "p99_ms": 282.825807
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
        "p50_ms": 132.461985,
        "p95_ms": 147.360186,
        "p99_ms": 151.889078,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.461985,
            "p95_ms": 147.360186,
            "p99_ms": 151.889078
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.455545046,
    "goodput_successful_per_second": 224.43943214035232,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 227.654206,
        "p95_ms": 276.417866,
        "p99_ms": 280.099902,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 227.654206,
            "p95_ms": 276.417866,
            "p99_ms": 280.099902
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
        "p50_ms": 129.862879,
        "p95_ms": 147.90182399999998,
        "p99_ms": 163.199225,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.862879,
            "p95_ms": 147.90182399999998,
            "p99_ms": 163.199225
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.553952585,
    "goodput_successful_per_second": 219.58946241422055,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 208.478794,
        "p95_ms": 289.20074,
        "p99_ms": 291.916682,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 208.478794,
            "p95_ms": 289.20074,
            "p99_ms": 291.916682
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
        "p50_ms": 133.533646,
        "p95_ms": 154.96452499999998,
        "p99_ms": 160.342114,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.533646,
            "p95_ms": 154.96452499999998,
            "p99_ms": 160.342114
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 4.547622549,
    "goodput_successful_per_second": 219.89511865268923,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 192.921028,
        "p95_ms": 281.614656,
        "p99_ms": 301.33322899999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 192.921028,
            "p95_ms": 281.614656,
            "p99_ms": 301.33322899999996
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
        "p50_ms": 132.546883,
        "p95_ms": 152.815594,
        "p99_ms": 166.814704,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.546883,
            "p95_ms": 152.815594,
            "p99_ms": 166.814704
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.718504369,
    "goodput_successful_per_second": 268.9253260898885,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.031985,
        "p95_ms": 11.221174000000001,
        "p99_ms": 13.484123,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.031985,
            "p95_ms": 11.221174000000001,
            "p99_ms": 13.484123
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
        "p50_ms": 113.798268,
        "p95_ms": 126.554005,
        "p99_ms": 243.77582999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.798268,
            "p95_ms": 126.554005,
            "p99_ms": 243.77582999999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.695413076,
    "goodput_successful_per_second": 270.60574269613807,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.6011489999999995,
        "p95_ms": 9.488707000000002,
        "p99_ms": 13.869451,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.6011489999999995,
            "p95_ms": 9.488707000000002,
            "p99_ms": 13.869451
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
        "p50_ms": 114.078463,
        "p95_ms": 122.415915,
        "p99_ms": 231.342465,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.078463,
            "p95_ms": 122.415915,
            "p99_ms": 231.342465
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.8122948,
    "goodput_successful_per_second": 262.3092002223962,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.542588,
        "p95_ms": 10.036052999999999,
        "p99_ms": 11.108655,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.542588,
            "p95_ms": 10.036052999999999,
            "p99_ms": 11.108655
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
        "p50_ms": 116.679932,
        "p95_ms": 130.559422,
        "p99_ms": 239.29775,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.679932,
            "p95_ms": 130.559422,
            "p99_ms": 239.29775
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.728854283,
    "goodput_successful_per_second": 268.17888930630545,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.456763,
        "p95_ms": 9.889949999999999,
        "p99_ms": 11.075064000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.456763,
            "p95_ms": 9.889949999999999,
            "p99_ms": 11.075064000000001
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
        "p50_ms": 113.703504,
        "p95_ms": 132.426489,
        "p99_ms": 236.054775,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.703504,
            "p95_ms": 132.426489,
            "p99_ms": 236.054775
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.714773384,
    "goodput_successful_per_second": 269.19542503107374,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.692791,
        "p95_ms": 10.214565,
        "p99_ms": 12.536959,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.692791,
            "p95_ms": 10.214565,
            "p99_ms": 12.536959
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
        "p50_ms": 113.96991700000001,
        "p95_ms": 124.700295,
        "p99_ms": 229.612599,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.96991700000001,
            "p95_ms": 124.700295,
            "p99_ms": 229.612599
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.793134033,
    "goodput_successful_per_second": 263.63423788879334,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.51529,
        "p95_ms": 9.703079,
        "p99_ms": 10.752288,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.51529,
            "p95_ms": 9.703079,
            "p99_ms": 10.752288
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
        "p50_ms": 116.234191,
        "p95_ms": 126.53969300000001,
        "p99_ms": 224.170912,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.234191,
            "p95_ms": 126.53969300000001,
            "p99_ms": 224.170912
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.622402672,
    "goodput_successful_per_second": 276.05986704064577,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.614209000000001,
        "p95_ms": 9.601963999999999,
        "p99_ms": 11.530639,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.614209000000001,
            "p95_ms": 9.601963999999999,
            "p99_ms": 11.530639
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
        "p50_ms": 111.009265,
        "p95_ms": 125.97961099999999,
        "p99_ms": 225.00412599999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.009265,
            "p95_ms": 125.97961099999999,
            "p99_ms": 225.00412599999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
    "wall_seconds": 3.604390072,
    "goodput_successful_per_second": 277.4394502327327,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.36987,
        "p95_ms": 10.017738,
        "p99_ms": 14.186651999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.36987,
            "p95_ms": 10.017738,
            "p99_ms": 14.186651999999999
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
        "p50_ms": 109.34132000000001,
        "p95_ms": 121.95460399999999,
        "p99_ms": 240.534268,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.34132000000001,
            "p95_ms": 121.95460399999999,
            "p99_ms": 240.534268
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27767,
      "largest_authority_bytes": 20388,
      "largest_ordinary_authority_bytes": 20340,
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
