# Contract: string representation

| Field | Size | Meaning |
| --- | --- | --- |
| header | 8 bytes | Collector header (011) |
| byte length | 4 bytes | Length of the WTF-8 bytes |
| UTF-16 length | 4 bytes | Value of `length` |
| flags | 4 bytes | bit 0 ASCII, bit 1 has lone surrogates, bit 2 interned, bit 3 index built |
| hash | 4 bytes | Lazily computed, 0 means not yet |
| index | 8 bytes | Pointer to the UTF-16 index, or null: for every 64 code units, the `u32` byte offset and the `u32` UTF-16 position of the code point that holds the unit |
| bytes | byte length | WTF-8 data, not NUL-terminated |

Literals and `comptime` strings use the same layout in read-only memory with flags and hash precomputed and the
collector header marking them immortal.
