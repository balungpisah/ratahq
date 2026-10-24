# atomic-batch-original-comparison

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 220.043 → 283.451 (+28.82%) | 80.084 → 9.278 (-88.41%) | 47.753 → 53.593 (+12.23%) |
| mix/32 | 220.792 → 293.240 (+32.81%) | 297.778 → 10.297 (-96.54%) | 166.202 → 185.392 (+11.55%) |

## mix/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.3096474842695165,
    "p99_ratio": {
      "read": 0.10780625994007084,
      "write": 1.0663063266516466
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2848087626967208,
    "p99_ratio": {
      "read": 0.11632851082513275,
      "write": 0.9616495287438601
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3037688974792194,
    "p99_ratio": {
      "read": 0.11535872288863924,
      "write": 1.2229613228412035
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2252139860707856,
    "p99_ratio": {
      "read": 0.11241337437676976,
      "write": 1.3371082370005283
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0123825392542622,
    "p99_ratio": {
      "read": 0.30458419689164684,
      "write": 2.1666437405799868
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3684955024470684,
    "p99_ratio": {
      "read": 0.1040650584203974,
      "write": 0.9266902595077132
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.322285278536933,
    "p99_ratio": {
      "read": 0.09342396953567847,
      "write": 0.8529116850955136
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.321849586183976,
    "p99_ratio": {
      "read": 0.10295671544777096,
      "write": 1.028071978107409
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
    "wall_seconds": 4.58395085,
    "goodput_successful_per_second": 218.15242630710145,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 54.288414,
        "p95_ms": 71.081786,
        "p99_ms": 81.31732799999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 54.288414,
            "p95_ms": 71.081786,
            "p99_ms": 81.31732799999999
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
        "p50_ms": 32.572177,
        "p95_ms": 37.753431,
        "p99_ms": 44.971229,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.572177,
            "p95_ms": 37.753431,
            "p99_ms": 44.971229
          },
          "non_success": {
            "count": 0,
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
    "trial": 3,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.462067036,
    "goodput_successful_per_second": 224.11137975561334,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.068429,
        "p95_ms": 70.330904,
        "p99_ms": 81.31881800000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.068429,
            "p95_ms": 70.330904,
            "p99_ms": 81.31881800000001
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
        "p50_ms": 31.796181999999998,
        "p95_ms": 37.91313,
        "p99_ms": 48.543028,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.796181999999998,
            "p95_ms": 37.91313,
            "p99_ms": 48.543028
          },
          "non_success": {
            "count": 0,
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
    "trial": 4,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.528651161,
    "goodput_successful_per_second": 220.81630146561866,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.064065,
        "p95_ms": 71.155096,
        "p99_ms": 78.849694,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.064065,
            "p95_ms": 71.155096,
            "p99_ms": 78.849694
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
        "p50_ms": 32.264903,
        "p95_ms": 37.902445,
        "p99_ms": 44.196808999999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.264903,
            "p95_ms": 37.902445,
            "p99_ms": 44.196808999999995
          },
          "non_success": {
            "count": 0,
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
    "trial": 7,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.357116198,
    "goodput_successful_per_second": 229.50960097392382,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.258804999999995,
        "p95_ms": 66.74512200000001,
        "p99_ms": 69.89993,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.258804999999995,
            "p95_ms": 66.74512200000001,
            "p99_ms": 69.89993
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
        "p50_ms": 31.066548,
        "p95_ms": 35.627246,
        "p99_ms": 38.367425,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.066548,
            "p95_ms": 35.627246,
            "p99_ms": 38.367425
          },
          "non_success": {
            "count": 0,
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
    "trial": 8,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.450929546,
    "goodput_successful_per_second": 224.67217008606409,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 48.15212,
        "p95_ms": 68.690292,
        "p99_ms": 76.854007,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 48.15212,
            "p95_ms": 68.690292,
            "p99_ms": 76.854007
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
        "p50_ms": 31.539025,
        "p95_ms": 37.090817,
        "p99_ms": 46.962514,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.539025,
            "p95_ms": 37.090817,
            "p99_ms": 46.962514
          },
          "non_success": {
            "count": 0,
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
    "trial": 11,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.733113061,
    "goodput_successful_per_second": 174.42530600043227,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 62.207037,
        "p95_ms": 102.45467699999999,
        "p99_ms": 119.41206,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 62.207037,
            "p95_ms": 102.45467699999999,
            "p99_ms": 119.41206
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
        "p50_ms": 39.122156999999994,
        "p95_ms": 59.984737,
        "p99_ms": 71.15746100000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 39.122156999999994,
            "p95_ms": 59.984737,
            "p99_ms": 71.15746100000001
          },
          "non_success": {
            "count": 0,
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
    "trial": 12,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.422802789,
    "goodput_successful_per_second": 184.406484784671,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 57.548832000000004,
        "p95_ms": 93.544026,
        "p99_ms": 131.606279,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 57.548832000000004,
            "p95_ms": 93.544026,
            "p99_ms": 131.606279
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
        "p50_ms": 37.236091,
        "p95_ms": 56.236359,
        "p99_ms": 83.678503,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 37.236091,
            "p95_ms": 56.236359,
            "p99_ms": 83.678503
          },
          "non_success": {
            "count": 0,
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
    "trial": 15,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.560576139,
    "goodput_successful_per_second": 219.27054159856007,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.779453,
        "p95_ms": 69.57179,
        "p99_ms": 78.759253,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.779453,
            "p95_ms": 69.57179,
            "p99_ms": 78.759253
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
        "p50_ms": 32.369618,
        "p95_ms": 37.079581,
        "p99_ms": 51.683604,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.369618,
            "p95_ms": 37.079581,
            "p99_ms": 51.683604
          },
          "non_success": {
            "count": 0,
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
    "trial": 1,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.500140996,
    "goodput_successful_per_second": 285.7027763003865,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.648246,
        "p95_ms": 6.865028,
        "p99_ms": 8.766517,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.648246,
            "p95_ms": 6.865028,
            "p99_ms": 8.766517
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
        "p50_ms": 25.906862,
        "p95_ms": 42.942295,
        "p99_ms": 47.953106000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.906862,
            "p95_ms": 42.942295,
            "p99_ms": 47.953106000000005
          },
          "non_success": {
            "count": 0,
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
    "trial": 2,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.472942562,
    "goodput_successful_per_second": 287.9402645300645,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.428689,
        "p95_ms": 6.734562,
        "p99_ms": 9.459697,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.428689,
            "p95_ms": 6.734562,
            "p99_ms": 9.459697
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
        "p50_ms": 26.143809,
        "p95_ms": 38.660272,
        "p99_ms": 46.681380000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.143809,
            "p95_ms": 38.660272,
            "p99_ms": 46.681380000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 5,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.47350759,
    "goodput_successful_per_second": 287.8934259072686,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.519355,
        "p95_ms": 6.905921,
        "p99_ms": 9.096,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.519355,
            "p95_ms": 6.905921,
            "p99_ms": 9.096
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
        "p50_ms": 26.090241,
        "p95_ms": 38.012891,
        "p99_ms": 54.050988000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.090241,
            "p95_ms": 38.012891,
            "p99_ms": 54.050988000000004
          },
          "non_success": {
            "count": 0,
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
    "trial": 6,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.556208342,
    "goodput_successful_per_second": 281.19837305077664,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.650472,
        "p95_ms": 7.249648,
        "p99_ms": 7.857687,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.650472,
            "p95_ms": 7.249648,
            "p99_ms": 7.857687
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
        "p50_ms": 26.345881000000002,
        "p95_ms": 43.676826000000005,
        "p99_ms": 51.301399999999994,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 26.345881000000002,
            "p95_ms": 43.676826000000005,
            "p99_ms": 51.301399999999994
          },
          "non_success": {
            "count": 0,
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
    "trial": 9,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.396489838,
    "goodput_successful_per_second": 227.45418205149505,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 7.193982,
        "p95_ms": 16.853081999999997,
        "p99_ms": 23.408516000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 7.193982,
            "p95_ms": 16.853081999999997,
            "p99_ms": 23.408516000000002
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
        "p50_ms": 29.303241,
        "p95_ms": 68.43082,
        "p99_ms": 101.751037,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.303241,
            "p95_ms": 68.43082,
            "p99_ms": 101.751037
          },
          "non_success": {
            "count": 0,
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
    "trial": 10,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.189354697,
    "goodput_successful_per_second": 238.7002467745452,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.7115789999999995,
        "p95_ms": 8.922371,
        "p99_ms": 12.426623,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.7115789999999995,
            "p95_ms": 8.922371,
            "p99_ms": 12.426623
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
        "p50_ms": 30.808959,
        "p95_ms": 47.982261,
        "p99_ms": 65.94092599999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.808959,
            "p95_ms": 47.982261,
            "p99_ms": 65.94092599999999
          },
          "non_success": {
            "count": 0,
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
    "trial": 13,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.101083841,
    "goodput_successful_per_second": 243.83798009751538,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.017703999999999,
        "p95_ms": 8.206025,
        "p99_ms": 12.295181000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.017703999999999,
            "p95_ms": 8.206025,
            "p99_ms": 12.295181000000001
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
        "p50_ms": 29.134897,
        "p95_ms": 54.559838,
        "p99_ms": 71.370373,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.134897,
            "p95_ms": 54.559838,
            "p99_ms": 71.370373
          },
          "non_success": {
            "count": 0,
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
    "trial": 14,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.450147571,
    "goodput_successful_per_second": 289.8426746743929,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.689412,
        "p95_ms": 6.550503,
        "p99_ms": 8.108794000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.689412,
            "p95_ms": 6.550503,
            "p99_ms": 8.108794000000001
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
        "p50_ms": 25.555787,
        "p95_ms": 39.711945,
        "p99_ms": 53.134465,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 25.555787,
            "p95_ms": 39.711945,
            "p99_ms": 53.134465
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.350941310923625,
    "p99_ratio": {
      "read": 0.027480505983316143,
      "write": 1.1405265652084564
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3278931622154568,
    "p99_ratio": {
      "read": 0.03351880189974537,
      "write": 1.1869658737537916
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3016748411099759,
    "p99_ratio": {
      "read": 0.030610471910548394,
      "write": 1.1918570732146476
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3133085641466633,
    "p99_ratio": {
      "read": 0.034177528246313815,
      "write": 1.1911748558974493
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2850563537538156,
    "p99_ratio": {
      "read": 0.03946723316964731,
      "write": 1.174195634264475
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.3350940514436613,
    "p99_ratio": {
      "read": 0.03529025128552741,
      "write": 1.1382703427019285
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.3204420990832524,
    "p99_ratio": {
      "read": 0.034176631027013696,
      "write": 1.0260067394227255
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.3573180474943527,
    "p99_ratio": {
      "read": 0.034344922356209284,
      "write": 1.073404704420148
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
    "wall_seconds": 4.482831081,
    "goodput_successful_per_second": 223.07331727006024,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 199.361392,
        "p95_ms": 275.42859400000003,
        "p99_ms": 282.99850100000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 199.361392,
            "p95_ms": 275.42859400000003,
            "p99_ms": 282.99850100000003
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
        "p50_ms": 131.661558,
        "p95_ms": 145.361242,
        "p99_ms": 153.558987,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 131.661558,
            "p95_ms": 145.361242,
            "p99_ms": 153.558987
          },
          "non_success": {
            "count": 0,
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
    "trial": 19,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.388424127,
    "goodput_successful_per_second": 227.87223182177166,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 214.569399,
        "p95_ms": 278.36641299999997,
        "p99_ms": 288.383279,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 214.569399,
            "p95_ms": 278.36641299999997,
            "p99_ms": 288.383279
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
        "p50_ms": 127.27297600000001,
        "p95_ms": 149.310722,
        "p99_ms": 165.976327,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 127.27297600000001,
            "p95_ms": 149.310722,
            "p99_ms": 165.976327
          },
          "non_success": {
            "count": 0,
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
    "trial": 20,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.534660596,
    "goodput_successful_per_second": 220.52367069811015,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 189.475706,
        "p95_ms": 279.301557,
        "p99_ms": 311.48856600000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 189.475706,
            "p95_ms": 279.301557,
            "p99_ms": 311.48856600000005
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
        "p50_ms": 132.600645,
        "p95_ms": 149.981314,
        "p99_ms": 166.427531,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.600645,
            "p95_ms": 149.981314,
            "p99_ms": 166.427531
          },
          "non_success": {
            "count": 0,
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
    "trial": 23,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.625338682,
    "goodput_successful_per_second": 216.2003841776186,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 205.625227,
        "p95_ms": 280.751086,
        "p99_ms": 309.985758,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 205.625227,
            "p95_ms": 280.751086,
            "p99_ms": 309.985758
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
        "p50_ms": 135.265896,
        "p95_ms": 147.710471,
        "p99_ms": 168.562596,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 135.265896,
            "p95_ms": 147.710471,
            "p99_ms": 168.562596
          },
          "non_success": {
            "count": 0,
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
    "trial": 24,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.523654369,
    "goodput_successful_per_second": 221.06021336485534,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 192.429722,
        "p95_ms": 273.989257,
        "p99_ms": 283.065295,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 192.429722,
            "p95_ms": 273.989257,
            "p99_ms": 283.065295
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
        "p50_ms": 132.96854,
        "p95_ms": 147.011261,
        "p99_ms": 153.888983,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.96854,
            "p95_ms": 147.011261,
            "p99_ms": 153.888983
          },
          "non_success": {
            "count": 0,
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
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.5904935,
    "goodput_successful_per_second": 217.84150222628568,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 206.40667,
        "p95_ms": 278.185563,
        "p99_ms": 295.67242,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 206.40667,
            "p95_ms": 278.185563,
            "p99_ms": 295.67242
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
        "p50_ms": 133.811809,
        "p95_ms": 153.335823,
        "p99_ms": 165.53609799999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 133.811809,
            "p95_ms": 153.335823,
            "p99_ms": 165.53609799999998
          },
          "non_success": {
            "count": 0,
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
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.453081908,
    "goodput_successful_per_second": 224.56357656558964,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 217.085997,
        "p95_ms": 274.696235,
        "p99_ms": 299.883859,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 217.085997,
            "p95_ms": 274.696235,
            "p99_ms": 299.883859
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
        "p50_ms": 129.647065,
        "p95_ms": 150.578598,
        "p99_ms": 177.737775,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.647065,
            "p95_ms": 150.578598,
            "p99_ms": 177.737775
          },
          "non_success": {
            "count": 0,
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
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.591105,
    "goodput_successful_per_second": 217.8124874077156,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 196.601688,
        "p95_ms": 286.19789499999996,
        "p99_ms": 301.189442,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 196.601688,
            "p95_ms": 286.19789499999996,
            "p99_ms": 301.189442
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
        "p50_ms": 134.127937,
        "p95_ms": 151.337583,
        "p99_ms": 166.888963,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 134.127937,
            "p95_ms": 151.337583,
            "p99_ms": 166.888963
          },
          "non_success": {
            "count": 0,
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
    "trial": 17,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.318301872,
    "goodput_successful_per_second": 301.35895966489693,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.591132,
        "p95_ms": 7.033181,
        "p99_ms": 7.776942,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.591132,
            "p95_ms": 7.033181,
            "p99_ms": 7.776942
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
        "p50_ms": 103.04743900000001,
        "p95_ms": 108.88257899999999,
        "p99_ms": 175.138104,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 103.04743900000001,
            "p95_ms": 108.88257899999999,
            "p99_ms": 175.138104
          },
          "non_success": {
            "count": 0,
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
    "trial": 18,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.304802112,
    "goodput_successful_per_second": 302.589978494906,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.616018,
        "p95_ms": 8.687879,
        "p99_ms": 9.666262,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.616018,
            "p95_ms": 8.687879,
            "p99_ms": 9.666262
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
        "p50_ms": 101.813195,
        "p95_ms": 110.350963,
        "p99_ms": 197.008236,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 101.813195,
            "p95_ms": 110.350963,
            "p99_ms": 197.008236
          },
          "non_success": {
            "count": 0,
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
    "trial": 21,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.483712255,
    "goodput_successful_per_second": 287.05011401695117,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.703374,
        "p95_ms": 7.970059999999999,
        "p99_ms": 9.534812,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.703374,
            "p95_ms": 7.970059999999999,
            "p99_ms": 9.534812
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
        "p50_ms": 107.88241599999999,
        "p95_ms": 116.61856700000001,
        "p99_ms": 198.35783,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.88241599999999,
            "p95_ms": 116.61856700000001,
            "p99_ms": 198.35783
          },
          "non_success": {
            "count": 0,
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
    "trial": 22,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.521897906,
    "goodput_successful_per_second": 283.93781611226524,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.811984,
        "p95_ms": 9.550289999999999,
        "p99_ms": 10.594546999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.811984,
            "p95_ms": 9.550289999999999,
            "p99_ms": 10.594546999999999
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
        "p50_ms": 107.541278,
        "p95_ms": 132.696879,
        "p99_ms": 200.78752599999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.541278,
            "p95_ms": 132.696879,
            "p99_ms": 200.78752599999999
          },
          "non_success": {
            "count": 0,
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
    "trial": 25,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.520199216,
    "goodput_successful_per_second": 284.07483174668147,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.503334000000001,
        "p95_ms": 9.449671,
        "p99_ms": 11.171804,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.503334000000001,
            "p95_ms": 9.449671,
            "p99_ms": 11.171804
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
        "p50_ms": 109.091197,
        "p95_ms": 121.816068,
        "p99_ms": 180.695772,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.091197,
            "p95_ms": 121.816068,
            "p99_ms": 180.695772
          },
          "non_success": {
            "count": 0,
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
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.438329678,
    "goodput_successful_per_second": 290.83889377986515,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.357192,
        "p95_ms": 8.511597,
        "p99_ms": 10.434353999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.357192,
            "p95_ms": 8.511597,
            "p99_ms": 10.434353999999999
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
        "p50_ms": 107.089529,
        "p95_ms": 116.33036200000001,
        "p99_ms": 188.42483099999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 107.089529,
            "p95_ms": 116.33036200000001,
            "p99_ms": 188.42483099999998
          },
          "non_success": {
            "count": 0,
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
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.372417398,
    "goodput_successful_per_second": 296.52320041790983,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.45684,
        "p95_ms": 8.860819000000001,
        "p99_ms": 10.24902,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.45684,
            "p95_ms": 8.860819000000001,
            "p99_ms": 10.24902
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
        "p50_ms": 101.76623599999999,
        "p95_ms": 142.759639,
        "p99_ms": 182.360155,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 101.76623599999999,
            "p95_ms": 142.759639,
            "p99_ms": 182.360155
          },
          "non_success": {
            "count": 0,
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
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.382482837,
    "goodput_successful_per_second": 295.64082012812884,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.806546,
        "p95_ms": 8.713149999999999,
        "p99_ms": 10.344327999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.806546,
            "p95_ms": 8.713149999999999,
            "p99_ms": 10.344327999999999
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
        "p50_ms": 104.637585,
        "p95_ms": 120.857527,
        "p99_ms": 179.139398,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 104.637585,
            "p95_ms": 120.857527,
            "p99_ms": 179.139398
          },
          "non_success": {
            "count": 0,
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
