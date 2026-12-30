# Contract: `JSON`

The language-core JSON; `rt:json` (026) adds typed parsing.

### `JSON.parse`

```ts
static parse(text: string, reviver?: (key: string, value: unknown) => unknown): unknown;
```

Returns a tagged JSON value (003 FR-015); `SyntaxError` with the position on malformed input; for typed parsing use `json.parse<T>` of `rt:json` (026).

### `JSON.stringify`

```ts
static stringify(value: unknown, replacer?: ((key: string, value: unknown) => unknown) | (string | i64)[] | null, space?: string | i32): string;
```

Generated per static type of `value` when no function replacer is given; output identical to ECMAScript, including key order (JD-011) and `toJSON`. The length of a list is the one it has before its first element is written: an element that a `toJSON` takes out is `null`, and one that it adds is not written. A value without a text, `undefined` or a function, throws `TypeError` with code `ERR_JSON_NO_TEXT` (JD-048). A value that holds itself throws `TypeError` with code `ERR_JSON_CYCLE`, and a `bigint` one with code `ERR_JSON_BIGINT`. An invalid `Date` is written `null`, without a call of its `toJSON`, which throws (JD-041).
