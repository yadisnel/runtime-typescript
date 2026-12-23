# Contract: collector parameters

| Parameter | Default | Setting |
| --- | --- | --- |
| Segment size | 1 MiB | fixed |
| Small object limit | 8 KiB | fixed |
| Heap growth factor | 1.0 | `gc.heap_growth` |
| Minimum collection threshold | 8 MiB | `gc.min_threshold` |
| Incremental slice | 1 ms | `gc.slice` |
| Card size | 512 bytes | fixed |
| First arena blocks | 1 KiB, 4 KiB and 16 KiB, one of each | fixed |
| Arena block size, from the fourth on | 64 KiB | `gc.arena_block`, a power of two from 32 KiB to 1 MiB |
| Dedicated arena block threshold | 16 KiB | fixed |
| Generations | on | fixed; off only to compare (T019) |
| Page size | 16 KiB | fixed |
| Pause budget, minor | 1 ms at 4 GiB live | SC-001 |
| Pause budget, major slice | 5 ms | SC-001 |
