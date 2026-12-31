import { elementAt, firstPlaces, putAt } from "../native.ts";
import { checkCount, checkUnchanged } from "./bounds.ts";
import { FromLast, Table } from "./table.ts";

/**
 * A map by the value of its keys: two objects with the same properties are one key.
 * @example
 * ```ts
 * const visits = new HashMap<{ x: number; y: number }, number>();
 * visits.update({ x: 1, y: 2 }, (count) => (count ?? 0) + 1);
 * visits.update({ x: 1, y: 2 }, (count) => (count ?? 0) + 1);
 * console.log(visits.get({ x: 1, y: 2 })); // 2
 * console.log(visits.size); // 1
 * ```
 */
export class HashMap<K, V> extends Table<K> {
  /** The value of the key at each place. */
  private readonly held: V[] = [];

  constructor(entries?: Iterable<readonly [K, V]>) {
    super();
    if (entries !== undefined) {
      for (const [k, v] of entries) {
        this.set(k, v);
      }
    }
  }

  static withCapacity<K, V>(capacity: i64): HashMap<K, V> {
    const out = new HashMap<K, V>();
    out.reserve(capacity);
    return out;
  }

  get(k: K): V | undefined {
    const place = this.placeOf(k);
    return place < 0 ? undefined : elementAt(this.held, place);
  }

  getOr(k: K, fallback: V): V {
    const place = this.placeOf(k);
    return place < 0 ? fallback : elementAt(this.held, place);
  }

  has(k: K): boolean {
    return this.placeOf(k) >= 0;
  }

  /** Gives `k` the value `v`, and returns the one it had. */
  set(k: K, v: V): V | undefined {
    return this.put(k, this.hashOfNew(k), v);
  }

  /** Gives `k` what `f` makes of the value it has. */
  update(k: K, f: (v: V | undefined) => V): V {
    const hash = this.hashOfNew(k);
    const place = this.search(k, hash);
    const value = f(place < 0 ? undefined : elementAt(this.held, place));
    // `f` may have changed the map.
    this.put(k, hash, value);
    return value;
  }

  /** The value of `k`, which gets the one of `f` when it has none. */
  getOrInsert(k: K, f: () => V): V {
    const hash = this.hashOfNew(k);
    const place = this.search(k, hash);
    if (place >= 0) {
      return elementAt(this.held, place);
    }
    const value = f();
    this.put(k, hash, value);
    return value;
  }

  /** Takes out `k`, and returns the value it had. */
  delete(k: K): V | undefined {
    const place = this.placeOf(k);
    return place < 0 ? undefined : this.removeAt(place);
  }

  clear(): void {
    this.takeOutAll();
    firstPlaces(this.held, 0);
  }

  keys(): IteratorObject<K> {
    return new FromLast(() => this.size, (place) => elementAt(this.items, place));
  }

  values(): IteratorObject<V> {
    return new FromLast(() => this.size, (place) => elementAt(this.held, place));
  }

  entries(): IteratorObject<[K, V]> {
    return this.walk();
  }

  forEach(f: (v: V, k: K) => void): void {
    for (const [k, v] of this.walk()) {
      f(v, k);
    }
  }

  /** Keeps the entries that `pred` accepts. */
  retain(pred: (k: K, v: V) => boolean): void {
    for (let place = this.size - 1; place >= 0; place -= 1) {
      const size = this.size;
      const isKept = pred(elementAt(this.items, place), elementAt(this.held, place));
      checkUnchanged(this.size === size);
      if (!isKept) {
        this.removeAt(place);
      }
    }
  }

  /** Makes room for `additional` more entries. */
  reserve(additional: i64): void {
    checkCount(additional);
    this.makeRoom(additional);
  }

  /** The same entries in a `Map`, where an object is only the same key as itself. */
  toMap(): Map<K, V> {
    const out = new Map<K, V>();
    this.forEach((v, k) => {
      out.set(k, v);
    });
    return out;
  }

  /** The entries, as the constructor takes them, for `JSON.stringify` and `rt:json`. */
  toJSON(): [K, V][] {
    return [...this];
  }

  [Symbol.iterator](): Iterator<[K, V]> {
    return this.walk();
  }

  protected value$(at: i64): [K, V] {
    return [elementAt(this.items, at), elementAt(this.held, at)];
  }

  private walk(): FromLast<[K, V]> {
    return new FromLast(
      () => this.size,
      (place): [K, V] => [elementAt(this.items, place), elementAt(this.held, place)],
    );
  }

  private placeOf(k: K): i64 {
    return this.search(k, this.hashOf(k));
  }

  private put(k: K, hash: i64, v: V): V | undefined {
    const place = this.search(k, hash);
    if (place < 0) {
      this.append(k, hash);
      this.held.push(v);
      return undefined;
    }
    const before = elementAt(this.held, place);
    putAt(this.held, v, place);
    return before;
  }

  private removeAt(place: i64): V {
    this.takeOut(place);
    const value = elementAt(this.held, place);
    // The size has one less by now.
    putAt(this.held, elementAt(this.held, this.size), place);
    firstPlaces(this.held, this.size);
    return value;
  }
}
