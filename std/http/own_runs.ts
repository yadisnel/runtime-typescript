// The runs of a task on the core that asks for them (044 FR-010). They are code of the core, so that they go on when the
// request that asked for them has ended.
import { Deque } from "../collections/structures/deque.ts";
import { error as report } from "../lang/console.ts";
import { Duration } from "../time/duration.ts";
import { retry } from "../timer/retry.ts";
import { nanosOf, runAt, timeIn } from "../timer/wait.ts";
import { unattended } from "../web/unattended.ts";
import { asCore } from "./as_core.ts";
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

  /** Waits for every run. Those with a delay start now, because the process will not be there then. */
  async drain(): Promise<void> {
    this.#isEnding = true;
    for (const start of [...this.#later]) {
      start();
    }
    if (this.#running > 0) {
      const { promise, resolve } = Promise.withResolvers<void>();
      this.#onIdle = resolve;
      await promise;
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
    try {
      await retry(() => this.#run(input), { attempts, base: backoff, max: LONGEST, jitter: false });
    } catch (error) {
      report(error);
    }
  }
}
