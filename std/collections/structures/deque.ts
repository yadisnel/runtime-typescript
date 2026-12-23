import { elementAt, lengthOf, putAt, retyped } from "../native.ts";
import { checkCount } from "./bounds.ts";
import { Walk } from "./walk.ts";

/** The places of the first ring; every ring has a power of two. */
const FIRST_RING: i64 = 8;

/** A queue with two ends over a ring of places. */
export class Deque<T> {
  private ring: (T | undefined)[];
  private first: i64 = 0;
  private count: i64 = 0;

  constructor(capacity: i64 = 0) {
    checkCount(capacity);
    this.ring = empty(capacity);
  }

  get length(): i64 {
    return this.count;
  }

  pushBack(v: T): void {
    this.grow();
    putAt(this.ring, v, this.place(this.count));
    this.count += 1;
  }

  pushFront(v: T): void {
    this.grow();
    this.first = this.place(-1);
    putAt(this.ring, v, this.first);
    this.count += 1;
  }

  popBack(): T | undefined {
    if (this.count === 0) {
      return undefined;
    }
    this.count -= 1;
    return this.take(this.place(this.count));
  }

  popFront(): T | undefined {
    if (this.count === 0) {
      return undefined;
    }
    const at = this.first;
    this.first = this.place(1);
    this.count -= 1;
    return this.take(at);
  }

  peekBack(): T | undefined {
    return this.get(this.count - 1);
  }

  peekFront(): T | undefined {
    return this.get(0);
  }

  get(i: i64): T | undefined {
    return i < 0 || i >= this.count ? undefined : elementAt(this.ring, this.place(i));
  }

  clear(): void {
    this.ring = empty(0);
    this.first = 0;
    this.count = 0;
  }

  [Symbol.iterator](): Iterator<T> {
    return new Walk((at) => at < this.count, (at) => this.present(at));
  }

  /** The element `i`, which is one of them. */
  private present(i: i64): T {
    return retyped<T | undefined, T>(elementAt(this.ring, this.place(i)));
  }

  /** The place in the ring of the element `i`. */
  private place(i: i64): i64 {
    return (this.first + i) & (lengthOf(this.ring) - 1);
  }

  /** The value at `at`, which the ring no longer keeps alive. */
  private take(at: i64): T | undefined {
    const value = elementAt(this.ring, at);
    putAt(this.ring, undefined, at);
    return value;
  }

  private grow(): void {
    if (this.count < lengthOf(this.ring)) {
      return;
    }
    const larger = empty<T>(this.count + 1);
    for (let i: i64 = 0; i < this.count; i += 1) {
      putAt(larger, this.get(i), i);
    }
    this.ring = larger;
    this.first = 0;
  }
}

/** A ring with room for `capacity` elements. */
function empty<T>(capacity: i64): (T | undefined)[] {
  let places = FIRST_RING;
  while (places < capacity) {
    places *= 2;
  }
  const ring: (T | undefined)[] = [];
  for (let i: i64 = 0; i < places; i += 1) {
    ring.push(undefined);
  }
  return ring;
}
