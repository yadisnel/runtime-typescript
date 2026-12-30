// `task` (044 FR-010): work that a request leaves for later, on the core that asks for it.
import { Deque } from "../../collections/structures/deque.ts";
import { error as report } from "../../lang/console.ts";
import { Duration } from "../../time/duration.ts";
import { retry } from "../../timer/retry.ts";
import { nanosOf, runAt, timeIn } from "../../timer/wait.ts";

const RETRIES: i32 = 3;
const BACKOFF = Duration.seconds(1);
/** The longest wait between two attempts. */
const LONGEST = Duration.minutes(1);
const CONCURRENCY: i32 = 10;

export interface TaskOptions {
  /** How many times a run that fails is tried again: 3 by default. */
  retries?: i32;
  /** The wait before the second attempt, 1 second by default; each one after it is twice as long, up to 1 minute. */
  backoff?: Duration;
  /** How many runs each core has at once: 10 by default. */
  concurrency?: i32;
}

export interface EnqueueOptions {
  delay?: Duration;
  /** While a run with this key waits to start, another one with it is not added. */
  key?: string;
}

interface Job<I> {
  readonly input: I;
  readonly key: string | undefined;
}

/**
 * Work that is done after the answer, in a queue.
 * @example
 * ```ts
 * const welcome = task(async (input: { email: string }) => {
 *   console.log(`welcome ${input.email}`);
 * });
 * async function signedUp(email: string): Promise<void> {
 *   await welcome.enqueue({ email }, { key: email });
 * }
 * ```
 */
export class Task<I> {
  readonly #run: (input: I) => Promise<void>;
  readonly #attempts: i32;
  readonly #backoff: Duration;
  readonly #concurrency: i32;
  readonly #waiting = new Deque<Job<I>>();
  /** The keys of the runs that have not started. */
  readonly #keys = new Set<string>();
  #running: i32 = 0;

  constructor(run: (input: I) => Promise<void>, options: TaskOptions) {
    const { retries = RETRIES, backoff = BACKOFF, concurrency = CONCURRENCY } = options;
    if (retries < 0 || concurrency < 1) {
      throw new RangeError("A task has at least one run at once, and no fewer than zero retries");
    }
    this.#run = run;
    this.#attempts = retries + 1;
    this.#backoff = backoff;
    this.#concurrency = concurrency;
  }

  /** Leaves a run with a copy of `input`, which starts after `delay`. */
  async enqueue(input: I, options: EnqueueOptions = {}): Promise<void> {
    const { delay, key } = options;
    if (key !== undefined && this.#keys.has(key)) {
      return;
    }
    const job: Job<I> = { input: structuredClone(input), key };
    if (key !== undefined) {
      this.#keys.add(key);
    }
    if (delay === undefined) {
      this.#add(job);
    } else {
      runAt(timeIn(nanosOf(delay)), () => this.#add(job));
    }
  }

  #add(job: Job<I>): void {
    this.#waiting.pushBack(job);
    if (this.#running < this.#concurrency) {
      this.#running += 1;
      queueMicrotask(() => this.#work());
    }
  }

  /** Does the runs that wait, one after the other. */
  async #work(): Promise<void> {
    let job = this.#waiting.popFront();
    while (job !== undefined) {
      await this.#attempt(job);
      job = this.#waiting.popFront();
    }
    this.#running -= 1;
  }

  async #attempt({ input, key }: Job<I>): Promise<void> {
    if (key !== undefined) {
      this.#keys.delete(key);
    }
    try {
      await retry(
        () => this.#run(input),
        { attempts: this.#attempts, base: this.#backoff, max: LONGEST, jitter: false },
      );
    } catch (error) {
      report(error);
    }
  }
}

/**
 * Makes work that is done after the answer, in a queue, and tried again when it fails.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * const resize = task(async (input: { photo: string }) => {
 *   console.log(input.photo);
 * }, { retries: 5, backoff: Duration.seconds(2), concurrency: 2 });
 * ```
 */
export function task<I>(f: (input: I) => Promise<void>, options: TaskOptions = {}): Task<I> {
  return new Task(f, options);
}
