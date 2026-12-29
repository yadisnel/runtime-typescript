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
    last += 1;
    const call = last;
    outer.set(call, taskContext());
    this.#values.set(call, value);
    try {
      return await inside(call, f);
    } finally {
      if (rest === undefined) {
        this.#forget(call);
      } else {
        detached(this.#forgetAfter(call, rest));
      }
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
