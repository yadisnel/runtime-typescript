# Research: 031 `rt:fs`

## R1. The engine's file layer

- Decision: reuse `file.rs`, `fstream.rs` and the I/O queues of the engine.
- Reason: they already schedule disk I/O per core with fair queueing.
