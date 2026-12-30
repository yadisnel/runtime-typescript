# Contract: `Array`

Arrays of rt have no holes (003); indexes and lengths are `i64`.

### `Array.isArray`

```ts
static isArray(value: unknown): value is unknown[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.from`

```ts
static from<T, U = T>(items: Iterable<T> | ArrayLike<T>, map?: (v: T, i: i64) => U): U[];
```

Builds an array; `ArrayLike` is accepted for `{ length: n }` with a mapping function (the replacement for `new Array(n)`).

### `Array.fromAsync`

```ts
static fromAsync<T>(items: AsyncIterable<T> | Iterable<T | Promise<T>>): Promise<T[]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.of`

```ts
static of<T>(...items: T[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.length`

```ts
length: i64;
```

UTF-free element count; writing a larger value throws `ERR_INDEX_GAP` (003 FR-018); a smaller value truncates.

### `Array.prototype.at`

```ts
at(index: i64): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.concat`

```ts
concat(...items: (T | readonly T[])[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests. An item that is an array adds its elements, so an
array of other elements is refused even where it is itself a `T` (`strict::concat-elements`, 003).

### `Array.prototype.copyWithin`

```ts
copyWithin(target: i64, start: i64, end?: i64): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.entries`

```ts
entries(): ArrayIterator<[i64, T]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.every`

```ts
every(pred: (v: T, i: i64, a: T[]) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.fill`

```ts
fill(value: T, start?: i64, end?: i64): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.filter`

```ts
filter(pred: (v: T, i: i64, a: T[]) => boolean): T[];
```

Inlined with its callback when the callback is a literal (008).

### `Array.prototype.find`

```ts
find(pred: (v: T, i: i64, a: T[]) => boolean): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findIndex`

```ts
findIndex(pred: (v: T, i: i64, a: T[]) => boolean): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findLast`

```ts
findLast(pred: (v: T, i: i64, a: T[]) => boolean): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findLastIndex`

```ts
findLastIndex(pred: (v: T, i: i64, a: T[]) => boolean): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.flat`

```ts
flat<D extends i32 = 1>(depth?: D): FlatArray<T[], D>[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.flatMap`

```ts
flatMap<U>(f: (v: T, i: i64, a: T[]) => U | readonly U[]): U[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.forEach`

```ts
forEach(f: (v: T, i: i64, a: T[]) => void): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.includes`

```ts
includes(value: T, from?: i64): boolean;
```

SameValueZero comparison.

### `Array.prototype.indexOf`

```ts
indexOf(value: T, from?: i64): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.join`

```ts
join(separator?: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.keys`

```ts
keys(): ArrayIterator<i64>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.lastIndexOf`

```ts
lastIndexOf(value: T, from?: i64): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.map`

```ts
map<U>(f: (v: T, i: i64, a: T[]) => U): U[];
```

Inlined with its callback when the callback is a literal (008).

### `Array.prototype.pop`

```ts
pop(): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.push`

```ts
push(...items: T[]): i64;
```

Amortized O(1).

### `Array.prototype.reduce`

```ts
reduce<U>(f: (acc: U, v: T, i: i64, a: T[]) => U, initial: U): U;
```

The overload without an initial value is accepted with `T` as the accumulator type.

### `Array.prototype.reduceRight`

```ts
reduceRight<U>(f: (acc: U, v: T, i: i64, a: T[]) => U, initial: U): U;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.reverse`

```ts
reverse(): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.shift`

```ts
shift(): T | undefined;
```

O(n), as in engines.

### `Array.prototype.slice`

```ts
slice(start?: i64, end?: i64): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.some`

```ts
some(pred: (v: T, i: i64, a: T[]) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.sort`

```ts
sort(compare?: (a: T, b: T) => f64): this;
```

Stable; without a comparator, UTF-16 order of the string conversions (004 FR-013).

### `Array.prototype.splice`

```ts
splice(start: i64, deleteCount?: i64, ...items: T[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[], options?: Intl.NumberFormatOptions): string;
```

Uses the embedded locales (D-034).

### `Array.prototype.toReversed`

```ts
toReversed(): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toSorted`

```ts
toSorted(compare?: (a: T, b: T) => f64): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toSpliced`

```ts
toSpliced(start: i64, deleteCount?: i64, ...items: T[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.unshift`

```ts
unshift(...items: T[]): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.values`

```ts
values(): ArrayIterator<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.with`

```ts
with(index: i64, value: T): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
