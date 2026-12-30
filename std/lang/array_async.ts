// `Array.fromAsync` (`contracts/language/api-array.md`). The rules for the names are those of `array.ts`.
//
// Each function waits for as many microtasks as the steps of ECMAScript take, so other code runs in the same order.

import { type Sized, elementsLike, iteratorOf } from "./iterator.ts";
import { elementAt, retyped } from "./native.ts";

/** What gives the values one by one; `close` tells what gives them that no more are asked for. */
export interface Steps<T> {
  next(): Promise<IteratorResult<T, unknown>>;
  close(): Promise<void>;
}

/** The values of an asynchronous iterator. */
class Asynchronous<T> implements Steps<T> {
  constructor(private readonly source: AsyncIterator<T, unknown, unknown>) {}

  next(): Promise<IteratorResult<T, unknown>> {
    return this.source.next();
  }

  async close(): Promise<void> {
    await this.source.return?.();
  }
}

/** The values of an iterator, each one waited for. */
class Waited<T> implements Steps<T> {
  constructor(private readonly source: Iterator<T | PromiseLike<T>, unknown, unknown>) {}

  async next(): Promise<IteratorResult<T, unknown>> {
    const step = this.source.next();
    if (step.done === true) {
      return { value: await step.value, done: true };
    }
    try {
      return { value: await step.value, done: false };
    } catch (error) {
      try {
        this.source.return?.();
      } finally {
        throw error;
      }
    }
  }

  async close(): Promise<void> {
    await this.source.return?.().value;
  }
}

export function stepsOf<T>(items: AsyncIterable<T> | Iterable<T | PromiseLike<T>>): Steps<T> {
  const given: unknown = items;
  if (typeof given === "string") {
    return new Waited<T>(iteratorOf(retyped<typeof items, Iterable<T | PromiseLike<T>>>(items)));
  }
  if (Symbol.asyncIterator in items) {
    return new Asynchronous<T>(items[Symbol.asyncIterator]());
  }
  return new Waited<T>(iteratorOf(items));
}

export async function fromAsync<Settled, Held>(
  items: AsyncIterable<Settled> | Iterable<Settled | PromiseLike<Settled>>,
  change: (value: Settled, index: number) => Held | PromiseLike<Held>,
): Promise<Held[]> {
  const steps = stepsOf<Settled>(items);
  const out: Held[] = [];
  let step = await steps.next();
  while (step.done !== true) {
    try {
      out.push(await change(step.value, out.length));
    } catch (error) {
      try {
        await steps.close();
      } finally {
        throw error;
      }
    }
    step = await steps.next();
  }
  return out;
}

export async function fromAsync$1<Settled>(
  items: AsyncIterable<Settled> | Iterable<Settled | PromiseLike<Settled>>,
): Promise<Settled[]> {
  const steps = stepsOf<Settled>(items);
  const out: Settled[] = [];
  let step = await steps.next();
  while (step.done !== true) {
    out.push(step.value);
    step = await steps.next();
  }
  return out;
}

/** What `Array.fromAsync` gives of something with a length that is not iterable. */
export async function fromAsyncLength<Settled, Held>(
  items: Sized,
  change: (value: Settled | undefined, index: number) => Held | PromiseLike<Held>,
): Promise<Held[]> {
  const out: Held[] = [];
  const list = elementsLike<Settled | PromiseLike<Settled>>(items);
  while (out.length < list.length) {
    const value = await elementAt(list, out.length);
    out.push(await change(value, out.length));
  }
  return out;
}

export async function fromAsyncLength$1<Settled>(items: Sized): Promise<(Settled | undefined)[]> {
  const out: (Settled | undefined)[] = [];
  const list = elementsLike<Settled | PromiseLike<Settled>>(items);
  while (out.length < list.length) {
    out.push(await elementAt(list, out.length));
  }
  return out;
}
