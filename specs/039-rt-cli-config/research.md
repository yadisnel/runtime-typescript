# Research: 039 `rt:cli` and `rt:config`

## R1. Exit code 78

- Decision: `EX_CONFIG` from `sysexits.h` for configuration errors.
- Reason: orchestrators and humans can tell a configuration error from a crash.
