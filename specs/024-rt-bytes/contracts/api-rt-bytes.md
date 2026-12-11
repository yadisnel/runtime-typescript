# Contract: `rt:bytes`

Exports of `rt:bytes`.

### `Bytes`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.from`

```ts
static from(src: Uint8Array | ArrayBuffer | string | readonly u8[]): Bytes;
```

Copies once; strings as UTF-8.

### `Bytes.view`

```ts
static view(src: Uint8Array): Bytes;
```

No copy; the source must not be written afterwards (checked in development builds).

### `Bytes.concat`

```ts
static concat(parts: readonly Bytes[]): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.empty`

```ts
static empty(): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.at`

```ts
at(i: i64): u8;
```

`ERR_INDEX_RANGE`.

### `Bytes.prototype.slice`

```ts
slice(start?: i64, end?: i64): Bytes;
```

O(1): shares the buffer.

### `Bytes.prototype.equals`

```ts
equals(o: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.compare`

```ts
compare(o: Bytes): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.indexOf`

```ts
indexOf(needle: Bytes | u8, from?: i64): i64;
```

memchr and two-way search.

### `Bytes.prototype.startsWith`

```ts
startsWith(p: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.endsWith`

```ts
endsWith(p: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.split`

```ts
split(sep: u8 | Bytes): Bytes[];
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.toUint8Array`

```ts
toUint8Array(): Uint8Array;
```

Copies.

### `Bytes.prototype.asUint8Array`

```ts
asUint8Array(): Readonly<Uint8Array>;
```

A read-only view.

### `Bytes.prototype.toText`

```ts
toText(fatal?: boolean): string;
```

UTF-8 decoding; invalid sequences become U+FFFD unless `fatal`.

### `Bytes.prototype.toHex`

```ts
toHex(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bytes.prototype.toBase64`

```ts
toBase64(url?: boolean): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut`

```ts
constructor(capacity?: i64);
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.capacity`

```ts
readonly capacity: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.push`

```ts
push(b: u8): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.append`

```ts
append(b: Bytes | Uint8Array | string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.reserve`

```ts
reserve(n: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.truncate`

```ts
truncate(n: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.set`

```ts
set(i: i64, b: u8): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BytesMut.prototype.freeze`

```ts
freeze(): Bytes;
```

O(1): ownership moves to the `Bytes`.

### `BytesMut.prototype.splitTo`

```ts
splitTo(n: i64): Bytes;
```

Takes the first `n` bytes out in O(1).

### `Reader`

```ts
constructor(src: Bytes);
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.remaining`

```ts
readonly remaining: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.position`

```ts
position: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u8`

```ts
u8(): u8;
```

`RangeError` `ERR_UNEXPECTED_END` past the end, for every read.

### `Reader.prototype.i8`

```ts
i8(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u16le`

```ts
u16le(): u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u16be`

```ts
u16be(): u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i16le`

```ts
i16le(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i16be`

```ts
i16be(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u32le`

```ts
u32le(): u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u32be`

```ts
u32be(): u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i32le`

```ts
i32le(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i32be`

```ts
i32be(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u64le`

```ts
u64le(): u64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.u64be`

```ts
u64be(): u64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i64le`

```ts
i64le(): i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.i64be`

```ts
i64be(): i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.f32le`

```ts
f32le(): f32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.f32be`

```ts
f32be(): f32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.f64le`

```ts
f64le(): f64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.f64be`

```ts
f64be(): f64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.varU64`

```ts
varU64(): u64;
```

LEB128.

### `Reader.prototype.varI64`

```ts
varI64(): i64;
```

Zig-zag LEB128.

### `Reader.prototype.bytes`

```ts
bytes(n: i64): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.text`

```ts
text(n: i64): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Reader.prototype.skip`

```ts
skip(n: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer`

```ts
constructor(capacity?: i64);
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u8`

```ts
u8(v: u8): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i8`

```ts
i8(v: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u16le`

```ts
u16le(v: u32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u16be`

```ts
u16be(v: u32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i16le`

```ts
i16le(v: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i16be`

```ts
i16be(v: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u32le`

```ts
u32le(v: u32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u32be`

```ts
u32be(v: u32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i32le`

```ts
i32le(v: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i32be`

```ts
i32be(v: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u64le`

```ts
u64le(v: u64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.u64be`

```ts
u64be(v: u64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i64le`

```ts
i64le(v: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.i64be`

```ts
i64be(v: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.f32le`

```ts
f32le(v: f32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.f32be`

```ts
f32be(v: f32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.f64le`

```ts
f64le(v: f64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.f64be`

```ts
f64be(v: f64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.varU64`

```ts
varU64(v: u64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.varI64`

```ts
varI64(v: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.bytes`

```ts
bytes(b: Bytes | Uint8Array): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.text`

```ts
text(s: string): i64;
```

Writes UTF-8 and returns the byte count.

### `Writer.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Writer.prototype.finish`

```ts
finish(): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `constantTimeEquals`

```ts
function constantTimeEquals(a: Bytes | Uint8Array, b: Bytes | Uint8Array): boolean;
```

Runs in time that depends only on the lengths.
