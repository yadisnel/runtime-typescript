// `Iterator` and its helpers. The iterators of the library extend the class, and `IteratorObject`, the
// type of what they give, is this class.
import {
  type AnyIterator,
  elementAt,
  integer,
  isArrayValue,
  keysOf,
  listedAt,
  listedLength,
  retyped,
  textOf,
  told,
  valuesOf,
} from "./native.ts";

export abstract class Iterator<T, TReturn = undefined, TNext = unknown> {
  abstract next(value?: TNext): IteratorResult<T, TReturn>;
  return?(value?: TReturn): IteratorResult<T, TReturn>;

  /** `value` itself when it extends this class; otherwise, an iterator that reads from it. */
  static from<Made>(value: Source<Made> | Iterable<Made>): Iterator<Made> {
    const given: unknown = value;
    // A text gives its characters.
    const source = typeof given === "string"
      ? iteratorOf(retyped<typeof value, Iterable<Made>>(value))
      : sourceOf(value);
    return source instanceof Iterator
      ? retyped<typeof source, Iterator<Made>>(source)
      : new Wrapped<Made>(source);
  }

  get [Symbol.toStringTag](): string {
    return "Iterator";
  }

  [Symbol.iterator](): Iterator<T, TReturn, TNext> {
    return this;
  }

  [Symbol.dispose](): void {
    this.return?.();
  }

  map<U>(change: (value: T, index: number) => U): Iterator<U> {
    return new Mapped<T, U>(this, change);
  }

  /** `S` is what `keeps` proves of the values it accepts, or `T`. */
  filter<S = T>(keeps: (value: T, index: number) => unknown): Iterator<S> {
    return new Filtered<T, S>(this, keeps);
  }

  take(limit: number): Iterator<T> {
    return new Taken<T>(this, countOf(this, limit));
  }

  drop(limit: number): Iterator<T> {
    return new Dropped<T>(this, countOf(this, limit));
  }

  flatMap<U>(change: (value: T, index: number) => Source<U> | Iterable<U>): Iterator<U> {
    return new FlatMapped<T, U>(this, change);
  }

  reduce$1(join: (total: T, value: T, index: number) => T): T {
    const first = this.next();
    if (first.done === true) {
      throw new TypeError("Reduce of a done iterator with no initial value");
    }
    return folded<T, T>(this, join, first.value, 1);
  }

  reduce<U>(join: (total: U, value: T, index: number) => U, initial: U): U {
    return folded<T, U>(this, join, initial, 0);
  }

  toArray(): T[] {
    const out: T[] = [];
    for (let step = this.next(); step.done !== true; step = this.next()) {
      out.push(step.value);
    }
    return out;
  }

  forEach(visit: (value: T, index: number) => void): void {
    let index = 0;
    for (let step = this.next(); step.done !== true; step = this.next()) {
      try {
        visit(step.value, index);
      } catch (error) {
        abandon(this, error);
      }
      index += 1;
    }
  }

  some(accepts: (value: T, index: number) => unknown): boolean {
    return search<T>(this, accepts, true) !== undefined;
  }

  every(accepts: (value: T, index: number) => unknown): boolean {
    return search<T>(this, accepts, false) === undefined;
  }

  find<S = T>(accepts: (value: T, index: number) => unknown): S | undefined {
    const found = search<T>(this, accepts, true);
    return found === undefined ? undefined : told<T, S>(found.value);
  }
}

/** What an iterator reads from. */
interface Source<T> {
  next(): IteratorResult<T, unknown>;
  return?(): IteratorResult<T, unknown>;
}

const END: IteratorReturnResult<undefined> = { value: undefined, done: true };

/** Closes `source` and throws `error`, also when closing it throws another. */
function abandon<T>(source: Source<T>, error: unknown): never {
  try {
    source.return?.();
  } finally {
    throw error;
  }
}

/** A limit as a whole number; one that is not from 0 up closes `source`. */
function countOf<T>(source: Source<T>, limit: number): number {
  const count = Math.trunc(limit);
  if (count >= 0) {
    return count;
  }
  return abandon(source, new RangeError(`${limit} must be positive`));
}

function folded<T, U>(
  source: Source<T>,
  join: (total: U, value: T, index: number) => U,
  initial: U,
  first: number,
): U {
  let total = initial;
  let index = first;
  for (let step = source.next(); step.done !== true; step = source.next()) {
    try {
      total = join(total, step.value, index);
    } catch (error) {
      abandon(source, error);
    }
    index += 1;
  }
  return total;
}

