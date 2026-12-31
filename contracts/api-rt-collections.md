# Contract: `rt:collections`

Exports of `rt:collections`.

A function of the program that a collection calls while it works, such as `compare`, `equals`, `hash` or `pred`, must not
change that collection: the operation ends there with a `TypeError` `ERR_INVALID_STATE`. An error of one of these functions
reaches the caller, and the collection keeps every element that it had. The two sorts of `Vec` work on a copy, so for them
neither is a change of the list an error.

### `Vec`

```ts
constructor(capacity?: i64);
```

An empty list with room for `capacity` elements, 0 when it is left out. A negative number throws `RangeError`
`ERR_INDEX_RANGE`.

### `Vec.from`

```ts
static from<T>(items: Iterable<T>): Vec<T>;
```

A list with the elements of `items`, in their order.

### `Vec.withCapacity`

```ts
static withCapacity<T>(capacity: i64): Vec<T>;
```

The same as `new Vec(capacity)`.

### `Vec.prototype.length`

```ts
readonly length: i64;
```

How many elements the list has.

### `Vec.prototype.capacity`

```ts
readonly capacity: i64;
```

How many elements fit before the list takes more memory.

### `Vec.prototype.get`

```ts
get(i: i64): T | undefined;
```

The element at `i`, or `undefined` out of bounds, with a negative `i` too.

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

Takes out the last element and gives it; `undefined` when there is none.

### `Vec.prototype.insert`

```ts
insert(i: i64, v: T): void;
```

Puts `v` at `i`, from 0 to the length, and moves the elements that follow one place up. `ERR_INDEX_RANGE` out of
bounds.

### `Vec.prototype.remove`

```ts
remove(i: i64): T;
```

Takes out the element at `i`, gives it, and moves the elements that follow one place down. `ERR_INDEX_RANGE` out of
bounds.

### `Vec.prototype.swapRemove`

```ts
swapRemove(i: i64): T;
```

O(1), order not kept.

### `Vec.prototype.truncate`

```ts
truncate(n: i64): void;
```

Leaves the first `n` elements, or all of them when there are fewer. `ERR_INDEX_RANGE` for a negative `n`.

### `Vec.prototype.clear`

```ts
clear(): void;
```

Takes out every element. The room stays.

### `Vec.prototype.reserve`

```ts
reserve(additional: i64): void;
```

Makes room for `additional` elements more than the ones there are. `ERR_INDEX_RANGE` for a negative number.

### `Vec.prototype.shrinkToFit`

```ts
shrinkToFit(): void;
```

Leaves only the room that the elements take.

### `Vec.prototype.extend`

```ts
extend(items: Iterable<T>): void;
```

Adds each of `items` at the end. A list that is given itself ends with its elements twice.

### `Vec.prototype.slice`

```ts
slice(start?: i64, end?: i64): Vec<T>;
```

A new list with the elements from `start` up to `end`, which is left out. Without them it goes from 0 and to the length.
A negative `start` counts as 0 and an `end` past the length as the length: no index counts from the end.

### `Vec.prototype.sort`

```ts
sort(compare?: (a: T, b: T) => i32): void;
```

In the natural order, or in that of `compare`. Equal elements keep the order they have. It sorts a copy: when `compare`
throws the list stays as it was, and what `compare` does to the list is lost.

### `Vec.prototype.sortUnstable`

```ts
sortUnstable(compare?: (a: T, b: T) => i32): void;
```

Pattern-defeating quicksort, for when the order of equal elements does not matter. As in `sort`, an error of `compare`
leaves the list as it was.

### `Vec.prototype.binarySearch`

```ts
binarySearch(v: T, compare?: (a: T, b: T) => i32): i64;
```

Index, or `-(insertion point) - 1`.

### `Vec.prototype.dedup`

```ts
dedup(): void;
```

Leaves the first one of each run of elements that follow one another and are `===`. A `NaN` is equal to itself.

### `Vec.prototype.retain`

```ts
retain(pred: (v: T) => boolean): void;
```

