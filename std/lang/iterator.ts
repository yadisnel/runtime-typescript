// `Iterator` and its helpers (019 FR-012). The iterators of the library extend the class, and the type
// `IteratorObject` of the global scope is this class.

export abstract class Iterator<T, TReturn = undefined, TNext = unknown> {
  abstract next(value?: TNext): IteratorResult<T, TReturn>;

  get [Symbol.toStringTag](): string {
    return "Iterator";
  }

  [Symbol.iterator](): Iterator<T, TReturn, TNext> {
    return this;
  }

  toArray(): T[] {
    const out: T[] = [];
    for (let step = this.next(); step.done !== true; step = this.next()) {
      out.push(step.value);
    }
    return out;
  }
}
