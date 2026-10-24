# read-cpu-original-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 217.082 → 259.693 (+19.63%) | 80.944 → 8.836 (-89.08%) | 45.793 → 59.492 (+29.92%) |
| mix/32 | 221.338 → 275.458 (+24.45%) | 290.485 → 9.858 (-96.61%) | 157.510 → 201.878 (+28.17%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1887424519510816,
    "p99_ratio": {
      "read": 0.11564351860471025,
      "write": 1.5670648832521252
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.234294909715878,
    "p99_ratio": {
      "read": 0.09099923418307199,
      "write": 1.2854800414397158
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2078770168377921,
    "p99_ratio": {
      "read": 0.1110170154745647,
      "write": 1.381250007247565
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1824873129663702,
    "p99_ratio": {
      "read": 0.11048520560198953,
      "write": 1.4059244891959828
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.1823867553710083,
    "p99_ratio": {
      "read": 0.1312783927953261,
      "write": 1.1617764591426545
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2778483916153331,
    "p99_ratio": {
      "read": 0.10633258539288583,
      "write": 1.013108124793028
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2123659110616383,
    "p99_ratio": {
      "read": 0.10848406513178162,
      "write": 1.2931974060672564
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.1784176729916516,
    "p99_ratio": {
      "read": 0.10108641234040414,
      "write": 1.2610952945963791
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
    "wall_seconds": 4.588743109,
    "goodput_successful_per_second": 217.92459857660774,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.566473,
        "p95_ms": 70.681774,
        "p99_ms": 75.68182900000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.566473,
            "p95_ms": 70.681774,
            "p99_ms": 75.68182900000001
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
        "p50_ms": 32.757988000000005,
        "p95_ms": 38.146004999999995,
        "p99_ms": 40.248784,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.757988000000005,
            "p95_ms": 38.146004999999995,
            "p99_ms": 40.248784
          },
          "non_success": {
            "count": 0,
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
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.773963023,
    "goodput_successful_per_second": 209.4695738492736,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 48.777449,
        "p95_ms": 76.656428,
        "p99_ms": 84.922385,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 48.777449,
            "p95_ms": 76.656428,
            "p99_ms": 84.922385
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
        "p50_ms": 34.194791,
        "p95_ms": 41.702352,
        "p99_ms": 47.509013,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 34.194791,
            "p95_ms": 41.702352,
            "p99_ms": 47.509013
          },
          "non_success": {
            "count": 0,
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
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.63980615,
    "goodput_successful_per_second": 215.5262456385166,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 55.360646,
        "p95_ms": 70.884551,
        "p99_ms": 75.504741,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 55.360646,
            "p95_ms": 70.884551,
            "p99_ms": 75.504741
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
        "p50_ms": 33.106508,
        "p95_ms": 38.01247600000001,
        "p99_ms": 40.530853,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.106508,
            "p95_ms": 38.01247600000001,
            "p99_ms": 40.530853
          },
          "non_success": {
            "count": 0,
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
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.624508328,
    "goodput_successful_per_second": 216.239204056635,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 54.734863000000004,
        "p95_ms": 71.50464,
        "p99_ms": 80.737959,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 54.734863000000004,
            "p95_ms": 71.50464,
            "p99_ms": 80.737959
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
        "p50_ms": 33.335332,
        "p95_ms": 38.957664,
        "p99_ms": 45.569532,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.335332,
            "p95_ms": 38.957664,
            "p99_ms": 45.569532
          },
          "non_success": {
            "count": 0,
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
    "trial": 8,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.579222062,
    "goodput_successful_per_second": 218.377703998754,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.547602999999995,
        "p95_ms": 70.303403,
        "p99_ms": 81.14998800000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.547602999999995,
            "p95_ms": 70.303403,
            "p99_ms": 81.14998800000001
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
        "p50_ms": 32.837259,
        "p95_ms": 37.989199,
        "p99_ms": 51.505108,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.837259,
            "p95_ms": 37.989199,
            "p99_ms": 51.505108
          },
          "non_success": {
            "count": 0,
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
    "trial": 11,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.870485412,
    "goodput_successful_per_second": 205.3183441502935,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 56.647343,
        "p95_ms": 75.22592,
        "p99_ms": 92.038522,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 56.647343,
            "p95_ms": 75.22592,
            "p99_ms": 92.038522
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
        "p50_ms": 34.169965,
        "p95_ms": 41.427986,
        "p99_ms": 54.216298,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 34.169965,
            "p95_ms": 41.427986,
            "p99_ms": 54.216298
          },
          "non_success": {
            "count": 0,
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
    "trial": 12,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.588325713,
    "goodput_successful_per_second": 217.94442298782812,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.219646000000004,
        "p95_ms": 73.170451,
        "p99_ms": 83.376623,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.219646000000004,
            "p95_ms": 73.170451,
            "p99_ms": 83.376623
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
        "p50_ms": 32.538630999999995,
        "p95_ms": 39.134403999999996,
        "p99_ms": 45.736421,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.538630999999995,
            "p95_ms": 39.134403999999996,
            "p99_ms": 45.736421
          },
          "non_success": {
            "count": 0,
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
    "trial": 15,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.489595262,
    "goodput_successful_per_second": 222.7372272204612,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.551755,
        "p95_ms": 69.10998000000001,
        "p99_ms": 74.513605,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.551755,
            "p95_ms": 69.10998000000001,
            "p99_ms": 74.513605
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
        "p50_ms": 31.650866999999998,
        "p95_ms": 36.77404,
        "p99_ms": 45.849053,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.650866999999998,
            "p95_ms": 36.77404,
            "p99_ms": 45.849053
          },
          "non_success": {
            "count": 0,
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
    "trial": 1,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.860165927,
    "goodput_successful_per_second": 259.05622165241186,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.796019,
        "p95_ms": 7.721497,
        "p99_ms": 8.752113000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.796019,
            "p95_ms": 7.721497,
            "p99_ms": 8.752113000000001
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
        "p50_ms": 28.6627,
        "p95_ms": 47.333895,
        "p99_ms": 63.072456,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.6627,
            "p95_ms": 47.333895,
            "p99_ms": 63.072456
          },
          "non_success": {
            "count": 0,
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
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.867765301,
    "goodput_successful_per_second": 258.5472287425126,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.578461,
        "p95_ms": 6.5059890000000005,
        "p99_ms": 7.7278720000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.578461,
            "p95_ms": 6.5059890000000005,
            "p99_ms": 7.7278720000000005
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
        "p50_ms": 28.73411,
        "p95_ms": 48.780046,
        "p99_ms": 61.071888,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.73411,
            "p95_ms": 48.780046,
            "p99_ms": 61.071888
          },
          "non_success": {
            "count": 0,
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
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.841290202,
    "goodput_successful_per_second": 260.32919863210066,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.741628,
        "p95_ms": 6.470614,
        "p99_ms": 8.382311,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.741628,
            "p95_ms": 6.470614,
            "p99_ms": 8.382311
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
        "p50_ms": 28.425642,
        "p95_ms": 49.48312,
        "p99_ms": 55.983241,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.425642,
            "p95_ms": 49.48312,
            "p99_ms": 55.983241
          },
          "non_success": {
            "count": 0,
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
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.910831243,
    "goodput_successful_per_second": 255.70011536291696,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.789034999999999,
        "p95_ms": 7.6742490000000005,
        "p99_ms": 8.920350000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.789034999999999,
            "p95_ms": 7.6742490000000005,
            "p99_ms": 8.920350000000001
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
        "p50_ms": 28.891523,
        "p95_ms": 49.263063,
        "p99_ms": 64.06732099999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.891523,
            "p95_ms": 49.263063,
            "p99_ms": 64.06732099999999
          },
          "non_success": {
            "count": 0,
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
    "trial": 9,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.872863123,
    "goodput_successful_per_second": 258.2069048764572,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.826191,
        "p95_ms": 8.063191000000002,
        "p99_ms": 10.65324,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.826191,
            "p95_ms": 8.063191000000002,
            "p99_ms": 10.65324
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
        "p50_ms": 28.588819,
        "p95_ms": 53.051362999999995,
        "p99_ms": 59.837422000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.588819,
            "p95_ms": 53.051362999999995,
            "p99_ms": 59.837422000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 10,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.811473602,
    "goodput_successful_per_second": 262.365715841576,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.994317,
        "p95_ms": 8.053061,
        "p99_ms": 9.786694,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.994317,
            "p95_ms": 8.053061,
            "p99_ms": 9.786694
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
        "p50_ms": 28.514747,
        "p95_ms": 46.953807,
        "p99_ms": 54.926972,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.514747,
            "p95_ms": 46.953807,
            "p99_ms": 54.926972
          },
          "non_success": {
            "count": 0,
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
    "trial": 13,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.78460469,
    "goodput_successful_per_second": 264.2283889364413,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.9256969999999995,
        "p95_ms": 7.088658000000001,
        "p99_ms": 9.045035,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.9256969999999995,
            "p95_ms": 7.088658000000001,
            "p99_ms": 9.045035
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
        "p50_ms": 28.28828,
        "p95_ms": 45.139282,
        "p99_ms": 59.146221,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.28828,
            "p95_ms": 45.139282,
            "p99_ms": 59.146221
          },
          "non_success": {
            "count": 0,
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
    "trial": 14,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.809850586,
    "goodput_successful_per_second": 262.47748498974863,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.94015,
        "p95_ms": 6.527997,
        "p99_ms": 7.532312999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.94015,
            "p95_ms": 6.527997,
            "p99_ms": 7.532312999999999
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
        "p50_ms": 28.48457,
        "p95_ms": 43.492376,
        "p99_ms": 57.820024999999994,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.48457,
            "p95_ms": 43.492376,
            "p99_ms": 57.820024999999994
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.2521044089726334,
    "p99_ratio": {
      "read": 0.05388449150514444,
      "write": 1.349788858536924
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2306427177282087,
    "p99_ratio": {
      "read": 0.03597207334943866,
      "write": 1.301208573221575
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2346825981189806,
    "p99_ratio": {
      "read": 0.03144536556103432,
      "write": 1.2057266681259875
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2284139062744128,
    "p99_ratio": {
      "read": 0.03450377282944796,
      "write": 1.3030736826211857
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.276240241506024,
    "p99_ratio": {
      "read": 0.03432221627258666,
      "write": 1.1882192312729223
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3008374213133642,
    "p99_ratio": {
      "read": 0.03647356032687536,
      "write": 1.322039672387505
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2226720324169063,
    "p99_ratio": {
      "read": 0.03248418362050505,
      "write": 1.0923486871149224
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.206896506924978,
    "p99_ratio": {
      "read": 0.028830788947202108,
      "write": 1.094410734789085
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
    "wall_seconds": 4.550316723,
    "goodput_successful_per_second": 219.7649220647448,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 208.479051,
        "p95_ms": 278.62739,
        "p99_ms": 291.576529,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 208.479051,
            "p95_ms": 278.62739,
            "p99_ms": 291.576529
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
        "p50_ms": 133.52764,
        "p95_ms": 150.006574,
        "p99_ms": 156.945725,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.52764,
            "p95_ms": 150.006574,
            "p99_ms": 156.945725
          },
          "non_success": {
            "count": 0,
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
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.588023102,
    "goodput_successful_per_second": 217.95879788924393,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 197.866151,
        "p95_ms": 284.205206,
        "p99_ms": 289.393244,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 197.866151,
            "p95_ms": 284.205206,
            "p99_ms": 289.393244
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
        "p50_ms": 134.068091,
        "p95_ms": 149.999644,
        "p99_ms": 154.212088,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 134.068091,
            "p95_ms": 149.999644,
            "p99_ms": 154.212088
          },
          "non_success": {
            "count": 0,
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
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.477585033,
    "goodput_successful_per_second": 223.33467541765384,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 204.464967,
        "p95_ms": 279.23194,
        "p99_ms": 284.162001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 204.464967,
            "p95_ms": 279.23194,
            "p99_ms": 284.162001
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
        "p50_ms": 132.07354099999998,
        "p95_ms": 148.627005,
        "p99_ms": 158.073522,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.07354099999998,
            "p95_ms": 148.627005,
            "p99_ms": 158.073522
          },
          "non_success": {
            "count": 0,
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
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.416974836,
    "goodput_successful_per_second": 226.3992975123212,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 191.602637,
        "p95_ms": 271.466045,
        "p99_ms": 276.601027,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 191.602637,
            "p95_ms": 271.466045,
            "p99_ms": 276.601027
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
        "p50_ms": 129.63146,
        "p95_ms": 144.195379,
        "p99_ms": 149.99931899999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.63146,
            "p95_ms": 144.195379,
            "p99_ms": 149.99931899999999
          },
          "non_success": {
            "count": 0,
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
    "trial": 24,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.536120074,
    "goodput_successful_per_second": 220.45271811294649,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 184.13168,
        "p95_ms": 279.174875,
        "p99_ms": 295.53444099999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 184.13168,
            "p95_ms": 279.174875,
            "p99_ms": 295.53444099999996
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
        "p50_ms": 133.18854399999998,
        "p95_ms": 147.515763,
        "p99_ms": 170.922768,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.18854399999998,
            "p95_ms": 147.515763,
            "p99_ms": 170.922768
          },
          "non_success": {
            "count": 0,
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
    "trial": 27,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.57134418,
    "goodput_successful_per_second": 218.754038336269,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 212.338829,
        "p95_ms": 278.379836,
        "p99_ms": 284.81902799999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 212.338829,
            "p95_ms": 278.379836,
            "p99_ms": 284.81902799999995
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
        "p50_ms": 134.842719,
        "p95_ms": 149.396682,
        "p99_ms": 153.88753699999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 134.842719,
            "p95_ms": 149.396682,
            "p99_ms": 153.88753699999998
          },
          "non_success": {
            "count": 0,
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
    "trial": 28,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.499994644,
    "goodput_successful_per_second": 222.2224867163642,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 195.869612,
        "p95_ms": 286.878978,
        "p99_ms": 294.69196800000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 195.869612,
            "p95_ms": 286.878978,
            "p99_ms": 294.69196800000003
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
        "p50_ms": 130.458648,
        "p95_ms": 156.435708,
        "p99_ms": 166.904441,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.458648,
            "p95_ms": 156.435708,
            "p99_ms": 166.904441
          },
          "non_success": {
            "count": 0,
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
    "trial": 31,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.424688923,
    "goodput_successful_per_second": 226.00458866201745,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 205.530303,
        "p95_ms": 274.559577,
        "p99_ms": 331.988591,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 205.530303,
            "p95_ms": 274.559577,
            "p99_ms": 331.988591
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
        "p50_ms": 127.13719100000002,
        "p95_ms": 146.501506,
        "p99_ms": 188.693712,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 127.13719100000002,
            "p95_ms": 146.501506,
            "p99_ms": 188.693712
          },
          "non_success": {
            "count": 0,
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
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.634135213,
    "goodput_successful_per_second": 275.1686278547941,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.663715,
        "p95_ms": 13.000459000000001,
        "p99_ms": 15.711453,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.663715,
            "p95_ms": 13.000459000000001,
            "p99_ms": 15.711453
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
        "p50_ms": 110.72312099999999,
        "p95_ms": 136.243512,
        "p99_ms": 211.843591,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.72312099999999,
            "p95_ms": 136.243512,
            "p99_ms": 211.843591
          },
          "non_success": {
            "count": 0,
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
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.728151994,
    "goodput_successful_per_second": 268.2294073871925,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.512665,
        "p95_ms": 8.298511999999999,
        "p99_ms": 10.410074999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.512665,
            "p95_ms": 8.298511999999999,
            "p99_ms": 10.410074999999999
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
        "p50_ms": 116.099436,
        "p95_ms": 121.48392199999999,
        "p99_ms": 200.66209099999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.099436,
            "p95_ms": 121.48392199999999,
            "p99_ms": 200.66209099999998
          },
          "non_success": {
            "count": 0,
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
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.626506958,
    "goodput_successful_per_second": 275.74743729472806,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.851193,
        "p95_ms": 8.400889999999999,
        "p99_ms": 8.935578,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.851193,
            "p95_ms": 8.400889999999999,
            "p99_ms": 8.935578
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
        "p50_ms": 112.077501,
        "p95_ms": 131.809964,
        "p99_ms": 190.593461,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.077501,
            "p95_ms": 131.809964,
            "p99_ms": 190.593461
          },
          "non_success": {
            "count": 0,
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
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.595673098,
    "goodput_successful_per_second": 278.11204543489345,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.745123,
        "p95_ms": 8.387819,
        "p99_ms": 9.543779,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.745123,
            "p95_ms": 8.387819,
            "p99_ms": 9.543779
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
        "p50_ms": 111.619279,
        "p95_ms": 119.271458,
        "p99_ms": 195.460165,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.619279,
            "p95_ms": 119.271458,
            "p99_ms": 195.460165
          },
          "non_success": {
            "count": 0,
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
    "trial": 25,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.554283846,
    "goodput_successful_per_second": 281.35063020512627,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.1074090000000005,
        "p95_ms": 8.801143000000001,
        "p99_ms": 10.143397,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.1074090000000005,
            "p95_ms": 8.801143000000001,
            "p99_ms": 10.143397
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
        "p50_ms": 110.39889799999999,
        "p95_ms": 118.493021,
        "p99_ms": 203.09372000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.39889799999999,
            "p95_ms": 118.493021,
            "p99_ms": 203.09372000000002
          },
          "non_success": {
            "count": 0,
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
    "trial": 26,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.514154886,
    "goodput_successful_per_second": 284.563439131237,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.258933000000001,
        "p95_ms": 7.248305,
        "p99_ms": 10.388364000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.258933000000001,
            "p95_ms": 7.248305,
            "p99_ms": 10.388364000000001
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
        "p50_ms": 107.937448,
        "p95_ms": 120.550747,
        "p99_ms": 203.44542900000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.937448,
            "p95_ms": 120.550747,
            "p99_ms": 203.44542900000002
          },
          "non_success": {
            "count": 0,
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
    "trial": 29,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.680459293,
    "goodput_successful_per_second": 271.705219482236,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.656615,
        "p95_ms": 8.185931,
        "p99_ms": 9.572828,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.656615,
            "p95_ms": 8.185931,
            "p99_ms": 9.572828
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
        "p50_ms": 114.493815,
        "p95_ms": 128.157104,
        "p99_ms": 182.317847,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.493815,
            "p95_ms": 128.157104,
            "p99_ms": 182.317847
          },
          "non_success": {
            "count": 0,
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
    "trial": 30,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.666170958,
    "goodput_successful_per_second": 272.7641486052053,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.069425,
        "p95_ms": 8.864886,
        "p99_ms": 9.571493,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.069425,
            "p95_ms": 8.864886,
            "p99_ms": 9.571493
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
        "p50_ms": 113.31287800000001,
        "p95_ms": 123.994569,
        "p99_ms": 206.508424,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.31287800000001,
            "p95_ms": 123.994569,
            "p99_ms": 206.508424
          },
          "non_success": {
            "count": 0,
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
