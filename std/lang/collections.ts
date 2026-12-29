// `Map` and `Set` (019 FR-005): the entries in the order they were added, with an index of their places by hash. A
// removed entry stays marked in its place until the removed ones are more than half of all. A `for…of` goes over them
// with `first$`, `after$` and `value$` (009 `contracts/cursors.md`).
import { Iterator } from "./iterator.ts";
import { elementAt, hashOf, hashSecret, keyOf, retyped } from "./native.ts";

/** Up to this many entries, looking at each one is faster than the index. */
const FEW = 8;
/** The hash of a removed entry; that of a key is not negative. */
const REMOVED = -1;

/** Any object with fields that `structuredClone` made. An `object` may be a function, which takes more than a pointer. */
export abstract class Copied {}

/** Something that has no copy, as a table with weak references. */
export abstract class Uncloneable extends Copied {}

/** Something that keeps hashes of objects, which are those of their addresses: a copy of it has to make them again. */
export abstract class Rehashed extends Copied {
  abstract rehash(): void;
}

/** The keys of a map or the values of a set. */
class Keys<K> extends Rehashed {
  list: K[] = [];
  size = 0;
  /** The hash of each key, or `REMOVED`. */
  private hashes: number[] = [];
  /** In each slot, one more than the place of a key, or 0. It is empty while the keys are few. */
  private slots: number[] = [];
  /** The number each key got when it was added, when it is not its place. */
  private numbers: number[] | undefined;
  /** How many keys were added in all. */
  private added = 0;
  /** What the hashes are made with. */
  private secret = hashSecret();

  /** The place of `key`, or -1. */
  placeOf<S>(key: S): number {
    return this.search(key, hashOf(key, this.secret));
  }

  /** Adds `key`, which the list may have already, and gives its place. */
  add(key: K): number {
    this.leaveBuild();
    const hash = hashOf(key, this.secret);
    const known = this.search(key, hash);
    if (known >= 0) {
      return known;
    }
    const place = this.list.length;
    this.list.push(keyOf(key));
    this.hashes.push(hash);
    this.numbers?.push(this.added);
    this.added += 1;
    this.size += 1;
    if (place >= FEW && (place + 1) * 4 > this.slots.length * 3) {
      this.index();
    } else if (this.slots.length > 0) {
      this.enter(hash, place);
    }
    return place;
  }

  /** Makes the hashes again with the secret of the process when they have that of a build: a key may come now from
   * anybody. */
  private leaveBuild(): void {
    if (this.secret === 0 || hashSecret() !== 0) {
      return;
    }
    this.secret = 0;
    for (let place = 0; place < this.hashes.length; place += 1) {
      if (elementAt(this.hashes, place) !== REMOVED) {
        this.hashes[place] = hashOf(elementAt(this.list, place), 0);
      }
    }
    this.index();
  }

  /** Marks the entry at `place` as removed. */
  remove(place: number): void {
    this.hashes[place] = REMOVED;
    this.size -= 1;
  }

  /** Whether the removed entries are more than those that stay, and `packed` must follow. */
  get isSparse(): boolean {
    return this.list.length > 2 * this.size;
  }

  /** Takes the removed entries out, and gives the places that the others had. */
  packed(): number[] {
    const kept: number[] = [];
    const list: K[] = [];
    const hashes: number[] = [];
    const numbers: number[] = [];
    for (let place = 0; place < this.list.length; place += 1) {
      const hash = elementAt(this.hashes, place);
      if (hash !== REMOVED) {
        kept.push(place);
        list.push(elementAt(this.list, place));
        hashes.push(hash);
        numbers.push(this.numberAt(place));
      }
    }
    this.list = list;
    this.hashes = hashes;
    this.numbers = numbers;
    this.index();
    return kept;
  }

  override rehash(): void {
    for (let place = 0; place < this.hashes.length; place += 1) {
      if (elementAt(this.hashes, place) !== REMOVED) {
        this.hashes[place] = hashOf(elementAt(this.list, place));
      }
    }
    this.index();
  }

  clear(): void {
    this.list = [];
    this.hashes = [];
    this.slots = [];
    this.numbers = [];
    this.size = 0;
  }

