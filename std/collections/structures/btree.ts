import { elementAt, firstPlaces, lengthOf, putAt } from "../native.ts";
import { checkUnchanged } from "./bounds.ts";
import { insertAt, removeAt, takeFrom } from "./lists.ts";
import { orderOf } from "./order.ts";

/** A node has up to 16 children, so up to 15 keys. */
const MOST_KEYS: i64 = 15;
/** The keys that a node other than the root has at least: two of these and a key between them fill a node. */
const FEWEST_KEYS: i64 = 7;

class Node<K, V> {
  constructor(
    readonly keys: K[],
    readonly values: V[],
    /** None in a leaf, and one more than keys in any other node. */
    readonly children: Node<K, V>[],
  ) {}

  get count(): i64 {
    return lengthOf(this.keys);
  }

  isLeaf(): boolean {
    return lengthOf(this.children) === 0;
  }

  entry(at: i64): [K, V] {
    return [elementAt(this.keys, at), elementAt(this.values, at)];
  }

  /** Splits the full child at `at`: its middle key comes up here. */
  splitChild(at: i64): void {
    const child = elementAt(this.children, at);
    const values = takeFrom(child.values, FEWEST_KEYS + 1);
    const keys = takeFrom(child.keys, FEWEST_KEYS + 1);
    const children = child.isLeaf() ? [] : takeFrom(child.children, FEWEST_KEYS + 1);
    insertAt(this.children, new Node(keys, values, children), at + 1);
    insertAt(this.keys, removeAt(child.keys, FEWEST_KEYS), at);
    insertAt(this.values, removeAt(child.values, FEWEST_KEYS), at);
  }

  /** Joins the child at `at`, the key after it and the next child in the first one. */
  mergeChildren(at: i64): void {
    const left = elementAt(this.children, at);
    const right = removeAt(this.children, at + 1);
    left.keys.push(removeAt(this.keys, at));
    left.values.push(removeAt(this.values, at));
    for (let i: i64 = 0; i < right.count; i += 1) {
      left.keys.push(elementAt(right.keys, i));
      left.values.push(elementAt(right.values, i));
    }
    for (let i: i64 = 0; i < lengthOf(right.children); i += 1) {
      left.children.push(elementAt(right.children, i));
    }
  }

  /** Moves the last key of the child before `at` up here, and the key that was here to the child at `at`. */
  private borrowBefore(at: i64): void {
    const from = elementAt(this.children, at - 1);
    const to = elementAt(this.children, at);
    insertAt(to.keys, elementAt(this.keys, at - 1), 0);
    insertAt(to.values, elementAt(this.values, at - 1), 0);
    putAt(this.values, removeAt(from.values, from.count - 1), at - 1);
    putAt(this.keys, removeAt(from.keys, from.count - 1), at - 1);
    if (!from.isLeaf()) {
      insertAt(to.children, removeAt(from.children, lengthOf(from.children) - 1), 0);
    }
  }

  /** The same with the first key of the child after `at`. */
  private borrowAfter(at: i64): void {
    const from = elementAt(this.children, at + 1);
    const to = elementAt(this.children, at);
    to.keys.push(elementAt(this.keys, at));
    to.values.push(elementAt(this.values, at));
    putAt(this.keys, removeAt(from.keys, 0), at);
    putAt(this.values, removeAt(from.values, 0), at);
    if (!from.isLeaf()) {
      to.children.push(removeAt(from.children, 0));
    }
  }

  /** The child at `at` with a key more than the fewest, so that it can lose one. */
  spareChild(at: i64): Node<K, V> {
    if (elementAt(this.children, at).count > FEWEST_KEYS) {
      return elementAt(this.children, at);
    }
    if (at > 0 && elementAt(this.children, at - 1).count > FEWEST_KEYS) {
      this.borrowBefore(at);
      return elementAt(this.children, at);
    }
    if (at < this.count && elementAt(this.children, at + 1).count > FEWEST_KEYS) {
      this.borrowAfter(at);
      return elementAt(this.children, at);
    }
    const first = at < this.count ? at : at - 1;
    this.mergeChildren(first);
    return elementAt(this.children, first);
  }

  /** Takes out the last entry below this node, which has a key to spare. */
  takeLast(): [K, V] {
    if (!this.isLeaf()) {
      return this.spareChild(this.count).takeLast();
    }
    const last = this.entry(this.count - 1);
    firstPlaces(this.values, this.count - 1);
    firstPlaces(this.keys, this.count - 1);
    return last;
  }

  /** The same with the first entry. */
  takeFirst(): [K, V] {
    if (!this.isLeaf()) {
      return this.spareChild(0).takeFirst();
    }
    return [removeAt(this.keys, 0), removeAt(this.values, 0)];
  }
}

/** What a walk over a map reads of it. */
interface Source<K, V> {
  root(): Node<K, V>;
  /** How many times the map has changed its nodes. */
  version(): i64;
  bound(node: Node<K, V>, k: K, isAfter: boolean): i64;
}

