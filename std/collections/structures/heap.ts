import { elementAt, firstPlaces, lengthOf, putAt } from "../native.ts";
import { checkUnchanged } from "./bounds.ts";
import { orderOf } from "./order.ts";
import { Vec } from "./vec.ts";
import { Walk } from "./walk.ts";

/** The place above `at`, which is not the top. */
function parentOf(at: i64): i64 {
  return (at - 1) >> 1;
}

/**
 * A heap whose top is its largest element. The children of the one at `i` are at `2 * i + 1` and `2 * i + 2`.
 * @example
 * ```ts
 * const heap = new BinaryHeap<number>((a, b) => (a < b ? 1 : a > b ? -1 : 0));
 * heap.push(5);
 * heap.push(1);
 * heap.push(3);
 * console.log(heap.pop()); // 1
 * console.log(heap.peek()); // 3
 * ```
 */
export class BinaryHeap<T> {
  private readonly items: T[] = [];

  /** Without `order`, the natural one: a copy of `structuredClone` cannot take a function. */
  constructor(private readonly order?: (a: T, b: T) => i32) {}

  private compare(a: T, b: T): i32 {
    const length = this.length;
    const order = this.order === undefined ? orderOf(a, b) : this.order(a, b);
    checkUnchanged(this.length === length);
    return order;
  }

  get length(): i64 {
    return lengthOf(this.items);
  }

  // `push` and `pop` compare first and move the elements after, so an error in `order` leaves the heap as it was.

  push(v: T): void {
    const last = this.length;
    let place = last;
    while (place > 0 && this.compare(elementAt(this.items, parentOf(place)), v) < 0) {
      place = parentOf(place);
    }
    this.items.push(v);
    for (let at = last; at > place; at = parentOf(at)) {
      putAt(this.items, elementAt(this.items, parentOf(at)), at);
    }
    putAt(this.items, v, place);
  }

  /** Takes out the largest element. */
  pop(): T | undefined {
    const last = this.length - 1;
    if (last < 0) {
      return undefined;
    }
    // The last element goes down from the top, and each one above its place goes up to the place of its parent.
    let carried = elementAt(this.items, last);
    let at = this.placeBelow(carried, last);
    while (at > 0) {
      const above = elementAt(this.items, at);
      putAt(this.items, carried, at);
      carried = above;
      at = parentOf(at);
    }
    const top = elementAt(this.items, 0);
    putAt(this.items, carried, 0);
    firstPlaces(this.items, last);
    return top;
  }

  /** The place of `v` among the first `length` elements when it goes down from the top. */
  private placeBelow(v: T, length: i64): i64 {
    let place: i64 = 0;
    while (2 * place + 1 < length) {
      let child = 2 * place + 1;
      if (
        child + 1 < length &&
        this.compare(elementAt(this.items, child), elementAt(this.items, child + 1)) < 0
      ) {
        child += 1;
      }
      if (this.compare(v, elementAt(this.items, child)) >= 0) {
        break;
      }
      place = child;
    }
    return place;
  }

  peek(): T | undefined {
    return this.length === 0 ? undefined : elementAt(this.items, 0);
  }

  clear(): void {
    firstPlaces(this.items, 0);
  }

  /** Moves the elements, from the least to the largest, to a list. */
  intoSortedVec(): Vec<T> {
    const out = new Vec<T>(this.length);
    out.extend(this);
    out.sortUnstable((a, b) => this.compare(a, b));
    this.clear();
    return out;
  }

  /** The elements, in the order of a walk, for `JSON.stringify` and `rt:json`. */
  toJSON(): T[] {
    return [...this];
  }

  /** The elements in the order of the heap. */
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
}
