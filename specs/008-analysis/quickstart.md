# Quickstart: 008 Analysis

```sh
cargo test -p rtc-analysis
rt build --explain src/routes/api/users/[id].ts:12
RT_ANALYSIS_DUMP=escape rt build    # writes .rt/analysis/escape.txt
```
