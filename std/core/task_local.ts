// A value for the code that a call runs, and for what goes on after each `await` of it. The runtime keeps one number for
// each piece of code that waits (`rt_task_context`), and here it leads to the values.
import { detached, taskContext, taskContextSet } from "./native.ts";

/** The number of the code of no call. */
const NONE: i64 = 0;

let last: i64 = NONE;
/** The call that each one is inside of, until it ends. */
const outer = new Map<i64, i64>();

export class TaskLocal<T> {
  readonly #values = new Map<i64, T>();

  /** The value of the innermost call that gave one; `undefined` outside all of them. */
  get value(): T | undefined {
    let call = taskContext();
    while (call !== NONE) {
      const own = this.#values.get(call);
      if (own !== undefined) {
        return own;
      }
      call = outer.get(call) ?? NONE;
    }
    return undefined;
  }

  /** Runs `f` with `value`, until its promise is settled and `rest` has ended too. */
  async run<R>(value: T, f: () => Promise<R>, rest?: () => Promise<void>): Promise<R> {
    const call = this.#opened(value);
    try {
      return await inside(call, f);
    } finally {
      this.#close(call, rest);
    }
  }

  /**
   * Gives `value` to the code that runs, and to what goes on after each `await` of it, until it calls what this returns.
   * The value stays until `rest` has ended too.
   */
  begin(value: T): (rest?: () => Promise<void>) => void {
    const call = this.#opened(value);
    const before = taskContextSet(call);
    return (rest) => {
      taskContextSet(before);
      this.#close(call, rest);
    };
  }

  /** The number of a new call with `value`, inside of the one that runs. */
  #opened(value: T): i64 {
    last += 1;
    outer.set(last, taskContext());
    this.#values.set(last, value);
    return last;
  }

  #close(call: i64, rest: (() => Promise<void>) | undefined): void {
    if (rest === undefined) {
      this.#forget(call);
    } else {
      detached(this.#forgetAfter(call, rest));
    }
  }

  async #forgetAfter(call: i64, rest: () => Promise<void>): Promise<void> {
    await rest();
    this.#forget(call);
  }

  #forget(call: i64): void {
    this.#values.delete(call);
    outer.delete(call);
  }
}

/** Calls `f` with the number of its call; the code that comes after has the one it had. */
function inside<R>(call: i64, f: () => Promise<R>): Promise<R> {
  const before = taskContextSet(call);
  try {
    return f();
  } finally {
    taskContextSet(before);
  }
}
