import { elementAt, firstPlaces, lengthOf, listWith, putAt } from "../native.ts";
import { checkCount } from "./bounds.ts";
import { Walk } from "./walk.ts";

/**
 * A queue with two ends. Each end is that of a list, so every place of a list has an element, held as its type says, and
 * an element that was taken is not kept alive.
 * @example
 * ```ts
 * const queue = new Deque<string>();
 * queue.pushBack("second");
 * queue.pushFront("first");
 * console.log(queue.popFront()); // first
 * console.log(queue.length); // 1
 * ```
 */
export class Deque<T> {
  /** The elements of the front, from the middle of the queue to its first one. */
  private front: T[] = [];
  /** The other ones, from the middle to the last one. */
  private back: T[];

  constructor(capacity: i64 = 0) {
    checkCount(capacity);
    this.back = listWith(capacity);
  }

  get length(): i64 {
    return lengthOf(this.front) + lengthOf(this.back);
  }

  pushBack(v: T): void {
    this.back.push(v);
  }

  pushFront(v: T): void {
    this.front.push(v);
  }

  popBack(): T | undefined {
    return takeLast(this.back, this.front);
  }

  popFront(): T | undefined {
    return takeLast(this.front, this.back);
  }

  peekBack(): T | undefined {
    return this.get(this.length - 1);
  }

  peekFront(): T | undefined {
    return this.get(0);
  }

  get(i: i64): T | undefined {
    return i < 0 || i >= this.length ? undefined : this.present(i);
  }

  clear(): void {
    this.front = [];
    this.back = [];
  }

  /** The elements, in the order of a walk, for `JSON.stringify` and `rt:json`. */
  toJSON(): T[] {
    return [...this];
  }

  [Symbol.iterator](): Iterator<T> {
    return new Walk((at) => at < this.length, (at) => this.present(at));
  }

  // What a `for…of` goes over the elements with (009 `contracts/cursors.md`).
  protected first$(): i64 {
    return this.length > 0 ? 0 : -1;
  }

  protected after$(at: i64): i64 {
    return at + 1 < this.length ? at + 1 : -1;
  }

  protected value$(at: i64): T {
    return this.present(at);
  }

  /** The element `i`, which is one of them. */
  private present(i: i64): T {
    const inFront = lengthOf(this.front);
    return i < inFront ? elementAt(this.front, inFront - 1 - i) : elementAt(this.back, i - inFront);
  }
}

/** Takes the last element of `list`, the one at its end of the queue. */
function takeLast<T>(list: T[], other: T[]): T | undefined {
  if (lengthOf(list) === 0) {
    share(other, list);
  }
  const last = lengthOf(list) - 1;
  if (last < 0) {
    return undefined;
  }
  const value = elementAt(list, last);
  firstPlaces(list, last);
  return value;
}

/** Moves to `empty` the half of `full` that is next to it. Half, so that many elements are taken before the next time. */
function share<T>(full: T[], empty: T[]): void {
  const length = lengthOf(full);
  const moved = (length + 1) >> 1;
  for (let i = moved - 1; i >= 0; i -= 1) {
    empty.push(elementAt(full, i));
  }
  for (let i = moved; i < length; i += 1) {
    putAt(full, elementAt(full, i), i - moved);
  }
  firstPlaces(full, length - moved);
}
