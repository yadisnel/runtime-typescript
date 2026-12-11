# Research: 024 `rt:bytes`

## R1. Shared buffers

- Decision: `Bytes` holds a handle to an engine `temporary_buffer` or a collector-managed array, plus offset and length.
- Reason: the engine already shares receive buffers by reference; `Bytes` exposes that to TypeScript.
