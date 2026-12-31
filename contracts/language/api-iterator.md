# Contract: Iterator helpers

ES2025 iterator helpers.

### `Iterator.from`

```ts
static from<T>(value: Iterator<T> | Iterable<T>): IteratorObject<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.map`

```ts
map<U>(f: (v: T, i: number) => U): IteratorObject<U>;
```

Fused into a single loop when the chain is visible to the compiler.

### `Iterator.prototype.filter`

```ts
filter(f: (v: T, i: number) => boolean): IteratorObject<T>;
```

Fused into a single loop when the chain is visible to the compiler.

### `Iterator.prototype.take`

```ts
take(n: number): IteratorObject<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.drop`

```ts
drop(n: number): IteratorObject<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.flatMap`

```ts
flatMap<U>(f: (v: T, i: number) => Iterator<U> | Iterable<U>): IteratorObject<U>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.reduce`

```ts
reduce<U>(f: (acc: U, v: T, i: number) => U, initial: U): U;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.toArray`

```ts
toArray(): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.forEach`

```ts
forEach(f: (v: T, i: number) => void): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.some`

```ts
some(f: (v: T, i: number) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.every`

```ts
every(f: (v: T, i: number) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Iterator.prototype.find`

```ts
find(f: (v: T, i: number) => boolean): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
