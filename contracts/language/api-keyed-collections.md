# Contract: `Map`, `Set` and weak references

Per-core objects; they cross cores only as copies (030). `Map` and `Set` are in `std/lang/collections.ts`; `WeakMap`,
`WeakSet`, `WeakRef` and `FinalizationRegistry`, in `std/lang/weak.ts`. A symbol can be a key of those four, except one
of `Symbol.for`, which throws `TypeError` where a key, a target or a token is kept.

### `Map`

```ts
constructor(entries?: Iterable<readonly [K, V]>);
```

Insertion-ordered hash table; keys compared with SameValueZero.

### `Map.prototype.get`

```ts
get(key: K): V | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.set`

```ts
set(key: K, value: V): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.has`

```ts
has(key: K): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.delete`

```ts
delete(key: K): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.clear`

```ts
clear(): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.size`

```ts
readonly size: i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.forEach`

```ts
forEach(f: (v: V, k: K, m: Map<K, V>) => void): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.keys`

```ts
keys(): MapIterator<K>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.values`

```ts
values(): MapIterator<V>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.prototype.entries`

```ts
entries(): MapIterator<[K, V]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Map.groupBy`

```ts
static groupBy<K, T>(items: Iterable<T>, key: (v: T, i: i64) => K): Map<K, T[]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set`

```ts
constructor(values?: Iterable<T>);
```

Insertion-ordered hash set.

### `Set.prototype.add`

```ts
add(value: T): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.has`

```ts
has(value: T): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.delete`

```ts
delete(value: T): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.clear`

```ts
clear(): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.size`

```ts
readonly size: i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.forEach`

```ts
forEach(f: (v: T, v2: T, s: Set<T>) => void): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.keys`

```ts
keys(): SetIterator<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.values`

```ts
values(): SetIterator<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.entries`

```ts
entries(): SetIterator<[T, T]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.union`

```ts
union<U>(other: ReadonlySetLike<U>): Set<T | U>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.intersection`

```ts
intersection<U>(other: ReadonlySetLike<U>): Set<T & U>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.difference`

```ts
difference<U>(other: ReadonlySetLike<U>): Set<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.symmetricDifference`

```ts
symmetricDifference<U>(other: ReadonlySetLike<U>): Set<T | U>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.isSubsetOf`

```ts
isSubsetOf(other: ReadonlySetLike<unknown>): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.isSupersetOf`

```ts
isSupersetOf(other: ReadonlySetLike<unknown>): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Set.prototype.isDisjointFrom`

```ts
isDisjointFrom(other: ReadonlySetLike<unknown>): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakMap.prototype.get`

```ts
get(key: K): V | undefined;
```

Keys are objects and functions; an entry dies with its key (011 FR-011). An entry whose key is a function dies
with the variables that the function captured, and it stays when there are none.

### `WeakMap.prototype.set`

```ts
set(key: K, value: V): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakMap.prototype.has`

```ts
has(key: K): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakMap.prototype.delete`

```ts
delete(key: K): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakSet.prototype.add`

```ts
add(value: T): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakSet.prototype.has`

```ts
has(value: T): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakSet.prototype.delete`

```ts
delete(value: T): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `WeakRef.prototype.deref`

```ts
deref(): T | undefined;
```

Per-core; a `WeakRef` cannot cross cores. The target stays alive until the task that made the `WeakRef` or read it ends.

### `FinalizationRegistry.prototype.register`

```ts
register(target: object, held: T, token?: object): void;
```

Callbacks run in microtasks of the core after the mark, never inside an allocation (011 FR-011). What a callback throws
is an unhandled rejection. A registry that nothing reaches calls nothing. `target` and `token` may be
functions; a `held` that is the target throws `TypeError`.

### `FinalizationRegistry.prototype.unregister`

```ts
unregister(token: object): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
