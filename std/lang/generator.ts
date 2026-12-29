// The objects that the functions with a `*` give (009 FR-006). The compiler makes of the body of such a function one
// that goes on from the `yield` where it stopped, and calls `generatorOf` with it, or `asyncGeneratorOf`. The body makes
// what it gives with `yielded` and `ended`.
import { Iterator, iteratorOf } from "./iterator.ts";
import { retyped } from "./native.ts";

/** How the body goes on: `sent` is the value of its `yield`, it returns `given`, or it throws `error`. */
const NEXT = 0;
const RETURN = 1;
const THROW = 2;

/** Runs the body up to its next `yield` or its end. */
type Resume<T, TReturn, TNext> = (
  how: number,
  sent: TNext | undefined,
  given: TReturn | undefined,
  error: unknown,
) => IteratorResult<T, TReturn>;

/** The same for a body that waits: it calls `tell` with what it gives, and `fail` with an error that leaves it. */
type AsyncResume<T, TReturn, TNext> = (
  how: number,
  sent: TNext | undefined,
  given: TReturn | PromiseLike<TReturn> | undefined,
  error: unknown,
  tell: (step: IteratorResult<T, TReturn>) => void,
  fail: (error: unknown) => void,
) => void;

/** Where the body is: before its first statement, at a `yield`, running, or at the end. */
type Stage = "fresh" | "paused" | "running" | "done";

/** The last step. One that the caller asks for after it, or by closing the generator, has no value. */
interface Last<TReturn> {
  value: TReturn | undefined;
  done: true;
}

/** What a `yield` gives. */
export function yielded<T, TReturn>(value: T): IteratorResult<T, TReturn> {
  return { value, done: false };
}

/** What the end gives. */
export function ended<T, TReturn>(value: TReturn | undefined): IteratorResult<T, TReturn> {
  return retyped<Last<TReturn>, IteratorResult<T, TReturn>>({ value, done: true });
}

/** What a `yield*` in an `async` generator, or a `for await`, calls for each step. */
type Delegate<T, TReturn, TNext> = (
  how: number,
  sent: TNext | undefined,
  given: TReturn | undefined,
  error: unknown,
) => Promise<IteratorResult<T, TReturn>>;

/** An iterator, as a `yield*` uses it. */
interface Steps<T, TReturn, TNext> {
  next(value?: TNext): IteratorResult<T, TReturn>;
  return?(value?: TReturn): IteratorResult<T, TReturn>;
  throw?(error?: unknown): IteratorResult<T, TReturn>;
}

/** The iterator of an `async` generator or of any other `AsyncIterable`. */
interface AsyncSteps<T, TReturn, TNext> {
  next(value?: TNext): Promise<IteratorResult<T, TReturn>>;
  return?(value?: TReturn): Promise<IteratorResult<T, TReturn>>;
  throw?(error?: unknown): Promise<IteratorResult<T, TReturn>>;
}

/** An iterator without a `throw` cannot get the error of the caller: it is closed first. */
function noThrow(): never {
  throw new TypeError("The iterator does not provide a 'throw' method.");
}

/** The function that a `yield*` over `iterator` calls for each step. */
export function delegated<T, TReturn, TNext>(iterator: Steps<T, TReturn, TNext>): Resume<
  T,
  TReturn,
  TNext
> {
  return (how, sent, given, error) => {
    if (how === NEXT) {
      return iterator.next(sent);
    }
    if (how === RETURN) {
      return iterator.return?.(given) ?? ended<T, TReturn>(given);
    }
    if (iterator.throw !== undefined) {
      return iterator.throw(error);
    }
    iterator.return?.();
    return noThrow();
  };
}