/** The entries of a map in order. When the map changes on the way, it goes on after the last key it gave. */
class Entries<K, V, R> extends Iterator<R> {
  /** The nodes from the root to the next entry, and the place of the next key in each. */
  private path: Node<K, V>[] = [];
  private places: i64[] = [];
  private seen: i64 = -1;
  private isAfter = false;

  constructor(
    private readonly source: Source<K, V>,
    /** The key to start from, or none. */
    private readonly from: K[],
    private readonly isWithin: (k: K) => boolean,
    private readonly shown: (k: K, v: V) => R,
  ) {
    super();
  }

  next(): IteratorResult<R> {
    if (this.seen !== this.source.version()) {
      this.seek();
    }
    const top = lengthOf(this.path) - 1;
    if (top < 0) {
      return { value: undefined, done: true };
    }
    const node = elementAt(this.path, top);
    const place = elementAt(this.places, top);
    const key = elementAt(node.keys, place);
    if (!this.isWithin(key)) {
      return { value: undefined, done: true };
    }
    firstPlaces(this.from, 0);
    this.from.push(key);
    this.isAfter = true;
    putAt(this.places, place + 1, top);
    if (!node.isLeaf()) {
      this.descend(elementAt(node.children, place + 1));
    }
    this.leaveEnded();
    return { value: this.shown(key, elementAt(node.values, place)), done: false };
  }

  /** Finds the next entry from the root. */
  private seek(): void {
    this.seen = this.source.version();
    this.path = [];
    this.places = [];
    this.descend(this.source.root());
    this.leaveEnded();
  }

  private descend(from: Node<K, V>): void {
    let node = from;
    while (true) {
      const place = lengthOf(this.from) === 0
        ? 0
        : this.source.bound(node, elementAt(this.from, 0), this.isAfter);
      this.path.push(node);
      this.places.push(place);
      if (node.isLeaf()) {
        return;
      }
      node = elementAt(node.children, place);
    }
  }

  /** Goes up from the nodes without more keys. */
  private leaveEnded(): void {
    let top = lengthOf(this.path) - 1;
    while (top >= 0 && elementAt(this.places, top) >= elementAt(this.path, top).count) {
      firstPlaces(this.path, top);
      firstPlaces(this.places, top);
      top -= 1;
    }
  }
}

/**
 * A map in the order of its keys, kept in a B-tree.
 * @example
 * ```ts
 * const prices = new BTreeMap<string, number>();
 * prices.set("pear", 2);
 * prices.set("apple", 1);
 * prices.set("plum", 3);
 * console.log(prices.first()?.[0]); // apple
 * for (const [name, price] of prices.range("p")) {
 *   console.log(`${name} ${price}`);
 * }
 * ```
 */
export class BTreeMap<K, V> {
  private root: Node<K, V> = new Node<K, V>([], [], []);
  private entriesHeld: i64 = 0;
  private changes: i64 = 0;

  /** Without `order`, the natural one: a copy of `structuredClone` cannot take a function. */
  constructor(private readonly order?: (a: K, b: K) => i32) {}

  private compare(a: K, b: K): i32 {
    const changes = this.changes;
    const order = this.order === undefined ? orderOf(a, b) : this.order(a, b);
    checkUnchanged(this.changes === changes);
    return order;
  }

  get size(): i64 {
    return this.entriesHeld;
  }

  get(k: K): V | undefined {
    let node = this.root;
    while (true) {
      const place = this.bound(node, k, false);
      if (this.isAt(node, place, k)) {
        return elementAt(node.values, place);
      }
      if (node.isLeaf()) {
        return undefined;
      }
      node = elementAt(node.children, place);
    }
  }

  has(k: K): boolean {
    const least = this.ceiling(k);
    return least !== undefined && this.compare(least[0], k) === 0;
  }

  /** Gives `v` to `k`, and returns the value that it had. Full nodes are split on the way down. */
  set(k: K, v: V): V | undefined {
    if (this.root.count === MOST_KEYS) {
      this.root = new Node<K, V>([], [], [this.root]);
      this.root.splitChild(0);
      this.changes += 1;
    }
    let node = this.root;
    while (true) {
      let place = this.bound(node, k, false);
      if (this.isAt(node, place, k)) {
        const before = elementAt(node.values, place);
        putAt(node.values, v, place);
        return before;
      }
      if (node.isLeaf()) {
        insertAt(node.keys, k, place);
        insertAt(node.values, v, place);
        this.entriesHeld += 1;
        this.changes += 1;
        return undefined;
      }
      if (elementAt(node.children, place).count === MOST_KEYS) {
        node.splitChild(place);
        this.changes += 1;
        place = this.bound(node, k, false);
        if (this.isAt(node, place, k)) {
          continue;
        }
      }
      node = elementAt(node.children, place);
    }
  }

