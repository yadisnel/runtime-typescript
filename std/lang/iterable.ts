// `[Symbol.iterator]()` of a list and of an `Iterable` that may be one (009 FR-007).
import { Iterator as Base } from "./iterator.ts";
import { listedAt, listedLength } from "./native.ts";

/** What goes over the list that an `Iterable` stands for: an array, a tuple or the characters of a text. */
class Listed<T> extends Base<T> {
  /** The next place; -1 at the end. */
  private place = 0;

  constructor(private readonly source: Iterable<T>) {
    super();
  }

  override get [Symbol.toStringTag](): string {
    const source: unknown = this.source;
    return typeof source === "string" ? "String Iterator" : "Array Iterator";
  }

  override next(): IteratorResult<T, undefined> {
    const place = this.place;
    if (place < 0 || place >= listedLength(this.source)) {
      this.place = -1;
      return { value: undefined, done: true };
    }
    this.place = place + 1;
    return { value: listedAt(this.source, place), done: false };
  }
}

/** The iterator of a tuple, of a text or of one of several kinds of list. */
export function overList<T>(self: Iterable<T>): Base<T> {
  return new Listed<T>(self);
}

/** The iterator of an `Iterable`. */
export function iteratorOf<T>(self: Iterable<T>): Iterator<T, unknown, unknown> {
  return listedLength(self) < 0 ? self[Symbol.iterator]() : new Listed<T>(self);
}
