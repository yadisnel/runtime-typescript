import type { Duration } from "../time/duration.ts";
import { nanosOf, runAt, timeIn } from "./wait.ts";

/** A function whose calls wait for a pause. */
export interface Debounced<A extends unknown[]> {
  (...a: A): void;
  /** Forgets the call that waits. */
  cancel(): void;
  /** Makes the call that waits now. */
  flush(): void;
}

/** A function that is called at most once in each period. */
export interface Throttled<A extends unknown[]> {
  (...a: A): void;
  /** Forgets the call that waits; the next one is made at once. */
  cancel(): void;
}

/** The last call that waits, and the timer that makes it. */
class Pending<A extends unknown[]> {
  private readonly f: (...a: A) => void;
  private given: { readonly values: A } | null = null;
  private stop: (() => void) | null = null;

  constructor(f: (...a: A) => void) {
    this.f = f;
  }

  get isRunning(): boolean {
    return this.stop !== null;
  }

  keep(values: A): void {
    this.given = { values };
  }

  /** Runs `ended` in `nanos`, in place of what the timer had to run. */
  start(nanos: i64, ended: () => void): void {
    this.stop?.();
    this.stop = runAt(timeIn(nanos), () => {
      this.stop = null;
      ended();
    });
  }

  /** Makes the call that waits, and says whether there was one. */
  call(): boolean {
    const given = this.given;
    if (given === null) {
      return false;
    }
    this.given = null;
    this.f(...given.values);
    return true;
  }

  /** Makes the call that waits now. The timer ends before, since the call may start another. */
  flush(): void {
    this.stop?.();
    this.stop = null;
    this.call();
  }

  cancel(): void {
    this.given = null;
    this.stop?.();
    this.stop = null;
  }
}

/**
 * Calls `f` when no call has come for `d`, with the arguments of the last one.
 * @example
 * ```ts
 * const save = debounce((text: string) => console.log(text), 10);
 * save("a");
 * save("ab");
 * await sleep(50);
 * ```
 */
export function debounce<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Debounced<
  A
> {
  const nanos = nanosOf(d);
  const pending = new Pending<A>(f);
  const debounced = (...a: A): void => {
    pending.keep(a);
    pending.start(nanos, () => {
      pending.call();
    });
  };
  debounced.cancel = (): void => pending.cancel();
  debounced.flush = (): void => {
    pending.flush();
  };
  return debounced;
}

/**
 * Calls `f` at once, and then at most once every `d` with the arguments of the last call.
 * @example
 * ```ts
 * const report = throttle((done: number) => console.log(done), 1_000);
 * report(1);
 * report(2);
 * report.cancel();
 * ```
 */
export function throttle<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Throttled<
  A
> {
  const nanos = nanosOf(d);
  const pending = new Pending<A>(f);
  // Each call starts a period, at the end of which the last of those that came in it is made.
  const next = (): void => {
    pending.start(nanos, next$);
  };
  const next$ = (): void => {
    if (pending.call()) {
      next();
    }
  };
  const throttled = (...a: A): void => {
    pending.keep(a);
    if (!pending.isRunning) {
      next();
      pending.call();
    }
  };
  throttled.cancel = (): void => pending.cancel();
  return throttled;
}
