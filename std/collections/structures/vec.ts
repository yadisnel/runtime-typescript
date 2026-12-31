import { elementAt, firstPlaces, lengthOf, listWith, putAt } from "../native.ts";
import { checkCount, checkPlace, checkUnchanged } from "./bounds.ts";
import { insertAt, removeAt } from "./lists.ts";
import { orderOf, sameKey } from "./order.ts";
import { sortStable, sortUnstable } from "./sort.ts";
import { Walk } from "./walk.ts";

/** The room that the first element makes in a list without any. */
const FIRST_ROOM: i64 = 4;

/**
 * A growable list of elements of one type.
 * @example
 * ```ts
 * const words = Vec.from(["pear", "apple", "plum"]);
 * words.sort();
 * console.log(words.at(0)); // apple
 * console.log(words.pop()); // plum
 * console.log(words.length); // 2
 * ```
 */
export class Vec<T> {
  private items: T[];
  private room: i64;

  constructor(capacity: i64 = 0) {
    checkCount(capacity);
    this.items = listWith(capacity);
    this.room = capacity;
  }

  static from<T>(items: Iterable<T>): Vec<T> {
    const out = new Vec<T>();
    out.extend(items);
    return out;
  }

  static withCapacity<T>(capacity: i64): Vec<T> {
    return new Vec<T>(capacity);
  }

  get length(): i64 {
    return lengthOf(this.items);
  }

  get capacity(): i64 {
    return this.room;
  }

  get(i: i64): T | undefined {
    return i < 0 || i >= this.length ? undefined : elementAt(this.items, i);
  }

  at(i: i64): T {
    checkPlace(i, this.length);
    return elementAt(this.items, i);
  }

  set(i: i64, v: T): void {
    checkPlace(i, this.length);
    putAt(this.items, v, i);
  }

  /** Adds `v` at the end. */
  push(v: T): void {
    this.makeRoom();
    this.items.push(v);
  }

  pop(): T | undefined {
    const last = this.length - 1;
    if (last < 0) {
      return undefined;
    }
    const value = elementAt(this.items, last);
    firstPlaces(this.items, last);
    return value;
  }

  /** Puts `v` at `i`, which may be the length, and moves what follows. */
  insert(i: i64, v: T): void {
    checkPlace(i, this.length + 1);
    this.makeRoom();
    insertAt(this.items, v, i);
  }

  /** Takes out the element at `i` and moves what follows. */
  remove(i: i64): T {
    checkPlace(i, this.length);
    return removeAt(this.items, i);
  }

  /** Takes out the element at `i` and puts the last one in its place. */
  swapRemove(i: i64): T {
    const value = this.at(i);
    const last = this.length - 1;
    putAt(this.items, elementAt(this.items, last), i);
    firstPlaces(this.items, last);
    return value;
  }

  /** Leaves the first `n` elements, or all when there are fewer. */
  truncate(n: i64): void {
    checkCount(n);
    if (n < this.length) {
      firstPlaces(this.items, n);
    }
  }

  clear(): void {
    firstPlaces(this.items, 0);
  }

  /** Makes room for `additional` elements more. */
  reserve(additional: i64): void {
    checkCount(additional);
    if (this.length + additional > this.room) {
      this.move(this.length + additional);
    }
  }

  shrinkToFit(): void {
    if (this.room > this.length) {
      this.move(this.length);
    }
  }

  /** Adds each of `items` at the end. A list that is given itself has its elements twice. */
  extend(items: Iterable<T>): void {
    for (const item of items === this ? this.toArray() : items) {
      this.push(item);
    }
  }

  /** The elements from `start` up to `end`, both kept within the bounds of the list. */
  slice(start: i64 = 0, end: i64 = this.length): Vec<T> {
    const from: i64 = start < 0 ? 0 : start;
    const to: i64 = end > this.length ? this.length : end;
    const out = new Vec<T>(to > from ? to - from : 0);
    for (let at = from; at < to; at += 1) {
      out.push(elementAt(this.items, at));
    }
    return out;
  }

  /**
   * Sorts the list. Equal elements keep the order they have. It sorts a copy, so the list stays as it was when `compare`
   * throws, and what `compare` does to the list is lost.
   */
  sort(compare: (a: T, b: T) => i32 = orderOf): void {
    this.replace(sortStable(this.toArray(), compare));
  }

