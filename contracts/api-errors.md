# Contract: error classes

Available as globals. The `cause` is any value, as in ECMAScript: `"cause" in error` says whether the error has one, also
when it is `undefined`. Every subclass accepts `(message?: string, options?: { cause?: unknown })`.

### `Error`

```ts
declare class Error { constructor(message?: string, options?: { cause?: unknown }); name: string; message: string; readonly stack?: string; cause?: unknown; code?: string; static stackTraceLimit: i32; }
```

Base class. `stack` is computed on first read.

### `Error.prototype.toString`

```ts
toString(): string;
```

`name` and `message` joined by `": "`, or one of them when the other is empty.

### `Error.stackTraceLimit`

```ts
static stackTraceLimit: i32;
```

Number of frames captured; default 32.

### `TypeError`

```ts
declare class TypeError extends Error {}
```

Wrong type of value at run time (checked casts, null assertions).

### `RangeError`

```ts
declare class RangeError extends Error {}
```

Value out of range (overflow, index gaps, stack overflow).

### `SyntaxError`

```ts
declare class SyntaxError extends Error {}
```

Parse failures (`JSON.parse`, `RegExp`).

### `ReferenceError`

```ts
declare class ReferenceError extends Error {}
```

Access in the temporal dead zone (`ERR_TDZ`).

### `URIError`

```ts
declare class URIError extends Error {}
```

Malformed URI sequences in `decodeURIComponent` and its relatives.

### `EvalError`

```ts
declare class EvalError extends Error {}
```

Exists for compatibility; nothing in rt throws it.

### `AggregateError`

```ts
declare class AggregateError extends Error { constructor(errors: Iterable<Error>, message?: string, options?: { cause?: unknown }); errors: Error[]; }
```

Several errors, as thrown by `Promise.any`.

### `SuppressedError`

```ts
declare class SuppressedError extends Error { constructor(error: Error, suppressed: Error, message?: string); error: Error; suppressed: Error; }
```

An error thrown while disposing a resource of `using` during another error.
