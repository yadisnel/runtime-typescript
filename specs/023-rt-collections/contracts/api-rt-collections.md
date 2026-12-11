# Contract: `rt:collections`

Exports of `rt:collections`.

### `Vec`

```ts
constructor(capacity?: i64);
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.from`

```ts
static from<T>(items: Iterable<T>): Vec<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.withCapacity`

```ts
static withCapacity<T>(capacity: i64): Vec<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.capacity`

```ts
readonly capacity: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.get`

```ts
get(i: i64): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.at`

```ts
at(i: i64): T;
```

`RangeError` `ERR_INDEX_RANGE` out of bounds.

### `Vec.prototype.set`

```ts
set(i: i64, v: T): void;
```

`ERR_INDEX_RANGE` out of bounds.

### `Vec.prototype.push`

```ts
push(v: T): void;
```

Amortized O(1).

### `Vec.prototype.pop`

```ts
pop(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.insert`

```ts
insert(i: i64, v: T): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.remove`

```ts
remove(i: i64): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.swapRemove`

```ts
swapRemove(i: i64): T;
```

O(1), order not kept.

### `Vec.prototype.truncate`

```ts
truncate(n: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.reserve`

```ts
reserve(additional: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.shrinkToFit`

```ts
shrinkToFit(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.extend`

```ts
extend(items: Iterable<T>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.slice`

```ts
slice(start?: i64, end?: i64): Vec<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.sort`

```ts
sort(compare?: (a: T, b: T) => i32): void;
```

Stable.

### `Vec.prototype.sortUnstable`

```ts
sortUnstable(compare?: (a: T, b: T) => i32): void;
```

Pattern-defeating quicksort.

### `Vec.prototype.binarySearch`

```ts
binarySearch(v: T, compare?: (a: T, b: T) => i32): i64;
```

Index, or `-(insertion point) - 1`.

### `Vec.prototype.dedup`

```ts
dedup(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.retain`

```ts
retain(pred: (v: T) => boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.reverse`

```ts
reverse(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.contains`

```ts
contains(v: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.indexOf`

```ts
indexOf(v: T): i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.map`

```ts
map<U>(f: (v: T, i: i64) => U): Vec<U>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.filter`

```ts
filter(pred: (v: T, i: i64) => boolean): Vec<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.forEach`

```ts
forEach(f: (v: T, i: i64) => void): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.toArray`

```ts
toArray(): T[];
```

Behaviour as described; errors carry the stable codes of this specification.

### `Vec.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap`

```ts
constructor(entries?: Iterable<readonly [K, V]>);
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.withCapacity`

```ts
static withCapacity<K, V>(capacity: i64): HashMap<K, V>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.size`

```ts
readonly size: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.get`

```ts
get(k: K): V | undefined;
```

Swiss-table lookup; keys hashed with the per-core keyed hash (SipHash-1-3 seeded per process) to resist flooding.

### `HashMap.prototype.getOr`

```ts
getOr(k: K, fallback: V): V;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.has`

```ts
has(k: K): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.set`

```ts
set(k: K, v: V): V | undefined;
```

Returns the previous value.

### `HashMap.prototype.update`

```ts
update(k: K, f: (v: V | undefined) => V): V;
```

The pattern of section 12.3 (`update(route, (n = 0) => n + 1)`).

### `HashMap.prototype.getOrInsert`

```ts
getOrInsert(k: K, f: () => V): V;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.delete`

```ts
delete(k: K): V | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.keys`

```ts
keys(): Iterator<K>;
```

Arbitrary but deterministic order for a given seed.

### `HashMap.prototype.values`

```ts
values(): Iterator<V>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.entries`

```ts
entries(): Iterator<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.forEach`

```ts
forEach(f: (v: V, k: K) => void): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.retain`

```ts
retain(pred: (k: K, v: V) => boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.reserve`

```ts
reserve(additional: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.toMap`

```ts
toMap(): Map<K, V>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet`

```ts
constructor(values?: Iterable<T>);
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.size`

```ts
readonly size: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.add`

```ts
add(v: T): boolean;
```

True when inserted.

### `HashSet.prototype.has`

```ts
has(v: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.delete`

```ts
delete(v: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.union`

```ts
union(o: HashSet<T>): HashSet<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.intersection`

```ts
intersection(o: HashSet<T>): HashSet<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.difference`

```ts
difference(o: HashSet<T>): HashSet<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.isSubsetOf`

```ts
isSubsetOf(o: HashSet<T>): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.values`

```ts
values(): Iterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.retain`

```ts
retain(pred: (v: T) => boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashSet.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque`

```ts
constructor(capacity?: i64);
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.pushBack`

```ts
pushBack(v: T): void;
```

Ring buffer, amortized O(1).

### `Deque.prototype.pushFront`

```ts
pushFront(v: T): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.popBack`

```ts
popBack(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.popFront`

```ts
popFront(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.peekBack`

```ts
peekBack(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.peekFront`

```ts
peekFront(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.get`

```ts
get(i: i64): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Deque.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap`

```ts
constructor(compare?: (a: T, b: T) => i32);
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.length`

```ts
readonly length: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.push`

```ts
push(v: T): void;
```

Max-heap by `compare` (natural order by default).

### `BinaryHeap.prototype.pop`

```ts
pop(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.peek`

```ts
peek(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.intoSortedVec`

```ts
intoSortedVec(): Vec<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BinaryHeap.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

Heap order.

### `BTreeMap`

```ts
constructor(compare?: (a: K, b: K) => i32);
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.size`

```ts
readonly size: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.get`

```ts
get(k: K): V | undefined;
```

O(log n).

### `BTreeMap.prototype.has`

```ts
has(k: K): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.set`

```ts
set(k: K, v: V): V | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.delete`

```ts
delete(k: K): V | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.first`

```ts
first(): [K, V] | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.last`

```ts
last(): [K, V] | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.range`

```ts
range(from?: K, to?: K, options?: { inclusiveEnd?: boolean }): Iterator<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.floor`

```ts
floor(k: K): [K, V] | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.ceiling`

```ts
ceiling(k: K): [K, V] | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.keys`

```ts
keys(): Iterator<K>;
```

Ascending.

### `BTreeMap.prototype.values`

```ts
values(): Iterator<V>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.entries`

```ts
entries(): Iterator<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet`

```ts
constructor(size?: i64);
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.size`

```ts
readonly size: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.get`

```ts
get(i: i64): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.set`

```ts
set(i: i64, v?: boolean): void;
```

Grows as needed.

### `BitSet.prototype.clear`

```ts
clear(i?: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.flip`

```ts
flip(i: i64): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.count`

```ts
count(): i64;
```

Popcount over 64-bit words.

### `BitSet.prototype.and`

```ts
and(o: BitSet): BitSet;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.or`

```ts
or(o: BitSet): BitSet;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.xor`

```ts
xor(o: BitSet): BitSet;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.ones`

```ts
ones(): Iterator<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Hashable`

```ts
interface Hashable { hash(h: Hasher): void; equals(other: this): boolean; }
```

User key types implement it; primitives, strings, tuples and object types of primitives get a generated implementation.

### `Hasher`

```ts
interface Hasher { writeI64(v: i64): void; writeF64(v: f64): void; writeString(s: string): void; writeBytes(b: Uint8Array): void; finish(): u64; }
```

Behaviour as described; errors carry the stable codes of this specification.

### `Comparable`

```ts
interface Comparable { compareTo(other: this): i32; }
```

Natural order for `BTreeMap`, `BinaryHeap` and `sort` without a comparator.
