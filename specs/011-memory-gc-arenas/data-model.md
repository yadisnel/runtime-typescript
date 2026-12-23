# Data model: 011 Memory, collector and arenas

| Structure | Fields |
| --- | --- |
| Segment | base address, size 1 MiB (more for one object over 1 MiB), free pages of 16 KiB, run of each page |
| Run of pages | size class or large, cell size, free list, bump index, cells in use, sweep state, cards |
| Cards | one byte per 512 bytes of each run, and the list of the dirty ones |
| Arena | list of blocks, each with its size, its bytes in use and the block before it at its start, bump pointer, end, the size of the next block, the arena around it |
| Arena pool | for each size of block, the free ones; the 1 MiB chunks, each cut in blocks of one size |
| Type info | type id, size, pointer offsets; bit 0 of an offset says that the slot may hold something else, or a pointer into an object. Every type of array has one, with the same size and offsets |
| Finalizer entry | object, finalizer function |
| Weak cell | key, value, notice |

The mark, the generation and the size class of an object are in its header (010 FR-001): flags `MARK` and `OLD`, and the
size class plus 1 in the collector's 16 bits, 0 for a large object. A cell with the type id 0 is free, and its second word
links to the next free one.
