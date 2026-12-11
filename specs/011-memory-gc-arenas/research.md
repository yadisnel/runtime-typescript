# Research: 011 Memory, collector and arenas

## R1. Non-moving with conservative roots

- Decision: D-019.
- Reason: conservative stack roots forbid moving objects they reference; a non-moving collector avoids the problem
  entirely. WebKit's Riptide collector and Immix-style sticky mark bits show that a non-moving generational design
  reaches short pauses.

## R2. Arenas from escape analysis

- Decision: request arenas fed by 008, released by the engine's task-end hook.
- Reason: section 5.2; most web request data dies with the request.

## R3. Size classes

- Decision: 16-byte steps to 128 bytes, then 12.5 % steps to 8 KiB, as common in modern allocators (mimalloc uses
  similar steps).
- Reason: bounded internal fragmentation with few classes.
