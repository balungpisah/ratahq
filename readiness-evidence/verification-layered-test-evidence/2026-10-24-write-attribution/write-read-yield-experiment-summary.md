# write-read-yield-experiment

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1234.765 → 1184.597 (-4.06%) | 11.804 → 11.633 (-1.44%) | — |
| read/32 | 1790.568 → 1722.022 (-3.83%) | 30.169 → 33.488 (+11.00%) | — |
| mix/8 | 236.835 → 236.020 (-0.34%) | 11.701 → 12.593 (+7.63%) | 72.415 → 74.276 (+2.57%) |
| mix/32 | 250.163 → 245.948 (-1.69%) | 25.038 → 23.806 (-4.92%) | 354.190 → 326.010 (-7.96%) |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 0.9520191527049474,
    "p99_ratio": {
      "read": 1.1497124119207163
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9532137891245531,
    "p99_ratio": {
      "read": 1.009733158805552
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.985656798613153,
    "p99_ratio": {
      "read": 0.9423743080102329
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9400758839904488,
    "p99_ratio": {
      "read": 1.0217923081832785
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
    "wall_seconds": 0.8066091029977542,
    "goodput_successful_per_second": 1239.7578905116625,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.041945001925342,
        "p95_ms": 9.769365002284758,
        "p99_ms": 11.99615299992729,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.041945001925342,
            "p95_ms": 9.769365002284758,
            "p99_ms": 11.99615299992729
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.8017465499979153,
    "goodput_successful_per_second": 1247.2769605339745,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.176769999001408,
        "p95_ms": 9.448581997276051,
        "p99_ms": 10.995299999194685,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.176769999001408,
            "p95_ms": 9.448581997276051,
            "p99_ms": 10.995299999194685
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.8211949290016491,
    "goodput_successful_per_second": 1217.7376706596683,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.246029002795694,
        "p95_ms": 9.82667900098022,
        "p99_ms": 12.099551000574138,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.246029002795694,
            "p95_ms": 9.82667900098022,
            "p99_ms": 12.099551000574138
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.813158762997773,
    "goodput_successful_per_second": 1229.7721496764325,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.091467999794986,
        "p95_ms": 9.732643997267587,
        "p99_ms": 11.611161000473658,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.091467999794986,
            "p95_ms": 9.732643997267587,
            "p99_ms": 11.611161000473658
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.847261424001772,
    "goodput_successful_per_second": 1180.2732564841858,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.403323000995442,
        "p95_ms": 10.443314000440296,
        "p99_ms": 13.79212599931634,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.403323000995442,
            "p95_ms": 10.443314000440296,
            "p99_ms": 13.79212599931634
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.8410983550020319,
    "goodput_successful_per_second": 1188.9215976383455,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.458604002546053,
        "p95_ms": 9.88585700179101,
        "p99_ms": 11.102319000201533,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.458604002546053,
            "p95_ms": 9.88585700179101,
            "p99_ms": 11.102319000201533
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.8331448940007249,
    "goodput_successful_per_second": 1200.2714140130468,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.235213000763906,
        "p95_ms": 9.870359997876221,
        "p99_ms": 11.402306001400575,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.235213000763906,
            "p95_ms": 9.870359997876221,
            "p99_ms": 11.402306001400575
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.864992685001198,
    "goodput_successful_per_second": 1156.0791407139068,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.444757000281243,
        "p95_ms": 10.614129998430144,
        "p99_ms": 11.864194999361644,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.444757000281243,
            "p95_ms": 10.614129998430144,
            "p99_ms": 11.864194999361644
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "goodput_ratio": 0.9631181146117275,
    "p99_ratio": {
      "read": 1.1108605271891552
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.065369335139325,
    "p99_ratio": {
      "read": 0.9916255542411146
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9603620645000562,
    "p99_ratio": {
      "read": 1.1090878869911176
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.8804048443383481,
    "p99_ratio": {
      "read": 1.5259094377829523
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
    "wall_seconds": 0.5673787129999255,
    "goodput_successful_per_second": 1762.4912198638149,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.323808002402075,
        "p95_ms": 25.710357000207296,
        "p99_ms": 31.39465499771177,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.323808002402075,
            "p95_ms": 25.710357000207296,
            "p99_ms": 31.39465499771177
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5866318789994693,
    "goodput_successful_per_second": 1704.6465352437906,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.758481000782922,
        "p95_ms": 26.28466500027571,
        "p99_ms": 31.694992998382077,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.758481000782922,
            "p95_ms": 26.28466500027571,
            "p99_ms": 31.694992998382077
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5498600979990442,
    "goodput_successful_per_second": 1818.6444218066142,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.93693899869686,
        "p95_ms": 24.38555600019754,
        "p99_ms": 28.944341000169516,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.93693899869686,
            "p95_ms": 24.38555600019754,
            "p99_ms": 28.944341000169516
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5260314299994207,
    "goodput_successful_per_second": 1901.027092622776,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.298833001201274,
        "p95_ms": 21.841394001967274,
        "p99_ms": 24.273355997138424,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.298833001201274,
            "p95_ms": 21.841394001967274,
            "p99_ms": 24.273355997138424
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5891060550020484,
    "goodput_successful_per_second": 1697.487220694961,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.517199001304107,
        "p95_ms": 28.247547001228668,
        "p99_ms": 34.87508300167974,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.517199001304107,
            "p95_ms": 28.247547001228668,
            "p99_ms": 34.87508300167974
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.550637098000152,
    "goodput_successful_per_second": 1816.0781459002312,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.380651999497786,
        "p95_ms": 26.22093099853373,
        "p99_ms": 31.429564998688875,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.380651999497786,
            "p95_ms": 26.22093099853373,
            "p99_ms": 31.429564998688875
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5725549960006902,
    "goodput_successful_per_second": 1746.557111517711,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.354084997350583,
        "p95_ms": 25.646444999438245,
        "p99_ms": 32.10181800022838,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.354084997350583,
            "p95_ms": 25.646444999438245,
            "p99_ms": 32.10181800022838
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 0.5974881139991339,
    "goodput_successful_per_second": 1673.6734615635376,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.553035999299027,
        "p95_ms": 29.41420600109268,
        "p99_ms": 37.03894300269894,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.553035999299027,
            "p95_ms": 29.41420600109268,
            "p99_ms": 37.03894300269894
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27771,
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "goodput_ratio": 1.0086888279764312,
    "p99_ratio": {
      "read": 1.0558912820872495,
      "write": 1.1585482515778578
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 0.9723275192490204,
    "p99_ratio": {
      "read": 1.0254682014782681,
      "write": 1.0716644755827613
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0011509867677695,
    "p99_ratio": {
      "read": 1.0321843930205676,
      "write": 0.8263463396113074
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0066097080456353,
    "p99_ratio": {
      "read": 1.2647713781111183,
      "write": 0.9837417633636896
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
    "wall_seconds": 4.234620947001531,
    "goodput_successful_per_second": 236.14864530155512,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.820279002364259,
        "p95_ms": 9.504255998763256,
        "p99_ms": 11.9770020028227,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.820279002364259,
            "p95_ms": 9.504255998763256,
            "p99_ms": 11.9770020028227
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
        "p50_ms": 30.65554500062717,
        "p95_ms": 60.47629000022425,
        "p99_ms": 67.20260799920652,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.65554500062717,
            "p95_ms": 60.47629000022425,
            "p99_ms": 67.20260799920652
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.16948905100071,
    "goodput_successful_per_second": 239.83754070777383,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.051725998986512,
        "p95_ms": 9.750962002726737,
        "p99_ms": 11.42408899977454,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.051725998986512,
            "p95_ms": 9.750962002726737,
            "p99_ms": 11.42408899977454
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
        "p50_ms": 30.176689000654733,
        "p95_ms": 57.25127500045346,
        "p99_ms": 69.10373600112507,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.176689000654733,
            "p95_ms": 57.25127500045346,
            "p99_ms": 69.10373600112507
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.210163162002573,
    "goodput_successful_per_second": 237.52048591018215,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.068383998353966,
        "p95_ms": 9.76423599786358,
        "p99_ms": 12.148993999289814,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.068383998353966,
            "p95_ms": 9.76423599786358,
            "p99_ms": 12.148993999289814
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
        "p50_ms": 29.910295001172926,
        "p95_ms": 66.03005099896109,
        "p99_ms": 83.91851899796166,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.910295001172926,
            "p95_ms": 66.03005099896109,
            "p99_ms": 83.91851899796166
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.297229689997039,
    "goodput_successful_per_second": 232.70806359915312,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.035157999576768,
        "p95_ms": 9.30614000026253,
        "p99_ms": 10.822906999237603,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.035157999576768,
            "p95_ms": 9.30614000026253,
            "p99_ms": 10.822906999237603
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
        "p50_ms": 30.501231998641742,
        "p95_ms": 64.88958699992509,
        "p99_ms": 75.72660100049688,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.501231998641742,
            "p95_ms": 64.88958699992509,
            "p99_ms": 75.72660100049688
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.198143995999999,
    "goodput_successful_per_second": 238.20050025744763,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.158699998195516,
        "p95_ms": 9.8027700005332,
        "p99_ms": 12.646412000322016,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.158699998195516,
            "p95_ms": 9.8027700005332,
            "p99_ms": 12.646412000322016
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
        "p50_ms": 30.076638999162242,
        "p95_ms": 63.018681001267396,
        "p99_ms": 77.85746399895288,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.076638999162242,
            "p95_ms": 63.018681001267396,
            "p99_ms": 77.85746399895288
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.288152879002155,
    "goodput_successful_per_second": 233.20064097917566,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.136424002761487,
        "p95_ms": 10.23108899971703,
        "p99_ms": 11.715040000126464,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.136424002761487,
            "p95_ms": 10.23108899971703,
            "p99_ms": 11.715040000126464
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
        "p50_ms": 30.964031000621617,
        "p95_ms": 58.24256300184061,
        "p99_ms": 74.05601900245529,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.964031000621617,
            "p95_ms": 58.24256300184061,
            "p99_ms": 74.05601900245529
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.205322891000833,
    "goodput_successful_per_second": 237.79386884653894,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.044875000952743,
        "p95_ms": 9.590394998667762,
        "p99_ms": 12.540001996967476,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.044875000952743,
            "p95_ms": 9.590394998667762,
            "p99_ms": 12.540001996967476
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
        "p50_ms": 30.144337000820087,
        "p95_ms": 60.977678000199376,
        "p99_ms": 69.34576099956757,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.144337000820087,
            "p95_ms": 60.977678000199376,
            "p99_ms": 69.34576099956757
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.269012761997146,
    "goodput_successful_per_second": 234.24619595940868,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.392248000338441,
        "p95_ms": 10.936630998912733,
        "p99_ms": 13.68850300059421,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.392248000338441,
            "p95_ms": 10.936630998912733,
            "p99_ms": 13.68850300059421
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
        "p50_ms": 30.58686100121122,
        "p95_ms": 62.330382999789435,
        "p99_ms": 74.49542000176734,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.58686100121122,
            "p95_ms": 62.330382999789435,
            "p99_ms": 74.49542000176734
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "goodput_ratio": 0.9351921066664816,
    "p99_ratio": {
      "read": 0.8273360110461796,
      "write": 1.0215156376186625
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0201484776471657,
    "p99_ratio": {
      "read": 0.7451390020920141,
      "write": 0.8961593150259224
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 0.9953141495830651,
    "p99_ratio": {
      "read": 1.0712597749315322,
      "write": 0.8890256316361339
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9856838179484526,
    "p99_ratio": {
      "read": 1.3950934698708004,
      "write": 0.9000497499660502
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
    "wall_seconds": 3.9305367279994243,
    "goodput_successful_per_second": 254.41817980644663,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.389609000412747,
        "p95_ms": 18.514045001211343,
        "p99_ms": 26.380162002169527,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.389609000412747,
            "p95_ms": 18.514045001211343,
            "p99_ms": 26.380162002169527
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
        "p50_ms": 116.35517200193135,
        "p95_ms": 139.72655999896233,
        "p99_ms": 347.0720289988094,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.35517200193135,
            "p95_ms": 139.72655999896233,
            "p99_ms": 347.0720289988094
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.1504663189989515,
    "goodput_successful_per_second": 240.93678231346047,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.075660000642529,
        "p95_ms": 22.35971099798917,
        "p99_ms": 29.830499999661697,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.075660000642529,
            "p95_ms": 22.35971099798917,
            "p99_ms": 29.830499999661697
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
        "p50_ms": 121.35561000104644,
        "p95_ms": 149.9662950009224,
        "p99_ms": 373.6939139998867,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.35561000104644,
            "p95_ms": 149.9662950009224,
            "p99_ms": 373.6939139998867
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 3.989668892998452,
    "goodput_successful_per_second": 250.64736618994112,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.826806999830296,
        "p95_ms": 18.94793099927483,
        "p99_ms": 23.69631399778882,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.826806999830296,
            "p95_ms": 18.94793099927483,
            "p99_ms": 23.69631399778882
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
        "p50_ms": 118.87913100144942,
        "p95_ms": 134.93118699989282,
        "p99_ms": 356.0310690008919,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.87913100144942,
            "p95_ms": 134.93118699989282,
            "p99_ms": 356.0310690008919
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.005154013997526,
    "goodput_successful_per_second": 249.67828865135314,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.78661100109457,
        "p95_ms": 17.02419600042049,
        "p99_ms": 19.168740000168327,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.78661100109457,
            "p95_ms": 17.02419600042049,
            "p99_ms": 19.168740000168327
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
        "p50_ms": 119.0517609975359,
        "p95_ms": 143.20617900011712,
        "p99_ms": 352.34794300049543,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 119.0517609975359,
            "p95_ms": 143.20617900011712,
            "p99_ms": 352.34794300049543
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.202919057999679,
    "goodput_successful_per_second": 237.92987354744253,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.925243001111085,
        "p95_ms": 19.250126999395434,
        "p99_ms": 21.825258001626935,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.925243001111085,
            "p95_ms": 19.250126999395434,
            "p99_ms": 21.825258001626935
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
        "p50_ms": 123.87360499997158,
        "p95_ms": 153.8634140015347,
        "p99_ms": 354.5395050023217,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 123.87360499997158,
            "p95_ms": 153.8634140015347,
            "p99_ms": 354.5395050023217
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.0684923910012,
    "goodput_successful_per_second": 245.79129168628324,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.971744999551447,
        "p95_ms": 18.816817999322666,
        "p99_ms": 22.227869001653744,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.971744999551447,
            "p95_ms": 18.816817999322666,
            "p99_ms": 22.227869001653744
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
        "p50_ms": 121.4275650017953,
        "p95_ms": 146.32434000304784,
        "p99_ms": 334.8892819994944,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 121.4275650017953,
            "p95_ms": 146.32434000304784,
            "p99_ms": 334.8892819994944
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.008451899000647,
    "goodput_successful_per_second": 249.47287012457636,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.106802001449978,
        "p95_ms": 19.75902599951951,
        "p99_ms": 25.384907999978168,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.106802001449978,
            "p95_ms": 19.75902599951951,
            "p99_ms": 25.384907999978168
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
        "p50_ms": 118.35669599895482,
        "p95_ms": 149.6069120003085,
        "p99_ms": 316.52074600060587,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.35669599895482,
            "p95_ms": 149.6069120003085,
            "p99_ms": 316.52074600060587
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
    "wall_seconds": 4.063325318998977,
    "goodput_successful_per_second": 246.10384881670157,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 11.47728500291123,
        "p95_ms": 21.859672997379676,
        "p99_ms": 26.742183999886038,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 11.47728500291123,
            "p95_ms": 21.859672997379676,
            "p99_ms": 26.742183999886038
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
        "p50_ms": 122.74565800180426,
        "p95_ms": 162.22126100183232,
        "p99_ms": 317.130677998648,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 122.74565800180426,
            "p95_ms": 162.22126100183232,
            "p99_ms": 317.130677998648
          },
          "non_success": {
            "count": 0,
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
      "largest_authority_bytes": 20392,
      "largest_ordinary_authority_bytes": 20344,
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
