# Contract: `rt:bytes`

Exports of `rt:bytes`.

### `Bytes`

```ts
private constructor();
```

Bytes that never change. There is no public constructor: `Bytes.from`, `Bytes.view`, `Bytes.concat`, `Bytes.empty` and the
other types of this module make them.

### `Bytes.from`

```ts
static from(src: Uint8Array | ArrayBuffer | string | readonly u8[]): Bytes;
```

A copy of the bytes of `src`. A string gives its UTF-8, with U+FFFD for each surrogate without its pair.

### `Bytes.view`

```ts
static view(src: Uint8Array): Bytes;
```

The bytes of `src` without a copy. Nobody may write them afterwards, through `src` or any other view of its buffer: in
development builds a write throws `TypeError` `ERR_VIEW_MUTATED`. `resize` and `transfer` of the buffer throw it in every
build.

### `Bytes.concat`

```ts
static concat(parts: readonly Bytes[]): Bytes;
```

The bytes of `parts`, one after another, in one copy.

### `Bytes.empty`

```ts
static empty(): Bytes;
```

No bytes.

### `Bytes.prototype.length`

```ts
readonly length: i64;
```

How many bytes there are.

### `Bytes.prototype.at`

```ts
at(i: i64): u8;
```

The byte at `i`. One that is negative or not under `length` throws `RangeError` `ERR_INDEX_RANGE`.

### `Bytes.prototype.slice`

```ts
slice(start?: i64, end?: i64): Bytes;
```

The bytes from `start` to before `end`, sharing the memory: O(1). A negative position counts from the end, and one out of
the bytes is the nearest end.

### `Bytes.prototype.equals`

```ts
equals(o: Bytes): boolean;
```

Whether both have the same bytes. It takes less time when they differ early: `constantTimeEquals` is for secrets.

### `Bytes.prototype.compare`

```ts
compare(o: Bytes): i32;
```

-1, 0 or 1 when these bytes go before those of `o`, are the same or go after. Bytes compare as numbers from 0 to 255, and
the beginning of a longer value goes before it.

### `Bytes.prototype.indexOf`

```ts
indexOf(needle: Bytes | u8, from?: i64): i64;
```

The first place of `needle` from `from` on, or -1. `from` counts as in `slice`. An empty `needle` is at `from`. The search
compares each byte a bounded number of times (two-way), and a single byte is looked for in blocks of 32.

### `Bytes.prototype.startsWith`

```ts
startsWith(p: Bytes): boolean;
```

Whether the first bytes are those of `p`.

### `Bytes.prototype.endsWith`

```ts
endsWith(p: Bytes): boolean;
```

Whether the last bytes are those of `p`.

### `Bytes.prototype.split`

```ts
split(sep: u8 | Bytes): Bytes[];
```

The parts between each `sep`, sharing the memory. An empty `sep` gives one part for each byte.

### `Bytes.prototype.toUint8Array`

```ts
toUint8Array(): Uint8Array<ArrayBuffer>;
```

A new array with a copy.

### `Bytes.prototype.asUint8Array`

```ts
asUint8Array(): Readonly<Uint8Array>;
```

An array over the same bytes, for the functions that take one. The guard of `Bytes.view` covers it.

### `Bytes.prototype.toText`

```ts
toText(fatal?: boolean): string;
```

The text of the UTF-8. Each wrong sequence is U+FFFD, or throws `TypeError` `ERR_ENCODING_INVALID_DATA` when `fatal`.

### `Bytes.prototype.toHex`

```ts
toHex(): string;
```

The hexadecimal digits, in lower case.

### `Bytes.prototype.toBase64`

```ts
toBase64(url?: boolean): string;
```

The base64 with its padding, or base64url without it when `url`.

### `BytesMut`

```ts
constructor(capacity?: i64);
```

A buffer that grows, with room for `capacity` bytes, 0 by default. One that is negative or above 2^48 throws `RangeError`
`ERR_INDEX_RANGE`.

### `BytesMut.prototype.length`

```ts
readonly length: i64;
```

How many bytes were written.

### `BytesMut.prototype.capacity`

```ts
readonly capacity: i64;
```

How many bytes it can hold before it moves them.

### `BytesMut.prototype.push`

```ts
push(b: u8): void;
```

Adds a byte: O(1) on average, since the room at least doubles when it is full.

### `BytesMut.prototype.append`

```ts
append(b: Bytes | Uint8Array | string): void;
```

Adds a copy of `b`. A string gives its UTF-8, as in `Bytes.from`.

### `BytesMut.prototype.reserve`

