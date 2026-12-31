# Contract: `Array`

Arrays of rt have no holes; indexes and lengths are of type `number`.

### `Array.isArray`

```ts
static isArray(value: unknown): value is unknown[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.from`

```ts
static from<T, U = T>(items: Iterable<T> | ArrayLike<T>, map?: (v: T, i: number) => U): U[];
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
length: number;
```

UTF-free element count; writing a larger value throws `ERR_INDEX_GAP`; a smaller value truncates.

### `Array.prototype.at`

```ts
at(index: number): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.concat`

```ts
concat(...items: (T | readonly T[])[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests. An item that is an array adds its elements, so an
array of other elements is refused even where it is itself a `T` (`strict::concat-elements`).

### `Array.prototype.copyWithin`

```ts
copyWithin(target: number, start: number, end?: number): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.entries`

```ts
entries(): ArrayIterator<[number, T]>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.every`

```ts
every(pred: (v: T, i: number, a: T[]) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.fill`

```ts
fill(value: T, start?: number, end?: number): this;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.filter`

```ts
filter(pred: (v: T, i: number, a: T[]) => boolean): T[];
```

Inlined with its callback when the callback is a literal.

### `Array.prototype.find`

```ts
find(pred: (v: T, i: number, a: T[]) => boolean): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findIndex`

```ts
findIndex(pred: (v: T, i: number, a: T[]) => boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findLast`

```ts
findLast(pred: (v: T, i: number, a: T[]) => boolean): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.findLastIndex`

```ts
findLastIndex(pred: (v: T, i: number, a: T[]) => boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.flat`

```ts
flat<D extends number = 1>(depth?: D): FlatArray<T[], D>[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.flatMap`

```ts
flatMap<U>(f: (v: T, i: number, a: T[]) => U | readonly U[]): U[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.forEach`

```ts
forEach(f: (v: T, i: number, a: T[]) => void): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.includes`

```ts
includes(value: T, from?: number): boolean;
```

SameValueZero comparison.

### `Array.prototype.indexOf`

```ts
indexOf(value: T, from?: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.join`

```ts
join(separator?: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.keys`

```ts
keys(): ArrayIterator<number>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.lastIndexOf`

```ts
lastIndexOf(value: T, from?: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.map`

```ts
map<U>(f: (v: T, i: number, a: T[]) => U): U[];
```

Inlined with its callback when the callback is a literal.

### `Array.prototype.pop`

```ts
pop(): T | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.push`

```ts
push(...items: T[]): number;
```

Amortized O(1).

### `Array.prototype.reduce`

```ts
reduce<U>(f: (acc: U, v: T, i: number, a: T[]) => U, initial: U): U;
```

The overload without an initial value is accepted with `T` as the accumulator type.

### `Array.prototype.reduceRight`

```ts
reduceRight<U>(f: (acc: U, v: T, i: number, a: T[]) => U, initial: U): U;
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
slice(start?: number, end?: number): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.some`

```ts
some(pred: (v: T, i: number, a: T[]) => boolean): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.sort`

```ts
sort(compare?: (a: T, b: T) => number): this;
```

Stable; without a comparator, UTF-16 order of the string conversions.

### `Array.prototype.splice`

```ts
splice(start: number, deleteCount?: number, ...items: T[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[], options?: Intl.NumberFormatOptions): string;
```

Uses the embedded locales.

### `Array.prototype.toReversed`

```ts
toReversed(): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toSorted`

```ts
toSorted(compare?: (a: T, b: T) => number): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toSpliced`

```ts
toSpliced(start: number, deleteCount?: number, ...items: T[]): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.unshift`

```ts
unshift(...items: T[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.values`

```ts
values(): ArrayIterator<T>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Array.prototype.with`

```ts
with(index: number, value: T): T[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
