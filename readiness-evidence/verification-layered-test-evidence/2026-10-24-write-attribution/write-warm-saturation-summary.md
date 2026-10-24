# write-warm-saturation

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 648.884 → 1274.110 (+96.35%) | 26.487 → 11.384 (-57.02%) | — |
| read/32 | 669.529 → 1803.638 (+169.39%) | 94.568 → 30.294 (-67.97%) | — |
| write/8 | 134.922 → 138.775 (+2.86%) | — | 79.327 → 69.100 (-12.89%) |
| write/32 | 134.432 → 136.405 (+1.47%) | — | 291.893 → 252.439 (-13.52%) |
| mix/8 | 212.559 → 249.172 (+17.22%) | 84.331 → 11.034 (-86.92%) | 48.777 → 67.806 (+39.01%) |
| mix/32 | 212.163 → 257.043 (+21.15%) | 301.417 → 20.758 (-93.11%) | 179.791 → 338.567 (+88.31%) |
| slow-body/32 | 389.587 → 1158.036 (+197.25%) | 152.872 → 26.562 (-82.62%) | — |

## read/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.977367063775769,
    "p99_ratio": {
      "read": 0.4615475068784252
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.9980236807717668,
    "p99_ratio": {
      "read": 0.4779442734888881
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.8812509111506133,
    "p99_ratio": {
      "read": 0.44900911121094067
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 2.1533538714994833,
    "p99_ratio": {
      "read": 0.19483805137691312
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 2.0217422186946337,
    "p99_ratio": {
      "read": 0.4334721296203358
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.9741721716532599,
    "p99_ratio": {
      "read": 0.3872685156982368
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.8750463060798843,
    "p99_ratio": {
      "read": 0.4555654899700351
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 2.0411824702302463,
    "p99_ratio": {
      "read": 0.3716391163080422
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
    "wall_seconds": 1.5248750259997905,
    "goodput_successful_per_second": 655.7914471347224,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.13824099957128,
        "p95_ms": 18.25221800027066,
        "p99_ms": 23.445943999831798,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.13824099957128,
            "p95_ms": 18.25221800027066,
            "p99_ms": 23.445943999831798
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.544581730999198,
    "goodput_successful_per_second": 647.4244644555615,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.341383000399219,
        "p95_ms": 18.312311000045156,
        "p99_ms": 23.55710200208705,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.341383000399219,
            "p95_ms": 18.312311000045156,
            "p99_ms": 23.55710200208705
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.5404000580019783,
    "goodput_successful_per_second": 649.1820061971952,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.334367001836654,
        "p95_ms": 18.64148399909027,
        "p99_ms": 27.70996999970521,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.334367001836654,
            "p95_ms": 18.64148399909027,
            "p99_ms": 27.70996999970521
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.6992263679967436,
    "goodput_successful_per_second": 588.5031087287814,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.635017999651609,
        "p95_ms": 22.45989899893175,
        "p99_ms": 59.15835699852323,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.635017999651609,
            "p95_ms": 22.45989899893175,
            "p99_ms": 59.15835699852323
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.5353037989989389,
    "goodput_successful_per_second": 651.3368889284505,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.408345999370795,
        "p95_ms": 18.455921002896503,
        "p99_ms": 23.919960000057472,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.408345999370795,
            "p95_ms": 18.455921002896503,
            "p99_ms": 23.919960000057472
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.5418171579985938,
    "goodput_successful_per_second": 648.5853363430477,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.373730998457177,
        "p95_ms": 18.616813998960424,
        "p99_ms": 27.734487997804536,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.373730998457177,
            "p95_ms": 18.616813998960424,
            "p99_ms": 27.734487997804536
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.516573636999965,
    "goodput_successful_per_second": 659.3811046182805,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.178622000443283,
        "p95_ms": 18.3564569997543,
        "p99_ms": 25.263651998102432,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.178622000443283,
            "p95_ms": 18.3564569997543,
            "p99_ms": 25.263651998102432
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.610018934999971,
    "goodput_successful_per_second": 621.1107076203535,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 11.421718998462893,
        "p95_ms": 20.252131998859113,
        "p99_ms": 32.91608300060034,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 11.421718998462893,
            "p95_ms": 20.252131998859113,
            "p99_ms": 32.91608300060034
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.771164370002225,
    "goodput_successful_per_second": 1296.7404082700484,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.954160998953739,
        "p95_ms": 9.198527000989998,
        "p99_ms": 10.82141699953354,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.954160998953739,
            "p95_ms": 9.198527000989998,
            "p99_ms": 10.82141699953354
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.7730547669998487,
    "goodput_successful_per_second": 1293.569411493191,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.859496999619296,
        "p95_ms": 9.304904997406993,
        "p99_ms": 11.258982001891127,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.859496999619296,
            "p95_ms": 9.304904997406993,
            "p99_ms": 11.258982001891127
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.8188169099994411,
    "goodput_successful_per_second": 1221.2742406610564,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.202178999956232,
        "p95_ms": 9.700827002234291,
        "p99_ms": 12.442029001249466,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.202178999956232,
            "p95_ms": 9.700827002234291,
            "p99_ms": 12.442029001249466
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.789106886000809,
    "goodput_successful_per_second": 1267.2554475706029,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.957434001174988,
        "p95_ms": 9.38851099999738,
        "p99_ms": 11.526299000252038,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.957434001174988,
            "p95_ms": 9.38851099999738,
            "p99_ms": 11.526299000252038
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.7593964180014154,
    "goodput_successful_per_second": 1316.8352869398657,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.817426997964503,
        "p95_ms": 8.97676300155581,
        "p99_ms": 10.36863600165816,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.817426997964503,
            "p95_ms": 8.97676300155581,
            "p99_ms": 10.36863600165816
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.7809942719977698,
    "goodput_successful_per_second": 1280.4191219508145,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.969915000605397,
        "p95_ms": 9.205283000483178,
        "p99_ms": 10.740694000560325,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.969915000605397,
            "p95_ms": 9.205283000483178,
            "p99_ms": 10.740694000560325
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.8088192979994346,
    "goodput_successful_per_second": 1236.3701045133805,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 6.135982999694534,
        "p95_ms": 9.75802399989334,
        "p99_ms": 11.509248000947991,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 6.135982999694534,
            "p95_ms": 9.75802399989334,
            "p99_ms": 11.509248000947991
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.7887677649996476,
    "goodput_successful_per_second": 1267.8002884669695,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 5.898760999116348,
        "p95_ms": 9.592185000656173,
        "p99_ms": 12.232903998665279,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 5.898760999116348,
            "p95_ms": 9.592185000656173,
            "p99_ms": 12.232903998665279
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "goodput_ratio": 2.7505405117012214,
    "p99_ratio": {
      "read": 0.3057612013040975
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 2.596721686722964,
    "p99_ratio": {
      "read": 0.3306197371277993
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 2.771000868336902,
    "p99_ratio": {
      "read": 0.3072969984858173
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 2.6453333012983746,
    "p99_ratio": {
      "read": 0.35261984799221674
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 2.6382695543776893,
    "p99_ratio": {
      "read": 0.30147032139896635
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 2.7157342248015146,
    "p99_ratio": {
      "read": 0.28750518483581256
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 2.718759925721463,
    "p99_ratio": {
      "read": 0.34035403139028003
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 2.6447215723147157,
    "p99_ratio": {
      "read": 0.3179175814530192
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
    "wall_seconds": 1.4908001170006173,
    "goodput_successful_per_second": 670.7807361941507,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.88689700176474,
        "p95_ms": 69.79675099864835,
        "p99_ms": 91.08341699902667,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.88689700176474,
            "p95_ms": 69.79675099864835,
            "p99_ms": 91.08341699902667
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.494125091998285,
    "goodput_successful_per_second": 669.288003631993,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.716218999587,
        "p95_ms": 67.52083299943479,
        "p99_ms": 94.71207699971274,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.716218999587,
            "p95_ms": 67.52083299943479,
            "p99_ms": 94.71207699971274
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.5072625239990884,
    "goodput_successful_per_second": 663.4544308491046,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.34760399837978,
        "p95_ms": 68.98721600009594,
        "p99_ms": 99.47442100019543,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.34760399837978,
            "p95_ms": 68.98721600009594,
            "p99_ms": 99.47442100019543
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.4791976460001024,
    "goodput_successful_per_second": 676.0421791530696,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 44.367298996803584,
        "p95_ms": 66.6094799998973,
        "p99_ms": 93.63974599909852,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 44.367298996803584,
            "p95_ms": 66.6094799998973,
            "p99_ms": 93.63974599909852
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.5044676440011244,
    "goodput_successful_per_second": 664.6869435759381,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 44.98676499861176,
        "p95_ms": 70.57734499903745,
        "p99_ms": 101.48930699870107,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 44.98676499861176,
            "p95_ms": 70.57734499903745,
            "p99_ms": 101.48930699870107
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.4930478319984104,
    "goodput_successful_per_second": 669.7709065767323,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 44.948352999199415,
        "p95_ms": 67.65685500067775,
        "p99_ms": 95.89947399945231,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 44.948352999199415,
            "p95_ms": 67.65685500067775,
            "p99_ms": 95.89947399945231
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.4761657500021101,
    "goodput_successful_per_second": 677.4307018019965,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.138890000089305,
        "p95_ms": 64.68910300100106,
        "p99_ms": 79.13586300128372,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.138890000089305,
            "p95_ms": 64.68910300100106,
            "p99_ms": 79.13586300128372
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 1.506940286999452,
    "goodput_successful_per_second": 663.5963008137188,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.108020000043325,
        "p95_ms": 70.26393699925393,
        "p99_ms": 94.4239380005456,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.108020000043325,
            "p95_ms": 70.26393699925393,
            "p99_ms": 94.4239380005456
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5420026030005829,
    "goodput_successful_per_second": 1845.0095893707812,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.703658002370503,
        "p95_ms": 23.35950899941963,
        "p99_ms": 27.84977500050445,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.703658002370503,
            "p95_ms": 23.35950899941963,
            "p99_ms": 27.84977500050445
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5753889989973686,
    "goodput_successful_per_second": 1737.954673694714,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.39426900167018,
        "p95_ms": 26.59190299891634,
        "p99_ms": 31.31368200047291,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.39426900167018,
            "p95_ms": 26.59190299891634,
            "p99_ms": 31.31368200047291
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5439415559994814,
    "goodput_successful_per_second": 1838.4328039848338,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.65357599995332,
        "p95_ms": 25.814343000092776,
        "p99_ms": 30.56819099947461,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.65357599995332,
            "p95_ms": 25.814343000092776,
            "p99_ms": 30.56819099947461
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5591725039994344,
    "goodput_successful_per_second": 1788.3568895959368,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.780236997874454,
        "p95_ms": 25.180118998832768,
        "p99_ms": 33.01923300023191,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.780236997874454,
            "p95_ms": 25.180118998832768,
            "p99_ms": 33.01923300023191
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5702478890016209,
    "goodput_successful_per_second": 1753.6233264287587,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.539461001433665,
        "p95_ms": 25.939790000848006,
        "p99_ms": 30.596013999456773,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.539461001433665,
            "p95_ms": 25.939790000848006,
            "p99_ms": 30.596013999456773
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5497768590030319,
    "goodput_successful_per_second": 1818.9197737667698,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.871834002813557,
        "p95_ms": 23.583070000313455,
        "p99_ms": 27.571595997869736,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.871834002813557,
            "p95_ms": 23.583070000313455,
            "p99_ms": 27.571595997869736
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5429555349983275,
    "goodput_successful_per_second": 1841.7714445126346,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 16.667961001076037,
        "p95_ms": 23.83862199712894,
        "p99_ms": 26.93421000003582,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 16.667961001076037,
            "p95_ms": 23.83862199712894,
            "p99_ms": 26.93421000003582
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "wall_seconds": 0.5697916570024972,
    "goodput_successful_per_second": 1755.0274520702876,
    "per_kind": {
      "read": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 17.53050700062886,
        "p95_ms": 25.908233001246117,
        "p99_ms": 30.01903000040329,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 17.53050700062886,
            "p95_ms": 25.908233001246117,
            "p99_ms": 30.01903000040329
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.0037091296908458,
    "p99_ratio": {
      "write": 0.9533150786355297
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0171582932456462,
    "p99_ratio": {
      "write": 0.8923884993573997
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.0502986525370137,
    "p99_ratio": {
      "write": 0.9634720061590416
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 0.9681039374452851,
    "p99_ratio": {
      "write": 1.3342703331116197
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0150798276245536,
    "p99_ratio": {
      "write": 0.9431989628971461
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0176156181980038,
    "p99_ratio": {
      "write": 0.8209386176964333
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.035634133461477,
    "p99_ratio": {
      "write": 0.9599957423751674
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0457211292569908,
    "p99_ratio": {
      "write": 0.8386099903337247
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
    "wall_seconds": 7.234683230999508,
    "goodput_successful_per_second": 138.22305249180135,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.437261999439215,
        "p95_ms": 63.44765700123389,
        "p99_ms": 71.81353000123636,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.437261999439215,
            "p95_ms": 63.44765700123389,
            "p99_ms": 71.81353000123636
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.36343469699932,
    "goodput_successful_per_second": 135.80618843642503,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.60903199936729,
        "p95_ms": 64.64955500268843,
        "p99_ms": 76.74978000068222,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.60903199936729,
            "p95_ms": 64.64955500268843,
            "p99_ms": 76.74978000068222
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.527423691000877,
    "goodput_successful_per_second": 132.8475772123086,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.650712999427924,
        "p95_ms": 66.85291100075119,
        "p99_ms": 85.00253300007898,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.650712999427924,
            "p95_ms": 66.85291100075119,
            "p99_ms": 85.00253300007898
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.480951321998873,
    "goodput_successful_per_second": 133.67283878179344,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 59.16308599989861,
        "p95_ms": 64.92498099760269,
        "p99_ms": 71.08006199996453,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 59.16308599989861,
            "p95_ms": 64.92498099760269,
            "p99_ms": 71.08006199996453
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 40,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.2964338550009415,
    "goodput_successful_per_second": 137.05325366783183,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.07924600230763,
        "p95_ms": 63.79677699806052,
        "p99_ms": 70.97143300052267,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.07924600230763,
            "p95_ms": 63.79677699806052,
            "p99_ms": 70.97143300052267
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 43,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.223734418999811,
    "goodput_successful_per_second": 138.43255330232068,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.20823599767755,
        "p95_ms": 63.357252998685,
        "p99_ms": 81.90350599761587,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.20823599767755,
            "p95_ms": 63.357252998685,
            "p99_ms": 81.90350599761587
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 44,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.460614498002542,
    "goodput_successful_per_second": 134.03721640727233,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 58.80858400269062,
        "p95_ms": 65.65944199974183,
        "p99_ms": 85.03349899910972,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 58.80858400269062,
            "p95_ms": 65.65944199974183,
            "p99_ms": 85.03349899910972
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 47,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.601875463999022,
    "goodput_successful_per_second": 131.54648543452234,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 60.08392399962759,
        "p95_ms": 66.34785800270038,
        "p99_ms": 83.12529400063795,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 60.08392399962759,
            "p95_ms": 66.34785800270038,
            "p99_ms": 83.12529400063795
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.20794801699958,
    "goodput_successful_per_second": 138.73573971975804,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.00628400154528,
        "p95_ms": 62.54453099973034,
        "p99_ms": 68.4609210002236,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.00628400154528,
            "p95_ms": 62.54453099973034,
            "p99_ms": 68.4609210002236
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.239222003001487,
    "goodput_successful_per_second": 138.1363908421907,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.32250200162525,
        "p95_ms": 63.56044399944949,
        "p99_ms": 68.49062100081937,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.32250200162525,
            "p95_ms": 63.56044399944949,
            "p99_ms": 68.49062100081937
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.16693644499901,
    "goodput_successful_per_second": 139.52963133889463,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.1938739992911,
        "p95_ms": 63.30578100096318,
        "p99_ms": 81.89756099818624,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.1938739992911,
            "p95_ms": 63.30578100096318,
            "p99_ms": 81.89756099818624
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "wall_seconds": 7.727425778000907,
    "goodput_successful_per_second": 129.40920155414304,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 60.14583300202503,
        "p95_ms": 70.02590699994471,
        "p99_ms": 94.84001800228725,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 60.14583300202503,
            "p95_ms": 70.02590699994471,
            "p99_ms": 94.84001800228725
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 41,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.18803945900072,
    "goodput_successful_per_second": 139.11999310852696,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.819937999534886,
        "p95_ms": 62.63797599967802,
        "p99_ms": 66.94018200141727,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.819937999534886,
            "p95_ms": 62.63797599967802,
            "p99_ms": 66.94018200141727
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 42,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.098686665001878,
    "goodput_successful_per_second": 140.87112830746918,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.363874002272496,
        "p95_ms": 62.46536199978436,
        "p99_ms": 67.2377509981743,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.363874002272496,
            "p95_ms": 62.46536199978436,
            "p99_ms": 67.2377509981743
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 45,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.20390942800077,
    "goodput_successful_per_second": 138.81351646553392,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.56042600094224,
        "p95_ms": 62.998415996844415,
        "p99_ms": 81.63179699840839,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.56042600094224,
            "p95_ms": 62.998415996844415,
            "p99_ms": 81.63179699840839
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 46,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.2695054649993835,
    "goodput_successful_per_second": 137.56093929837698,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.92192399894702,
        "p95_ms": 63.78474400116829,
        "p99_ms": 69.70970199836302,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.92192399894702,
            "p95_ms": 63.78474400116829,
            "p99_ms": 69.70970199836302
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "goodput_ratio": 0.991393660024454,
    "p99_ratio": {
      "write": 1.293929735642215
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.0599141184386143,
    "p99_ratio": {
      "write": 0.7585380838557741
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.011585689941628,
    "p99_ratio": {
      "write": 0.8535115720333513
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.0188793089672097,
    "p99_ratio": {
      "write": 0.835618834474894
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.0225358354388507,
    "p99_ratio": {
      "write": 0.9069979050112982
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.0082336003661274,
    "p99_ratio": {
      "write": 0.8679265932488953
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.070350417194307,
    "p99_ratio": {
      "write": 0.8292685231220606
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.0079903792963911,
    "p99_ratio": {
      "write": 0.8767881906447196
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 48,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.365090147002775,
    "goodput_successful_per_second": 135.775663303585,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.75486399891088,
        "p95_ms": 256.8123739984003,
        "p99_ms": 265.31777000127477,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.75486399891088,
            "p95_ms": 256.8123739984003,
            "p99_ms": 265.31777000127477
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 51,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.758346872000402,
    "goodput_successful_per_second": 128.89343780296346,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 244.25048000193783,
        "p95_ms": 267.7894420012308,
        "p99_ms": 329.8206659965217,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 244.25048000193783,
            "p95_ms": 267.7894420012308,
            "p99_ms": 329.8206659965217
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 52,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.469257673001266,
    "goodput_successful_per_second": 133.88211302639183,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 234.1117950018088,
        "p95_ms": 266.7755229995237,
        "p99_ms": 298.73489400051767,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 234.1117950018088,
            "p95_ms": 266.7755229995237,
            "p99_ms": 298.73489400051767
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 55,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.281173940998997,
    "goodput_successful_per_second": 137.3404904350901,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.4788430010376,
        "p95_ms": 242.8817149993847,
        "p99_ms": 294.1906199994264,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.4788430010376,
            "p95_ms": 242.8817149993847,
            "p99_ms": 294.1906199994264
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 56,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.507903002999228,
    "goodput_successful_per_second": 133.19298339370178,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 237.4120620006579,
        "p95_ms": 255.48580500253593,
        "p99_ms": 290.8115780010121,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 237.4120620006579,
            "p95_ms": 255.48580500253593,
            "p99_ms": 290.8115780010121
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 59,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.4084449639995,
    "goodput_successful_per_second": 134.98109317939011,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 235.23602600107552,
        "p95_ms": 253.98698700155364,
        "p99_ms": 285.17386599924066,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 235.23602600107552,
            "p95_ms": 253.98698700155364,
            "p99_ms": 285.17386599924066
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 60,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.671308336997754,
    "goodput_successful_per_second": 130.35586057428117,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 244.72979799975292,
        "p95_ms": 263.59313600187306,
        "p99_ms": 292.97382599906996,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 244.72979799975292,
            "p95_ms": 263.59313600187306,
            "p99_ms": 292.97382599906996
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 63,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.376337265999609,
    "goodput_successful_per_second": 135.56863846361617,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.10054499961552,
        "p95_ms": 249.61544000325375,
        "p99_ms": 290.4888109987951,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.10054499961552,
            "p95_ms": 249.61544000325375,
            "p99_ms": 290.4888109987951
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "trial": 49,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.4290268780023325,
    "goodput_successful_per_second": 134.60713178478906,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.34537600001204,
        "p95_ms": 259.77886599866906,
        "p99_ms": 343.30255199893145,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.34537600001204,
            "p95_ms": 259.77886599866906,
            "p99_ms": 343.30255199893145
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 50,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.319788214001164,
    "goodput_successful_per_second": 136.61597450145038,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.42135799955577,
        "p95_ms": 244.4482130013057,
        "p99_ms": 250.18153600103687,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.42135799955577,
            "p95_ms": 244.4482130013057,
            "p99_ms": 250.18153600103687
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 53,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.383712271999684,
    "goodput_successful_per_second": 135.4332296766456,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 234.54751699682674,
        "p95_ms": 249.33295899973018,
        "p99_ms": 254.97368899959838,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 234.54751699682674,
            "p95_ms": 249.33295899973018,
            "p99_ms": 254.97368899959838
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 54,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.146257536998746,
    "goodput_successful_per_second": 139.93338398772227,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 226.06650899979286,
        "p95_ms": 242.87262800135068,
        "p99_ms": 245.83122299736715,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 226.06650899979286,
            "p95_ms": 242.87262800135068,
            "p99_ms": 245.83122299736715
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 57,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.342435094000393,
    "goodput_successful_per_second": 136.19459854907183,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.18847799964715,
        "p95_ms": 243.50151799808373,
        "p99_ms": 263.7654919999477,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.18847799964715,
            "p95_ms": 243.50151799808373,
            "p99_ms": 263.7654919999477
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 58,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.347944921999442,
    "goodput_successful_per_second": 136.0924735576122,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.53439800121123,
        "p95_ms": 244.55386900081066,
        "p99_ms": 247.5099820003379,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.53439800121123,
            "p95_ms": 244.55386900081066,
            "p99_ms": 247.5099820003379
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 61,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.167099870999664,
    "goodput_successful_per_second": 139.52644974940478,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 227.63480700086802,
        "p95_ms": 240.14406399874133,
        "p99_ms": 242.95397199966828,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 227.63480700086802,
            "p95_ms": 240.14406399874133,
            "p99_ms": 242.95397199966828
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 62,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 7.3178647509994335,
    "goodput_successful_per_second": 136.65188330563578,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 233.79725199993118,
        "p95_ms": 242.88820899892016,
        "p99_ms": 254.69715899816947,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 233.79725199993118,
            "p95_ms": 242.88820899892016,
            "p99_ms": 254.69715899816947
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27788,
      "largest_authority_bytes": 20404,
      "largest_ordinary_authority_bytes": 20356,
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
    "goodput_ratio": 1.1679080616355368,
    "p99_ratio": {
      "read": 0.11206302940678906,
      "write": 1.4171692183046813
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1561419781746936,
    "p99_ratio": {
      "read": 0.14572735992444424,
      "write": 1.5616091884165455
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2018037214655177,
    "p99_ratio": {
      "read": 0.11610201206697845,
      "write": 1.2237382220345814
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.1690820475427106,
    "p99_ratio": {
      "read": 0.14701084992109367,
      "write": 1.587027209361585
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.1766410462642158,
    "p99_ratio": {
      "read": 0.14373908499650956,
      "write": 1.5282423516154684
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.289749429447604,
    "p99_ratio": {
      "read": 0.11643511190830705,
      "write": 1.1064669590603302
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.1278408185261006,
    "p99_ratio": {
      "read": 0.14728435549760188,
      "write": 1.5127020741299977
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.1962153752423395,
    "p99_ratio": {
      "read": 0.11999055615561957,
      "write": 1.15104068210648
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 64,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.680698099000438,
    "goodput_successful_per_second": 213.64334525517674,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 54.41090699969209,
        "p95_ms": 71.53737200133037,
        "p99_ms": 90.343069001392,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 54.41090699969209,
            "p95_ms": 71.53737200133037,
            "p99_ms": 90.343069001392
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
        "p50_ms": 33.14699399925303,
        "p95_ms": 38.69225299786194,
        "p99_ms": 53.12439899716992,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.14699399925303,
            "p95_ms": 38.69225299786194,
            "p99_ms": 53.12439899716992
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 67,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.65805292100049,
    "goodput_successful_per_second": 214.68197484222932,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 54.4602619993384,
        "p95_ms": 71.05211399903055,
        "p99_ms": 76.25909100170247,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 54.4602619993384,
            "p95_ms": 71.05211399903055,
            "p99_ms": 76.25909100170247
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
        "p50_ms": 32.70233000148437,
        "p95_ms": 39.16367999772774,
        "p99_ms": 43.952964999334654,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.70233000148437,
            "p95_ms": 39.16367999772774,
            "p99_ms": 43.952964999334654
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 68,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.736443662000966,
    "goodput_successful_per_second": 211.1288703849036,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.587518999847816,
        "p95_ms": 72.64318099987577,
        "p99_ms": 93.14924700083793,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.587518999847816,
            "p95_ms": 72.64318099987577,
            "p99_ms": 93.14924700083793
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
        "p50_ms": 33.24543800044921,
        "p95_ms": 41.945801000110805,
        "p99_ms": 50.43367600228521,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.24543800044921,
            "p95_ms": 41.945801000110805,
            "p99_ms": 50.43367600228521
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 71,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.698368645000301,
    "goodput_successful_per_second": 212.83983347371756,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 54.48081299982732,
        "p95_ms": 71.12771999891265,
        "p99_ms": 78.3187499982887,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 54.48081299982732,
            "p95_ms": 71.12771999891265,
            "p99_ms": 78.3187499982887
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
        "p50_ms": 33.449649999965914,
        "p95_ms": 38.69227800169028,
        "p99_ms": 47.1200849970046,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.449649999965914,
            "p95_ms": 38.69227800169028,
            "p99_ms": 47.1200849970046
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 72,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.710816726998019,
    "goodput_successful_per_second": 212.27741556340547,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 56.254180999530945,
        "p95_ms": 71.22047700249823,
        "p99_ms": 74.1961519997858,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 56.254180999530945,
            "p95_ms": 71.22047700249823,
            "p99_ms": 74.1961519997858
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
        "p50_ms": 33.45766499842284,
        "p95_ms": 39.32690800138516,
        "p99_ms": 43.028623000282096,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.45766499842284,
            "p95_ms": 39.32690800138516,
            "p99_ms": 43.028623000282096
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 75,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.06767211999977,
    "goodput_successful_per_second": 197.32926209915203,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 55.424205998861,
        "p95_ms": 76.20569800201338,
        "p99_ms": 100.65229300016654,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 55.424205998861,
            "p95_ms": 76.20569800201338,
            "p99_ms": 100.65229300016654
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
        "p50_ms": 33.65816699806601,
        "p95_ms": 45.86037400076748,
        "p99_ms": 63.3899950007617,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.65816699806601,
            "p95_ms": 45.86037400076748,
            "p99_ms": 63.3899950007617
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 76,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.574543225000525,
    "goodput_successful_per_second": 218.6010604369981,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.970423999999184,
        "p95_ms": 69.68115699783084,
        "p99_ms": 74.37917599963839,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.970423999999184,
            "p95_ms": 69.68115699783084,
            "p99_ms": 74.37917599963839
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
        "p50_ms": 32.28537100221729,
        "p95_ms": 37.67697200237308,
        "p99_ms": 44.274541000049794,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.28537100221729,
            "p95_ms": 37.67697200237308,
            "p99_ms": 44.274541000049794
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 79,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.825502142000914,
    "goodput_successful_per_second": 207.23231916033217,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.938666998874396,
        "p95_ms": 77.79252999898745,
        "p99_ms": 97.2740219986008,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.938666998874396,
            "p95_ms": 77.79252999898745,
            "p99_ms": 97.2740219986008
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
        "p50_ms": 33.439455000916496,
        "p95_ms": 43.10915499809198,
        "p99_ms": 57.9591529967729,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 33.439455000916496,
            "p95_ms": 43.10915499809198,
            "p99_ms": 57.9591529967729
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "trial": 65,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.007762470999296,
    "goodput_successful_per_second": 249.51578523830526,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.501248000655323,
        "p95_ms": 8.765491998929065,
        "p99_ms": 10.124117998202564,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.501248000655323,
            "p95_ms": 8.765491998929065,
            "p99_ms": 10.124117998202564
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
        "p50_ms": 28.726745000312803,
        "p95_ms": 61.679989001277136,
        "p99_ms": 75.2862629997253,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.726745000312803,
            "p95_ms": 61.679989001277136,
            "p99_ms": 75.2862629997253
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 66,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.02896271300051,
    "goodput_successful_per_second": 248.2028430725448,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.963930001598783,
        "p95_ms": 9.025538001878886,
        "p99_ms": 11.113036001916043,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.963930001598783,
            "p95_ms": 9.025538001878886,
            "p99_ms": 11.113036001916043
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
        "p50_ms": 28.885846000775928,
        "p95_ms": 59.22707400168292,
        "p99_ms": 68.63735400111182,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.885846000775928,
            "p95_ms": 59.22707400168292,
            "p99_ms": 68.63735400111182
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 69,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9411124939979345,
    "goodput_successful_per_second": 253.73546213738808,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.785295001260238,
        "p95_ms": 9.28412999928696,
        "p99_ms": 10.814814999321243,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.785295001260238,
            "p95_ms": 9.28412999928696,
            "p99_ms": 10.814814999321243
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
        "p50_ms": 28.62294000078691,
        "p95_ms": 51.613155999802984,
        "p99_ms": 61.71761700170464,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.62294000078691,
            "p95_ms": 51.613155999802984,
            "p99_ms": 61.71761700170464
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 70,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.018852787001379,
    "goodput_successful_per_second": 248.8272283161033,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.920407998928567,
        "p95_ms": 9.047845000168309,
        "p99_ms": 11.513706002006074,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.920407998928567,
            "p95_ms": 9.047845000168309,
            "p99_ms": 11.513706002006074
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
        "p50_ms": 28.565156000695424,
        "p95_ms": 60.16119700143463,
        "p99_ms": 74.78085699767689,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.565156000695424,
            "p95_ms": 60.16119700143463,
            "p99_ms": 74.78085699767689
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 73,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.003614137000113,
    "goodput_successful_per_second": 249.77432034678912,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.897844999708468,
        "p95_ms": 8.996956999908434,
        "p99_ms": 10.664886998711154,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.897844999708468,
            "p95_ms": 8.996956999908434,
            "p99_ms": 10.664886998711154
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
        "p50_ms": 28.86687600039295,
        "p95_ms": 58.00878999798442,
        "p99_ms": 65.75816400072654,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.86687600039295,
            "p95_ms": 58.00878999798442,
            "p99_ms": 65.75816400072654
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 74,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9291912090011465,
    "goodput_successful_per_second": 254.50530320569803,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.835750998812728,
        "p95_ms": 9.161237001535483,
        "p99_ms": 11.7194609993021,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.835750998812728,
            "p95_ms": 9.161237001535483,
            "p99_ms": 11.7194609993021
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
        "p50_ms": 28.100356998038478,
        "p95_ms": 59.0124830014247,
        "p99_ms": 70.13893500334234,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 28.100356998038478,
            "p95_ms": 59.0124830014247,
            "p99_ms": 70.13893500334234
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 77,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.05601850000312,
    "goodput_successful_per_second": 246.54719893393752,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.983973998809233,
        "p95_ms": 9.254603002773365,
        "p99_ms": 10.95488899954944,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.983973998809233,
            "p95_ms": 9.254603002773365,
            "p99_ms": 10.95488899954944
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
        "p50_ms": 29.052066001895582,
        "p95_ms": 56.410946999676526,
        "p99_ms": 66.97419000192895,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.052066001895582,
            "p95_ms": 56.410946999676526,
            "p99_ms": 66.97419000192895
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 78,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.033974351001234,
    "goodput_successful_per_second": 247.894486426717,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.777592999947956,
        "p95_ms": 9.331090001069242,
        "p99_ms": 11.671963999106083,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.777592999947956,
            "p95_ms": 9.331090001069242,
            "p99_ms": 11.671963999106083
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
        "p50_ms": 29.201757002738304,
        "p95_ms": 58.47776899827295,
        "p99_ms": 66.71334299971932,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 29.201757002738304,
            "p95_ms": 58.47776899827295,
            "p99_ms": 66.71334299971932
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "goodput_ratio": 1.2914542429240004,
    "p99_ratio": {
      "read": 0.06306294136521778,
      "write": 1.7202975099438875
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.1844844947713713,
    "p99_ratio": {
      "read": 0.07462751689063447,
      "write": 1.884273216724804
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2335094355150675,
    "p99_ratio": {
      "read": 0.06148784095693767,
      "write": 1.7639037724991322
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2170495156909207,
    "p99_ratio": {
      "read": 0.06120288566542459,
      "write": 1.9962425086361562
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2248611680146744,
    "p99_ratio": {
      "read": 0.05788207252999931,
      "write": 1.8060250157424806
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2445433803876462,
    "p99_ratio": {
      "read": 0.07058251654789822,
      "write": 1.8625616912706646
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.1842325999117276,
    "p99_ratio": {
      "read": 0.07574967982619274,
      "write": 2.09440711188377
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.1692708146440178,
    "p99_ratio": {
      "read": 0.07414454850607201,
      "write": 1.9643415655637857
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 80,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 5.0409836859980715,
    "goodput_successful_per_second": 198.37398061366838,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 222.331220000342,
        "p95_ms": 321.9185779998952,
        "p99_ms": 346.3114869991841,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 222.331220000342,
            "p95_ms": 321.9185779998952,
            "p99_ms": 346.3114869991841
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
        "p50_ms": 143.00965899747098,
        "p95_ms": 177.2570410030312,
        "p99_ms": 196.96282999939285,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 143.00965899747098,
            "p95_ms": 177.2570410030312,
            "p99_ms": 196.96282999939285
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 83,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.680998207997618,
    "goodput_successful_per_second": 213.62964811468453,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 230.17731599975377,
        "p95_ms": 275.4692359994806,
        "p99_ms": 290.4304859985132,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 230.17731599975377,
            "p95_ms": 275.4692359994806,
            "p99_ms": 290.4304859985132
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
        "p50_ms": 134.43298699712614,
        "p95_ms": 151.96536999792443,
        "p99_ms": 177.95111400118913,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 134.43298699712614,
            "p95_ms": 151.96536999792443,
            "p99_ms": 177.95111400118913
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 84,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.796239000999776,
    "goodput_successful_per_second": 208.49669914104572,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 233.84794099911232,
        "p95_ms": 285.9076050008298,
        "p99_ms": 322.45988299837336,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 233.84794099911232,
            "p95_ms": 285.9076050008298,
            "p99_ms": 322.45988299837336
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
        "p50_ms": 136.39213499845937,
        "p95_ms": 164.35139600071125,
        "p99_ms": 195.24954499865999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 136.39213499845937,
            "p95_ms": 164.35139600071125,
            "p99_ms": 195.24954499865999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 87,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.669850921000034,
    "goodput_successful_per_second": 214.1395982263719,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 199.78418499886175,
        "p95_ms": 289.1652670004987,
        "p99_ms": 312.4034069987829,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 199.78418499886175,
            "p95_ms": 289.1652670004987,
            "p99_ms": 312.4034069987829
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
        "p50_ms": 132.85111599907395,
        "p95_ms": 155.57237599932705,
        "p99_ms": 173.1681960009155,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 132.85111599907395,
            "p95_ms": 155.57237599932705,
            "p99_ms": 173.1681960009155
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 88,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.770816315001866,
    "goodput_successful_per_second": 209.60773460413742,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 224.84271899884334,
        "p95_ms": 288.3038940017286,
        "p99_ms": 322.7194739993138,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 224.84271899884334,
            "p95_ms": 288.3038940017286,
            "p99_ms": 322.7194739993138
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
        "p50_ms": 135.6982010001957,
        "p95_ms": 162.36957499859273,
        "p99_ms": 186.9514780009922,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 135.6982010001957,
            "p95_ms": 162.36957499859273,
            "p99_ms": 186.9514780009922
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 91,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.746169125999586,
    "goodput_successful_per_second": 210.6962422645213,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 223.54690599968308,
        "p95_ms": 280.2438689977862,
        "p99_ms": 285.804997998639,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 223.54690599968308,
            "p95_ms": 280.2438689977862,
            "p99_ms": 285.804997998639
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
        "p50_ms": 136.56481300131418,
        "p95_ms": 147.72235200143768,
        "p99_ms": 181.6312150003796,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 136.56481300131418,
            "p95_ms": 147.72235200143768,
            "p99_ms": 181.6312150003796
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 92,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.609656846001599,
    "goodput_successful_per_second": 216.93588772608894,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 210.96598300209735,
        "p95_ms": 279.6001879978576,
        "p99_ms": 281.7524779966334,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 210.96598300209735,
            "p95_ms": 279.6001879978576,
            "p99_ms": 281.7524779966334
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
        "p50_ms": 134.4152719975682,
        "p95_ms": 151.38812199802487,
        "p99_ms": 166.14051299984567,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 134.4152719975682,
            "p95_ms": 151.38812199802487,
            "p99_ms": 166.14051299984567
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 95,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 4.52966693900089,
    "goodput_successful_per_second": 220.76678340076154,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 212.59864099920378,
        "p95_ms": 276.43247000014526,
        "p99_ms": 290.301234999788,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 212.59864099920378,
            "p95_ms": 276.43247000014526,
            "p99_ms": 290.301234999788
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
        "p50_ms": 129.35350499901688,
        "p95_ms": 150.63140200072667,
        "p99_ms": 171.65992000082042,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.35350499901688,
            "p95_ms": 150.63140200072667,
            "p99_ms": 171.65992000082042
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "trial": 81,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.903338978998363,
    "goodput_successful_per_second": 256.19091894924543,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.787952000100631,
        "p95_ms": 18.823998001607833,
        "p99_ms": 21.83942099873093,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.787952000100631,
            "p95_ms": 18.823998001607833,
            "p99_ms": 21.83942099873093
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
        "p50_ms": 115.99109599774238,
        "p95_ms": 127.84027099769446,
        "p99_ms": 338.8346659994568,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.99109599774238,
            "p95_ms": 127.84027099769446,
            "p99_ms": 338.8346659994568
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 82,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.9519286479990114,
    "goodput_successful_per_second": 253.04100581530795,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.07093600128428,
        "p95_ms": 18.01967100254842,
        "p99_ms": 21.67410599940922,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.07093600128428,
            "p95_ms": 18.01967100254842,
            "p99_ms": 21.67410599940922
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
        "p50_ms": 118.41094899864402,
        "p95_ms": 127.42133800202282,
        "p99_ms": 335.3085179987829,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 118.41094899864402,
            "p95_ms": 127.42133800202282,
            "p99_ms": 335.3085179987829
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 85,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.888287241999933,
    "goodput_successful_per_second": 257.1826456642262,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.289787998772226,
        "p95_ms": 16.928348999499576,
        "p99_ms": 19.82736200079671,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.289787998772226,
            "p95_ms": 16.928348999499576,
            "p99_ms": 19.82736200079671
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
        "p50_ms": 114.56012000053306,
        "p95_ms": 173.63608099913108,
        "p99_ms": 344.40140900187544,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.56012000053306,
            "p95_ms": 173.63608099913108,
            "p99_ms": 344.40140900187544
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 86,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.8370262349999393,
    "goodput_successful_per_second": 260.6184943116543,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.969101000024239,
        "p95_ms": 16.241353998339036,
        "p99_ms": 19.119990000035614,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.969101000024239,
            "p95_ms": 16.241353998339036,
            "p99_ms": 19.119990000035614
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
        "p50_ms": 114.91691899936995,
        "p95_ms": 121.91652500041528,
        "p99_ms": 345.6857140008651,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 114.91691899936995,
            "p95_ms": 121.91652500041528,
            "p99_ms": 345.6857140008651
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 89,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.894985358001577,
    "goodput_successful_per_second": 256.74037463213364,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 9.975177999876905,
        "p95_ms": 15.786814998136833,
        "p99_ms": 18.679672000871506,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 9.975177999876905,
            "p95_ms": 15.786814998136833,
            "p99_ms": 18.679672000871506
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
        "p50_ms": 116.0375009967538,
        "p95_ms": 126.27776599765639,
        "p99_ms": 337.639045999822,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 116.0375009967538,
            "p95_ms": 126.27776599765639,
            "p99_ms": 337.639045999822
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 90,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.813582716997189,
    "goodput_successful_per_second": 262.2206135828618,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.639030999300303,
        "p95_ms": 17.511550002382137,
        "p99_ms": 20.17283600071096,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.639030999300303,
            "p95_ms": 17.511550002382137,
            "p99_ms": 20.17283600071096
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
        "p50_ms": 113.25096300060977,
        "p95_ms": 123.60111599991797,
        "p99_ms": 338.2993429986527,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 113.25096300060977,
            "p95_ms": 123.60111599991797,
            "p99_ms": 338.2993429986527
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 93,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.8925265579964616,
    "goodput_successful_per_second": 256.90255033602494,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.657439997885376,
        "p95_ms": 18.047475001367275,
        "p99_ms": 21.342659998481395,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.657439997885376,
            "p95_ms": 18.047475001367275,
            "p99_ms": 21.342659998481395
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
        "p50_ms": 115.68379599702894,
        "p95_ms": 125.52257299830671,
        "p99_ms": 347.9658719988947,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.68379599702894,
            "p95_ms": 125.52257299830671,
            "p99_ms": 347.9658719988947
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 94,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 3.873924570998497,
    "goodput_successful_per_second": 258.1361566733479,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 10.135451000678586,
        "p95_ms": 16.573020999203436,
        "p99_ms": 21.52425399981439,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 10.135451000678586,
            "p95_ms": 16.573020999203436,
            "p99_ms": 21.52425399981439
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
        "p50_ms": 115.53582899796311,
        "p95_ms": 124.78726700283005,
        "p99_ms": 337.1987159989658,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 115.53582899796311,
            "p95_ms": 124.78726700283005,
            "p99_ms": 337.1987159989658
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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

## slow-body/32: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 3.312713234163128,
    "p99_ratio": {
      "read": 0.1786864133728237
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 2.867915132009286,
    "p99_ratio": {
      "read": 0.20325141744810898
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 2.490354835433705,
    "p99_ratio": {
      "read": 0.2648982666300682
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 2.3073459715925537,
    "p99_ratio": {
      "read": 0.1942863538579211
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 3.2165499071304855,
    "p99_ratio": {
      "read": 0.2172284196027086
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 3.223767148352,
    "p99_ratio": {
      "read": 0.18758137998188157
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 3.8628859066055012,
    "p99_ratio": {
      "read": 0.12283235075733698
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 2.804722275094738,
    "p99_ratio": {
      "read": 0.13363703618599576
    }
  }
]
```

before — every trial, extremes and correctness:

```json
[
  {
    "trial": 96,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.16431674799969187,
    "goodput_successful_per_second": 389.49164208215717,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 62.2640980000142,
        "p95_ms": 100.84981099862489,
        "p99_ms": 130.09512899952824,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 62.2640980000142,
            "p95_ms": 100.84981099862489,
            "p99_ms": 130.09512899952824
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 99,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.16890837399841985,
    "goodput_successful_per_second": 378.9036534127001,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 69.95891400219989,
        "p95_ms": 117.6104160003888,
        "p99_ms": 159.41742699942552,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 69.95891400219989,
            "p95_ms": 117.6104160003888,
            "p99_ms": 159.41742699942552
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 100,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.16423642099834979,
    "goodput_successful_per_second": 389.6821399964814,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 61.71594700208516,
        "p95_ms": 129.28932599970722,
        "p99_ms": 152.70432499892195,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 61.71594700208516,
            "p95_ms": 129.28932599970722,
            "p99_ms": 152.70432499892195
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 103,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.15475629700085847,
    "goodput_successful_per_second": 413.5534465498679,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 59.282865997374756,
        "p95_ms": 120.0165090012888,
        "p99_ms": 125.67460099671734,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 59.282865997374756,
            "p95_ms": 120.0165090012888,
            "p99_ms": 125.67460099671734
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 104,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.15867362599965418,
    "goodput_successful_per_second": 403.3436533437478,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 54.86293399735587,
        "p95_ms": 106.95304600085365,
        "p99_ms": 136.57777400294435,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 54.86293399735587,
            "p95_ms": 106.95304600085365,
            "p99_ms": 136.57777400294435
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 107,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.17042937299993355,
    "goodput_successful_per_second": 375.52212317312785,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 60.74956299926271,
        "p95_ms": 112.51653900035308,
        "p99_ms": 153.03978999872925,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 60.74956299926271,
            "p95_ms": 112.51653900035308,
            "p99_ms": 153.03978999872925
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 108,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.18070196299959207,
    "goodput_successful_per_second": 354.17434840010276,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 73.90602200030116,
        "p95_ms": 143.0855270009488,
        "p99_ms": 161.3476000020455,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 73.90602200030116,
            "p95_ms": 143.0855270009488,
            "p99_ms": 161.3476000020455
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 111,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.16237551999802236,
    "goodput_successful_per_second": 394.14808341047643,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 57.74342400036403,
        "p95_ms": 152.51423199879355,
        "p99_ms": 158.22988599757082,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 57.74342400036403,
            "p95_ms": 152.51423199879355,
            "p99_ms": 158.22988599757082
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
    "trial": 97,
    "repetition": 1,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04960186300013447,
    "goodput_successful_per_second": 1290.2741173214904,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 14.911435999238165,
        "p95_ms": 21.515801003261004,
        "p99_ms": 23.24623199820053,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 14.911435999238165,
            "p95_ms": 21.515801003261004,
            "p99_ms": 23.24623199820053
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 98,
    "repetition": 2,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.058895876001770375,
    "goodput_successful_per_second": 1086.6635211958846,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 13.952594999864232,
        "p95_ms": 24.814112999592908,
        "p99_ms": 32.401818003563676,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 13.952594999864232,
            "p95_ms": 24.814112999592908,
            "p99_ms": 32.401818003563676
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 101,
    "repetition": 3,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.06594900399795733,
    "goodput_successful_per_second": 970.4468016223914,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 23.177490998932626,
        "p95_ms": 35.463863001496065,
        "p99_ms": 40.451110999129014,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 23.177490998932626,
            "p95_ms": 35.463863001496065,
            "p99_ms": 40.451110999129014
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 102,
    "repetition": 4,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.0670711279999523,
    "goodput_successful_per_second": 954.2108789350541,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 11.835659999633208,
        "p95_ms": 22.437874002207536,
        "p99_ms": 24.416860000201268,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 11.835659999633208,
            "p95_ms": 22.437874002207536,
            "p99_ms": 24.416860000201268
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 105,
    "repetition": 5,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04933037900264026,
    "goodput_successful_per_second": 1297.3749907045028,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 13.807668998197187,
        "p95_ms": 24.291429999721004,
        "p99_ms": 29.668573999515502,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 13.807668998197187,
            "p95_ms": 24.291429999721004,
            "p99_ms": 29.668573999515502
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 106,
    "repetition": 6,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.05286652700306149,
    "goodput_successful_per_second": 1210.5958841649228,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 16.68835899909027,
        "p95_ms": 23.650252998777432,
        "p99_ms": 28.70741500009899,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 16.68835899909027,
            "p95_ms": 23.650252998777432,
            "p99_ms": 28.70741500009899
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 109,
    "repetition": 7,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.04677900599926943,
    "goodput_successful_per_second": 1368.1350989159437,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.869974998058751,
        "p95_ms": 15.931950001686346,
        "p99_ms": 19.81870499730576,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.869974998058751,
            "p95_ms": 15.931950001686346,
            "p99_ms": 19.81870499730576
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
      "largest_grant_partition_bytes": 48,
      "encoded_limit_refusals": 0,
      "format_refusals": 0,
      "authority_limit_refusals": 0,
      "ordinary_write_capacity_refusals": 0,
      "owner_grant_partition_refusals": 0
    }
  },
  {
    "trial": 110,
    "repetition": 8,
    "complete": true,
    "healthy_ok": true,
    "wall_seconds": 0.057893618002708536,
    "goodput_successful_per_second": 1105.475909227262,
    "per_kind": {
      "read": {
        "offered": 64,
        "statuses": {
          "200": 64
        },
        "p50_ms": 10.654117999365553,
        "p95_ms": 18.20616999975755,
        "p99_ms": 21.145373000763357,
        "by_outcome": {
          "success": {
            "count": 64,
            "p50_ms": 10.654117999365553,
            "p95_ms": 18.20616999975755,
            "p99_ms": 21.145373000763357
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27787,
      "largest_authority_bytes": 20403,
      "largest_ordinary_authority_bytes": 20355,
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