```ts
reserve(n: i64): void;
```

Makes room for `n` bytes more. A negative `n`, or a total above 2^48, throws `RangeError` `ERR_INDEX_RANGE`.

### `BytesMut.prototype.clear`

```ts
clear(): void;
```

Drops every byte and keeps the room.

### `BytesMut.prototype.truncate`

```ts
truncate(n: i64): void;
```

Keeps the first `n` bytes, or all of them when there are fewer. A negative `n` throws `RangeError` `ERR_INDEX_RANGE`.

### `BytesMut.prototype.set`

```ts
set(i: i64, b: u8): void;
```

Writes the byte at `i`, which has to be under `length`, or throws `RangeError` `ERR_INDEX_RANGE`.

### `BytesMut.prototype.freeze`

```ts
freeze(): Bytes;
```

The bytes as a `Bytes`, without a copy. The buffer is left empty and without room, and can be used again.

### `BytesMut.prototype.splitTo`

```ts
splitTo(n: i64): Bytes;
```

The first `n` bytes as a `Bytes`, without a copy; the buffer keeps the rest. An `n` that is negative or above `length`
throws `RangeError` `ERR_INDEX_RANGE`.

### `Reader`

```ts
constructor(src: Bytes);
```

Reads from the first byte of `src`, which it shares. A read past the end throws `RangeError` `ERR_UNEXPECTED_END` and leaves
`position` as it was. `le` in a name says that the lowest byte comes first, and `be` that the highest does.

### `Reader.prototype.remaining`

```ts
readonly remaining: i64;
```

How many bytes are left.

### `Reader.prototype.position`

```ts
position: i64;
```

The place of the next byte. Setting it to a negative place or past the end throws `RangeError` `ERR_INDEX_RANGE`.

### `Reader.prototype.u8`

```ts
u8(): u8;
```

An unsigned integer of 8 bits.

### `Reader.prototype.i8`

```ts
i8(): i32;
```

A signed integer of 8 bits.

### `Reader.prototype.u16le`

```ts
u16le(): u32;
```

An unsigned integer of 16 bits, the lowest byte first.

### `Reader.prototype.u16be`

```ts
u16be(): u32;
```

An unsigned integer of 16 bits, the highest byte first.

### `Reader.prototype.i16le`

```ts
i16le(): i32;
```

A signed integer of 16 bits, the lowest byte first.

### `Reader.prototype.i16be`

```ts
i16be(): i32;
```

A signed integer of 16 bits, the highest byte first.

### `Reader.prototype.u32le`

```ts
u32le(): u32;
```

An unsigned integer of 32 bits, the lowest byte first.

### `Reader.prototype.u32be`

```ts
u32be(): u32;
```

An unsigned integer of 32 bits, the highest byte first.

### `Reader.prototype.i32le`

```ts
i32le(): i32;
```

A signed integer of 32 bits, the lowest byte first.

### `Reader.prototype.i32be`

```ts
i32be(): i32;
```

A signed integer of 32 bits, the highest byte first.

### `Reader.prototype.u64le`

```ts
u64le(): u64;
```

An unsigned integer of 64 bits, the lowest byte first.

### `Reader.prototype.u64be`

```ts
u64be(): u64;
```

An unsigned integer of 64 bits, the highest byte first.

### `Reader.prototype.i64le`

```ts
i64le(): i64;
```

A signed integer of 64 bits, the lowest byte first.

### `Reader.prototype.i64be`

```ts
i64be(): i64;
```

A signed integer of 64 bits, the highest byte first.

### `Reader.prototype.f32le`

```ts
f32le(): f32;
```

A float of 32 bits, the lowest byte first.

### `Reader.prototype.f32be`

```ts
f32be(): f32;
```

A float of 32 bits, the highest byte first.

### `Reader.prototype.f64le`

```ts
f64le(): f64;
```

A float of 64 bits, the lowest byte first.

### `Reader.prototype.f64be`

```ts
f64be(): f64;
```

A float of 64 bits, the highest byte first.

### `Reader.prototype.varU64`

```ts
varU64(): u64;
```

An integer in unsigned LEB128, of up to ten bytes. One that does not fit in 64 bits throws `RangeError` `ERR_INT_RANGE`
and leaves `position` as it was.

### `Reader.prototype.varI64`

```ts
varI64(): i64;
```

An integer in LEB128 with the zig-zag encoding, with the errors of `varU64`.

### `Reader.prototype.bytes`

```ts
bytes(n: i64): Bytes;
```