/** The same in an `async` generator, and for a `for await`. */
export function delegatedAsync<T, TReturn, TNext>(
  iterator: AsyncSteps<T, TReturn, TNext>,
): Delegate<T, TReturn, TNext> {
  return (how, sent, given, error) => {
    if (how === NEXT) {
      return iterator.next(sent);
    }
    if (how === RETURN) {
      return iterator.return?.(given) ?? Promise.resolve(ended<T, TReturn>(given));
    }
    return iterator.throw?.(error) ?? closed(iterator);
  };
}

async function closed<T, TReturn, TNext>(iterator: AsyncSteps<T, TReturn, TNext>): Promise<never> {
  await iterator.return?.();
  return noThrow();
}

/** The same over an iterator that does not wait: the promises among its values are awaited. */
export function delegatedSync<T, TReturn, TNext>(
  iterator: Steps<T | PromiseLike<T>, TReturn | PromiseLike<TReturn>, TNext>,
): Delegate<T, TReturn, TNext> {
  const next = delegated(iterator);
  return async (how, sent, given, error) => {
    const step = next(how, sent, given, error);
    if (step.done === true) {
      return { value: await step.value, done: true };
    }
    try {
      return { value: await step.value, done: false };
    } catch (reason) {
      if (how !== RETURN) {
        closeAfter(iterator);
      }
      throw reason;
    }
  };
}

/** The same over `items` that may have an iterator of either kind. */
export function delegatedEither<T, TReturn, TNext>(
  items: AsyncIterable<T> | Iterable<T | PromiseLike<T>>,
): Delegate<T, TReturn, TNext> {
  type Plain = Steps<T | PromiseLike<T>, TReturn | PromiseLike<TReturn>, TNext>;
  const given: unknown = items;
  if (typeof given !== "string" && Symbol.asyncIterator in items) {
    const iterator = items[Symbol.asyncIterator]();
    return delegatedAsync(retyped<typeof iterator, AsyncSteps<T, TReturn, TNext>>(iterator));
  }
  const iterator = iteratorOf(retyped<typeof items, Iterable<T | PromiseLike<T>>>(items));
  return delegatedSync<T, TReturn, TNext>(retyped<typeof iterator, Plain>(iterator));
}

/** Closes `iterator` because of an error, which hides the one that closing it throws. */
function closeAfter<T, TReturn, TNext>(iterator: Steps<T, TReturn, TNext>): void {
  try {
    iterator.return?.();
  } catch {
    // The first error is the one the program gets.
  }
}

export class Generator<T, TReturn, TNext> extends Iterator<T, TReturn, TNext> {
  private stage: Stage = "fresh";

  constructor(private readonly resume: Resume<T, TReturn, TNext>) {
    super();
  }

  override get [Symbol.toStringTag](): string {
    return "Generator";
  }

  override [Symbol.iterator](): Generator<T, TReturn, TNext> {
    return this;
  }

  override next(value?: TNext): IteratorResult<T, TReturn> {
    return this.stage === "done"
      ? ended<T, TReturn>(undefined)
      : this.run(NEXT, value, undefined, undefined);
  }

  override return(value?: TReturn): IteratorResult<T, TReturn> {
    return this.isOver() ? ended<T, TReturn>(value) : this.run(RETURN, undefined, value, undefined);
  }

  throw(error: unknown): IteratorResult<T, TReturn> {
    if (this.isOver()) {
      throw error;
    }
    return this.run(THROW, undefined, undefined, error);
  }

  /** Whether no statement of the body is left to run. One that has not begun ends here. */
  private isOver(): boolean {
    if (this.stage === "fresh") {
      this.stage = "done";
    }
    return this.stage === "done";
  }

  private run(
    how: number,
    sent: TNext | undefined,
    given: TReturn | undefined,
    error: unknown,
  ): IteratorResult<T, TReturn> {
    if (this.stage === "running") {
      throw new TypeError("Generator is already running");
    }
    this.stage = "running";
    let isDone = true;
    try {
      const step = this.resume(how, sent, given, error);
      isDone = step.done === true;
      return step;
    } finally {
      this.stage = isDone ? "done" : "paused";
    }
  }
}

