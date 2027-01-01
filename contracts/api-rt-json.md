# Contract: `rt:json`

Exports of `rt:json` under the namespace object `json` and the types `JsonValue`, `JsonObject`, `Codec`, `CodecOptions`.

### `json.parse`

```ts
function parse<T>(text: string | Bytes): T;
```

Parses and validates against `T` with a decoder generated from the type: unknown fields are ignored, missing required fields and wrong types throw `ValidationError` with the JSON path of each problem; numbers parse directly into `i32`, `i64` (exact beyond 2^53), `decimal` and `f64`. A `Date`, and a `Timestamp`, `PlainDate`, `PlainTime`, `PlainDateTime`, `ZonedDateTime` or `Duration` of `rt:time`, is read from the string that its `toJSON` writes, and another string is a problem with the code `format`. A `Date` also takes the same instant with another offset or without the thousandths of a second. A type that no text has, as a function or another class, is the error `validate::type` of the compiler.

### `json.tryParse`

```ts
function tryParse<T>(text: string | Bytes): Result<T, ValidationError | SyntaxError>;
```

the string of its `toJSON`.

### `json.stringify`

```ts
function stringify<T>(value: T, options?: { indent?: i32 | string; sortKeys?: boolean }): string;
```

Encoder generated from `T`; same output as `JSON.stringify` for the same value, with every `i64` digit written and `decimal` as a string.

### `json.stringifyBytes`

```ts
function stringifyBytes<T>(value: T): Bytes;
```

Writes UTF-8 directly into a buffer.

### `json.parseLines`

```ts
function parseLines<T>(source: ReadableStream<Uint8Array> | AsyncIterable<string>): AsyncIterable<T>;
```

The values of the lines of `source`, one by one (NDJSON). The texts are chunks of it, as the bytes, and not whole lines.

### `json.stringifyLines`

```ts
function stringifyLines<T>(items: AsyncIterable<T> | Iterable<T>): ReadableStream<Uint8Array>;
```

The text of each item as `json.stringify` writes it, each with `\n` after it, in UTF-8. Cancelling the stream ends `items`.

### `json.codec`

```ts
function codec<T>(options: CodecOptions<T>): Codec<T>;
```

Per-type options: `rename` (map of field names, typed by `keyof T`), `case` (`"camel" | "snake" | "kebab" | "pascal"`), `skip` (fields never serialized), `defaults` (values for missing fields), `unknownFields` (`"ignore" | "error"`). `rename` comes before `case`, and `case` keeps the `_` that a name starts with. A missing field takes its value from `defaults`, also when its type is required.

The decoder of `T` is made by the compiler and takes the names of the text as data; the names, the skipped fields and the text of the defaults are worked out once, when the codec is made. Two fields with the same name throw a `TypeError` with the code `ERR_JSON_CODEC`.

### `Codec.prototype.parse`

```ts
parse(text: string | Bytes): T;
```

The value that `text` has, with the names of the codec and with its defaults in the fields that are missing. Text that is
not JSON is a `SyntaxError`, and a value that is not a `T` a `ValidationError` whose pointers have the names of the text.

### `Codec.prototype.tryParse`

```ts
tryParse(text: string | Bytes): Result<T, ValidationError | SyntaxError>;
```

The same as `parse`, with those two errors in the `Err`.

### `Codec.prototype.stringify`

```ts
stringify(value: T): string;
```

The JSON of `value` with the names of the codec and without the fields of `skip`.

### `JsonValue`

```ts
type JsonValue = null | boolean | f64 | string | JsonValue[] | JsonObject;
```

The dynamic JSON tree; the run-time representation behind `JSON.parse`.

### `JsonObject`

```ts
class JsonObject { get(k: string): JsonValue | undefined; has(k: string): boolean; keys(): string[]; entries(): [string, JsonValue][]; size: i64; }
```

Insertion-ordered.

### `json.value`

```ts
function value(text: string | Bytes): JsonValue;
```

Parses into the dynamic tree.

### `json.pointer`

```ts
function pointer(v: JsonValue, path: string): JsonValue | undefined;
```

RFC 6901 JSON Pointer.

### `json.equals`

```ts
function equals(a: JsonValue, b: JsonValue): boolean;
```

Structural equality.

### `json.merge`

```ts
function merge(target: JsonValue, patch: JsonValue): JsonValue;
```

RFC 7396 merge patch.
