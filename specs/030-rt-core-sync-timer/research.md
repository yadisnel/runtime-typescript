# Research: 030 `rt:core`, `rt:sync` and `rt:timer`

## R1. Copy, do not share

- Decision: values cross cores by copy or move, checked by type.
- Reason: principle II; Seastar's `submit_to` follows the same rule.
