# Contract: `rt:encoding`

Exports of `rt:encoding` as namespace objects `base64`, `base32`, `hex`, `url`, `csv`, `msgpack`, `protobuf`, `utf16`.

### `base64.encode`

```ts
function encode(data: Bytes | Uint8Array | string, options?: { url?: boolean; pad?: boolean }): string;
```

RFC 4648.

### `base64.decode`

```ts
function decode(s: string, options?: { url?: boolean; strict?: boolean }): Bytes;
```

`SyntaxError` `ERR_BASE64`.

### `base32.encode`

```ts
function encode(data: Bytes | Uint8Array, options?: { pad?: boolean; alphabet?: "rfc4648" | "crockford" }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `base32.decode`

```ts
function decode(s: string, options?: { alphabet?: "rfc4648" | "crockford" }): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hex.encode`

```ts
function encode(data: Bytes | Uint8Array, upper?: boolean): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hex.decode`

```ts
function decode(s: string): Bytes;
```

`SyntaxError` `ERR_HEX`.

### `url.encodeComponent`

```ts
function encodeComponent(s: string): string;
```

RFC 3986 unreserved set.

### `url.decodeComponent`

```ts
function decodeComponent(s: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `url.encodeForm`

```ts
function encodeForm(pairs: Iterable<readonly [string, string]>): string;
```

`application/x-www-form-urlencoded`.

### `url.decodeForm`

```ts
function decodeForm(s: string): [string, string][];
```

Behaviour as described; errors carry the stable codes of this specification.

### `csv.parse`

```ts
function parse<T>(text: string | Bytes, options?: CsvOptions<T>): T[];
```

RFC 4180 with options `delimiter`, `quote`, `header` (`true` maps columns to fields of `T` by name), `columns`, `trim`; each row is validated against `T` (048).

### `csv.stringify`

```ts
function stringify<T>(rows: Iterable<T>, options?: CsvOptions<T>): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `csv.reader`

```ts
function reader<T>(source: ReadableStream<Uint8Array>, options?: CsvOptions<T>): AsyncIterable<T>;
```

Streaming.

### `csv.writer`

```ts
function writer<T>(options?: CsvOptions<T>): TransformStream<T, Uint8Array>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `msgpack.encode`

```ts
function encode<T>(value: T): Bytes;
```

Encoder generated per type; MessagePack specification 2.0 with the timestamp extension.

### `msgpack.decode`

```ts
function decode<T>(data: Bytes | Uint8Array): T;
```

Validated decoding.

### `protobuf.schema`

```ts
function schema<M>(protoSource: string): ProtoSchema<M>;
```

Takes the text of a `.proto` file (proto3), usually from a `comptime` read; generates the message types and codecs at build time.

### `protobuf.encode`

```ts
function encode<M>(schema: ProtoSchema<M>, message: M): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `protobuf.decode`

```ts
function decode<M>(schema: ProtoSchema<M>, data: Bytes | Uint8Array): M;
```

Unknown fields kept for re-encoding.

### `utf16.encode`

```ts
function encode(s: string, order?: "le" | "be"): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `utf16.decode`

```ts
function decode(b: Bytes | Uint8Array, order?: "le" | "be"): string;
```

Behaviour as described; errors carry the stable codes of this specification.
