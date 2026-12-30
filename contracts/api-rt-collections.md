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

### `Vec.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `Vec.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HashMap`

```ts
constructor(entries?: Iterable<readonly [K, V]>);
```

A map that compares its keys by value, with the rules of `Hashable`. A `Map` compares objects by identity. The later of two entries with the same key stays. A key object that changes while it is in the map may not be found again.

### `HashMap.withCapacity`

```ts
static withCapacity<K, V>(capacity: i64): HashMap<K, V>;
```

A map with room for `capacity` entries. A negative one throws `RangeError` `ERR_INDEX_RANGE`.

### `HashMap.prototype.size`

```ts
readonly size: i64;
```

The number of entries.

### `HashMap.prototype.get`

```ts
get(k: K): V | undefined;
```

Swiss-table lookup; keys hashed with the per-core keyed hash (SipHash-1-3 seeded per process) to resist flooding.

### `HashMap.prototype.getOr`

```ts
getOr(k: K, fallback: V): V;
```

The value of `k`, or `fallback` when it has none.

### `HashMap.prototype.has`

```ts
has(k: K): boolean;
```

Whether the map has `k`.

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

The value of `k`. When it has none it gets the one that `f` gives, and `f` is not called otherwise.

### `HashMap.prototype.delete`

```ts
delete(k: K): V | undefined;
```

Takes out `k` and returns the value it had.

### `HashMap.prototype.clear`

```ts
clear(): void;
```

Takes out every entry.

### `HashMap.prototype.keys`

```ts
keys(): IteratorObject<K>;
```

The keys in the order of the last one first, which a removal changes. A walk over a map, also with `values`, `entries` and `for…of`, may remove the entry it is at. One that removes another may see an entry twice, and it does not see those added on the way: `retain` removes as many as it needs.

### `HashMap.prototype.values`

```ts
values(): IteratorObject<V>;
```

The values, in the order of `keys`.

### `HashMap.prototype.entries`

```ts
entries(): IteratorObject<[K, V]>;
```

The pairs of a key and its value, in the order of `keys`.

### `HashMap.prototype.forEach`

```ts
forEach(f: (v: V, k: K) => void): void;
```

Calls `f` with each entry, in the order of `keys`.

### `HashMap.prototype.retain`

```ts
retain(pred: (k: K, v: V) => boolean): void;
```

Keeps the entries for which `pred` gives `true`.

### `HashMap.prototype.reserve`

```ts
reserve(additional: i64): void;
```

Makes room for `additional` more entries. A negative number throws `RangeError` `ERR_INDEX_RANGE`.

### `HashMap.prototype.toMap`

```ts
toMap(): Map<K, V>;
```

A `Map` with the same entries, where an object is only the same key as itself.

### `HashMap.prototype.toJSON`

```ts
toJSON(): [K, V][];
```

What `JSON.stringify` and `rt:json` write. The entries, which `new HashMap` takes to make the same map.

### `HashMap.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<[K, V]>;
```

The same as `entries`.

### `HashSet`

```ts
constructor(values?: Iterable<T>);
```

A set that compares its values by the rules of `Hashable`, as the keys of a `HashMap`.

### `HashSet.prototype.size`

```ts
readonly size: i64;
```

The number of values.

### `HashSet.prototype.add`

```ts
add(v: T): boolean;
```

True when inserted.

### `HashSet.prototype.has`

```ts
has(v: T): boolean;
```

Whether the set has `v`.

### `HashSet.prototype.delete`

```ts
delete(v: T): boolean;
```

Takes out `v`, and says whether the set had it.

### `HashSet.prototype.clear`

```ts
clear(): void;
```

Takes out every value.

### `HashSet.prototype.union`

```ts
union(o: HashSet<T>): HashSet<T>;
```

A new set with the values of both.

### `HashSet.prototype.intersection`

```ts
intersection(o: HashSet<T>): HashSet<T>;
```

A new set with the values that both have.

### `HashSet.prototype.difference`

```ts
difference(o: HashSet<T>): HashSet<T>;
```

A new set with the values that `o` does not have.

### `HashSet.prototype.isSubsetOf`

```ts
isSubsetOf(o: HashSet<T>): boolean;
```

Whether `o` has every value of this set.

### `HashSet.prototype.values`

```ts
values(): IteratorObject<T>;
```

The values, in the order and with the rules of `HashMap.prototype.keys`.

### `HashSet.prototype.retain`

```ts
retain(pred: (v: T) => boolean): void;
```

Keeps the values for which `pred` gives `true`.

### `HashSet.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `HashSet.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

The same as `values`.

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

Amortized O(1), as `pushFront`, `popBack` and `popFront`. Each end of the queue is that of a list of `T`, so the elements are stored by their own type (FR-004).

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

### `Deque.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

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

### `BinaryHeap.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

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
range(from?: K, to?: K, options?: { inclusiveEnd?: boolean }): IteratorObject<[K, V]>;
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
keys(): IteratorObject<K>;
```

Ascending.

### `BTreeMap.prototype.values`

```ts
values(): IteratorObject<V>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.entries`

```ts
entries(): IteratorObject<[K, V]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BTreeMap.prototype.toJSON`

```ts
toJSON(): [K, V][];
```

What `JSON.stringify` and `rt:json` write. The entries, in the order of the keys.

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
ones(): IteratorObject<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `BitSet.prototype.toJSON`

```ts
toJSON(): i64[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `BitSet.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Hashable`

```ts
interface Hashable { hash(h: Hasher): void; equals(other: this): boolean; }
```

The type that the program declares for the keys of a `HashMap`, or for the values of a `HashSet`, says when one is the same as another:

- Primitives compare as the keys of a `Map`: a `NaN` is equal to itself and `-0` is 0, also inside a tuple or an object. A `symbol` is only equal to itself.
- Two tuples are the same when their elements are, and two values of an object type when the properties that the type names are. A property that is not there is `undefined`, and one that the type does not name does not count.
- An object whose type has the methods `hash` and `equals` says it itself. `equals` compares and `hash` writes the parts it compares, so that two equal objects write the same.

A type without these rules is `type::not-hashable`: `unknown`, `object`, an array, a function, a class without the two methods, and a union with a type that has them and another object type. A type that contains itself is not hashable either, because a value of it may contain itself and the comparison would not end. A class with the two methods can contain itself, and says how far it reads. The type argument of a generic function is checked where the function is compiled for it.

### `Hasher`

```ts
interface Hasher { writeI64(v: i64): void; writeF64(v: f64): void; writeString(s: string): void; writeBytes(b: Uint8Array): void; finish(): u64; }
```

Takes the parts of a key, in an order that counts. `finish` gives the hash of those written so far.

### `Comparable`

```ts
interface Comparable { compareTo(other: this): i32; }
```

The natural order, which `BTreeMap`, `BinaryHeap`, `sort`, `sortUnstable` and `binarySearch` of `Vec` use when they get no function that compares:

- Numbers and `bigint` go from lower to higher, and a `NaN` comes after any other number. Strings have the order of `<`, and `false` comes before `true`.
- Two tuples have the order of their first elements that differ. Two values of an object type have that of their first properties that differ, taken in alphabetical order, because the type does not keep the order in which it was written.
- An object whose type has the method `compareTo` says it itself.

Two values without an order throw a `TypeError` when they are compared: arrays, functions, `unknown`, a class without the method, a type that contains itself, and two values of different types of a union.
