# shared-json-exploratory

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1492.630 → 1925.597 (+29.01%) | 8.945 → 6.758 (-24.45%) | — |
| read/32 | 2124.568 → 3545.293 (+66.87%) | 20.386 → 12.044 (-40.92%) | — |
| write/32 | 144.939 → 142.659 (-1.57%) | — | 238.597 → 242.202 (+1.51%) |
| mix/8 | 262.383 → 267.762 (+2.05%) | 9.429 → 7.921 (-16.00%) | 65.633 → 58.098 (-11.48%) |
| mix/32 | 272.321 → 277.450 (+1.88%) | 14.649 → 9.666 (-34.02%) | 293.529 → 208.953 (-28.81%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.2809510500955406,
    "p99_ratio": {
      "read": 0.6646653463268165
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.2809631055400523,
    "p99_ratio": {
      "read": 0.8539020427281014
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2379372067229866,
    "p99_ratio": {
      "read": 0.8712031923613749
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.3135674040168253,
    "p99_ratio": {
      "read": 0.617146336756338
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
    "wall_seconds": 0.660894442,
    "goodput_successful_per_second": 1513.1009378347896,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.13533,
        "p95_ms": 7.446001,
        "p99_ms": 8.841663,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.13533,
            "p95_ms": 7.446001,
            "p99_ms": 8.841663
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.661922645,
    "goodput_successful_per_second": 1510.7505500132875,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.09628,
        "p95_ms": 7.481256,
        "p99_ms": 8.945635000000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.09628,
            "p95_ms": 7.481256,
            "p99_ms": 8.945635000000001
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.678191502,
    "goodput_successful_per_second": 1474.5097764436453,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.197954,
        "p95_ms": 7.635395,
        "p99_ms": 8.943599,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.197954,
            "p95_ms": 7.635395,
            "p99_ms": 8.943599
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.685586016,
    "goodput_successful_per_second": 1458.6061802054026,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.257638,
        "p95_ms": 7.79045,
        "p99_ms": 9.078184,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.257638,
            "p95_ms": 7.79045,
            "p99_ms": 9.078184
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.515940435,
    "goodput_successful_per_second": 1938.2082352200212,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.02836,
        "p95_ms": 4.84301,
        "p99_ms": 5.876747,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.02836,
            "p95_ms": 4.84301,
            "p99_ms": 5.876747
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.516738259,
    "goodput_successful_per_second": 1935.215716241363,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.0122990000000005,
        "p95_ms": 5.385333,
        "p99_ms": 7.638696,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.0122990000000005,
            "p95_ms": 5.385333,
            "p99_ms": 7.638696
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.547839986,
    "goodput_successful_per_second": 1825.3505139363815,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.227533,
        "p95_ms": 5.3467150000000006,
        "p99_ms": 7.791692,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.227533,
            "p95_ms": 5.3467150000000006,
            "p99_ms": 7.791692
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.521926788,
    "goodput_successful_per_second": 1915.9775336153084,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 4.05933,
        "p95_ms": 4.971208000000001,
        "p99_ms": 5.602568,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 4.05933,
            "p95_ms": 4.971208000000001,
            "p99_ms": 5.602568
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.6674654150417088,
    "p99_ratio": {
      "read": 0.5748182979647862
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.7059889701538478,
    "p99_ratio": {
      "read": 0.5671560308266914
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.6383947968143338,
    "p99_ratio": {
      "read": 0.6034775973442639
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.700668678478847,
    "p99_ratio": {
      "read": 0.5798394947250418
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
    "wall_seconds": 0.474881199,
    "goodput_successful_per_second": 2105.789831447928,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.757156,
        "p95_ms": 19.444436,
        "p99_ms": 23.576786,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.757156,
            "p95_ms": 19.444436,
            "p99_ms": 23.576786
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.46656,
    "goodput_successful_per_second": 2143.3470507544585,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.499912,
        "p95_ms": 18.503994,
        "p99_ms": 20.333937,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.499912,
            "p95_ms": 18.503994,
            "p99_ms": 20.333937
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.462818584,
    "goodput_successful_per_second": 2160.673824627578,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 14.329655,
        "p95_ms": 18.525968,
        "p99_ms": 20.276413,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 14.329655,
            "p95_ms": 18.525968,
            "p99_ms": 20.276413
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.4789875,
    "goodput_successful_per_second": 2087.737153892325,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 15.131468,
        "p95_ms": 18.933253,
        "p99_ms": 20.438456000000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 15.131468,
            "p95_ms": 18.933253,
            "p99_ms": 20.438456000000002
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.284792233,
    "goodput_successful_per_second": 3511.331715285929,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 9.021579000000001,
        "p95_ms": 11.763169,
        "p99_ms": 13.552368,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 9.021579000000001,
            "p95_ms": 11.763169,
            "p99_ms": 13.552368
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.273483597,
    "goodput_successful_per_second": 3656.5264277988854,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.558303,
        "p95_ms": 10.188584,
        "p99_ms": 11.532515,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.558303,
            "p95_ms": 10.188584,
            "p99_ms": 11.532515
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.282482943,
    "goodput_successful_per_second": 3540.03675188275,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.821937,
        "p95_ms": 10.878686,
        "p99_ms": 12.236360999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.821937,
            "p95_ms": 10.878686,
            "p99_ms": 12.236360999999999
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 0.28164657,
    "goodput_successful_per_second": 3550.5491865212493,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 8.889421,
        "p95_ms": 10.59755,
        "p99_ms": 11.851024,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 8.889421,
            "p95_ms": 10.59755,
            "p99_ms": 11.851024
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 0.9961516959623995,
    "p99_ratio": {
      "write": 1.022930433825485
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9747305633382897,
    "p99_ratio": {
      "write": 1.0274299555617041
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9714479474941704,
    "p99_ratio": {
      "write": 0.8682246922308121
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9746346684868588,
    "p99_ratio": {
      "write": 1.3076394898787171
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
    "wall_seconds": 6.98695609,
    "goodput_successful_per_second": 143.12384207355166,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 221.427339,
        "p95_ms": 232.497498,
        "p99_ms": 235.842507,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 221.427339,
            "p95_ms": 232.497498,
            "p99_ms": 235.842507
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 6.828439839,
    "goodput_successful_per_second": 146.4463367295986,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 216.89761900000002,
        "p95_ms": 230.089308,
        "p99_ms": 235.138405,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 216.89761900000002,
            "p95_ms": 230.089308,
            "p99_ms": 235.138405
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 6.971923204,
    "goodput_successful_per_second": 143.43244621889556,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 220.457788,
        "p95_ms": 240.119846,
        "p99_ms": 279.668753,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 220.457788,
            "p95_ms": 240.119846,
            "p99_ms": 279.668753
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 6.821557255,
    "goodput_successful_per_second": 146.5940931987384,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 215.642158,
        "p95_ms": 236.688739,
        "p99_ms": 241.350683,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 215.642158,
            "p95_ms": 236.688739,
            "p99_ms": 241.350683
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 7.013947894,
    "goodput_successful_per_second": 142.5730580142231,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 222.126101,
        "p95_ms": 238.360658,
        "p99_ms": 241.250478,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 222.126101,
            "p95_ms": 238.360658,
            "p99_ms": 241.250478
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 7.005463967,
    "goodput_successful_per_second": 142.74572029927052,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 221.857244,
        "p95_ms": 236.07957900000002,
        "p99_ms": 241.588241,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 221.857244,
            "p95_ms": 236.07957900000002,
            "p99_ms": 241.588241
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 7.17683662,
    "goodput_successful_per_second": 139.33715548341408,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 228.905978,
        "p95_ms": 239.919616,
        "p99_ms": 242.815317,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 228.905978,
            "p95_ms": 239.919616,
            "p99_ms": 242.815317
          },
          "non_success": {
            "count": 0,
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
    "wall_seconds": 6.999091532,
    "goodput_successful_per_second": 142.87568542688408,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 220.16481199999998,
        "p95_ms": 235.236962,
        "p99_ms": 315.59968399999997,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 220.16481199999998,
            "p95_ms": 235.236962,
            "p99_ms": 315.59968399999997
          },
          "non_success": {
            "count": 0,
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
    "goodput_ratio": 1.0149662284635,
    "p99_ratio": {
      "read": 0.8545152773654536,
      "write": 0.8930194961931474
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9910586877836278,
    "p99_ratio": {
      "read": 0.8819098141184272,
      "write": 0.9442784156649197
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0531267268089544,
    "p99_ratio": {
      "read": 0.8993752346145121,
      "write": 0.8009847200160978
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0362124297141073,
    "p99_ratio": {
      "read": 0.7902522336223122,
      "write": 0.7718536800498326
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
    "wall_seconds": 3.813804475,
    "goodput_successful_per_second": 262.20536646677465,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.140299,
        "p95_ms": 8.333397,
        "p99_ms": 9.465309999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.140299,
            "p95_ms": 8.333397,
            "p99_ms": 9.465309999999999
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 27.693804999999998,
        "p95_ms": 56.732933,
        "p99_ms": 65.56203,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.693804999999998,
            "p95_ms": 56.732933,
            "p99_ms": 65.56203
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.786079871,
    "goodput_successful_per_second": 264.12543688252265,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.19676,
        "p95_ms": 7.881858,
        "p99_ms": 8.790866,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.19676,
            "p95_ms": 7.881858,
            "p99_ms": 8.790866
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 27.399805,
        "p95_ms": 58.611871,
        "p99_ms": 65.70380300000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.399805,
            "p95_ms": 58.611871,
            "p99_ms": 65.70380300000001
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.909231666,
    "goodput_successful_per_second": 255.80474257828237,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.464974,
        "p95_ms": 8.027074,
        "p99_ms": 9.427698999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.464974,
            "p95_ms": 8.027074,
            "p99_ms": 9.427698999999999
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 28.470631,
        "p95_ms": 55.168485000000004,
        "p99_ms": 71.970102,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.470631,
            "p95_ms": 55.168485000000004,
            "p99_ms": 71.970102
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.808651339,
    "goodput_successful_per_second": 262.56013244377476,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.15266,
        "p95_ms": 7.771387,
        "p99_ms": 9.42975,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.15266,
            "p95_ms": 7.771387,
            "p99_ms": 9.42975
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 27.694597,
        "p95_ms": 54.38817,
        "p99_ms": 64.348327,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.694597,
            "p95_ms": 54.38817,
            "p99_ms": 64.348327
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.757567856,
    "goodput_successful_per_second": 266.12959188567214,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.579984,
        "p95_ms": 6.868744,
        "p99_ms": 8.088252,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.579984,
            "p95_ms": 6.868744,
            "p99_ms": 8.088252
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 28.090931,
        "p95_ms": 47.648378,
        "p99_ms": 58.548171,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.090931,
            "p95_ms": 47.648378,
            "p99_ms": 58.548171
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.82023781,
    "goodput_successful_per_second": 261.7638088870703,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.522399,
        "p95_ms": 6.528332000000001,
        "p99_ms": 7.752751000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.522399,
            "p95_ms": 6.528332000000001,
            "p99_ms": 7.752751000000001
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 28.658739,
        "p95_ms": 43.483206,
        "p99_ms": 62.042683000000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.658739,
            "p95_ms": 43.483206,
            "p99_ms": 62.042683000000004
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.712023982,
    "goodput_successful_per_second": 269.39481125367365,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.498819,
        "p95_ms": 6.742695,
        "p99_ms": 8.479039,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.498819,
            "p95_ms": 6.742695,
            "p99_ms": 8.479039
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 27.433881,
        "p95_ms": 51.106493,
        "p99_ms": 57.646952,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.433881,
            "p95_ms": 51.106493,
            "p99_ms": 57.646952
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.675550717,
    "goodput_successful_per_second": 272.06807278562167,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.479253,
        "p95_ms": 6.0925959999999995,
        "p99_ms": 7.451880999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.479253,
            "p95_ms": 6.0925959999999995,
            "p99_ms": 7.451880999999999
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 27.639751,
        "p95_ms": 41.937289,
        "p99_ms": 49.667493,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 27.639751,
            "p95_ms": 41.937289,
            "p99_ms": 49.667493
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "goodput_ratio": 1.1267633386467197,
    "p99_ratio": {
      "read": 0.6334814531478294,
      "write": 0.7220694756907191
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0212940207515455,
    "p99_ratio": {
      "read": 0.5994986066119324,
      "write": 0.6615222598115628
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0336540339580853,
    "p99_ratio": {
      "read": 0.6970879967354481,
      "write": 0.7141123070107928
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0073205097963829,
    "p99_ratio": {
      "read": 0.636105836735781,
      "write": 0.7223437628542919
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
    "wall_seconds": 4.070237277,
    "goodput_successful_per_second": 245.68592245242706,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.766057,
        "p95_ms": 13.243775,
        "p99_ms": 15.738385000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.766057,
            "p95_ms": 13.243775,
            "p99_ms": 15.738385000000001
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 114.794161,
        "p95_ms": 196.678503,
        "p99_ms": 294.581339,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.794161,
            "p95_ms": 196.678503,
            "p99_ms": 294.581339
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.672792453,
    "goodput_successful_per_second": 272.27239567626066,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.4139,
        "p95_ms": 12.417898000000001,
        "p99_ms": 14.581365,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.4139,
            "p95_ms": 12.417898000000001,
            "p99_ms": 14.581365
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 110.38977299999999,
        "p95_ms": 121.53438399999999,
        "p99_ms": 296.266614,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.38977299999999,
            "p95_ms": 121.53438399999999,
            "p99_ms": 296.266614
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.671492117,
    "goodput_successful_per_second": 272.36882666034603,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.477279000000001,
        "p95_ms": 12.879068,
        "p99_ms": 14.428932999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.477279000000001,
            "p95_ms": 12.879068,
            "p99_ms": 14.428932999999999
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 110.872233,
        "p95_ms": 123.754752,
        "p99_ms": 292.477431,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 110.872233,
            "p95_ms": 123.754752,
            "p99_ms": 292.477431
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.651768569,
    "goodput_successful_per_second": 273.839916496636,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 8.894795,
        "p95_ms": 12.889940000000001,
        "p99_ms": 14.716856,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 8.894795,
            "p95_ms": 12.889940000000001,
            "p99_ms": 14.716856
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 109.345209,
        "p95_ms": 125.894732,
        "p99_ms": 289.397504,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.345209,
            "p95_ms": 125.894732,
            "p99_ms": 289.397504
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.612326686,
    "goodput_successful_per_second": 276.8298902409958,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.701398,
        "p95_ms": 9.199667,
        "p99_ms": 9.969975000000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.701398,
            "p95_ms": 9.199667,
            "p99_ms": 9.969975000000002
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 111.091386,
        "p95_ms": 127.747006,
        "p99_ms": 212.708193,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.091386,
            "p95_ms": 127.747006,
            "p99_ms": 212.708193
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.596214585,
    "goodput_successful_per_second": 278.07016971986394,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.941895,
        "p95_ms": 7.306535,
        "p99_ms": 8.741508,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.941895,
            "p95_ms": 7.306535,
            "p99_ms": 8.741508
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 112.12522799999999,
        "p95_ms": 121.32190399999999,
        "p99_ms": 195.98695999999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 112.12522799999999,
            "p95_ms": 121.32190399999999,
            "p99_ms": 195.98695999999998
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.551954519,
    "goodput_successful_per_second": 281.53513640189715,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.377309,
        "p95_ms": 7.999373,
        "p99_ms": 10.058235999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.377309,
            "p95_ms": 7.999373,
            "p99_ms": 10.058235999999999
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 109.069737,
        "p95_ms": 121.29627799999999,
        "p99_ms": 208.861733,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 109.069737,
            "p95_ms": 121.29627799999999,
            "p99_ms": 208.861733
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
    "wall_seconds": 3.625230037,
    "goodput_successful_per_second": 275.8445642879903,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.3467590000000005,
        "p95_ms": 8.687268999999999,
        "p99_ms": 9.361478,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.3467590000000005,
            "p95_ms": 8.687268999999999,
            "p99_ms": 9.361478
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      },
      "write": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 111.296735,
        "p95_ms": 122.930048,
        "p99_ms": 209.04448200000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 111.296735,
            "p95_ms": 122.930048,
            "p99_ms": 209.04448200000002
          },
          "non_success": {
            "count": 0,
            "p50_ms": null,
            "p95_ms": null,
            "p99_ms": null
          }
        }
      }
    },
    "paced": null,
    "checks": {
      "admissions": 756,
      "expected": 756,
      "identical_replay": true,
      "divergent_replay_409": true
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