  /** Sorts the list as `sort` does, with equal elements in any order. */
  sortUnstable(compare: (a: T, b: T) => i32 = orderOf): void {
    const items = this.toArray();
    sortUnstable(items, compare);
    this.replace(items);
  }

  /** The index of `v` in a sorted list, or `-(insertion point) - 1`. */
  binarySearch(v: T, compare: (a: T, b: T) => i32 = orderOf): i64 {
    const length = this.length;
    let low: i64 = 0;
    let high = length;
    while (low < high) {
      const middle = low + ((high - low) >> 1);
      const order = compare(elementAt(this.items, middle), v);
      checkUnchanged(this.length === length);
      if (order === 0) {
        return middle;
      }
      if (order < 0) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return -low - 1;
  }

  /** Leaves the first one of each run of equal elements. */
  dedup(): void {
    let kept: i64 = 0;
    for (let at: i64 = 0; at < this.length; at += 1) {
      const value = elementAt(this.items, at);
      if (kept === 0 || !sameKey(elementAt(this.items, kept - 1), value)) {
        putAt(this.items, value, kept);
        kept += 1;
      }
    }
    firstPlaces(this.items, kept);
  }

  /** Leaves the elements that `pred` accepts. It works on a copy, so an error in `pred` changes nothing. */
  retain(pred: (v: T) => boolean): void {
    const kept = this.filter(pred);
    this.items = kept.items;
    this.room = kept.room;
  }

  reverse(): void {
    let last = this.length - 1;
    for (let at: i64 = 0; at < last; at += 1) {
      const value = elementAt(this.items, at);
      putAt(this.items, elementAt(this.items, last), at);
      putAt(this.items, value, last);
      last -= 1;
    }
  }

  contains(v: T): boolean {
    return this.indexOf(v) >= 0;
  }

  /** The first index of `v`, or -1. */
  indexOf(v: T): i64 {
    for (let at: i64 = 0; at < this.length; at += 1) {
      if (sameKey(elementAt(this.items, at), v)) {
        return at;
      }
    }
    return -1;
  }

  map<U>(f: (v: T, i: i64) => U): Vec<U> {
    const out = new Vec<U>(this.length);
    for (let at: i64 = 0; at < this.length; at += 1) {
      out.push(f(elementAt(this.items, at), at));
    }
    return out;
  }

  filter(pred: (v: T, i: i64) => boolean): Vec<T> {
    const out = new Vec<T>();
    for (let at: i64 = 0; at < this.length; at += 1) {
      const value = elementAt(this.items, at);
      if (pred(value, at)) {
        out.push(value);
      }
    }
    return out;
  }

  forEach(f: (v: T, i: i64) => void): void {
    for (let at: i64 = 0; at < this.length; at += 1) {
      f(elementAt(this.items, at), at);
    }
  }

  toArray(): T[] {
    return this.slice().items;
  }

  /** The elements, in the order of a walk, for `JSON.stringify` and `rt:json`. */
  toJSON(): T[] {
    return this.toArray();
  }

  [Symbol.iterator](): Iterator<T> {
    return new Walk((at) => at < this.length, (at) => elementAt(this.items, at));
  }

  // What a `for…of` goes over the elements with (`contracts/cursors.md`).
  protected first$(): i64 {
    return this.length > 0 ? 0 : -1;
  }

  protected after$(at: i64): i64 {
    return at + 1 < this.length ? at + 1 : -1;
  }

  protected value$(at: i64): T {
    return elementAt(this.items, at);
  }

  private replace(items: T[]): void {
    this.items = items;
    this.room = lengthOf(items) > this.room ? lengthOf(items) : this.room;
  }

  /** Makes room for an element more: the room doubles when there is none left. */
  private makeRoom(): void {
    if (this.length === this.room) {
      this.move(this.room === 0 ? FIRST_ROOM : this.room * 2);
    }
  }

  /** Moves the elements to an array with room for `room`. */
  private move(room: i64): void {
    const items = listWith<T>(room);
    for (let at: i64 = 0; at < this.length; at += 1) {
      items.push(elementAt(this.items, at));
    }
    this.items = items;
    this.room = room;
  }
}
