# Contract: `Object`, `Function` and `Symbol`

Only the members compatible with fixed shapes; the rest are rejected by 003.

### `Object.keys`

```ts
static keys<T extends object>(o: T): (keyof T & string)[];
```

Static array in declaration order (003 FR-023).

### `Object.values`

```ts
static values<T extends object>(o: T): T[keyof T][];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Object.entries`

```ts
static entries<T extends object>(o: T): [keyof T & string, T[keyof T]][];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Object.freeze`

```ts
static freeze<T>(o: T): Readonly<T>;
```

Type-only: writes are already impossible through the readonly type.

### `Object.isFrozen`

```ts
static isFrozen(o: object): boolean;
```

True for values created by `freeze`, `as const` literals and `comptime` results.

### `Object.is`

```ts
static is(a: unknown, b: unknown): boolean;
```

SameValue.

### `Object.hasOwn`

```ts
static hasOwn<T extends object>(o: T, key: string): boolean;
```

Accepted when `key` is a literal or the object is a `JSON.parse` value.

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