/** The first value for which `accepts` gives `wanted`, in an object; the iterator is closed then. */
function search<T>(
  source: Source<T>,
  accepts: (value: T, index: number) => unknown,
  wanted: boolean,
): { value: T } | undefined {
  let index = 0;
  for (let step = source.next(); step.done !== true; step = source.next()) {
    let found: boolean;
    try {
      found = Boolean(accepts(step.value, index)) === wanted;
    } catch (error) {
      abandon(source, error);
    }
    if (found) {
      source.return?.();
      return { value: step.value };
    }
    index += 1;
  }
  return undefined;
}

/** Where a helper is: before its first value, between two, making one, or at the end. */
type Stage = "fresh" | "paused" | "running" | "done";

/** What the methods of an iterator that take a function give: an iterator that reads from another one. */
abstract class Helper<T, U> extends Iterator<U> {
  private stage: Stage = "fresh";

  constructor(protected readonly source: Source<T>) {
    super();
  }

  override get [Symbol.toStringTag](): string {
    return "Iterator Helper";
  }

  /** The next value, or the end. */
  protected abstract advance(): IteratorResult<U, undefined>;

  /** Closes what the helper reads from. */
  protected close(): void {
    this.source.return?.();
  }

  override next(): IteratorResult<U, undefined> {
    if (this.stage === "done") {
      return END;
    }
    this.start();
    let ended = true;
    try {
      const step = this.advance();
      ended = step.done === true;
      return step;
    } finally {
      this.stage = ended ? "done" : "paused";
    }
  }

  override return(): IteratorResult<U, undefined> {
    if (this.stage === "fresh") {
      this.stage = "done";
      this.close();
    } else if (this.stage !== "done") {
      this.start();
      try {
        this.close();
      } finally {
        this.stage = "done";
      }
    }
    return END;
  }

  private start(): void {
    if (this.stage === "running") {
      throw new TypeError("Generator is already running");
    }
    this.stage = "running";
  }

  /** `call` of a value and its index, which closes the source when it throws. */
  protected ask<R>(call: (value: T, index: number) => R, value: T, index: number): R {
    try {
      return call(value, index);
    } catch (error) {
      abandon(this.source, error);
    }
  }
}

class Mapped<T, U> extends Helper<T, U> {
  private index = 0;

  constructor(source: Source<T>, private readonly change: (value: T, index: number) => U) {
    super(source);
  }

  protected override advance(): IteratorResult<U, undefined> {
    const step = this.source.next();
    if (step.done === true) {
      return END;
    }
    const value = this.ask(this.change, step.value, this.index);
    this.index += 1;
    return { value, done: false };
  }
}

class Filtered<T, S> extends Helper<T, S> {
  private index = 0;

  constructor(source: Source<T>, private readonly keeps: (value: T, index: number) => unknown) {
    super(source);
  }

  protected override advance(): IteratorResult<S, undefined> {
    for (let step = this.source.next(); step.done !== true; step = this.source.next()) {
      const kept = this.ask(this.keeps, step.value, this.index);
      this.index += 1;
      if (kept) {
        return { done: false, value: told<T, S>(step.value) };
      }
    }
    return END;
  }
}

class FlatMapped<T, U> extends Helper<T, U> {
  private index = 0;
  /** What the last call of `change` gave, while it has values. */
  private inner: Source<U> | undefined;

  constructor(
    source: Source<T>,
    private readonly change: (value: T, index: number) => Source<U> | Iterable<U>,
  ) {
    super(source);
  }

  protected override advance(): IteratorResult<U, undefined> {
    for (;;) {
      const inner = this.inner ?? this.open();
      if (inner === undefined) {
        return END;
      }
      const step = this.stepOf(inner);
      if (step.done !== true) {
        this.inner = inner;
        return { value: step.value, done: false };
      }
      this.inner = undefined;
    }
  }

  /** The iterator that the next value of the source gives. */
  private open(): Source<U> | undefined {
    const step = this.source.next();
    if (step.done === true) {
      return undefined;
    }
    const given = this.ask(this.change, step.value, this.index);
    this.index += 1;
    try {
      return sourceOf(given);
    } catch (error) {
      abandon(this.source, error);
    }
  }

  private stepOf(inner: Source<U>): IteratorResult<U, unknown> {
    try {
      return inner.next();
    } catch (error) {
      abandon(this.source, error);
    }
  }

  protected override close(): void {
    try {
      this.inner?.return?.();
    } catch (error) {
      abandon(this.source, error);
    }
    super.close();
  }
}

class Taken<T> extends Helper<T, T> {
  constructor(source: Source<T>, private left: number) {
    super(source);
  }