  /** Takes out `k`, and returns the value that it had. */
  delete(k: K): V | undefined {
    if (!this.has(k)) {
      return undefined;
    }
    // The search moves keys between the nodes, also when an error in `order` ends it.
    this.changes += 1;
    this.lower();
    const value = this.take(k);
    this.lower();
    this.entriesHeld -= 1;
    return value;
  }

  /** Takes out a root without keys, whose only child has them all. */
  private lower(): void {
    if (this.root.count === 0 && !this.root.isLeaf()) {
      this.root = elementAt(this.root.children, 0);
    }
  }

  first(): [K, V] | undefined {
    let node = this.root;
    while (!node.isLeaf()) {
      node = elementAt(node.children, 0);
    }
    return node.count === 0 ? undefined : node.entry(0);
  }

  last(): [K, V] | undefined {
    let node = this.root;
    while (!node.isLeaf()) {
      node = elementAt(node.children, node.count);
    }
    return node.count === 0 ? undefined : node.entry(node.count - 1);
  }

  /** The entries from `from` up to `to`, which is left out unless `inclusiveEnd`. */
  range(from?: K, to?: K, options?: { inclusiveEnd?: boolean }): IteratorObject<[K, V]> {
    const start: K[] = [];
    if (from !== undefined) {
      start.push(from);
    }
    if (to === undefined) {
      return this.walk(start, () => true, (k, v): [K, V] => [k, v]);
    }
    const most: i32 = options?.inclusiveEnd === true ? 0 : -1;
    return this.walk(start, (k) => this.compare(k, to) <= most, (k, v): [K, V] => [k, v]);
  }

  /** The entry with the largest key that is not above `k`. */
  floor(k: K): [K, V] | undefined {
    let best: [K, V] | undefined = undefined;
    let node = this.root;
    while (true) {
      const place = this.bound(node, k, true);
      if (place > 0) {
        best = node.entry(place - 1);
      }
      if (node.isLeaf()) {
        return best;
      }
      node = elementAt(node.children, place);
    }
  }

  /** The entry with the least key that is not below `k`. */
  ceiling(k: K): [K, V] | undefined {
    let best: [K, V] | undefined = undefined;
    let node = this.root;
    while (true) {
      const place = this.bound(node, k, false);
      if (place < node.count) {
        best = node.entry(place);
      }
      if (node.isLeaf()) {
        return best;
      }
      node = elementAt(node.children, place);
    }
  }

  keys(): IteratorObject<K> {
    return this.walk([], () => true, (k) => k);
  }

  values(): IteratorObject<V> {
    return this.walk([], () => true, (_, v) => v);
  }

  entries(): IteratorObject<[K, V]> {
    return this.range();
  }

  clear(): void {
    this.root = new Node<K, V>([], [], []);
    this.entriesHeld = 0;
    this.changes += 1;
  }

  /** The entries, in the order of the keys, for `JSON.stringify` and `rt:json`. */
  toJSON(): [K, V][] {
    return [...this];
  }

  [Symbol.iterator](): Iterator<[K, V]> {
    return this.range();
  }

  private walk<R>(from: K[], isWithin: (k: K) => boolean, shown: (k: K, v: V) => R): IteratorObject<
    R
  > {
    const source: Source<K, V> = {
      root: () => this.root,
      version: () => this.changes,
      bound: (node, k, isAfter) => this.bound(node, k, isAfter),
    };
    return new Entries(source, from, isWithin, shown);
  }

  /** The place of the first key of `node` that is not below `k`, or that is above it when `isAfter`. */
  private bound(node: Node<K, V>, k: K, isAfter: boolean): i64 {
    let low: i64 = 0;
    let high = node.count;
    while (low < high) {
      const middle = (low + high) >> 1;
      const order = this.compare(elementAt(node.keys, middle), k);
      if (order < 0 || (isAfter && order === 0)) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return low;
  }

  private isAt(node: Node<K, V>, place: i64, k: K): boolean {
    return place < node.count && this.compare(elementAt(node.keys, place), k) === 0;
  }

  /** Takes out `k`, which the map has. Each node has a key to spare before the search enters it. */
  private take(k: K): V {
    let node = this.root;
    while (true) {
      const place = this.bound(node, k, false);
      if (!this.isAt(node, place, k)) {
        node = node.spareChild(place);
        continue;
      }
      if (node.isLeaf()) {
        removeAt(node.keys, place);
        return removeAt(node.values, place);
      }
      const value = elementAt(node.values, place);
      const before = elementAt(node.children, place);
      const after = elementAt(node.children, place + 1);
      if (before.count <= FEWEST_KEYS && after.count <= FEWEST_KEYS) {
        node.mergeChildren(place);
        node = before;
        continue;
      }
      const [key, held] = before.count > FEWEST_KEYS ? before.takeLast() : after.takeFirst();
      putAt(node.keys, key, place);
      putAt(node.values, held, place);
      return value;
    }
  }
}
