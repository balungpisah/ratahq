# shared-json-original-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 221.423 → 265.027 (+19.69%) | 78.863 → 8.493 (-89.23%) | 45.281 → 57.256 (+26.45%) |
| mix/32 | 224.240 → 273.844 (+22.12%) | 291.183 → 9.456 (-96.75%) | 158.750 → 198.579 (+25.09%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2328962243279862,
    "p99_ratio": {
      "read": 0.0836421865292023,
      "write": 0.9835136008682749
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2161471683291762,
    "p99_ratio": {
      "read": 0.1231870497548105,
      "write": 1.410569183766909
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2035300555080402,
    "p99_ratio": {
      "read": 0.09379633856999113,
      "write": 1.1303357941226864
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2023259049705861,
    "p99_ratio": {
      "read": 0.12047861382583358,
      "write": 1.305232490088176
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2211582758192823,
    "p99_ratio": {
      "read": 0.09438327801994142,
      "write": 1.334023189145426
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.1733032211852794,
    "p99_ratio": {
      "read": 0.11358600669426606,
      "write": 1.3230260955514503
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2526716341558228,
    "p99_ratio": {
      "read": 0.07970053373755355,
      "write": 1.0030360869442958
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.1853872594667783,
    "p99_ratio": {
      "read": 0.1206977349964675,
      "write": 1.438567859924895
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
    "wall_seconds": 4.6564604,
    "goodput_successful_per_second": 214.75539660983694,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.970137,
        "p95_ms": 72.42298,
        "p99_ms": 97.804557,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.970137,
            "p95_ms": 72.42298,
            "p99_ms": 97.804557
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
        "p50_ms": 32.837756000000006,
        "p95_ms": 40.034199,
        "p99_ms": 64.171381,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.837756000000006,
            "p95_ms": 40.034199,
            "p99_ms": 64.171381
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.439121795,
    "goodput_successful_per_second": 225.26978221826417,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.775224,
        "p95_ms": 68.183454,
        "p99_ms": 73.321855,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.775224,
            "p95_ms": 68.183454,
            "p99_ms": 73.321855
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
        "p50_ms": 31.604100000000003,
        "p95_ms": 37.332073,
        "p99_ms": 40.246457,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.604100000000003,
            "p95_ms": 37.332073,
            "p99_ms": 40.246457
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.581908773,
    "goodput_successful_per_second": 218.24965304694422,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.10531,
        "p95_ms": 70.870438,
        "p99_ms": 82.780662,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.10531,
            "p95_ms": 70.870438,
            "p99_ms": 82.780662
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
        "p50_ms": 32.715024,
        "p95_ms": 37.274161,
        "p99_ms": 49.452831,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.715024,
            "p95_ms": 37.274161,
            "p99_ms": 49.452831
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.532251765,
    "goodput_successful_per_second": 220.64087607013155,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.547705,
        "p95_ms": 68.565158,
        "p99_ms": 77.152556,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.547705,
            "p95_ms": 68.565158,
            "p99_ms": 77.152556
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
        "p50_ms": 32.462239,
        "p95_ms": 37.697593000000005,
        "p99_ms": 43.315438,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.462239,
            "p95_ms": 37.697593000000005,
            "p99_ms": 43.315438
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.500336748,
    "goodput_successful_per_second": 222.20559393570076,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.058293,
        "p95_ms": 69.89775900000001,
        "p99_ms": 80.573616,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.058293,
            "p95_ms": 69.89775900000001,
            "p99_ms": 80.573616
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
        "p50_ms": 32.003412000000004,
        "p95_ms": 37.843899,
        "p99_ms": 47.246587999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.003412000000004,
            "p95_ms": 37.843899,
            "p99_ms": 47.246587999999996
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.379515614,
    "goodput_successful_per_second": 228.3357540279796,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 47.111568,
        "p95_ms": 68.79241599999999,
        "p99_ms": 72.534912,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 47.111568,
            "p95_ms": 68.79241599999999,
            "p99_ms": 72.534912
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
        "p50_ms": 31.205485000000003,
        "p95_ms": 36.186197,
        "p99_ms": 39.448946,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.205485000000003,
            "p95_ms": 36.186197,
            "p99_ms": 39.448946
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.894025305,
    "goodput_successful_per_second": 204.33077838366427,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.888388,
        "p95_ms": 86.79212899999999,
        "p99_ms": 111.535903,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.888388,
            "p95_ms": 86.79212899999999,
            "p99_ms": 111.535903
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
        "p50_ms": 33.209786,
        "p95_ms": 51.675833,
        "p99_ms": 63.727424000000006,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.209786,
            "p95_ms": 51.675833,
            "p99_ms": 63.727424000000006
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.490168241,
    "goodput_successful_per_second": 222.7088042868726,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.257115,
        "p95_ms": 68.337842,
        "p99_ms": 72.468717,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.257115,
            "p95_ms": 68.337842,
            "p99_ms": 72.468717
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
        "p50_ms": 32.07894,
        "p95_ms": 37.479938999999995,
        "p99_ms": 40.138867000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.07894,
            "p95_ms": 37.479938999999995,
            "p99_ms": 40.138867000000005
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.776846995,
    "goodput_successful_per_second": 264.77111763432714,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.436003,
        "p95_ms": 6.963363,
        "p99_ms": 8.180587,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.436003,
            "p95_ms": 6.963363,
            "p99_ms": 8.180587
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
        "p50_ms": 27.821751,
        "p95_ms": 50.238376,
        "p99_ms": 63.113426,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.821751,
            "p95_ms": 50.238376,
            "p99_ms": 63.113426
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.650151816,
    "goodput_successful_per_second": 273.9612077548722,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.517594,
        "p95_ms": 6.562308,
        "p99_ms": 9.032303,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.517594,
            "p95_ms": 6.562308,
            "p99_ms": 9.032303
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
        "p50_ms": 27.242042,
        "p95_ms": 44.643998999999994,
        "p99_ms": 56.770412,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.242042,
            "p95_ms": 44.643998999999994,
            "p99_ms": 56.770412
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.807058039,
    "goodput_successful_per_second": 262.6700170461993,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.323429999999999,
        "p95_ms": 6.429773,
        "p99_ms": 7.764523,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.323429999999999,
            "p95_ms": 6.429773,
            "p99_ms": 7.764523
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
        "p50_ms": 28.427101,
        "p95_ms": 49.042791,
        "p99_ms": 55.898305,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.427101,
            "p95_ms": 49.042791,
            "p99_ms": 55.898305
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.769570086,
    "goodput_successful_per_second": 265.2822409945239,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.509969,
        "p95_ms": 6.823816,
        "p99_ms": 9.295233,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.509969,
            "p95_ms": 6.823816,
            "p99_ms": 9.295233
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
        "p50_ms": 28.108535,
        "p95_ms": 47.851759,
        "p99_ms": 56.536717,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.108535,
            "p95_ms": 47.851759,
            "p99_ms": 56.536717
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.685301764,
    "goodput_successful_per_second": 271.3481999679199,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.398092999999999,
        "p95_ms": 6.443839,
        "p99_ms": 7.604802,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.398092999999999,
            "p95_ms": 6.443839,
            "p99_ms": 7.604802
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
        "p50_ms": 26.989154000000003,
        "p95_ms": 48.514146000000004,
        "p99_ms": 63.02804400000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.989154000000003,
            "p95_ms": 48.514146000000004,
            "p99_ms": 63.02804400000001
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.73263751,
    "goodput_successful_per_second": 267.9070757127981,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.4234160000000005,
        "p95_ms": 6.7071190000000005,
        "p99_ms": 8.238951,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.4234160000000005,
            "p95_ms": 6.7071190000000005,
            "p99_ms": 8.238951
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
        "p50_ms": 27.589738999999998,
        "p95_ms": 49.581429,
        "p99_ms": 52.191985,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.589738999999998,
            "p95_ms": 49.581429,
            "p99_ms": 52.191985
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.906870062,
    "goodput_successful_per_second": 255.959370066196,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.475509,
        "p95_ms": 6.705289,
        "p99_ms": 8.889471,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.475509,
            "p95_ms": 6.705289,
            "p99_ms": 8.889471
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
        "p50_ms": 28.195230000000002,
        "p95_ms": 50.478031,
        "p99_ms": 63.920906,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.195230000000002,
            "p95_ms": 50.478031,
            "p99_ms": 63.920906
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.78793361,
    "goodput_successful_per_second": 263.996179172739,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.6438369999999995,
        "p95_ms": 6.604581,
        "p99_ms": 8.74681,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.6438369999999995,
            "p95_ms": 6.604581,
            "p99_ms": 8.74681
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
        "p50_ms": 28.273587,
        "p95_ms": 46.176233999999994,
        "p99_ms": 57.742484,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.273587,
            "p95_ms": 46.176233999999994,
            "p99_ms": 57.742484
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "goodput_ratio": 1.2053366055001373,
    "p99_ratio": {
      "read": 0.03322195657653517,
      "write": 1.337605628087763
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1996979821479736,
    "p99_ratio": {
      "read": 0.04840519342566767,
      "write": 1.3264806292437845
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2530904056076098,
    "p99_ratio": {
      "read": 0.03212771101676216,
      "write": 1.0068121058472352
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.230991727886658,
    "p99_ratio": {
      "read": 0.028612988828972372,
      "write": 1.3222309948978002
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2126648324739306,
    "p99_ratio": {
      "read": 0.03526301073710444,
      "write": 1.2372968418337014
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2415363187760489,
    "p99_ratio": {
      "read": 0.029105663370755465,
      "write": 1.2047445262519973
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.1914162273948992,
    "p99_ratio": {
      "read": 0.032821043536924735,
      "write": 1.3394438729663967
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.2288749927124418,
    "p99_ratio": {
      "read": 0.029098907590264265,
      "write": 1.133909023667291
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
    "wall_seconds": 4.405052823,
    "goodput_successful_per_second": 227.01203372153068,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 193.71366500000002,
        "p95_ms": 270.432967,
        "p99_ms": 278.761035,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 193.71366500000002,
            "p95_ms": 270.432967,
            "p99_ms": 278.761035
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
        "p50_ms": 130.42308699999998,
        "p95_ms": 141.474242,
        "p99_ms": 148.409626,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.42308699999998,
            "p95_ms": 141.474242,
            "p99_ms": 148.409626
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.382670661,
    "goodput_successful_per_second": 228.17137707806424,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 183.19971099999998,
        "p95_ms": 275.289015,
        "p99_ms": 288.320137,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 183.19971099999998,
            "p95_ms": 275.289015,
            "p99_ms": 288.320137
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
        "p50_ms": 128.337248,
        "p95_ms": 143.60777299999998,
        "p99_ms": 154.214062,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 128.337248,
            "p95_ms": 143.60777299999998,
            "p99_ms": 154.214062
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.577948912,
    "goodput_successful_per_second": 218.438435907124,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 205.960572,
        "p95_ms": 283.247658,
        "p99_ms": 312.467452,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 205.960572,
            "p95_ms": 283.247658,
            "p99_ms": 312.467452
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
        "p50_ms": 133.118193,
        "p95_ms": 152.002218,
        "p99_ms": 197.29992900000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.118193,
            "p95_ms": 152.002218,
            "p99_ms": 197.29992900000002
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.468176539,
    "goodput_successful_per_second": 223.80494397918417,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 189.362426,
        "p95_ms": 270.23669099999995,
        "p99_ms": 286.357362,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 189.362426,
            "p95_ms": 270.23669099999995,
            "p99_ms": 286.357362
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
        "p50_ms": 131.680837,
        "p95_ms": 148.07021,
        "p99_ms": 153.292901,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 131.680837,
            "p95_ms": 148.07021,
            "p99_ms": 153.292901
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.487268165,
    "goodput_successful_per_second": 222.85273873307727,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 194.424903,
        "p95_ms": 284.48051200000003,
        "p99_ms": 294.88965299999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 194.424903,
            "p95_ms": 284.48051200000003,
            "p99_ms": 294.88965299999995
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
        "p50_ms": 130.853418,
        "p95_ms": 152.31662200000002,
        "p99_ms": 157.436263,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.853418,
            "p95_ms": 152.31662200000002,
            "p99_ms": 157.436263
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.469073419,
    "goodput_successful_per_second": 223.76002948364183,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 209.12826900000002,
        "p95_ms": 274.78006100000005,
        "p99_ms": 285.54673,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 209.12826900000002,
            "p95_ms": 274.78006100000005,
            "p99_ms": 285.54673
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
        "p50_ms": 129.987721,
        "p95_ms": 149.967717,
        "p99_ms": 160.06441099999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.987721,
            "p95_ms": 149.967717,
            "p99_ms": 160.06441099999998
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.349007037,
    "goodput_successful_per_second": 229.9375447067137,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 195.555129,
        "p95_ms": 272.82655500000004,
        "p99_ms": 294.046653,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 195.555129,
            "p95_ms": 272.82655500000004,
            "p99_ms": 294.046653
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
        "p50_ms": 126.978282,
        "p95_ms": 146.23415400000002,
        "p99_ms": 162.98380500000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.978282,
            "p95_ms": 146.23415400000002,
            "p99_ms": 162.98380500000002
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 4.450852773,
    "goodput_successful_per_second": 224.6760454684669,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 179.274756,
        "p95_ms": 277.01568399999996,
        "p99_ms": 305.894198,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 179.274756,
            "p95_ms": 277.01568399999996,
            "p99_ms": 305.894198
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
        "p50_ms": 130.37964699999998,
        "p95_ms": 143.945469,
        "p99_ms": 170.097118,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.37964699999998,
            "p95_ms": 143.945469,
            "p99_ms": 170.097118
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.654624611,
    "goodput_successful_per_second": 273.6259141335925,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.374765999999999,
        "p95_ms": 7.310327999999999,
        "p99_ms": 9.260987,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.374765999999999,
            "p95_ms": 7.310327999999999,
            "p99_ms": 9.260987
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
        "p50_ms": 113.188367,
        "p95_ms": 123.243465,
        "p99_ms": 198.513551,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.188367,
            "p95_ms": 123.243465,
            "p99_ms": 198.513551
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.65314498,
    "goodput_successful_per_second": 273.7367406644781,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.268921000000001,
        "p95_ms": 9.240719,
        "p99_ms": 13.956192,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.268921000000001,
            "p95_ms": 9.240719,
            "p99_ms": 13.956192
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
        "p50_ms": 112.50143,
        "p95_ms": 127.564876,
        "p99_ms": 204.561966,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.50143,
            "p95_ms": 127.564876,
            "p99_ms": 204.561966
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.65332692,
    "goodput_successful_per_second": 273.7231082511499,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.357556000000001,
        "p95_ms": 8.840262999999998,
        "p99_ms": 10.038864,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.357556000000001,
            "p95_ms": 8.840262999999998,
            "p99_ms": 10.038864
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
        "p50_ms": 112.93055100000001,
        "p95_ms": 123.332991,
        "p99_ms": 198.643957,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.93055100000001,
            "p95_ms": 123.332991,
            "p99_ms": 198.643957
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.629737258,
    "goodput_successful_per_second": 275.5020346985126,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.104374,
        "p95_ms": 7.087602,
        "p99_ms": 8.193539999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.104374,
            "p95_ms": 7.087602,
            "p99_ms": 8.193539999999999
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
        "p50_ms": 112.935901,
        "p95_ms": 120.402772,
        "p99_ms": 202.688625,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.935901,
            "p95_ms": 120.402772,
            "p99_ms": 202.688625
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.700336684,
    "goodput_successful_per_second": 270.2456790821038,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.214930000000001,
        "p95_ms": 8.852722,
        "p99_ms": 10.398697,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.214930000000001,
            "p95_ms": 8.852722,
            "p99_ms": 10.398697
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
        "p50_ms": 114.601327,
        "p95_ms": 124.442798,
        "p99_ms": 194.79539100000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.601327,
            "p95_ms": 124.442798,
            "p99_ms": 194.79539100000002
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.599631643,
    "goodput_successful_per_second": 277.80620329434083,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.17897,
        "p95_ms": 7.031638,
        "p99_ms": 8.311027000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.17897,
            "p95_ms": 7.031638,
            "p99_ms": 8.311027000000001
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
        "p50_ms": 110.62499000000001,
        "p95_ms": 128.905934,
        "p99_ms": 192.83672299999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.62499000000001,
            "p95_ms": 128.905934,
            "p99_ms": 192.83672299999998
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.650283534,
    "goodput_successful_per_second": 273.9513220509188,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.602333,
        "p95_ms": 8.808603999999999,
        "p99_ms": 9.650917999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.602333,
            "p95_ms": 8.808603999999999,
            "p99_ms": 9.650917999999999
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
        "p50_ms": 113.51056299999999,
        "p95_ms": 119.408865,
        "p99_ms": 218.307659,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.51056299999999,
            "p95_ms": 119.408865,
            "p99_ms": 218.307659
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
    "wall_seconds": 3.621892218,
    "goodput_successful_per_second": 276.0987737377225,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.385797999999999,
        "p95_ms": 7.858222,
        "p99_ms": 8.901187,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.385797999999999,
            "p95_ms": 7.858222,
            "p99_ms": 8.901187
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
        "p50_ms": 112.469837,
        "p95_ms": 120.410792,
        "p99_ms": 192.874657,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.469837,
            "p95_ms": 120.410792,
            "p99_ms": 192.874657
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20407,
      "largest_ordinary_authority_bytes": 20359,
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
