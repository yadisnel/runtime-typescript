# Contract: `Object`, `Function` and `Symbol`

Only the members compatible with fixed shapes; the rest are rejected by 003.

### `Object.keys`

```ts
static keys(o: object): string[];
```

A new array with the names of the properties the object holds, in declaration order (003 FR-023). An optional property
that is absent is not in it. The elements are `string`, as in TypeScript: the object may be of a type with more
properties than the one the program sees.

### `Object.values`

```ts
static values<T extends object>(o: T): T[keyof T][];
```

The values in the order of `keys`. A property the type does not name whose value is of no type of the elements throws
`TypeError` `ERR_BAD_CAST` (JD-026).

### `Object.entries`

```ts
static entries<T extends object>(o: T): [string, T[keyof T]][];
```

The pairs of `keys` and `values`, with the error of `values`.

### `Object.freeze`

```ts
static freeze<T>(o: T): Readonly<T>;
```

Gives the same object. Its type refuses a write, and the running program does not check one made through another name
of the object (JD-027).

### `Object.isFrozen`

```ts
static isFrozen(o: unknown): boolean;
```

True for an object given to `freeze`, for the result of a `comptime`, for a function (JD-028) and for a value that is no
object. An `as const` literal is not frozen, as in JavaScript.

### `Object.is`

```ts
static is(a: unknown, b: unknown): boolean;
```

SameValue.

### `Object.hasOwn`

```ts
static hasOwn(o: object, key: PropertyKey): boolean;
```

Whether the object holds a property that `Object.keys` gives with that name, or `key` is `"length"` and it is a list.

### `Function.prototype.call`

```ts
call(thisArg: This, ...args: A): R;
```

Direct call.

### `Function.prototype.apply`

```ts
apply(thisArg: This, args: A): R;
```

Accepted when `args` is a tuple of the parameter types.

### `Function.prototype.bind`

```ts
bind(thisArg: This, ...args: Partial<A>): (...rest: unknown[]) => R;
```

Creates a closure.

### `Function.prototype.name`

```ts
readonly name: string;
```

Compile-time constant.

### `Function.prototype.length`

```ts
readonly length: i32;
```

Compile-time constant.

### `Symbol.iterator`

```ts
readonly iterator: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.asyncIterator`

```ts
readonly asyncIterator: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.dispose`

```ts
readonly dispose: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.asyncDispose`

```ts
readonly asyncDispose: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.toStringTag`

```ts
readonly toStringTag: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.hasInstance`

```ts
readonly hasInstance: unique symbol;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Symbol.prototype.description`

```ts
readonly description: string | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
