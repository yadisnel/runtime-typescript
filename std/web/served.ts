// A request that the server has received (033): what the program asks the server about it. Its operations are those of
// `crates/rt-std-http`, whose `request.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { error as report } from "../lang/console.ts";
import { retyped } from "../lang/native.ts";
import { AbortSignal as Signal } from "./abort.ts";
import { DOMException } from "./dom_exception.ts";
import { numberOf, requestModule, requestPart, wholeOf } from "./native.ts";

const LIMIT: i64 = 0;
const HOLD: i64 = 1;
const RELEASE: i64 = 2;
const LEFT: i64 = 3;
const WATCH: i64 = 4;
const CORES: i64 = 5;
/** Why nobody waits for the answer. */
const CLIENT: i64 = 1;
const TIME: i64 = 2;
/** The nonce among the parts of a request. */
const NONCE = 4;

/** Runs an operation that never waits, and gives its number. */
function done(call: Call): i64 {
  call.now();
  const number = call.numberAt(0);
  call.end();
  return number;
}

function abort(signal: Signal, left: i64): void {
  if (left === CLIENT) {
    signal.abort$(new DOMException("The client has left", "AbortError"));
  } else if (left === TIME) {
    signal.abort$(new DOMException("The time of the request is over", "TimeoutError"));
  }
}

/** One of the requests of the server, or 0 for one that the program has made, about which nobody has anything to say. */
export class Served {
  readonly #id: number;
  #signal: Signal | undefined = undefined;
  /** What goes on by itself. None of them fails. */
  readonly #works: Promise<void>[] = [];

  constructor(id: number) {
    this.#id = id;
  }

  #call(operation: i64): Call {
    return new Call(requestModule(), operation).number(wholeOf(this.#id));
  }

  /** The nonce of its scripts; empty outside the server. */
  nonce(): string {
    return requestPart(this.#id, NONCE);
  }

  /** Gives it so many milliseconds from when it came. */
  limit(millis: i64): void {
    done(this.#call(LIMIT).number(millis));
  }

  /** How many cores answer the requests of the program. */
  cores(): number {
    return numberOf(done(this.#call(CORES)));
  }

  /** Keeps it after its answer until `work` ends. */
  keep(work: Promise<unknown>): void {
    this.#works.push(this.#hold(work));
  }

  async #hold(work: Promise<unknown>): Promise<void> {
    done(this.#call(HOLD));
    try {
      await work;
    } catch (error) {
      report(error);
    } finally {
      done(this.#call(RELEASE));
    }
  }

  /** The signal that is aborted when nobody waits for it. */
  signal(): AbortSignal {
    let signal = this.#signal;
    if (signal === undefined) {
      signal = Signal.new$();
      this.#signal = signal;
      abort(signal, done(this.#call(LEFT)));
      if (!signal.aborted) {
        this.#works.push(this.#watch(signal));
      }
    }
    return retyped<Signal, AbortSignal>(signal);
  }

  async #watch(signal: Signal): Promise<void> {
    const call = this.#call(WATCH);
    await call.start();
    const left = call.numberAt(0);
    call.end();
    abort(signal, left);
  }
}
