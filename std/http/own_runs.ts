// The runs of a task on the core that asks for them. They are code of the core, so that they go on when the
// request that asked for them has ended.
import { Deque } from "../collections/structures/deque.ts";
import { asCore } from "../core/as_core.ts";
import { error as report } from "../lang/console.ts";
import { Duration } from "../time/duration.ts";
import { retry } from "../timer/retry.ts";
import { nanosOf, runAt, timeIn } from "../timer/wait.ts";
import { unattended } from "../web/unattended.ts";
import { enter, leave } from "./task_drain.ts";

/** The longest wait between two attempts. */
export const LONGEST: Duration = Duration.minutes(1);

/** How the runs of a task go. */
export interface TaskPolicy {
  readonly attempts: i32;
  readonly backoff: Duration;
  /** How many runs a core has at once. */
  readonly concurrency: i32;
}

interface Job<I> {
  readonly input: I;
  readonly key: string | undefined;
}

export class OwnRuns<I> {
  readonly #run: (input: I) => Promise<void>;
  readonly #policy: TaskPolicy;
  readonly #waiting = new Deque<Job<I>>();
  /** The keys of the runs that have not started. */
  readonly #keys = new Set<string>();
  /** What starts each run that waits for its time. */
  readonly #later = new Set<() => void>();
  #running: i32 = 0;
  #isEnding = false;
  /** Aborted when no run is tried again. */
  #retries = new AbortController();
  #onIdle: () => void = () => {};

  constructor(run: (input: I) => Promise<void>, policy: TaskPolicy) {
    this.#run = run;
    this.#policy = policy;
  }

  async add(input: I, delay: Duration | undefined, key: string | undefined): Promise<void> {
    if (key !== undefined && this.#keys.has(key)) {
      return;
    }
    const job: Job<I> = { input: structuredClone(input), key };
    if (key !== undefined) {
      this.#keys.add(key);
    }
    enter(this);
    if (delay === undefined || this.#isEnding) {
      this.#add(job);
      return;
    }
    const time = timeIn(nanosOf(delay));
    let cancel = (): void => {};
    const start = (): void => {
      this.#later.delete(start);
      cancel();
      this.#add(job);
    };
    this.#later.add(start);
    asCore(() => {
      if (this.#later.has(start)) {
        cancel = runAt(time, start);
      }
    });
  }

  /**
   * Waits for every run. Those with a delay start now, because the process will not be there then. The server of a test
   * does not wait for new attempts, and it leaves the runs that have not ended when it is `over`.
   */
  async drain(over: Promise<void> | undefined): Promise<void> {
    this.#isEnding = true;
    if (over !== undefined) {
      this.#retries.abort();
    }
    for (const start of [...this.#later]) {
      start();
    }
    if (this.#running > 0) {
      const { promise, resolve } = Promise.withResolvers<void>();
      this.#onIdle = resolve;
      await (over === undefined ? promise : Promise.race([promise, over]));
    }
    if (over !== undefined) {
      this.#isEnding = false;
      this.#retries = new AbortController();
    }
  }

  #add(job: Job<I>): void {
    this.#waiting.pushBack(job);
    if (this.#running < this.#policy.concurrency) {
      this.#running += 1;
      asCore(() => unattended(this.#work()));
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
    if (this.#running === 0) {
      if (this.#later.size === 0) {
        leave(this);
      }
      this.#onIdle();
    }
  }

  async #attempt({ input, key }: Job<I>): Promise<void> {
    if (key !== undefined) {
      this.#keys.delete(key);
    }
    const { attempts, backoff } = this.#policy;
    const { signal } = this.#retries;
    let failure: unknown = undefined;
    const once = async (): Promise<void> => {
      try {
        await this.#run(input);
      } catch (error) {
        failure = error;
        throw error;
      }
    };
    const all = { attempts, base: backoff, max: LONGEST, jitter: false };
    try {
      await retry(once, signal.aborted ? { attempts: 1 } : { ...all, signal });
    } catch {
      // The signal ends a wait with an error of its own.
      report(failure);
    }
  }
}
