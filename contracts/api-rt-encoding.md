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

`SyntaxError` `ERR_BASE64`, with the position of the first character that does not belong. Without `strict`, ASCII white
space is skipped and the padding may be missing, whole or nothing. With `strict`, white space and bits left over that are
not zero are refused, and the standard alphabet needs its padding. With `url` the padding is always optional.

### `base32.encode`

```ts
function encode(data: Bytes | Uint8Array, options?: { pad?: boolean; alphabet?: "rfc4648" | "crockford" }): string;
```

In upper case. RFC 4648 has padding unless `pad` is `false`. The alphabet of Crockford has none.

### `base32.decode`

```ts
function decode(s: string, options?: { alphabet?: "rfc4648" | "crockford" }): Bytes;
```

`SyntaxError` `ERR_BASE32`, with the position. Both alphabets take upper and lower case. The padding of RFC 4648 may be
missing. In the alphabet of Crockford, which has no padding, hyphens are skipped, `O` is `0`, and `I` and `L` are `1`.

### `hex.encode`

```ts
function encode(data: Bytes | Uint8Array, upper?: boolean): string;
```

Two digits for each byte, in lower case unless `upper` is `true`.

### `hex.decode`

```ts
function decode(s: string): Bytes;
```

`SyntaxError` `ERR_HEX`, with the position. It takes upper and lower case.

### `url.encodeComponent`

```ts
function encodeComponent(s: string): string;
```

RFC 3986 unreserved set.

### `url.decodeComponent`

```ts
function decodeComponent(s: string): string;
```

The text whose escapes `s` has. An escape that is not of UTF-8 is a `URIError`, as in `decodeURIComponent`.

### `url.encodeForm`

```ts
function encodeForm(pairs: Iterable<readonly [string, string]>): string;
```

`application/x-www-form-urlencoded`.

### `url.decodeForm`

```ts
function decodeForm(s: string): [string, string][];
```

The pairs of a form in their order, repeated names included. `+` is a space, and an escape that is not of UTF-8 gives
U+FFFD.

### `csv.parse`

```ts
function parse<T>(text: string | Bytes, options?: CsvOptions<T>): T[];
```

The rows of RFC 4180, whose lines may end in CR LF, LF or CR. A line with nothing is no row. Options:

- `delimiter` and `quote`: one character each, `,` and `"` unless they are given.
- `header`: whether the first row has the names of the columns. It has them unless `columns` is given.
- `columns`: the properties of the columns, in place of the names of the header.
- `trim`: whether the fields without quotes lose the white space at their ends.

Each row is validated against `T`, whose properties are read from their texts. Columns with the same name are the
elements of one property, a list. A field with nothing and without
quotes is no value for a property that may have none. The `ValidationError` has the issues of every row, and their path
starts with the place of the row, from 0. A text that is not CSV and a row with more or fewer fields than there are
columns are a `SyntaxError` `ERR_CSV`, with the position.

### `csv.stringify`

```ts
function stringify<T>(rows: Iterable<T>, options?: CsvOptions<T>): string;
```

One line for each row, which ends in CR LF. The first has the names of the columns unless `header` is `false`. The columns
are the properties of `T` in the order of its declaration, or those of `columns`. A field has quotes when it needs them.
A property without a value is a field with nothing, and one with quotes where it is the only column: a line with nothing
is no row. A value that is no text, boolean nor finite number is a `TypeError`
`ERR_CSV_VALUE`.

### `csv.reader`

```ts
function reader<T>(source: ReadableStream<Uint8Array>, options?: CsvOptions<T>): AsyncIterable<T>;
```

The rows of a stream whose bytes are UTF-8, by the rules of `csv.parse`. Each row is read when it is asked for, and the memory
in use is that of one chunk and one row. The first row that is no `T` ends it with a `ValidationError`. The positions of the
errors count from the start of the stream. Leaving the loop cancels the stream. Bytes that are not UTF-8 are a `TypeError`.

### `csv.writer`

```ts
function writer<T>(options?: CsvOptions<T>): TransformStream<T, Uint8Array>;
```

The bytes of the text that `csv.stringify` makes of the rows that it takes. The line with the names of the columns goes out
without waiting for a row. A row without a form in CSV fails the stream with the `TypeError` `ERR_CSV_VALUE`.

