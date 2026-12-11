# Research: 034 `rt:http` client

## R1. Pools per core

- Decision: one pool per origin per core.
- Reason: principle II; a shared pool would need locks.
