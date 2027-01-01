# Contract: string representation

| Field | Size | Meaning |
| --- | --- | --- |
| header | 8 bytes | Collector header |
| byte length | 4 bytes | Length of the WTF-8 bytes |
| UTF-16 length | 4 bytes | Value of `length` |
| flags | 4 bytes | bit 0 ASCII, bit 1 has lone surrogates, bit 2 interned, bit 3 index built, bit 4 UTF-16 units kept by the core for the next search |
| hash | 4 bytes | Lazily computed, 0 means not yet |
| index | 8 bytes | Pointer to the object of the UTF-16 index, or null: after its header, for every 64 code units, the `u32` byte offset and the `u32` UTF-16 position of the code point that holds the unit |
| bytes | byte length | WTF-8 data, not NUL-terminated |

Literals and `comptime` strings use the same layout in read-only memory with flags and hash precomputed and the
collector header marking them immortal. A literal that is not ASCII and has more than 64 code units carries its index;
nothing builds one for read-only memory. The runtime builds the index of a longer string on its first indexed read, always in
the heap, because a string of an arena can be read inside another arena that ends first.
