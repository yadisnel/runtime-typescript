# Research: 038 `rt:log`

## R1. One flusher thread

- Decision: a dedicated thread outside the cores.
- Reason: section 13.1; writes to a pipe or a file may block.