export function generatorOf<T, TReturn, TNext>(resume: Resume<T, TReturn, TNext>): Generator<
  T,
  TReturn,
  TNext
> {
  return new Generator<T, TReturn, TNext>(resume);
}

/** A call of `next`, `return` or `throw` that waits for its turn. */
interface Request<T, TReturn, TNext> {
  readonly how: number;
  readonly sent: TNext | undefined;
  readonly given: TReturn | PromiseLike<TReturn> | undefined;
  readonly error: unknown;
  readonly settle: (step: IteratorResult<T, TReturn>) => void;
  readonly reject: (error: unknown) => void;
}

export class AsyncGenerator<T, TReturn, TNext> {
  private stage: Stage = "fresh";
  private requests: Request<T, TReturn, TNext>[] = [];

  constructor(private readonly resume: AsyncResume<T, TReturn, TNext>) {}

  get [Symbol.toStringTag](): string {
    return "AsyncGenerator";
  }

  [Symbol.asyncIterator](): AsyncGenerator<T, TReturn, TNext> {
    return this;
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.return();
  }

  next(value?: TNext): Promise<IteratorResult<T, TReturn>> {
    return this.ask(NEXT, value, undefined, undefined);
  }

  return(value?: TReturn | PromiseLike<TReturn>): Promise<IteratorResult<T, TReturn>> {
    return this.ask(RETURN, undefined, value, undefined);
  }

  throw(error: unknown): Promise<IteratorResult<T, TReturn>> {
    return this.ask(THROW, undefined, undefined, error);
  }

  private ask(
    how: number,
    sent: TNext | undefined,
    given: TReturn | PromiseLike<TReturn> | undefined,
    error: unknown,
  ): Promise<IteratorResult<T, TReturn>> {
    return new Promise<IteratorResult<T, TReturn>>((settle, reject) => {
      this.requests.push({ how, sent, given, error, settle, reject });
      this.goOn();
    });
  }

  /** Answers the requests in order until one of them needs the body, or to wait. */
  private goOn(): void {
    while (this.stage !== "running") {
      const request = this.requests[0];
      if (request === undefined) {
        return;
      }
      if (this.stage === "fresh" && request.how !== NEXT) {
        this.stage = "done";
      }
      if (this.stage !== "done") {
        this.stage = "running";
        const { how, sent, given, error } = request;
        this.resume(
          how,
          sent,
          given,
          error,
          (step) => this.tell(step),
          (reason) => this.fail(reason),
        );
      } else if (request.how === NEXT) {
        this.answer().settle(ended<T, TReturn>(undefined));
      } else if (request.how === THROW) {
        this.answer().reject(request.error);
      } else {
        this.stage = "running";
        void this.finish(request.given);
      }
    }
  }

  /** Takes the first request, which gets its answer. */
  private answer(): Request<T, TReturn, TNext> {
    const [first] = this.requests;
    this.requests = this.requests.slice(1);
    return first!;
  }

  private tell(step: IteratorResult<T, TReturn>): void {
    this.stage = step.done === true ? "done" : "paused";
    this.answer().settle(step);
    this.goOn();
  }

  private fail(error: unknown): void {
    this.stage = "done";
    this.answer().reject(error);
    this.goOn();
  }

  /** The end by a `return` of the caller, whose value may be a promise, when no statement is left to run. */
  private async finish(given: TReturn | PromiseLike<TReturn> | undefined): Promise<void> {
    try {
      this.tell(ended<T, TReturn>(await given));
    } catch (error) {
      this.fail(error);
    }
  }
}

export function asyncGeneratorOf<T, TReturn, TNext>(
  resume: AsyncResume<T, TReturn, TNext>,
): AsyncGenerator<T, TReturn, TNext> {
  return new AsyncGenerator<T, TReturn, TNext>(resume);
}