The next `n` bytes, without a copy. A negative `n` throws `RangeError` `ERR_INDEX_RANGE`.

### `Reader.prototype.text`

```ts
text(n: i64): string;
```

The text of the next `n` bytes of UTF-8, with U+FFFD for each wrong sequence. A negative `n` throws as in `bytes`.

### `Reader.prototype.skip`

```ts
skip(n: i64): void;
```

Goes past `n` bytes. A negative `n` throws as in `bytes`.

### `Writer`

```ts
constructor(capacity?: i64);
```

Writes in a buffer that grows, with room for `capacity` bytes, as in `BytesMut`.

### `Writer.prototype.u8`

```ts
u8(v: u8): void;
```

Writes an unsigned integer of 8 bits.

### `Writer.prototype.i8`

```ts
i8(v: i32): void;
```

Writes a signed integer of 8 bits. One that does not fit throws `RangeError` `ERR_INT_RANGE`.

### `Writer.prototype.u16le`

```ts
u16le(v: u32): void;
```

Writes an unsigned integer of 16 bits, the lowest byte first. One that does not fit throws `RangeError` `ERR_INT_RANGE`.

### `Writer.prototype.u16be`

```ts
u16be(v: u32): void;
```

Writes an unsigned integer of 16 bits, the highest byte first. One that does not fit throws `RangeError` `ERR_INT_RANGE`.

### `Writer.prototype.i16le`

```ts
i16le(v: i32): void;
```

Writes a signed integer of 16 bits, the lowest byte first. One that does not fit throws `RangeError` `ERR_INT_RANGE`.

### `Writer.prototype.i16be`

```ts
i16be(v: i32): void;
```

Writes a signed integer of 16 bits, the highest byte first. One that does not fit throws `RangeError` `ERR_INT_RANGE`.

### `Writer.prototype.u32le`

```ts
u32le(v: u32): void;
```

Writes an unsigned integer of 32 bits, the lowest byte first.

### `Writer.prototype.u32be`

```ts
u32be(v: u32): void;
```

Writes an unsigned integer of 32 bits, the highest byte first.

### `Writer.prototype.i32le`

```ts
i32le(v: i32): void;
```

Writes a signed integer of 32 bits, the lowest byte first.

### `Writer.prototype.i32be`

```ts
i32be(v: i32): void;
```

Writes a signed integer of 32 bits, the highest byte first.

### `Writer.prototype.u64le`

```ts
u64le(v: u64): void;
```

Writes an unsigned integer of 64 bits, the lowest byte first.

### `Writer.prototype.u64be`

```ts
u64be(v: u64): void;
```

Writes an unsigned integer of 64 bits, the highest byte first.

### `Writer.prototype.i64le`

```ts
i64le(v: i64): void;
```

Writes a signed integer of 64 bits, the lowest byte first.

### `Writer.prototype.i64be`

```ts
i64be(v: i64): void;
```

Writes a signed integer of 64 bits, the highest byte first.

### `Writer.prototype.f32le`

```ts
f32le(v: f32): void;
```

Writes a float of 32 bits, the lowest byte first.

### `Writer.prototype.f32be`

```ts
f32be(v: f32): void;
```

Writes a float of 32 bits, the highest byte first.

### `Writer.prototype.f64le`

```ts
f64le(v: f64): void;
```

Writes a float of 64 bits, the lowest byte first.

### `Writer.prototype.f64be`

```ts
f64be(v: f64): void;
```

Writes a float of 64 bits, the highest byte first.

### `Writer.prototype.varU64`

```ts
varU64(v: u64): void;
```

Writes `v` in unsigned LEB128, in as few bytes as it takes.

### `Writer.prototype.varI64`

```ts
varI64(v: i64): void;
```

Writes `v` in LEB128 with the zig-zag encoding, short for the integers near 0.

### `Writer.prototype.bytes`

```ts
bytes(b: Bytes | Uint8Array): void;
```

Writes a copy of `b`.

### `Writer.prototype.text`

```ts
text(s: string): i64;
```

Writes the UTF-8 of `s`, as in `Bytes.from`, and returns how many bytes it has.

### `Writer.prototype.length`

```ts
readonly length: i64;
```

How many bytes were written.

### `Writer.prototype.finish`

```ts
finish(): Bytes;
```

The bytes as a `Bytes`, without a copy. The writer is left empty and can be used again.

### `constantTimeEquals`

```ts
function constantTimeEquals(a: Bytes | Uint8Array, b: Bytes | Uint8Array): boolean;
```

Whether both have the same bytes, in a time that depends only on the lengths.
