// A value for the code that a call runs, and for what goes on after each `await` of it. The runtime keeps one number for
// each piece of code that waits (`rt_task_context`), and here it leads to the values.
import { detached, retyped, taskContext, taskContextSet } from "./native.ts";

/** The number of the code of no call. */
const NONE: i64 = 0;

/** The digits of a number below this one are the place of its call in `calls`, and the others change when the call ends. */
const PLACES: i64 = 0x1000_0000;
const LAST: i64 = 0x7fff_ffff_0000_0000;

/** What every call has. When it ends, the next one of the same `TaskLocal` takes it with another number. */
class Numbered {
  number: i64;
  /** The number of the call that this one is inside of. */
  outer: i64 = NONE;
  readonly owner: object;

  constructor(number: i64, owner: object) {
    this.number = number;
    this.owner = owner;
  }
}

class Call<T> extends Numbered {
  value: T | undefined = undefined;
}

/** Each call, in the place that its number says. */
const calls: Numbered[] = [];
let next: i64 = PLACES;

export class TaskLocal<T> {
  /** The calls that have ended. */
  readonly #free: Call<T>[] = [];

  /** The value of the innermost call that gave one; `undefined` outside all of them. */
  get value(): T | undefined {
    let number = taskContext();
    while (number !== NONE) {
      const call = calls[Number(number % PLACES)];
      if (call?.number !== number) {
        // It has ended.
        return undefined;
      }
      if (call.owner === this) {
        return retyped<Numbered, Call<T>>(call).value;
      }
      number = call.outer;
    }
    return undefined;
  }

  /** Runs `f` with `value`, until its promise is settled and `rest` has ended too. */
  async run<R>(value: T, f: () => Promise<R>, rest?: () => Promise<void>): Promise<R> {
    const call = this.open(value);
    try {
      return await inside(call.number, f);
    } finally {
      this.close(call, rest);
    }
  }

  /**
   * Gives `value` to the code that runs, and to what goes on after each `await` of it, until it calls what this returns.
   * The value stays until `rest` has ended too.
   */
  begin(value: T): (rest?: () => Promise<void>) => void {
    const call = this.open(value);
    const before = taskContextSet(call.number);
    return (rest) => {
      taskContextSet(before);
      this.close(call, rest);
    };
  }

  /** Begins a call with `value`, inside of the one that runs. `close` ends it. */
  open(value: T): Call<T> {
    const call = this.#free.pop() ?? this.#made();
    call.outer = taskContext();
    call.value = value;
    return call;
  }

  #made(): Call<T> {
    const call = new Call<T>(next, this);
    next += 1;
    calls.push(call);
    return call;
  }

  /** Ends `call`, once `rest` has ended. */
  close(call: Call<T>, rest?: () => Promise<void>): void {
    if (rest === undefined) {
      this.#forget(call);
    } else {
      detached(this.#forgetAfter(call, rest));
    }
  }

  async #forgetAfter(call: Call<T>, rest: () => Promise<void>): Promise<void> {
    await rest();
    this.#forget(call);
  }

  #forget(call: Call<T>): void {
    // Code that goes on with the number of before finds no call.
    call.number = call.number > LAST ? call.number % PLACES + PLACES : call.number + PLACES;
    call.value = undefined;
    this.#free.push(call);
  }
}

/** Calls `f` with the number of its call; the code that comes after has the one it had. */
export function inside<R>(call: i64, f: () => Promise<R>): Promise<R> {
  const before = taskContextSet(call);
  try {
    return f();
  } finally {
    taskContextSet(before);
  }
}
