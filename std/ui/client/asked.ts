// What a component asks for. One that reads a value that is not there yet is called again when it is, as on the server.
import { exchange, type Requests } from "./calls.ts";
import { owned, type Owner, untrack } from "./signals.ts";

/** What a component asked for, in order. */
export class Asked implements Requests {
  /** What lasts from one call to the next is of it. */
  readonly #keeper: Owner;
  readonly #all: unknown[] = [];
  #next = 0;

  constructor(keeper: Owner) {
    this.#keeper = keeper;
  }

  take<T>(ask: () => T, again: (known: T) => void): T {
    const place = this.#next;
    this.#next += 1;
    if (place < this.#all.length) {
      const known = this.#all[place] as T;
      again(known);
      return known;
    }
    const asked = owned(this.#keeper, ask);
    this.#all.push(asked);
    return asked;
  }

  /** Calls a component. */
  run<T>(call: () => T): T {
    const outer = exchange(this);
    this.#next = 0;
    try {
      return untrack(call);
    } finally {
      exchange(outer);
    }
  }
}
