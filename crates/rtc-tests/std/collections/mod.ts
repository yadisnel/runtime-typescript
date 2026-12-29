// The exports of `rt:collections` as its contract declares them. `crates/rt-cli/tests/habits.rs` compares them with it.

export interface Hashable { hash(h: Hasher): void; equals(other: this): boolean; }

export interface Hasher { writeI64(v: i64): void; writeF64(v: f64): void; writeString(s: string): void; writeBytes(b: Uint8Array): void; finish(): u64; }

export interface Comparable { compareTo(other: this): i32; }

export declare class Vec<T> {
  constructor(capacity?: i64);
  static from<T>(items: Iterable<T>): Vec<T>;
  static withCapacity<T>(capacity: i64): Vec<T>;
  readonly length: i64;
  readonly capacity: i64;
  get(i: i64): T | undefined;
  at(i: i64): T;
  set(i: i64, v: T): void;
  push(v: T): void;
  pop(): T | undefined;
  insert(i: i64, v: T): void;
  remove(i: i64): T;
  swapRemove(i: i64): T;
  truncate(n: i64): void;
  clear(): void;
  reserve(additional: i64): void;
  shrinkToFit(): void;
  extend(items: Iterable<T>): void;
  slice(start?: i64, end?: i64): Vec<T>;
  sort(compare?: (a: T, b: T) => i32): void;
  sortUnstable(compare?: (a: T, b: T) => i32): void;
  binarySearch(v: T, compare?: (a: T, b: T) => i32): i64;
  dedup(): void;
  retain(pred: (v: T) => boolean): void;
  reverse(): void;
  contains(v: T): boolean;
  indexOf(v: T): i64;
  map<U>(f: (v: T, i: i64) => U): Vec<U>;
  filter(pred: (v: T, i: i64) => boolean): Vec<T>;
  forEach(f: (v: T, i: i64) => void): void;
  toArray(): T[];
  toJSON(): T[];
}

export declare class HashMap<K, V> {
  constructor(entries?: Iterable<readonly [K, V]>);
  static withCapacity<K, V>(capacity: i64): HashMap<K, V>;
  readonly size: i64;
  get(k: K): V | undefined;
  getOr(k: K, fallback: V): V;
  has(k: K): boolean;
  set(k: K, v: V): V | undefined;
  update(k: K, f: (v: V | undefined) => V): V;
  getOrInsert(k: K, f: () => V): V;
  delete(k: K): V | undefined;
  clear(): void;
  keys(): IteratorObject<K>;
  values(): IteratorObject<V>;
  entries(): IteratorObject<[K, V]>;
  forEach(f: (v: V, k: K) => void): void;
  retain(pred: (k: K, v: V) => boolean): void;
  reserve(additional: i64): void;
  toMap(): Map<K, V>;
  toJSON(): [K, V][];
}

export declare class HashSet<T> {
  constructor(values?: Iterable<T>);
  readonly size: i64;
  add(v: T): boolean;
  has(v: T): boolean;
  delete(v: T): boolean;
  clear(): void;
  union(o: HashSet<T>): HashSet<T>;
  intersection(o: HashSet<T>): HashSet<T>;
  difference(o: HashSet<T>): HashSet<T>;
  isSubsetOf(o: HashSet<T>): boolean;
  values(): IteratorObject<T>;
  retain(pred: (v: T) => boolean): void;
  toJSON(): T[];
}

export declare class Deque<T> {
  constructor(capacity?: i64);
  readonly length: i64;
  pushBack(v: T): void;
  pushFront(v: T): void;
  popBack(): T | undefined;
  popFront(): T | undefined;
  peekBack(): T | undefined;
  peekFront(): T | undefined;
  get(i: i64): T | undefined;
  clear(): void;
  toJSON(): T[];
}

export declare class BinaryHeap<T> {
  constructor(compare?: (a: T, b: T) => i32);
  readonly length: i64;
  push(v: T): void;
  pop(): T | undefined;
  peek(): T | undefined;
  clear(): void;
  intoSortedVec(): Vec<T>;
  toJSON(): T[];
}

export declare class BTreeMap<K, V> {
  constructor(compare?: (a: K, b: K) => i32);
  readonly size: i64;
  get(k: K): V | undefined;
  has(k: K): boolean;
  set(k: K, v: V): V | undefined;
  delete(k: K): V | undefined;
  first(): [K, V] | undefined;
  last(): [K, V] | undefined;
  range(from?: K, to?: K, options?: { inclusiveEnd?: boolean }): IteratorObject<[K, V]>;
  floor(k: K): [K, V] | undefined;
  ceiling(k: K): [K, V] | undefined;
  keys(): IteratorObject<K>;
  values(): IteratorObject<V>;
  entries(): IteratorObject<[K, V]>;
  clear(): void;
  toJSON(): [K, V][];
}

export declare class BitSet {
  constructor(size?: i64);
  readonly size: i64;
  get(i: i64): boolean;
  set(i: i64, v?: boolean): void;
  clear(i?: i64): void;
  flip(i: i64): void;
  count(): i64;
  and(o: BitSet): BitSet;
  or(o: BitSet): BitSet;
  xor(o: BitSet): BitSet;
  ones(): IteratorObject<i64>;
  toJSON(): i64[];
}
