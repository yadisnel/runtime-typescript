# Contract: `Promise`

Microtask semantics of 009.

### `Promise`

```ts
constructor(executor: (resolve: (v: T | PromiseLike<T>) => void, reject: (e: Error) => void) => void);
```

Rejection reasons are `Error` values (005). The types take any reason, as the official ones do; a promise rejected with
another value is rejected with a `TypeError` whose code is `ERR_BAD_CAST`, as `throw` does with it (JD-004).

### `Promise.prototype.then`

```ts
then<U = T, E = never>(ok?: (v: T) => U | PromiseLike<U>, err?: (e: Error) => E | PromiseLike<E>): Promise<U | E>;
```

Continuations run as microtasks in registration order (009 FR-005).

### `Promise.prototype.catch`

```ts
catch<E = never>(err: (e: Error) => E | PromiseLike<E>): Promise<T | E>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.prototype.finally`

```ts
finally(f: () => void): Promise<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.all`

```ts
static all<T extends readonly unknown[]>(values: T): Promise<{ -readonly [P in keyof T]: Awaited<T[P]> }>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.allSettled`

```ts
static allSettled<T extends readonly unknown[]>(values: T): Promise<{ -readonly [P in keyof T]: PromiseSettledResult<Awaited<T[P]>> }>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.any`

```ts
static any<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.race`

```ts
static race<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.resolve`

```ts
static resolve<T>(value: T | PromiseLike<T>): Promise<Awaited<T>>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.reject`

```ts
static reject<T = never>(reason: Error): Promise<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.withResolvers`

```ts
static withResolvers<T>(): { promise: Promise<T>; resolve: (v: T) => void; reject: (e: Error) => void };
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Promise.try`

```ts
static try<T, A extends unknown[]>(f: (...a: A) => T | PromiseLike<T>, ...args: A): Promise<Awaited<T>>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
