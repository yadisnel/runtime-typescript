# Contract: collector parameters

| Parameter | Default | Setting |
| --- | --- | --- |
| Segment size | 1 MiB | fixed |
| Small object limit | 8 KiB | fixed |
| Heap growth factor | 1.0 | `gc.heap_growth` |
| Minimum collection threshold | 8 MiB | `gc.min_threshold` |
| Bytes that minor collections may keep before a major one, at least | an eighth of the minimum threshold | fixed |
| Incremental slice | 1 ms | `gc.slice` |
| Slice of a major collection while the program allocates | two incremental slices for each MiB | fixed |
| Card size | 64 bytes | fixed |
| First arena blocks | 1,040 bytes, 512 bytes, 2 KiB and 8 KiB, one of each | fixed |
| Arena block size, from the fifth on | 64 KiB | `gc.arena_block`, a power of two from 32 KiB to 1 MiB |
| Start of an arena block, which holds no object | 16 bytes | fixed |
| Dedicated arena block threshold | 16 KiB | fixed |
| Generations | on | fixed; off only to compare |
| Page size | 16 KiB | fixed |
| Pause budget, minor | 1 ms at 4 GiB live | target |
| Pause budget, major slice | 5 ms | target |