Leaves the elements for which `pred` gives `true`. When `pred` throws, the list stays as it was.

### `Vec.prototype.reverse`

```ts
reverse(): void;
```

Puts the elements in the opposite order.

### `Vec.prototype.contains`

```ts
contains(v: T): boolean;
```

Whether some element is `===` to `v`. A `NaN` is equal to itself.

### `Vec.prototype.indexOf`

```ts
indexOf(v: T): i64;
```

The first index whose element is `===` to `v`, or -1. A `NaN` is equal to itself.

### `Vec.prototype.map`

```ts
map<U>(f: (v: T, i: i64) => U): Vec<U>;
```

A new list with what `f` gives for each element and its index.

### `Vec.prototype.filter`

```ts
filter(pred: (v: T, i: i64) => boolean): Vec<T>;
```

A new list with the elements for which `pred` gives `true`.

### `Vec.prototype.forEach`

```ts
forEach(f: (v: T, i: i64) => void): void;
```

Calls `f` with each element and its index, in order.

### `Vec.prototype.toArray`

```ts
toArray(): T[];
```

A new array with the elements.

### `Vec.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `Vec.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

The elements in order. A walk sees the elements that are added while it goes on.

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

An empty queue with room for `capacity` elements. `ERR_INDEX_RANGE` for a negative number.

### `Deque.prototype.length`

```ts
readonly length: i64;
```

How many elements the queue has.

### `Deque.prototype.pushBack`

```ts
pushBack(v: T): void;
```

Amortized O(1), as `pushFront`, `popBack` and `popFront`. Each end of the queue is that of a list of `T`, so the elements are stored by their own type.

### `Deque.prototype.pushFront`

```ts
pushFront(v: T): void;
```

Adds `v` before the first element. Amortized O(1).

### `Deque.prototype.popBack`

```ts
popBack(): T | undefined;
```

Takes out the last element and gives it; `undefined` when there is none. Amortized O(1).

### `Deque.prototype.popFront`

```ts
popFront(): T | undefined;
```

Takes out the first element and gives it; `undefined` when there is none. Amortized O(1).

### `Deque.prototype.peekBack`

```ts
peekBack(): T | undefined;
```

The last element, which stays in the queue, or `undefined`.

### `Deque.prototype.peekFront`

```ts
peekFront(): T | undefined;
```

The first element, which stays in the queue, or `undefined`.

### `Deque.prototype.get`

```ts
get(i: i64): T | undefined;
```

The element at `i`, counted from the front, or `undefined` out of bounds. O(1).

### `Deque.prototype.clear`

```ts
clear(): void;
```

Takes out every element.

### `Deque.prototype.toJSON`