  /** The place of the first entry that stays among those with the number `from` or a later one; -1 when there is none. */
  next(from: number): number {
    for (let place = this.firstFrom(from); place < this.list.length; place += 1) {
      if (elementAt(this.hashes, place) !== REMOVED) {
        return place;
      }
    }
    return -1;
  }

  /** The number of the first entry that stays among those with the number `from` or a later one; -1 at the end. */
  numberFrom(from: number): number {
    const place = this.next(from);
    return place < 0 ? -1 : this.numberAt(place);
  }

  /** The number of the entry at `place`. */
  numberAt(place: number): number {
    return this.numbers === undefined ? place : elementAt(this.numbers, place);
  }

  /** The place of the first entry with the number `from` or a later one, removed or not. */
  firstFrom(from: number): number {
    if (this.numbers === undefined) {
      return from;
    }
    let low = 0;
    let high = this.numbers.length;
    while (low < high) {
      const middle = Math.floor((low + high) / 2);
      if (elementAt(this.numbers, middle) < from) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return low;
  }

  private search<S>(key: S, hash: number): number {
    if (this.slots.length === 0) {
      for (let place = 0; place < this.hashes.length; place += 1) {
        if (elementAt(this.hashes, place) === hash && isSame(elementAt(this.list, place), key)) {
          return place;
        }
      }
      return -1;
    }
    const last = this.slots.length - 1;
    for (let slot = hash & last;; slot = (slot + 1) & last) {
      const place = elementAt(this.slots, slot) - 1;
      if (place < 0) {
        return -1;
      }
      if (elementAt(this.hashes, place) === hash && isSame(elementAt(this.list, place), key)) {
        return place;
      }
    }
  }

  /** Makes the index again, with room to add as many entries as there are. */
  private index(): void {
    this.slots = [];
    if (this.list.length <= FEW) {
      return;
    }
    let count = 2 * FEW;
    while (count * 3 < this.list.length * 8) {
      count *= 2;
    }
    for (let slot = 0; slot < count; slot += 1) {
      this.slots.push(0);
    }
    for (let place = 0; place < this.hashes.length; place += 1) {
      const hash = elementAt(this.hashes, place);
      if (hash !== REMOVED) {
        this.enter(hash, place);
      }
    }
  }

  private enter(hash: number, place: number): void {
    const last = this.slots.length - 1;
    let slot = hash & last;
    while (elementAt(this.slots, slot) !== 0) {
      slot = (slot + 1) & last;
    }
    this.slots[slot] = place + 1;
  }
}

/** The keys of a map, with the value of each one at its place. */
class Pairs<K, V> extends Keys<K> {
  held: V[] = [];
}

/** SameValueZero: `===`, and a NaN is the same as another. */
function isSame<K, S>(one: K, other: K | S): boolean {
  return one === other || (one !== one && other !== other);
}

/** Goes over the entries of a map or a set, those added on the way included. */
abstract class Entries<K, T> extends Iterator<T> {
  /** The number of the first entry to visit; -1 at the end. */
  private from = 0;

  constructor(private readonly keys: Keys<K>) {
    super();
  }

  /** What the iterator gives of the entry at `place`. */
  protected abstract read(place: number): T;

  override next(): IteratorResult<T, undefined> {
    const place = this.from < 0 ? -1 : this.keys.next(this.from);
    if (place < 0) {
      this.from = -1;
      return { value: undefined, done: true };
    }
    this.from = this.keys.numberAt(place) + 1;
    return { value: this.read(place), done: false };
  }
}

abstract class MapIterator<K, V, T> extends Entries<K, T> {
  constructor(protected readonly pairs: Pairs<K, V>) {
    super(pairs);
  }

  override get [Symbol.toStringTag](): string {
    return "Map Iterator";
  }
}

class MapEntries<K, V> extends MapIterator<K, V, [K, V]> {
  protected override read(place: number): [K, V] {
    return [elementAt(this.pairs.list, place), elementAt(this.pairs.held, place)];
  }
}

class MapKeys<K, V> extends MapIterator<K, V, K> {
  protected override read(place: number): K {
    return elementAt(this.pairs.list, place);
  }
}

class MapValues<K, V> extends MapIterator<K, V, V> {
  protected override read(place: number): V {
    return elementAt(this.pairs.held, place);
  }
}

abstract class SetIterator<T, U> extends Entries<T, U> {
  constructor(protected readonly kept: Keys<T>) {
    super(kept);
  }

