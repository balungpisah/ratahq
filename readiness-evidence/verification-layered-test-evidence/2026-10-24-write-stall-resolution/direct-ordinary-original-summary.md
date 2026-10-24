# direct-ordinary-original

Every registered trial is retained. Medians are of per-trial measurements, not pooled requests.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 140.808 → 183.723 (+30.48%) | — | 71.029 → 50.052 (-29.53%) |
| write/32 | 141.173 → 181.077 (+28.27%) | — | 266.896 → 192.158 (-28.00%) |
| mix/8 | 222.324 → 335.065 (+50.71%) | 77.638 → 8.315 (-89.29%) | 42.194 → 43.978 (+4.23%) |
| mix/32 | 225.323 → 349.036 (+54.91%) | 290.312 → 10.289 (-96.46%) | 163.525 → 160.245 (-2.01%) |

## write/8: every pair

```json
[
  {
    "repetition": 1,
    "goodput_ratio": 1.1769217669591463,
    "p99_ratio": {
      "write": 1.223534604501264
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.3344432669976143,
    "p99_ratio": {
      "write": 0.794487171244556
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.3757600893242703,
    "p99_ratio": {
      "write": 0.5228035128606606
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2937683665192756,
    "p99_ratio": {
      "write": 0.6857093593743545
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.3370919496508273,
    "p99_ratio": {
      "write": 0.5076764705922872
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2875110523851627,
    "p99_ratio": {
      "write": 0.7346429582426376
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2867035316852071,
    "p99_ratio": {
      "write": 0.7851509730789576
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.308355349750019,
    "p99_ratio": {
      "write": 0.5720303250925897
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
    "wall_seconds": 7.117006637,
    "goodput_successful_per_second": 140.50851024940528,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 56.262479,
        "p95_ms": 63.479883,
        "p99_ms": 66.76746999999999,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 56.262479,
            "p95_ms": 63.479883,
            "p99_ms": 66.76746999999999
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.241958692,
    "goodput_successful_per_second": 138.08419000023758,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.4702,
        "p95_ms": 62.523513,
        "p99_ms": 71.812461,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.4702,
            "p95_ms": 62.523513,
            "p99_ms": 71.812461
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.502271655,
    "goodput_successful_per_second": 133.29296058394996,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 57.414152,
        "p95_ms": 85.018332,
        "p99_ms": 97.000033,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 57.414152,
            "p95_ms": 85.018332,
            "p99_ms": 97.000033
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.028783396,
    "goodput_successful_per_second": 142.27213212589373,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.816536,
        "p95_ms": 60.831602,
        "p99_ms": 70.246298,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.816536,
            "p95_ms": 60.831602,
            "p99_ms": 70.246298
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.158118863,
    "goodput_successful_per_second": 139.70150805527354,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.106949,
        "p95_ms": 70.718456,
        "p99_ms": 94.365567,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.106949,
            "p95_ms": 70.718456,
            "p99_ms": 94.365567
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.086745895,
    "goodput_successful_per_second": 141.1084882704123,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.907458,
        "p95_ms": 62.468164,
        "p99_ms": 67.232024,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.907458,
            "p95_ms": 62.468164,
            "p99_ms": 67.232024
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.051146234,
    "goodput_successful_per_second": 141.82091348185193,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.950477,
        "p95_ms": 61.777423,
        "p99_ms": 66.88470600000001,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.950477,
            "p95_ms": 61.777423,
            "p99_ms": 66.88470600000001
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.041753431,
    "goodput_successful_per_second": 142.01008453344693,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 55.809948,
        "p95_ms": 61.160911,
        "p99_ms": 82.1366,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 55.809948,
            "p95_ms": 61.160911,
            "p99_ms": 82.1366
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 6.047136553,
    "goodput_successful_per_second": 165.36752415552738,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 45.110865,
        "p95_ms": 68.466071,
        "p99_ms": 81.69231,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 45.110865,
            "p95_ms": 68.466071,
            "p99_ms": 81.69231
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.426951352,
    "goodput_successful_per_second": 184.26551762463635,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.002681,
        "p95_ms": 46.072327,
        "p99_ms": 57.054079,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.002681,
            "p95_ms": 46.072327,
            "p99_ms": 57.054079
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.45318309,
    "goodput_successful_per_second": 183.37913535927143,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.341197,
        "p95_ms": 46.190113999999994,
        "p99_ms": 50.711958,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.341197,
            "p95_ms": 46.190113999999994,
            "p99_ms": 50.711958
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.432798929,
    "goodput_successful_per_second": 184.0671839817321,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.242269,
        "p95_ms": 46.097843,
        "p99_ms": 48.168544,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.242269,
            "p95_ms": 46.097843,
            "p99_ms": 48.168544
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.353497839,
    "goodput_successful_per_second": 186.79376177478645,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 42.448294999999995,
        "p95_ms": 46.326755999999996,
        "p99_ms": 47.907178,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 42.448294999999995,
            "p95_ms": 46.326755999999996,
            "p99_ms": 47.907178
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.504221406,
    "goodput_successful_per_second": 181.67873823351792,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.721872000000005,
        "p95_ms": 46.786135,
        "p99_ms": 49.391533,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.721872000000005,
            "p95_ms": 46.786135,
            "p99_ms": 49.391533
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.480008456,
    "goodput_successful_per_second": 182.48147024392108,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 43.608365000000006,
        "p95_ms": 46.624054,
        "p99_ms": 52.514592,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 43.608365000000006,
            "p95_ms": 46.624054,
            "p99_ms": 52.514592
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.382141352,
    "goodput_successful_per_second": 185.79965381778774,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 42.861924,
        "p95_ms": 45.466591,
        "p99_ms": 46.984626,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 42.861924,
            "p95_ms": 45.466591,
            "p99_ms": 46.984626
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "goodput_ratio": 1.3122477237632106,
    "p99_ratio": {
      "write": 0.7173890147033982
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.442612550209877,
    "p99_ratio": {
      "write": 0.45089383635940206
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.2370124799807722,
    "p99_ratio": {
      "write": 0.7875762082149993
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.2919970032118315,
    "p99_ratio": {
      "write": 0.7081767063961051
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.2895569126154203,
    "p99_ratio": {
      "write": 0.7229881921925017
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.2654516562735831,
    "p99_ratio": {
      "write": 0.7374741405086257
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.2799239172612082,
    "p99_ratio": {
      "write": 0.7615389190725954
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 0.8069270250670512,
    "p99_ratio": {
      "write": 1.698340963020614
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
    "wall_seconds": 7.189638169,
    "goodput_successful_per_second": 139.0890579600738,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 226.494579,
        "p95_ms": 246.736962,
        "p99_ms": 278.560435,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 226.494579,
            "p95_ms": 246.736962,
            "p99_ms": 278.560435
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.927323318,
    "goodput_successful_per_second": 126.14598394509434,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 230.397491,
        "p95_ms": 370.664746,
        "p99_ms": 410.153879,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 230.397491,
            "p95_ms": 370.664746,
            "p99_ms": 410.153879
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 6.927751776,
    "goodput_successful_per_second": 144.34697320771903,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 218.967934,
        "p95_ms": 240.230967,
        "p99_ms": 248.301151,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 218.967934,
            "p95_ms": 240.230967,
            "p99_ms": 248.301151
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.056352613,
    "goodput_successful_per_second": 141.71627395117537,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 224.218482,
        "p95_ms": 241.262743,
        "p99_ms": 259.588702,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 224.218482,
            "p95_ms": 241.262743,
            "p99_ms": 259.588702
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.017081992,
    "goodput_successful_per_second": 142.50937941726704,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 221.904039,
        "p95_ms": 248.317206,
        "p99_ms": 252.33829400000002,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 221.904039,
            "p95_ms": 248.317206,
            "p99_ms": 252.33829400000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.023490115,
    "goodput_successful_per_second": 142.37935607886877,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 220.640236,
        "p95_ms": 246.28613199999998,
        "p99_ms": 274.203479,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 220.640236,
            "p95_ms": 246.28613199999998,
            "p99_ms": 274.203479
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.110913818,
    "goodput_successful_per_second": 140.62890165658874,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 224.953248,
        "p95_ms": 238.502683,
        "p99_ms": 247.867173,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 224.953248,
            "p95_ms": 238.502683,
            "p99_ms": 247.867173
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 7.379892299,
    "goodput_successful_per_second": 135.50333249924302,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 232.738654,
        "p95_ms": 254.48799,
        "p99_ms": 283.092424,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 232.738654,
            "p95_ms": 254.48799,
            "p99_ms": 283.092424
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.478872654,
    "goodput_successful_per_second": 182.51929970847613,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 174.862519,
        "p95_ms": 182.956639,
        "p99_ms": 199.836196,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 174.862519,
            "p95_ms": 182.956639,
            "p99_ms": 199.836196
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.495116008,
    "goodput_successful_per_second": 181.97977959776676,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 174.654007,
        "p95_ms": 181.21990599999998,
        "p99_ms": 184.935856,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 174.654007,
            "p95_ms": 181.21990599999998,
            "p99_ms": 184.935856
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.600389558,
    "goodput_successful_per_second": 178.5590073053986,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 177.477051,
        "p95_ms": 191.732405,
        "p99_ms": 195.55607899999998,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 177.477051,
            "p95_ms": 191.732405,
            "p99_ms": 195.55607899999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.461585898,
    "goodput_successful_per_second": 183.0970012512655,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 173.712187,
        "p95_ms": 182.25584,
        "p99_ms": 183.834672,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 173.712187,
            "p95_ms": 182.25584,
            "p99_ms": 183.834672
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.441467471,
    "goodput_successful_per_second": 183.77395534007042,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 172.982242,
        "p95_ms": 180.546757,
        "p99_ms": 182.437607,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 172.982242,
            "p95_ms": 180.546757,
            "p99_ms": 182.437607
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.550184458,
    "goodput_successful_per_second": 180.17419196917075,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 175.264605,
        "p95_ms": 187.762205,
        "p99_ms": 202.217975,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 175.264605,
            "p95_ms": 187.762205,
            "p99_ms": 202.217975
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 5.555731651,
    "goodput_successful_per_second": 179.99429468844227,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 177.115005,
        "p95_ms": 183.991072,
        "p99_ms": 188.760499,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 177.115005,
            "p95_ms": 183.991072,
            "p99_ms": 188.760499
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "wall_seconds": 9.145674974,
    "goodput_successful_per_second": 109.34130098028564,
    "per_kind": {
      "write": {
        "offered": 1000,
        "statuses": {
          "200": 1000
        },
        "p50_ms": 265.08907,
        "p95_ms": 447.064668,
        "p99_ms": 480.78746,
        "by_outcome": {
          "success": {
            "count": 1000,
            "p50_ms": 265.08907,
            "p95_ms": 447.064668,
            "p99_ms": 480.78746
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27804,
      "largest_authority_bytes": 20415,
      "largest_ordinary_authority_bytes": 20367,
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
    "goodput_ratio": 1.4859153603988613,
    "p99_ratio": {
      "read": 0.10612589264445818,
      "write": 1.1696807038894976
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 1.5994656207301243,
    "p99_ratio": {
      "read": 0.09953122204890368,
      "write": 0.7915229284541284
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.4453825865506467,
    "p99_ratio": {
      "read": 0.14131921073366954,
      "write": 1.21370747381919
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.4688314667126594,
    "p99_ratio": {
      "read": 0.10287644370027514,
      "write": 1.1816102820340875
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.5210773921108076,
    "p99_ratio": {
      "read": 0.10132532458927114,
      "write": 0.9788101668897836
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.517702566463238,
    "p99_ratio": {
      "read": 0.1080265505686404,
      "write": 1.0114816755831928
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.5565686646668875,
    "p99_ratio": {
      "read": 0.08635175929588562,
      "write": 0.766726799711035
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.467355334773445,
    "p99_ratio": {
      "read": 0.11464741090136402,
      "write": 1.00427186065075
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
    "wall_seconds": 4.5793069,
    "goodput_successful_per_second": 218.3736582494613,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 53.927718999999996,
        "p95_ms": 70.483696,
        "p99_ms": 80.409114,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 53.927718999999996,
            "p95_ms": 70.483696,
            "p99_ms": 80.409114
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
        "p50_ms": 32.571268,
        "p95_ms": 37.987725,
        "p99_ms": 46.543442,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.571268,
            "p95_ms": 37.987725,
            "p99_ms": 46.543442
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.736685715,
    "goodput_successful_per_second": 211.1180813270403,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.683936,
        "p95_ms": 76.79675,
        "p99_ms": 91.94630400000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.683936,
            "p95_ms": 76.79675,
            "p99_ms": 91.94630400000001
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
        "p50_ms": 32.396883,
        "p95_ms": 45.706841999999995,
        "p99_ms": 56.015028,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.396883,
            "p95_ms": 45.706841999999995,
            "p99_ms": 56.015028
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.357706433,
    "goodput_successful_per_second": 229.47851475886696,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 50.400649,
        "p95_ms": 65.795477,
        "p99_ms": 68.258632,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 50.400649,
            "p95_ms": 65.795477,
            "p99_ms": 68.258632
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
        "p50_ms": 31.129819,
        "p95_ms": 34.825198,
        "p99_ms": 35.971194,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.129819,
            "p95_ms": 34.825198,
            "p99_ms": 35.971194
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.371335986,
    "goodput_successful_per_second": 228.76301506054034,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.827203000000004,
        "p95_ms": 67.51185699999999,
        "p99_ms": 71.14271,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.827203000000004,
            "p95_ms": 67.51185699999999,
            "p99_ms": 71.14271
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
        "p50_ms": 30.731635999999998,
        "p95_ms": 36.690053,
        "p99_ms": 39.110627,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.731635999999998,
            "p95_ms": 36.690053,
            "p99_ms": 39.110627
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.559794222,
    "goodput_successful_per_second": 219.30814227870655,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 52.636362,
        "p95_ms": 69.51560699999999,
        "p99_ms": 79.91099,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 52.636362,
            "p95_ms": 69.51560699999999,
            "p99_ms": 79.91099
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
        "p50_ms": 32.014801000000006,
        "p95_ms": 37.560217,
        "p99_ms": 45.256515,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.014801000000006,
            "p95_ms": 37.560217,
            "p99_ms": 45.256515
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.43773214,
    "goodput_successful_per_second": 225.34032439371163,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 50.505613999999994,
        "p95_ms": 68.036961,
        "p99_ms": 72.007196,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 50.505613999999994,
            "p95_ms": 68.036961,
            "p99_ms": 72.007196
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
        "p50_ms": 31.550137999999997,
        "p95_ms": 36.32594,
        "p99_ms": 39.131831999999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 31.550137999999997,
            "p95_ms": 36.32594,
            "p99_ms": 39.131831999999996
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.658762703,
    "goodput_successful_per_second": 214.6492671446975,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 51.684585999999996,
        "p95_ms": 71.968757,
        "p99_ms": 89.386158,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 51.684585999999996,
            "p95_ms": 71.968757,
            "p99_ms": 89.386158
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
        "p50_ms": 32.79207,
        "p95_ms": 39.662656999999996,
        "p99_ms": 54.651593,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 32.79207,
            "p95_ms": 39.662656999999996,
            "p99_ms": 54.651593
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.310972434,
    "goodput_successful_per_second": 231.96622463023618,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 48.490627,
        "p95_ms": 66.069002,
        "p99_ms": 75.365688,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 48.490627,
            "p95_ms": 66.069002,
            "p99_ms": 75.365688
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
        "p50_ms": 30.456225,
        "p95_ms": 35.153081,
        "p99_ms": 38.712171,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 30.456225,
            "p95_ms": 35.153081,
            "p99_ms": 38.712171
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 3.08180871,
    "goodput_successful_per_second": 324.48477309936607,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.781874,
        "p95_ms": 6.653759,
        "p99_ms": 8.533489,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.781874,
            "p95_ms": 6.653759,
            "p99_ms": 8.533489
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
        "p50_ms": 22.237291,
        "p95_ms": 36.034214,
        "p99_ms": 54.440966,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.237291,
            "p95_ms": 36.034214,
            "p99_ms": 54.440966
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.961417647,
    "goodput_successful_per_second": 337.6761129971074,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.813123,
        "p95_ms": 6.825806999999999,
        "p99_ms": 9.151528,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.813123,
            "p95_ms": 6.825806999999999,
            "p99_ms": 9.151528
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
        "p50_ms": 22.09169,
        "p95_ms": 32.776705,
        "p99_ms": 44.337179,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.09169,
            "p95_ms": 32.776705,
            "p99_ms": 44.337179
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 3.014915548,
    "goodput_successful_per_second": 331.6842492199719,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.882061,
        "p95_ms": 6.607574,
        "p99_ms": 9.646256000000001,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.882061,
            "p95_ms": 6.607574,
            "p99_ms": 9.646256000000001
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
        "p50_ms": 22.184821,
        "p95_ms": 35.787304,
        "p99_ms": 43.658507,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.184821,
            "p95_ms": 35.787304,
            "p99_ms": 43.658507
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.976063684,
    "goodput_successful_per_second": 336.01431494098364,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.7906010000000006,
        "p95_ms": 6.411741999999999,
        "p99_ms": 7.3189090000000006,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.7906010000000006,
            "p95_ms": 6.411741999999999,
            "p99_ms": 7.3189090000000006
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
        "p50_ms": 21.88664,
        "p95_ms": 34.511092,
        "p99_ms": 46.213519,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.88664,
            "p95_ms": 34.511092,
            "p99_ms": 46.213519
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.99773979,
    "goodput_successful_per_second": 333.5846571259609,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.790479,
        "p95_ms": 6.820239,
        "p99_ms": 8.097007,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.790479,
            "p95_ms": 6.820239,
            "p99_ms": 8.097007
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
        "p50_ms": 22.088696000000002,
        "p95_ms": 36.972857999999995,
        "p99_ms": 44.297537,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 22.088696000000002,
            "p95_ms": 36.972857999999995,
            "p99_ms": 44.297537
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.923980125,
    "goodput_successful_per_second": 341.99958865999474,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.6519889999999995,
        "p95_ms": 6.729061,
        "p99_ms": 7.778689,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.6519889999999995,
            "p95_ms": 6.729061,
            "p99_ms": 7.778689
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
        "p50_ms": 21.662715,
        "p95_ms": 33.712065,
        "p99_ms": 39.581131,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.662715,
            "p95_ms": 33.712065,
            "p99_ms": 39.581131
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.992969606,
    "goodput_successful_per_second": 334.1163231311478,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.703709,
        "p95_ms": 6.830554,
        "p99_ms": 7.7186520000000005,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.703709,
            "p95_ms": 6.830554,
            "p99_ms": 7.7186520000000005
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
        "p50_ms": 21.999298,
        "p95_ms": 36.53775,
        "p99_ms": 41.902841,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.999298,
            "p95_ms": 36.53775,
            "p99_ms": 41.902841
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.937919897,
    "goodput_successful_per_second": 340.37687719843234,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 4.7992870000000005,
        "p95_ms": 6.964696,
        "p99_ms": 8.640481,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 4.7992870000000005,
            "p95_ms": 6.964696,
            "p99_ms": 8.640481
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
        "p50_ms": 21.945732999999997,
        "p95_ms": 32.980069,
        "p99_ms": 38.877544,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 21.945732999999997,
            "p95_ms": 32.980069,
            "p99_ms": 38.877544
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "goodput_ratio": 1.0350423334761238,
    "p99_ratio": {
      "read": 0.08731800869061945,
      "write": 2.3401086266521105
    }
  },
  {
    "repetition": 2,
    "goodput_ratio": 2.008417148645814,
    "p99_ratio": {
      "read": 0.01645140454658968,
      "write": 0.39096979447719304
    }
  },
  {
    "repetition": 3,
    "goodput_ratio": 1.5448197951688314,
    "p99_ratio": {
      "read": 0.03292375795754542,
      "write": 1.0372192534083746
    }
  },
  {
    "repetition": 4,
    "goodput_ratio": 1.5467447126561007,
    "p99_ratio": {
      "read": 0.03809253766455429,
      "write": 1.0073452421036546
    }
  },
  {
    "repetition": 5,
    "goodput_ratio": 1.4547868920734537,
    "p99_ratio": {
      "read": 0.031299931941211626,
      "write": 1.0634958704003157
    }
  },
  {
    "repetition": 6,
    "goodput_ratio": 1.5361869844523626,
    "p99_ratio": {
      "read": 0.04188348932742919,
      "write": 0.9968979933350245
    }
  },
  {
    "repetition": 7,
    "goodput_ratio": 1.56767212416302,
    "p99_ratio": {
      "read": 0.04089310776590628,
      "write": 0.9313051523276686
    }
  },
  {
    "repetition": 8,
    "goodput_ratio": 1.5378745930333304,
    "p99_ratio": {
      "read": 0.031427823845258274,
      "write": 1.026520040430215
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
    "wall_seconds": 4.52905903,
    "goodput_successful_per_second": 220.79641562984884,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 217.257779,
        "p95_ms": 276.327027,
        "p99_ms": 340.16562500000003,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 217.257779,
            "p95_ms": 276.327027,
            "p99_ms": 340.16562500000003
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
        "p50_ms": 130.57258299999998,
        "p95_ms": 164.030866,
        "p99_ms": 189.049921,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.57258299999998,
            "p95_ms": 164.030866,
            "p99_ms": 189.049921
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 5.853245751,
    "goodput_successful_per_second": 170.84538092888968,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 193.249535,
        "p95_ms": 538.487934,
        "p99_ms": 585.093265,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 193.249535,
            "p95_ms": 538.487934,
            "p99_ms": 585.093265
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
        "p50_ms": 143.708383,
        "p95_ms": 321.348209,
        "p99_ms": 396.77508900000004,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 143.708383,
            "p95_ms": 321.348209,
            "p99_ms": 396.77508900000004
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.421810453,
    "goodput_successful_per_second": 226.1517110760695,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 182.56107999999998,
        "p95_ms": 272.664453,
        "p99_ms": 293.596345,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 182.56107999999998,
            "p95_ms": 272.664453,
            "p99_ms": 293.596345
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
        "p50_ms": 128.15947699999998,
        "p95_ms": 147.99943199999998,
        "p99_ms": 156.750968,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 128.15947699999998,
            "p95_ms": 147.99943199999998,
            "p99_ms": 156.750968
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.421129943,
    "goodput_successful_per_second": 226.18652084255191,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 187.516127,
        "p95_ms": 269.525396,
        "p99_ms": 286.434028,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 187.516127,
            "p95_ms": 269.525396,
            "p99_ms": 286.434028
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
        "p50_ms": 129.66102099999998,
        "p95_ms": 146.652447,
        "p99_ms": 156.631733,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.66102099999998,
            "p95_ms": 146.652447,
            "p99_ms": 156.631733
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.520981811,
    "goodput_successful_per_second": 221.19089211261593,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 177.875967,
        "p95_ms": 279.740426,
        "p99_ms": 295.047862,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 177.875967,
            "p95_ms": 279.740426,
            "p99_ms": 295.047862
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
        "p50_ms": 130.436736,
        "p95_ms": 148.00988900000002,
        "p99_ms": 163.174533,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 130.436736,
            "p95_ms": 148.00988900000002,
            "p99_ms": 163.174533
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.333376548,
    "goodput_successful_per_second": 230.76692941940016,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 177.77004699999998,
        "p95_ms": 259.047284,
        "p99_ms": 263.802185,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 177.77004699999998,
            "p95_ms": 259.047284,
            "p99_ms": 263.802185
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
        "p50_ms": 126.50931200000001,
        "p95_ms": 138.871638,
        "p99_ms": 145.699558,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 126.50931200000001,
            "p95_ms": 138.871638,
            "p99_ms": 145.699558
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.454475933,
    "goodput_successful_per_second": 224.49329955780456,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 203.785407,
        "p95_ms": 276.94928200000004,
        "p99_ms": 286.76888699999995,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 203.785407,
            "p95_ms": 276.94928200000004,
            "p99_ms": 286.76888699999995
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
        "p50_ms": 129.039587,
        "p95_ms": 148.92892799999998,
        "p99_ms": 169.55245399999998,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 129.039587,
            "p95_ms": 148.92892799999998,
            "p99_ms": 169.55245399999998
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.41019436,
    "goodput_successful_per_second": 226.74737627663194,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 211.882239,
        "p95_ms": 271.447629,
        "p99_ms": 287.02773199999996,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 211.882239,
            "p95_ms": 271.447629,
            "p99_ms": 287.02773199999996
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
        "p50_ms": 128.73247700000002,
        "p95_ms": 148.375855,
        "p99_ms": 163.876447,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 128.73247700000002,
            "p95_ms": 148.375855,
            "p99_ms": 163.876447
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 4.375723469,
    "goodput_successful_per_second": 228.53363725668285,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.508061,
        "p95_ms": 15.959629999999999,
        "p99_ms": 29.702585,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.508061,
            "p95_ms": 15.959629999999999,
            "p99_ms": 29.702585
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
        "p50_ms": 120.029927,
        "p95_ms": 305.318577,
        "p99_ms": 442.397351,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 120.029927,
            "p95_ms": 305.318577,
            "p99_ms": 442.397351
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.914357585,
    "goodput_successful_per_second": 343.12879282450854,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.847339,
        "p95_ms": 8.506918,
        "p99_ms": 9.625606,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.847339,
            "p95_ms": 8.506918,
            "p99_ms": 9.625606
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
        "p50_ms": 89.76636,
        "p95_ms": 107.189995,
        "p99_ms": 155.127075,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 89.76636,
            "p95_ms": 107.189995,
            "p99_ms": 155.127075
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.862347095,
    "goodput_successful_per_second": 349.3636399816144,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.639355,
        "p95_ms": 9.057644,
        "p99_ms": 9.666295,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.639355,
            "p95_ms": 9.057644,
            "p99_ms": 9.666295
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
        "p50_ms": 88.250102,
        "p95_ms": 96.186119,
        "p99_ms": 162.585122,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 88.250102,
            "p95_ms": 96.186119,
            "p99_ms": 162.585122
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.858344953,
    "goodput_successful_per_second": 349.8528051872961,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 6.0096050000000005,
        "p95_ms": 9.471988000000001,
        "p99_ms": 10.910998999999999,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 6.0096050000000005,
            "p95_ms": 9.471988000000001,
            "p99_ms": 10.910998999999999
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
        "p50_ms": 88.42183,
        "p95_ms": 97.884686,
        "p99_ms": 157.782231,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 88.42183,
            "p95_ms": 97.884686,
            "p99_ms": 157.782231
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 3.10765916,
    "goodput_successful_per_second": 321.78561049146714,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.790876000000001,
        "p95_ms": 8.556947000000001,
        "p99_ms": 9.234978,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.790876000000001,
            "p95_ms": 8.556947000000001,
            "p99_ms": 9.234978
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
        "p50_ms": 89.502422,
        "p95_ms": 149.969055,
        "p99_ms": 173.53544200000002,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 89.502422,
            "p95_ms": 149.969055,
            "p99_ms": 173.53544200000002
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.820865293,
    "goodput_successful_per_second": 354.5011534161195,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.848241,
        "p95_ms": 9.114903,
        "p99_ms": 11.048956,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.848241,
            "p95_ms": 9.114903,
            "p99_ms": 11.048956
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
        "p50_ms": 87.057227,
        "p95_ms": 93.283832,
        "p99_ms": 145.247597,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.057227,
            "p95_ms": 93.283832,
            "p99_ms": 145.247597
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.841458915,
    "goodput_successful_per_second": 351.9318877781486,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.434805,
        "p95_ms": 8.292009,
        "p99_ms": 11.726871,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.434805,
            "p95_ms": 8.292009,
            "p99_ms": 11.726871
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
        "p50_ms": 87.35817899999999,
        "p95_ms": 94.503343,
        "p99_ms": 157.905074,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.35817899999999,
            "p95_ms": 94.503343,
            "p99_ms": 157.905074
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
    "wall_seconds": 2.867720411,
    "goodput_successful_per_second": 348.7090290128008,
    "per_kind": {
      "read": {
        "offered": 500,
        "statuses": {
          "200": 500
        },
        "p50_ms": 5.566721,
        "p95_ms": 8.007612,
        "p99_ms": 9.020657,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 5.566721,
            "p95_ms": 8.007612,
            "p99_ms": 9.020657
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
        "p50_ms": 87.850575,
        "p95_ms": 100.131015,
        "p99_ms": 168.222457,
        "by_outcome": {
          "success": {
            "count": 500,
            "p50_ms": 87.850575,
            "p95_ms": 100.131015,
            "p99_ms": 168.222457
          },
          "non_success": {
            "count": 0,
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
      "largest_encoded_bytes": 27803,
      "largest_authority_bytes": 20414,
      "largest_ordinary_authority_bytes": 20366,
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
