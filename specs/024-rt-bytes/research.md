# Research: 024 `rt:bytes`

## R1. Shared buffers

- Decision: `Bytes` holds an array of the collector, plus offset and length. What the engine receives is read into such an
  array, lent to it as a `temporary_buffer` (D-082).
- Reason: the elements of an array follow a preamble that the collector reads, which the memory of the engine does not
  have, and an arena runs no finalizers that could release that memory.