### `msgpack.encode`

```ts
function encode<T>(value: T): Bytes;
```

The bytes of `value` in MessagePack 2.0, by a function that the compiler makes for `T`. Each value has the shortest form
that holds it whole:

- A `number` with no decimals and up to 53 bits, a native integer and a `bigint` of 64 bits are integers. An `f32` is a
  float of 32 bits, and any other `number` is one of 64 bits. `NaN` has one form of each width.
- `Bytes` and `Uint8Array` are data, and a `Date` is the timestamp extension.
- An array and a tuple are arrays. Any other object is a map with its own enumerable properties, in their order. A
  property that holds `undefined` is left out. In an array it is nil, as `null`.

A function, a symbol, a promise, a `bigint` of more than 64 bits, a `Date` that is no instant and a value with more than
64 levels are a `TypeError` `ERR_MSGPACK_VALUE`.

### `msgpack.decode`

```ts
function decode<T>(data: Bytes | Uint8Array): T;
```

The `T` that `data` is, checked with the validator of `T`, which throws a `ValidationError`. Besides the types of
`rt:validate`, `T` can have `Bytes` for data, which are a view of `data`, and `Date` for a timestamp, whose fractions of a
millisecond are dropped. An `i64` or a `u64` takes any integer of its range. In an `unknown`, an integer that a `number`
does not hold is a `bigint`.

Bytes that are not one whole value are a `SyntaxError` `ERR_MSGPACK`, with the position: a value that ends before its last
byte, bytes after it, another extension, a key that is no text, a text that is not UTF-8 or more than 64 levels.

### `protobuf.schema`

```ts
function schema<M>(protoSource: string): ProtoSchema<M>;
```

The schema of the message `M` of a `.proto` file of proto3, whose text is a literal or a constant, or what `comptime`
reads. The compiler reads the text, and the program has only the numbers, the types and the names of the fields. The
message is the one with the name of the type `M`. In a file with only one message that is in no other, the type may have
any name. A file has no imports, and its options and services are not used.

`M` has a property for each field, with its name in JSON:

- A `double` or a `float` is a `number` or a native float. An integer or an enum is a `number` or a native integer, which
  for 64 bits has every digit. A `bytes` is `Bytes`.
- A `repeated` field is an array, and a `map` is an array of pairs of a key and a value.
- A message, an `optional` field and a member of a `oneof` are optional properties.

A text that is no schema, one that is not known when the program is checked and a type without these properties do not
compile (`encoding::proto`). `rt check` does not run `comptime`, so `rt build` reports what is wrong in the text that it
reads, at the call of `schema`.

### `protobuf.encode`

```ts
function encode<M>(schema: ProtoSchema<M>, message: M): Bytes;
```

The bytes of `message`: its fields by their numbers, and then the unknown ones that `decode` kept for that object. A field
without presence is not written when it has the value of its type by default, and `NaN` has one form. Two members of a `oneof`, more than 64
levels and an integer out of the range of its field are a `TypeError` `ERR_PROTOBUF_VALUE`.

### `protobuf.decode`

```ts
function decode<M>(schema: ProtoSchema<M>, data: Bytes | Uint8Array): M;
```

The message that `data` is, checked with the validator of `M`, which throws a `ValidationError`. A field that is not
in the bytes has the value of its type by default, or no value when it is optional. The last value of a field stays, and
the pieces of a message are joined. The unknown fields of a message, and those with the bytes of another type, stay with
its object, and `encode` writes them again; a copy of the object does not have them.

Bytes that are not a message are a `SyntaxError` `ERR_PROTOBUF`, with the position: a value that ends before its last byte,
an integer of more than ten bytes, a text that is not UTF-8, a field without a number or more than 64 levels.

### `utf16.encode`

```ts
function encode(s: string, order?: "le" | "be"): Bytes;
```

Two bytes for each code unit, the low one first unless `order` is `"be"`, with no byte order mark. A surrogate without its
pair is written as it is.

### `utf16.decode`

```ts
function decode(b: Bytes | Uint8Array, order?: "le" | "be"): string;
```

The text of `encode`. A byte order mark is a character as any other. An odd number of bytes is a `SyntaxError` `ERR_UTF16`.
