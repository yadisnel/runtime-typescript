// `AbortController` and `AbortSignal` of the DOM standard (`contracts/api-events-abort.md`).

import { apart } from "../lang/apart.ts";
import { DOMException } from "./dom_exception.ts";
import { EventTarget } from "./events.ts";
import type {
  AddEventListenerOptions,
  Event,
  EventListener,
  EventListenerOptions,
  EventListenerOrEventListenerObject,
} from "./events.ts";

const ABORT = "abort";

/** The longest delay of `setTimeout`: a longer one goes in several. */
const MAX_DELAY = 2_147_483_647;

/** How many followers a signal may have before it looks for those that nothing uses any more. */
const FIRST_SWEEP = 16;

/**
 * Tells an operation that it has to stop.
 * @example
 * ```ts
 * const signal = AbortSignal.timeout(60_000);
 * console.log(signal.aborted); // false
 * ```
 */
export class AbortSignal extends EventTarget {
  #reason: Error | undefined = undefined;
  #algorithms: Set<() => void> = new Set();
  /** The signals of `any` that wait for this one. It does not keep them: a signal may live as long as the program. */
  #followers: WeakRef<AbortSignal>[] = [];
  /** How many followers make the next one look for those that are gone. */
  #sweepAt = FIRST_SWEEP;
  /** The followers that somebody waits for, which may have no other reference. */
  readonly #awaited: Set<AbortSignal> = new Set();
  /** The signals that this one, of `any`, waits for: none of them is of `any`. */
  #sources: Set<AbortSignal> = new Set();
  #onabort: ((event: Event) => void) | null = null;
  readonly #handler: EventListener = (event) => this.#onabort?.(event);

  private constructor() {
    super();
  }

  static abort(reason?: Error): AbortSignal {
    const signal = new AbortSignal();
    signal.#reason = reason ?? new DOMException("This operation was aborted", "AbortError");
    return signal;
  }

  /** Throws a `RangeError` with code `ERR_OUT_OF_RANGE` when `milliseconds` is negative, not finite or too large. */
  static timeout(milliseconds: number): AbortSignal {
    if (!(milliseconds > -1 && milliseconds <= Number.MAX_SAFE_INTEGER)) {
      const error = new RangeError(`A signal cannot wait for ${milliseconds} ms`);
      error.code = "ERR_OUT_OF_RANGE";
      throw error;
    }
    const signal = new AbortSignal();
    wait(signal, Math.trunc(milliseconds));
    return signal;
  }

  static any(signals: readonly AbortSignal[]): AbortSignal {
    const made = new AbortSignal();
    const aborted = signals.find((signal) => signal.aborted);
    if (aborted !== undefined) {
      made.#reason = aborted.#reason;
      return made;
    }
    for (const signal of signals) {
      for (const source of signal.#sources.size === 0 ? [signal] : signal.#sources) {
        if (!made.#sources.has(source)) {
          made.#sources.add(source);
          source.#take(made);
        }
      }
    }
    return made;
  }

  /** A signal that nothing has aborted. */
  static new$(): AbortSignal {
    return new AbortSignal();
  }

  get aborted(): boolean {
    return this.#reason !== undefined;
  }

  get reason(): Error | undefined {
    return this.#reason;
  }

  get onabort(): ((event: Event) => void) | null {
    return this.#onabort;
  }

  set onabort(handler: ((event: Event) => void) | null) {
    if (handler === null) {
      this.removeEventListener(ABORT, this.#handler);
    } else if (this.#onabort === null) {
      this.addEventListener(ABORT, this.#handler);
    }
    this.#onabort = handler;
  }

  override addEventListener(
    type: string,
    callback: EventListenerOrEventListenerObject | null,
    options?: AddEventListenerOptions | boolean,
  ): void {
    super.addEventListener(type, callback, options);
    this.#stay();
  }

  override removeEventListener(
    type: string,
    callback: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean,
  ): void {
    super.removeEventListener(type, callback, options);
    this.#stay();
  }

  throwIfAborted(): void {
    if (this.#reason !== undefined) {
      throw this.#reason;
    }
  }

  /** Runs `algorithm` when the signal is aborted, before its listeners. What it gives takes the algorithm away. */
  onAbort$(algorithm: () => void): () => void {
    this.#algorithms.add(algorithm);
    this.#stay();
    return () => {
      this.#algorithms.delete(algorithm);
      this.#stay();
    };
  }

  /** Aborts the signal, and those of `any` that follow it, with `reason`. */
  abort$(reason: Error | undefined): void {
    if (this.aborted) {
      return;
    }
    this.#reason = reason ?? new DOMException("This operation was aborted", "AbortError");
    const followers: AbortSignal[] = [];
    for (const reference of this.#followers) {
      const follower = reference.deref();
      if (follower !== undefined && !follower.aborted) {
        follower.#reason = this.#reason;
        followers.push(follower);
      }
    }
    this.#run();
    for (const follower of followers) {
      follower.#run();
    }
  }

  /** Has the signals that this one waits for keep it while somebody waits for it. */
  #stay(): void {
    if (this.#sources.size === 0) {
      return;
    }
    const isAwaited = this.#algorithms.size > 0 || this.listenersOf$(ABORT).length > 0;
    for (const source of this.#sources) {
      if (isAwaited) {
        source.#awaited.add(this);
      } else {
        source.#awaited.delete(this);
      }
    }
  }

  /** Takes `follower`, a signal of `any`. */
  #take(follower: AbortSignal): void {
    if (this.#followers.length >= this.#sweepAt) {
      this.#followers = this.#followers.filter((reference) => reference.deref()?.aborted === false);
      this.#sweepAt = Math.max(FIRST_SWEEP, this.#followers.length * 2);
    }
    this.#followers.push(new WeakRef(follower));
  }

  /** Runs what waits for the signal, now aborted, and leaves the signals it waited for. */
  #run(): void {
    for (const source of this.#sources) {
      source.#awaited.delete(this);
    }
    this.#sources.clear();
    this.#followers = [];
    const algorithms = [...this.#algorithms];
    this.#algorithms.clear();
    for (const algorithm of algorithms) {
      algorithm();
    }
    this.fire$(ABORT);
  }

  override get [Symbol.toStringTag](): string {
    return "AbortSignal";
  }
}

/** Aborts `signal` after a time. No program can clear its timer, so a test does not leave it. */
function wait(signal: AbortSignal, milliseconds: number): void {
  const id = setTimeout(
    () => {
      if (milliseconds > MAX_DELAY) {
        wait(signal, milliseconds - MAX_DELAY);
      } else {
        signal.abort$(new DOMException("The operation was aborted due to timeout", "TimeoutError"));
      }
    },
    Math.min(milliseconds, MAX_DELAY),
  );
  apart(id);
}

/**
 * Makes a signal and aborts it.
 * @example
 * ```ts
 * const controller = new AbortController();
 * controller.abort();
 * console.log(controller.signal.aborted); // true
 * ```
 */
export class AbortController {
  readonly signal: AbortSignal = AbortSignal.new$();

  abort(reason?: Error): void {
    this.signal.abort$(reason);
  }

  get [Symbol.toStringTag](): string {
    return "AbortController";
  }
}