  override get [Symbol.toStringTag](): string {
    return "Set Iterator";
  }
}

class SetEntries<T> extends SetIterator<T, [T, T]> {
  protected override read(place: number): [T, T] {
    const value = elementAt(this.kept.list, place);
    return [value, value];
  }
}

class SetValues<T> extends SetIterator<T, T> {
  protected override read(place: number): T {
    return elementAt(this.kept.list, place);
  }
}

export class Map<K, V> {
  readonly #names: Pairs<K, V> = new Pairs<K, V>();

  constructor(entries?: Iterable<readonly [K, V]> | null) {
    if (entries !== undefined && entries !== null) {
      for (const [key, value] of entries) {
        this.set(key, value);
      }
    }
  }

  static groupBy<K, T>(items: Iterable<T>, keyOf: (item: T, index: number) => K): Map<K, T[]> {
    const groups = new Map<K, T[]>();
    let index = 0;
    for (const item of items) {
      const key = keyOf(item, index);
      const group = groups.get(key);
      if (group === undefined) {
        groups.set(key, [item]);
      } else {
        group.push(item);
      }
      index += 1;
    }
    return groups;
  }

  get [Symbol.toStringTag](): string {
    return "Map";
  }

  get size(): number {
    return this.#names.size;
  }

  get<S>(key: S): V | undefined {
    const place = this.#names.placeOf(key);
    return place < 0 ? undefined : elementAt(this.#names.held, place);
  }

  has<S>(key: S): boolean {
    return this.#names.placeOf(key) >= 0;
  }

  set(key: K, value: V): Map<K, V> {
    const place = this.#names.add(key);
    if (place === this.#names.held.length) {
      this.#names.held.push(value);
    } else {
      this.#names.held[place] = value;
    }
    return this;
  }

  delete<S>(key: S): boolean {
    const place = this.#names.placeOf(key);
    if (place < 0) {
      return false;
    }
    this.#names.remove(place);
    if (this.#names.isSparse) {
      // In the same list: a map of a narrower type may be seen as this one, and has no room for another list.
      let count = 0;
      for (const kept of this.#names.packed()) {
        this.#names.held[count] = elementAt(this.#names.held, kept);
        count += 1;
      }
      this.#names.held.length = count;
    }
    return true;
  }

  clear(): void {
    this.#names.clear();
    this.#names.held.length = 0;
  }

  forEach(visit: (value: V, key: K, map: Map<K, V>) => void): void {
    for (const [key, value] of this) {
      visit(value, key, this);
    }
  }

  entries(): Iterator<[K, V]> {
    return new MapEntries<K, V>(this.#names);
  }

  keys(): Iterator<K> {
    return new MapKeys<K, V>(this.#names);
  }

  values(): Iterator<V> {
    return new MapValues<K, V>(this.#names);
  }

  [Symbol.iterator](): Iterator<[K, V]> {
    return this.entries();
  }

  protected first$(): number {
    return this.#names.numberFrom(0);
  }

  protected after$(at: number): number {
    return this.#names.numberFrom(at + 1);
  }

  protected value$(at: number): [K, V] {
    const place = this.#names.firstFrom(at);
    return [elementAt(this.#names.list, place), elementAt(this.#names.held, place)];
  }
}

/** What a set takes to combine itself with: a set, a map or something with the same members. */
interface SetLike<T> {
  readonly size: number;
  has<S>(value: S): boolean;
  keys(): Keyed<T>;
}

interface Keyed<T> {
  next(): IteratorResult<T, unknown>;
  return?(): unknown;
}

/** The size that `other` says it has, which must be one. */
function sizeOf(other: { readonly size: number }): number {
  const size = Math.trunc(other.size);
  if (Number.isNaN(size)) {
    throw new TypeError("The 'size' property must be a number, and it is NaN");
  }
  if (size < 0) {
    throw new RangeError(`'${size}' is an invalid size`);
  }
  return size;
}

export class Set<T> {
  readonly #kept: Keys<T> = new Keys<T>();

  constructor(values?: Iterable<T> | null) {
    if (values !== undefined && values !== null) {
      for (const value of values) {
        this.add(value);
      }
    }
  }

  get [Symbol.toStringTag](): string {
    return "Set";
  }

  get size(): number {
    return this.#kept.size;
  }

  has<S>(value: S): boolean {
    return this.#kept.placeOf(value) >= 0;
  }

  add(value: T): Set<T> {
    this.#kept.add(value);
    return this;
  }

  delete<S>(value: S): boolean {
    const place = this.#kept.placeOf(value);
    if (place < 0) {
      return false;
    }
    this.#kept.remove(place);
    if (this.#kept.isSparse) {
      this.#kept.packed();
    }
    return true;
  }

  clear(): void {
    this.#kept.clear();
  }

  forEach(visit: (value: T, same: T, set: Set<T>) => void): void {
    for (const value of this) {
      visit(value, value, this);
    }
  }

  entries(): Iterator<[T, T]> {
    return new SetEntries<T>(this.#kept);
  }

  keys(): Iterator<T> {
    return this.values();
  }

  union<U>(other: SetLike<U>): Set<T | U> {
    sizeOf(other);
    const keys = other.keys();
    const made = new Set<T | U>(this);
    for (let step = keys.next(); step.done !== true; step = keys.next()) {
      made.add(step.value);
    }
    return made;
  }

  intersection<U>(other: SetLike<U>): Set<T & U> {
    const made = new Set<T & U>();
    if (this.size <= sizeOf(other)) {
      for (const value of this) {
        if (other.has(value)) {
          made.add(retyped<T, T & U>(value));
        }
      }
      return made;
    }
    const keys = other.keys();
    for (let step = keys.next(); step.done !== true; step = keys.next()) {
      if (this.has(step.value)) {
        made.add(retyped<U, T & U>(step.value));
      }
    }
    return made;
  }

  difference<U>(other: SetLike<U>): Set<T> {
    if (this.size <= sizeOf(other)) {
      const kept = new Set<T>();
      for (const value of this) {
        if (!other.has(value)) {
          kept.add(value);
        }
      }
      return kept;
    }
    const keys = other.keys();
    const made = new Set<T>(this);
    for (let step = keys.next(); step.done !== true; step = keys.next()) {
      made.delete(step.value);
    }
    return made;
  }

  symmetricDifference<U>(other: SetLike<U>): Set<T | U> {
    sizeOf(other);
    const keys = other.keys();
    const made = new Set<T | U>(this);
    for (let step = keys.next(); step.done !== true; step = keys.next()) {
      if (this.has(step.value)) {
        made.delete(step.value);
      } else {
        made.add(step.value);
      }
    }
    return made;
  }

  isSubsetOf(other: SetLike<unknown>): boolean {
    if (this.size > sizeOf(other)) {
      return false;
    }
    for (const value of this) {
      if (!other.has(value)) {
        return false;
      }
    }
    return true;
  }

  isSupersetOf(other: SetLike<unknown>): boolean {
    return this.size >= sizeOf(other) && this.#agrees(other.keys(), true);
  }

  isDisjointFrom(other: SetLike<unknown>): boolean {
    if (this.size > sizeOf(other)) {
      return this.#agrees(other.keys(), false);
    }
    for (const value of this) {
      if (other.has(value)) {
        return false;
      }
    }
    return true;
  }

  /** Whether this set has each of `keys`, or none of them; the first that says no closes them. */
  #agrees(keys: Keyed<unknown>, has: boolean): boolean {
    for (let step = keys.next(); step.done !== true; step = keys.next()) {
      if (this.has(step.value) !== has) {
        keys.return?.();
        return false;
      }
    }
    return true;
  }

  values(): Iterator<T> {
    return new SetValues<T>(this.#kept);
  }

  [Symbol.iterator](): Iterator<T> {
    return this.values();
  }

  protected first$(): number {
    return this.#kept.numberFrom(0);
  }

  protected after$(at: number): number {
    return this.#kept.numberFrom(at + 1);
  }

  protected value$(at: number): T {
    return elementAt(this.#kept.list, this.#kept.firstFrom(at));
  }
}
