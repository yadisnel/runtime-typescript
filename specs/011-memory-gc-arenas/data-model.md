# Data model: 011 Memory, collector and arenas

| Structure | Fields |
| --- | --- |
| Segment | base address, size 1 MiB, page kind (small class, large), owning core |
| Page (small) | size class, free list, mark bitmap, live count, sweep state |
| Large object | header, size, mark bit, generation bit |
| Card table | one byte per 512 bytes of old-generation pages |
| Arena | list of blocks, bump pointer, end, owning task |
| Type info | type id, size, pointer offsets |
| Finalizer entry | object, finalizer function |
