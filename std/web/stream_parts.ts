// What the streams share (021 FR-005): the queue with the sizes of its chunks, and promises that their owner settles.
import {
  detached,
  elementAt,
  fulfilPromise,
  pendingPromise,
  rejectPromise,
} from "../lang/native.ts";

/** The size of a chunk by the strategy of its stream. */
export type Size<T> = (chunk: T) => number;

/** How much a stream keeps, and how each chunk is measured. */
export interface QueuingStrategy<T> {
  highWaterMark?: number;
  size?: Size<T>;
}

/** A promise already fulfilled. */
export function fulfilled(): Promise<void> {
  const promise = pendingPromise<void>();
  fulfilPromise(promise, undefined);
  return promise;
}

/** A promise already rejected with `reason`. */
export function rejected<T>(reason: unknown): Promise<T> {
  const promise = pendingPromise<T>();
  rejectPromise(promise, reason);
  return promise;
}

/** Nobody has to handle the rejection of `promise`. */
export function quiet(promise: Promise<void>): Promise<void> {
  silence(promise);
  return promise;
}

/** The same for a promise that the caller has. */
export function silence(promise: Promise<void>): void {
  detached(settled(promise));
}

async function settled(promise: Promise<void>): Promise<void> {
  await endsWell(promise);
}

/** Whether a step ends well. Who asked for it has its error. */
export async function endsWell(step: Promise<unknown>): Promise<boolean> {
  try {
    await step;
    return true;
  } catch {
    return false;
  }
}

/** What `run`, a function of the program, gives, as a promise: what it throws rejects it. */
export function promised(run: () => unknown): Promise<unknown> {
  try {
    return Promise.resolve(run());
  } catch (error) {
    return rejected(error);
  }
}

/**
 * What `start` gave, as a promise of the standard: one that follows another takes two turns more than it. A stream that
 * the program ends before then has not started.
 */
export function begun(started: unknown): Promise<unknown> {
  return new Promise((settle) => {
    settle(started);
  });
}

export function invalidState(message: string): TypeError {
  const error = new TypeError(message);
  error.code = "ERR_INVALID_STATE";
  return error;
}

function invalidValue(message: string): RangeError {
  const error = new RangeError(message);
  error.code = "ERR_INVALID_ARG_VALUE";
  return error;
}

/** The mark of a strategy, or `usual` when it has none. */
export function highWaterMarkOf(given: number | undefined, usual: number): number {
  const mark = given ?? usual;
  if (Number.isNaN(mark) || mark < 0) {
    throw invalidValue(`${mark} is not a high water mark`);
  }
  return mark;
}

/** How many places at the start of a list are empty before it gives them back. */
const SPARE = 32;

/** The first that goes in is the first that goes out. */
export class Line<T> {
  #values: (T | undefined)[] = [];
  #first = 0;

  get length(): number {
    return this.#values.length - this.#first;
  }

  add(value: T): void {
    this.#values.push(value);
  }

  /** The first value, which stays; the line has one. */
  first(): T | undefined {
    return this.#first < this.#values.length ? elementAt(this.#values, this.#first) : undefined;
  }

  take(): T | undefined {
    if (this.#first >= this.#values.length) {
      return undefined;
    }
    const value = elementAt(this.#values, this.#first);
    this.#values[this.#first] = undefined;
    this.#first += 1;
    if (this.#first === this.#values.length) {
      this.#values = [];
      this.#first = 0;
    } else if (this.#first >= SPARE && this.#first * 2 >= this.#values.length) {
      this.#values = this.#values.slice(this.#first);
      this.#first = 0;
    }
    return value;
  }

  /** Every value, and the line is empty. */
  takeAll(): T[] {
    const all: T[] = [];
    let value = this.take();
    while (value !== undefined) {
      all.push(value);
      value = this.take();
    }
    return all;
  }
}

/** A chunk with its size. A chunk may be `undefined`, so it goes in an object. */
interface Sized<T> {
  readonly chunk: T;
  readonly size: number;
}

/** The queue of a stream, which adds up the sizes of its chunks. */
export class ChunkQueue<T> {
  readonly #line: Line<Sized<T>> = new Line();
  #total = 0;

  get isEmpty(): boolean {
    return this.#line.length === 0;
  }

  get total(): number {
    return this.#total;
  }

  /** Throws a `RangeError` when `size` is no size. */
  add(chunk: T, size: number): void {
    if (!(size >= 0) || size === Infinity) {
      throw invalidValue(`${size} is not the size of a chunk`);
    }
    this.#line.add({ chunk, size });
    this.#total += size;
  }

  first(): Sized<T> | undefined {
    return this.#line.first();
  }

  take(): Sized<T> | undefined {
    const taken = this.#line.take();
    if (taken !== undefined) {
      // The sum of numbers with decimals may end a little below 0.
      this.#total = Math.max(0, this.#total - taken.size);
    }
    return taken;
  }

  clear(): void {
    this.#line.takeAll();
    this.#total = 0;
  }
}
