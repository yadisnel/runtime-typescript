# Research: 037 `rt:redis`, `rt:cache` and `rt:nats`

## R1. Automatic pipelining

- Decision: batch commands issued in the same reactor tick on one connection.
- Reason: amortizes system calls without changing the API.
