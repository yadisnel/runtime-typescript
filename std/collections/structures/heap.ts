import { elementAt, firstPlaces, lengthOf, putAt } from "../native.ts";
import { orderOf } from "./order.ts";
import { sink } from "./sort.ts";
import { Vec } from "./vec.ts";
import { Walk } from "./walk.ts";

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
    return this.order === undefined ? orderOf(a, b) : this.order(a, b);
  }

  get length(): i64 {
    return lengthOf(this.items);
  }

  push(v: T): void {
    let at = this.length;
    this.items.push(v);
    while (at > 0) {
      const parent = (at - 1) >> 1;
      const above = elementAt(this.items, parent);
      if (this.compare(above, v) >= 0) {
        break;
      }
      putAt(this.items, above, at);
      at = parent;
    }
    putAt(this.items, v, at);
  }

  /** Takes out the largest element. */
  pop(): T | undefined {
    const last = this.length - 1;
    if (last < 0) {
      return undefined;
    }
    const top = elementAt(this.items, 0);
    putAt(this.items, elementAt(this.items, last), 0);
    firstPlaces(this.items, last);
    sink(this.items, 0, [0, last], (a, b) => this.compare(a, b));
    return top;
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

  // What a `for…of` goes over the elements with (009 `contracts/cursors.md`).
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
