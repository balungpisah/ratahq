# writer-reuse-original-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 224.012 → 295.751 (+32.02%) | 75.335 → 7.866 (-89.56%) | 41.685 → 49.383 (+18.47%) |
| mix/32 | 225.644 → 308.704 (+36.81%) | 281.160 → 9.839 (-96.50%) | 163.917 → 176.728 (+7.82%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.360334219629613,
    "p99_ratio": {
      "read": 0.11524738981963296,
      "write": 1.1912542689304821
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2747300587296673,
    "p99_ratio": {
      "read": 0.11543372876211092,
      "write": 1.2721841744879772
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3547376694462812,
    "p99_ratio": {
      "read": 0.10036369142911625,
      "write": 1.0715584445629054
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2853095949309532,
    "p99_ratio": {
      "read": 0.10792319958810632,
      "write": 1.2874553193152847
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.4029652779500768,
    "p99_ratio": {
      "read": 0.08960310796550315,
      "write": 0.9168264907735154
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3156809422432072,
    "p99_ratio": {
      "read": 0.10926398190509963,
      "write": 0.9909755499449882
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.3415086353986547,
    "p99_ratio": {
      "read": 0.10124240326440251,
      "write": 1.4136015474762036
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.2833079178989593,
    "p99_ratio": {
      "read": 0.10721469326138533,
      "write": 1.092186155784414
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
    "wall_seconds": 4.587006486,
    "goodput_successful_per_second": 218.007103990827,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 48.836906,
        "p95_ms": 70.98196499999999,
        "p99_ms": 75.610771,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 48.836906,
            "p95_ms": 70.98196499999999,
            "p99_ms": 75.610771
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
        "p50_ms": 32.674363,
        "p95_ms": 38.918912999999996,
        "p99_ms": 42.695413,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.674363,
            "p95_ms": 38.918912999999996,
            "p99_ms": 42.695413
          },
          "non_success": {
            "count": 0,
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
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.400960025,
    "goodput_successful_per_second": 227.22315002168193,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 50.7148,
        "p95_ms": 68.378461,
        "p99_ms": 70.612126,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 50.7148,
            "p95_ms": 68.378461,
            "p99_ms": 70.612126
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
        "p50_ms": 31.305871999999997,
        "p95_ms": 36.649406,
        "p99_ms": 38.230485,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.305871999999997,
            "p95_ms": 36.649406,
            "p99_ms": 38.230485
          },
          "non_success": {
            "count": 0,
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
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.482994387,
    "goodput_successful_per_second": 223.06519118111046,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 49.74911,
        "p95_ms": 69.63548899999999,
        "p99_ms": 75.599252,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 49.74911,
            "p95_ms": 69.63548899999999,
            "p99_ms": 75.599252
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
        "p50_ms": 31.964731000000004,
        "p95_ms": 36.902077,
        "p99_ms": 40.675409,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.964731000000004,
            "p95_ms": 36.902077,
            "p99_ms": 40.675409
          },
          "non_success": {
            "count": 0,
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
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.357884057,
    "goodput_successful_per_second": 229.46916139122976,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 48.844370999999995,
        "p95_ms": 68.119596,
        "p99_ms": 71.536908,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 48.844370999999995,
            "p95_ms": 68.119596,
            "p99_ms": 71.536908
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
        "p50_ms": 31.110934,
        "p95_ms": 35.793416,
        "p99_ms": 39.496653,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.110934,
            "p95_ms": 35.793416,
            "p99_ms": 39.496653
          },
          "non_success": {
            "count": 0,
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
    "trial": 8,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.596287528,
    "goodput_successful_per_second": 217.56689369586366,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.731325000000005,
        "p95_ms": 70.141379,
        "p99_ms": 86.467369,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.731325000000005,
            "p95_ms": 70.141379,
            "p99_ms": 86.467369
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
        "p50_ms": 32.641207,
        "p95_ms": 38.860054,
        "p99_ms": 48.306751,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.641207,
            "p95_ms": 38.860054,
            "p99_ms": 48.306751
          },
          "non_success": {
            "count": 0,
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
    "trial": 11,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.430733632,
    "goodput_successful_per_second": 225.69625778848896,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 50.610305000000004,
        "p95_ms": 68.28100099999999,
        "p99_ms": 78.771365,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 50.610305000000004,
            "p95_ms": 68.28100099999999,
            "p99_ms": 78.771365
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
        "p50_ms": 31.331494000000003,
        "p95_ms": 36.936443,
        "p99_ms": 48.041487000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.331494000000003,
            "p95_ms": 36.936443,
            "p99_ms": 48.041487000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 12,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.575368514,
    "goodput_successful_per_second": 218.56162994087518,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.279707,
        "p95_ms": 70.034816,
        "p99_ms": 75.06990900000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.279707,
            "p95_ms": 70.034816,
            "p99_ms": 75.06990900000001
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
        "p50_ms": 32.838456,
        "p95_ms": 37.359604999999995,
        "p99_ms": 40.179487,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.838456,
            "p95_ms": 37.359604999999995,
            "p99_ms": 40.179487
          },
          "non_success": {
            "count": 0,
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
    "trial": 15,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.445249129,
    "goodput_successful_per_second": 224.95927021866586,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.137194,
        "p95_ms": 67.792196,
        "p99_ms": 74.467116,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.137194,
            "p95_ms": 67.792196,
            "p99_ms": 74.467116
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
        "p50_ms": 31.478669,
        "p95_ms": 37.483101,
        "p99_ms": 45.899213,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.478669,
            "p95_ms": 37.483101,
            "p99_ms": 45.899213
          },
          "non_success": {
            "count": 0,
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
    "trial": 1,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.371970226,
    "goodput_successful_per_second": 296.56252368107357,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.545264,
        "p95_ms": 6.860145,
        "p99_ms": 8.713944,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.545264,
            "p95_ms": 6.860145,
            "p99_ms": 8.713944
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
        "p50_ms": 25.062089999999998,
        "p95_ms": 43.879136,
        "p99_ms": 50.861093000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.062089999999998,
            "p95_ms": 43.879136,
            "p99_ms": 50.861093000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.452464304,
    "goodput_successful_per_second": 289.6481793718786,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.855804,
        "p95_ms": 7.088569000000001,
        "p99_ms": 8.151021,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.855804,
            "p95_ms": 7.088569000000001,
            "p99_ms": 8.151021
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
        "p50_ms": 25.344188,
        "p95_ms": 39.669128,
        "p99_ms": 48.636218,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.344188,
            "p95_ms": 39.669128,
            "p99_ms": 48.636218
          },
          "non_success": {
            "count": 0,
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
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.309123595,
    "goodput_successful_per_second": 302.19481723528673,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.429716,
        "p95_ms": 6.2590129999999995,
        "p99_ms": 7.58742,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.429716,
            "p95_ms": 6.2590129999999995,
            "p99_ms": 7.58742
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
        "p50_ms": 25.117873,
        "p95_ms": 36.114049,
        "p99_ms": 43.586078,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.117873,
            "p95_ms": 36.114049,
            "p99_ms": 43.586078
          },
          "non_success": {
            "count": 0,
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
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.39053258,
    "goodput_successful_per_second": 294.93891487690706,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.591213000000001,
        "p95_ms": 7.053251,
        "p99_ms": 7.720492,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.591213000000001,
            "p95_ms": 7.053251,
            "p99_ms": 7.720492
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
        "p50_ms": 25.208811,
        "p95_ms": 40.326278,
        "p99_ms": 50.850176,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.208811,
            "p95_ms": 40.326278,
            "p99_ms": 50.850176
          },
          "non_success": {
            "count": 0,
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
    "trial": 9,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.276123508,
    "goodput_successful_per_second": 305.23879748675216,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.686732,
        "p95_ms": 6.649075,
        "p99_ms": 7.747745,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.686732,
            "p95_ms": 6.649075,
            "p99_ms": 7.747745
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
        "p50_ms": 24.885907,
        "p95_ms": 33.68031,
        "p99_ms": 44.288909000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.885907,
            "p95_ms": 33.68031,
            "p99_ms": 44.288909000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 10,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.367635336,
    "goodput_successful_per_second": 296.94426510792493,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.789761,
        "p95_ms": 7.1208290000000005,
        "p99_ms": 8.606872999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.789761,
            "p95_ms": 7.1208290000000005,
            "p99_ms": 8.606872999999998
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
        "p50_ms": 24.929037,
        "p95_ms": 39.942471,
        "p99_ms": 47.607939,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 24.929037,
            "p95_ms": 39.942471,
            "p99_ms": 47.607939
          },
          "non_success": {
            "count": 0,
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
    "trial": 13,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.410614284,
    "goodput_successful_per_second": 293.20231393248923,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.751135,
        "p95_ms": 6.604153,
        "p99_ms": 7.600258,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.751135,
            "p95_ms": 6.604153,
            "p99_ms": 7.600258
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
        "p50_ms": 25.522514,
        "p95_ms": 39.719749,
        "p99_ms": 56.797785000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.522514,
            "p95_ms": 39.719749,
            "p99_ms": 56.797785000000005
          },
          "non_success": {
            "count": 0,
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
    "trial": 14,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.46389909,
    "goodput_successful_per_second": 288.69201267638545,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.6768540000000005,
        "p95_ms": 7.37982,
        "p99_ms": 7.983969,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.6768540000000005,
            "p95_ms": 7.37982,
            "p99_ms": 7.983969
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
        "p50_ms": 25.494781,
        "p95_ms": 42.305145,
        "p99_ms": 50.130485,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.494781,
            "p95_ms": 42.305145,
            "p99_ms": 50.130485
          },
          "non_success": {
            "count": 0,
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

## mix/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.3767159957509332,
    "p99_ratio": {
      "read": 0.035138941771508746,
      "write": 1.0159384930485331
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2665056382862196,
    "p99_ratio": {
      "read": 0.03822880578552159,
      "write": 0.9174476328682223
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2561889212629402,
    "p99_ratio": {
      "read": 0.03358815711022047,
      "write": 1.1638392778771005
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.370848326993725,
    "p99_ratio": {
      "read": 0.03568742146155917,
      "write": 1.0533564994436106
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.3379018371739635,
    "p99_ratio": {
      "read": 0.035480368141897534,
      "write": 1.1375936714858268
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3884524349316085,
    "p99_ratio": {
      "read": 0.03462023643640253,
      "write": 1.1204845995989334
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.3089400492205865,
    "p99_ratio": {
      "read": 0.03751075152990137,
      "write": 1.2513005888923077
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.3827496166328455,
    "p99_ratio": {
      "read": 0.033480924953884494,
      "write": 0.966460123999374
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
    "wall_seconds": 4.454277655,
    "goodput_successful_per_second": 224.50329266687797,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 203.509221,
        "p95_ms": 268.932951,
        "p99_ms": 303.37629599999997,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 203.509221,
            "p95_ms": 268.932951,
            "p99_ms": 303.37629599999997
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
        "p50_ms": 129.777332,
        "p95_ms": 149.295784,
        "p99_ms": 176.017958,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.777332,
            "p95_ms": 149.295784,
            "p99_ms": 176.017958
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 4.561102097,
    "goodput_successful_per_second": 219.24525667990108,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 213.751989,
        "p95_ms": 286.74877999999995,
        "p99_ms": 299.289731,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 213.751989,
            "p95_ms": 286.74877999999995,
            "p99_ms": 299.289731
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
        "p50_ms": 131.208045,
        "p95_ms": 161.211097,
        "p99_ms": 193.841722,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 131.208045,
            "p95_ms": 161.211097,
            "p99_ms": 193.841722
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 4.324039546,
    "goodput_successful_per_second": 231.26522996882878,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 176.302535,
        "p95_ms": 265.767241,
        "p99_ms": 287.616018,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 176.302535,
            "p95_ms": 265.767241,
            "p99_ms": 287.616018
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
        "p50_ms": 125.609666,
        "p95_ms": 140.332705,
        "p99_ms": 150.894647,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 125.609666,
            "p95_ms": 140.332705,
            "p99_ms": 150.894647
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 4.40946771,
    "goodput_successful_per_second": 226.78474268723014,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 219.765385,
        "p95_ms": 267.389792,
        "p99_ms": 280.685003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 219.765385,
            "p95_ms": 267.389792,
            "p99_ms": 280.685003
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
        "p50_ms": 128.262774,
        "p95_ms": 144.00966200000002,
        "p99_ms": 161.18660500000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 128.262774,
            "p95_ms": 144.00966200000002,
            "p99_ms": 161.18660500000001
          },
          "non_success": {
            "count": 0,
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
    "trial": 24,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.320472799,
    "goodput_successful_per_second": 231.45614994531527,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 201.14290200000002,
        "p95_ms": 265.45171899999997,
        "p99_ms": 268.062833,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 201.14290200000002,
            "p95_ms": 265.45171899999997,
            "p99_ms": 268.062833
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
        "p50_ms": 126.60487,
        "p95_ms": 144.924685,
        "p99_ms": 151.689571,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.60487,
            "p95_ms": 144.924685,
            "p99_ms": 151.689571
          },
          "non_success": {
            "count": 0,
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
    "trial": 27,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.483554878,
    "goodput_successful_per_second": 223.03730571177366,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 198.204999,
        "p95_ms": 269.675458,
        "p99_ms": 274.501216,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 198.204999,
            "p95_ms": 269.675458,
            "p99_ms": 274.501216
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
        "p50_ms": 131.488801,
        "p95_ms": 144.589374,
        "p99_ms": 166.64809499999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 131.488801,
            "p95_ms": 144.589374,
            "p99_ms": 166.64809499999998
          },
          "non_success": {
            "count": 0,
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
    "trial": 28,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.278210803,
    "goodput_successful_per_second": 233.74257278270912,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 196.138137,
        "p95_ms": 259.917094,
        "p99_ms": 269.77556000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 196.138137,
            "p95_ms": 259.917094,
            "p99_ms": 269.77556000000004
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
        "p50_ms": 124.444312,
        "p95_ms": 139.74512000000001,
        "p99_ms": 152.299663,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 124.444312,
            "p95_ms": 139.74512000000001,
            "p99_ms": 152.299663
          },
          "non_success": {
            "count": 0,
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
    "trial": 31,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.484620645,
    "goodput_successful_per_second": 222.9843010500613,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 216.120642,
        "p95_ms": 270.134535,
        "p99_ms": 281.63523000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 216.120642,
            "p95_ms": 270.134535,
            "p99_ms": 281.63523000000004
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
        "p50_ms": 130.706683,
        "p95_ms": 144.94504999999998,
        "p99_ms": 169.166338,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.706683,
            "p95_ms": 144.94504999999998,
            "p99_ms": 169.166338
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 3.235436843,
    "goodput_successful_per_second": 309.0772741132441,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.57004,
        "p95_ms": 8.574071,
        "p99_ms": 10.660322,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.57004,
            "p95_ms": 8.574071,
            "p99_ms": 10.660322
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
        "p50_ms": 99.944265,
        "p95_ms": 105.29184099999999,
        "p99_ms": 178.823419,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.944265,
            "p95_ms": 105.29184099999999,
            "p99_ms": 178.823419
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 3.601327905,
    "goodput_successful_per_second": 277.67535375260417,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.5194399999999995,
        "p95_ms": 9.226698,
        "p99_ms": 11.441489,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.5194399999999995,
            "p95_ms": 9.226698,
            "p99_ms": 11.441489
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
        "p50_ms": 109.636714,
        "p95_ms": 147.987858,
        "p99_ms": 177.839629,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.636714,
            "p95_ms": 147.987858,
            "p99_ms": 177.839629
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 3.442188888,
    "goodput_successful_per_second": 290.51281976016884,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.2095270000000005,
        "p95_ms": 8.683472,
        "p99_ms": 9.660492,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.2095270000000005,
            "p95_ms": 8.683472,
            "p99_ms": 9.660492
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
        "p50_ms": 104.123247,
        "p95_ms": 152.450156,
        "p99_ms": 175.61711699999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 104.123247,
            "p95_ms": 152.450156,
            "p99_ms": 175.61711699999998
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 3.216597798,
    "goodput_successful_per_second": 310.88748510049186,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.52025,
        "p95_ms": 8.738289,
        "p99_ms": 10.016924,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.52025,
            "p95_ms": 8.738289,
            "p99_ms": 10.016924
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
        "p50_ms": 99.564278,
        "p95_ms": 110.924634,
        "p99_ms": 169.786958,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.564278,
            "p95_ms": 110.924634,
            "p99_ms": 169.786958
          },
          "non_success": {
            "count": 0,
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
    "trial": 25,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.229289832,
    "goodput_successful_per_second": 309.6656082370497,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.533519,
        "p95_ms": 8.272056,
        "p99_ms": 9.510968,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.533519,
            "p95_ms": 8.272056,
            "p99_ms": 9.510968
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
        "p50_ms": 100.32432,
        "p95_ms": 108.40269099999999,
        "p99_ms": 172.561096,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 100.32432,
            "p95_ms": 108.40269099999999,
            "p99_ms": 172.561096
          },
          "non_success": {
            "count": 0,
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
    "trial": 26,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.22917427,
    "goodput_successful_per_second": 309.6766901960977,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.582628,
        "p95_ms": 8.551118,
        "p99_ms": 9.503297000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.582628,
            "p95_ms": 8.551118,
            "p99_ms": 9.503297000000002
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
        "p50_ms": 99.717474,
        "p95_ms": 110.07170500000001,
        "p99_ms": 186.72662400000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 99.717474,
            "p95_ms": 110.07170500000001,
            "p99_ms": 186.72662400000002
          },
          "non_success": {
            "count": 0,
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
    "trial": 29,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.268454354,
    "goodput_successful_per_second": 305.9550147231458,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.675191,
        "p95_ms": 8.787853,
        "p99_ms": 10.119484,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.675191,
            "p95_ms": 8.787853,
            "p99_ms": 10.119484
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
        "p50_ms": 100.921358,
        "p95_ms": 108.493997,
        "p99_ms": 190.57265800000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 100.921358,
            "p95_ms": 108.493997,
            "p99_ms": 190.57265800000002
          },
          "non_success": {
            "count": 0,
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
    "trial": 30,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.243262982,
    "goodput_successful_per_second": 308.33145679211526,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.742136,
        "p95_ms": 8.31978,
        "p99_ms": 9.429408,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.742136,
            "p95_ms": 8.31978,
            "p99_ms": 9.429408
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
        "p50_ms": 100.915404,
        "p95_ms": 108.56437700000001,
        "p99_ms": 163.49252,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 100.915404,
            "p95_ms": 108.56437700000001,
            "p99_ms": 163.49252
          },
          "non_success": {
            "count": 0,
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