  protected override advance(): IteratorResult<T, undefined> {
    if (this.left === 0) {
      this.close();
      return END;
    }
    this.left -= 1;
    const step = this.source.next();
    return step.done === true ? END : { value: step.value, done: false };
  }
}

class Dropped<T> extends Helper<T, T> {
  constructor(source: Source<T>, private left: number) {
    super(source);
  }

  protected override advance(): IteratorResult<T, undefined> {
    for (; this.left > 0; this.left -= 1) {
      if (this.source.next().done === true) {
        return END;
      }
    }
    const step = this.source.next();
    return step.done === true ? END : { value: step.value, done: false };
  }
}

/** What `keys`, `values` and `entries` of an array give: it reads each element when it gets there. */
abstract class ListIterator<T, U> extends Iterator<U> {
  /** The next place; -1 at the end. */
  private place = 0;

  constructor(private readonly list: readonly T[]) {
    super();
  }

  /** What the iterator gives of the element `value` at `place`. */
  protected abstract read(value: T, place: number): U;

  override get [Symbol.toStringTag](): string {
    return "Array Iterator";
  }

  override next(): IteratorResult<U, undefined> {
    const place = this.place;
    if (place < 0 || place >= this.list.length) {
      this.place = -1;
      return END;
    }
    this.place = place + 1;
    return { value: this.read(elementAt(this.list, place), place), done: false };
  }
}

export class ListEntries<T> extends ListIterator<T, [number, T]> {
  protected override read(value: T, place: number): [number, T] {
    return [place, value];
  }
}

export class ListKeys<T> extends ListIterator<T, number> {
  protected override read(_: T, place: number): number {
    return place;
  }
}

export class ListValues<T> extends ListIterator<T, T> {
  protected override read(value: T): T {
    return value;
  }
}

/** The iterator of `value`, or `value` itself when it is one with no `[Symbol.iterator]`. A text is refused. */
function sourceOf<T>(value: Source<T> | Iterable<T>): Source<T> {
  if (typeof value === "string") {
    throw new TypeError("Iterator.prototype.flatMap called on non-object");
  }
  return Symbol.iterator in value ? iteratorOf(value) : value;
}

/** An iterator of the program that does not extend `Iterator`, with the methods of one. */
class Wrapped<T> extends Iterator<T> {
  constructor(private readonly source: Source<T>) {
    super();
  }

  override next(): IteratorResult<T, undefined> {
    const step = this.source.next();
    return step.done === true ? END : step;
  }

  override return(): IteratorResult<T, undefined> {
    this.source.return?.();
    return END;
  }
}

/** What goes over the list that an `Iterable` stands for: an array, a tuple or the characters of a text. */
class Listed<T> extends Iterator<T> {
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
export function overList<T>(self: Iterable<T>): Iterator<T> {
  return new Listed<T>(self);
}

/** The iterator of an `Iterable`. */
export function iteratorOf<T>(self: Iterable<T>): AnyIterator<T> {
  return listedLength(self) < 0 ? self[Symbol.iterator]() : new Listed<T>(self);
}

/** The most elements that an array has. */
const MOST_ELEMENTS = 4294967295;

/** Something with a length and a property for each of its places. Its type does not say that it is iterable, and it may be
 * a text, a typed array or another object with an iterator. */
export interface Sized {
  readonly length: number;
}

/** What the iterator of `items` gives, or its places when it has none. */
export function elementsLike<T>(items: Sized): (T | undefined)[] {
  // The places of an array are what its iterator gives.
  if (typeof items === "string" || (!isArrayValue(items) && Symbol.iterator in items)) {
    return [...retyped<Sized, Iterable<T>>(items)];
  }
  return placesOf<T>(items);
}

/** The elements in the places of `items`, `undefined` in those that have none. */
export function placesOf<T>(items: Sized): (T | undefined)[] {
  const keys = keysOf(items);
  const values: unknown[] = valuesOf(items);
  const length = integer(items.length);
  if (length > MOST_ELEMENTS) {
    throw new RangeError(`Invalid array length: ${length}`);
  }
  const out: (T | undefined)[] = [];
  for (let index = 0; index < length; index += 1) {
    const at = placeOf(keys, index);
    out.push(at < 0 ? undefined : retyped(elementAt(values, at)));
  }
  return out;
}

/** Where `keys` has the name of the place `index`, or -1. */
function placeOf(keys: readonly string[], index: number): number {
  // The only name is `length`.
  if (keys.length < 2) {
    return -1;
  }
  const name = textOf(index);
  let at = 0;
  for (const key of keys) {
    if (key === name) {
      return at;
    }
    at += 1;
  }
  return -1;
}