```ts
toJSON(): T[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `Deque.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<T>;
```

The elements from the front to the back. A walk sees the elements that are added while it goes on.

### `BinaryHeap`

```ts
constructor(compare?: (a: T, b: T) => i32);
```

An empty heap in the natural order, or in that of `compare`.

### `BinaryHeap.prototype.length`

```ts
readonly length: i64;
```

How many elements the heap has.

### `BinaryHeap.prototype.push`

```ts
push(v: T): void;
```

Max-heap by `compare` (natural order by default).

### `BinaryHeap.prototype.pop`

```ts
pop(): T | undefined;
```

Takes out the largest element and gives it; `undefined` when there is none. O(log n).

### `BinaryHeap.prototype.peek`

```ts
peek(): T | undefined;
```

The largest element, which stays in the heap, or `undefined`. O(1).

### `BinaryHeap.prototype.clear`

```ts
clear(): void;
```

Takes out every element.

### `BinaryHeap.prototype.intoSortedVec`

```ts
intoSortedVec(): Vec<T>;
```

A list with the elements from the least to the largest. The heap ends empty.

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

An empty map in the natural order of its keys, or in that of `compare`.

### `BTreeMap.prototype.size`

```ts
readonly size: i64;
```

How many entries the map has.

### `BTreeMap.prototype.get`

```ts
get(k: K): V | undefined;
```

O(log n).

### `BTreeMap.prototype.has`

```ts
has(k: K): boolean;
```

Whether the map has `k`.

### `BTreeMap.prototype.set`

```ts
set(k: K, v: V): V | undefined;
```

Gives `k` the value `v`, and returns the value that it had, or `undefined`.

### `BTreeMap.prototype.delete`

```ts
delete(k: K): V | undefined;
```

Takes out `k`, and returns the value that it had, or `undefined`.

### `BTreeMap.prototype.first`

```ts
first(): [K, V] | undefined;
```

The entry with the least key, or `undefined` in an empty map.

### `BTreeMap.prototype.last`

```ts
last(): [K, V] | undefined;
```

The entry with the greatest key, or `undefined` in an empty map.

### `BTreeMap.prototype.range`

```ts
range(from?: K, to?: K, options?: { inclusiveEnd?: boolean }): IteratorObject<[K, V]>;
```

The entries whose keys go from `from`, which is included, up to `to`, which is left out unless `inclusiveEnd` is `true`.
Without one of them the walk has no limit on that side. When the map changes on the way, the walk goes on after the last
key that it gave.

### `BTreeMap.prototype.floor`

```ts
floor(k: K): [K, V] | undefined;
```

The entry with the greatest key that is not above `k`, or `undefined`.

### `BTreeMap.prototype.ceiling`

```ts
ceiling(k: K): [K, V] | undefined;
```

The entry with the least key that is not below `k`, or `undefined`.

### `BTreeMap.prototype.keys`

```ts
keys(): IteratorObject<K>;
```

Ascending.

### `BTreeMap.prototype.values`

```ts
values(): IteratorObject<V>;
```

The values, in the order of their keys.

### `BTreeMap.prototype.entries`

```ts
entries(): IteratorObject<[K, V]>;
```

The entries, in the order of their keys.

### `BTreeMap.prototype.clear`

```ts
clear(): void;
```

Takes out every entry.

### `BTreeMap.prototype.toJSON`

```ts
toJSON(): [K, V][];
```

What `JSON.stringify` and `rt:json` write. The entries, in the order of the keys.

### `BTreeMap.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<[K, V]>;
```

The same as `entries`.

### `BitSet`

```ts
constructor(size?: i64);
```

A set of the whole numbers from 0 up to `size`, with none of them in it. `ERR_INDEX_RANGE` for a negative size.

### `BitSet.prototype.size`

```ts
readonly size: i64;
```

How many positions there are, set or not.

### `BitSet.prototype.get`

```ts
get(i: i64): boolean;
```

Whether `i` is set; `false` out of bounds.

### `BitSet.prototype.set`

```ts
set(i: i64, v?: boolean): void;
```

Grows as needed.

### `BitSet.prototype.clear`

```ts
clear(i?: i64): void;
```

Clears `i`, or every position when it is left out. The size does not change.

### `BitSet.prototype.flip`

```ts
flip(i: i64): void;
```

Sets `i` when it was clear and clears it when it was set. The set grows up to `i`. `ERR_INDEX_RANGE` for a negative one.

### `BitSet.prototype.count`

```ts
count(): i64;
```

Popcount over 64-bit words.

### `BitSet.prototype.and`

```ts
and(o: BitSet): BitSet;
```

A new set with the positions that are set in both, of the larger of the two sizes.

### `BitSet.prototype.or`

```ts
or(o: BitSet): BitSet;
```

A new set with the positions that are set in one of them or in both, of the larger of the two sizes.

### `BitSet.prototype.xor`

```ts
xor(o: BitSet): BitSet;
```

A new set with the positions that are set in only one of them, of the larger of the two sizes.

### `BitSet.prototype.ones`

```ts
ones(): IteratorObject<i64>;
```

The positions that are set, in ascending order.

### `BitSet.prototype.toJSON`

```ts
toJSON(): i64[];
```

What `JSON.stringify` and `rt:json` write. The elements, in the order of a walk.

### `BitSet.prototype.[Symbol.iterator]`

```ts
[Symbol.iterator](): Iterator<i64>;
```

The same as `ones`.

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
