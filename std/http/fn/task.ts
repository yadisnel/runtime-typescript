// `task` (044 FR-010): work that a request leaves for later, on the core that asks for it or on any process that shares a
// server of Redis or NATS.
import type { NatsClient } from "../../nats/client.ts";
import type { Redis } from "../../redis/client.ts";
import { Duration } from "../../time/duration.ts";
import { OwnRuns } from "../own_runs.ts";
import { SharedRuns, taskName } from "../shared_runs.ts";

const RETRIES: i32 = 3;
const BACKOFF = Duration.seconds(1);
const CONCURRENCY: i32 = 10;

/**
 * A queue that the processes share in a server of Redis.
 * @example
 * ```ts
 * function reminders(redis: RedisBackend): Task<string> {
 *   return task(async (name: string) => console.log(name), { queue: redis });
 * }
 * ```
 */
export type RedisBackend = Redis;
/**
 * A queue that the processes share in a server of NATS.
 * @example
 * ```ts
 * function reminders(nats: NatsBackend): Task<string> {
 *   return task(async (name: string) => console.log(name), { queue: nats });
 * }
 * ```
 */
export type NatsBackend = NatsClient;

/** How a `task` runs: its attempts, how many at once and how long each one may take. */
export interface TaskOptions {
  /** How many times a run that fails is tried again: 3 by default. */
  retries?: i32;
  /** The wait before the second attempt, 1 second by default; each one after it is twice as long, up to 1 minute. */
  backoff?: Duration;
  /** How many runs each core has at once: 10 by default. */
  concurrency?: i32;
  /** Where the runs wait: in the core, by default, or in a server that the processes share. */
  queue?: "core" | RedisBackend | NatsBackend;
  /** What the task is called in that server. */
  name?: string;
}

/** When a run of a task starts, and the key that keeps it from being there twice. */
export interface EnqueueOptions {
  delay?: Duration;
  /** While a run with this key waits to start, another one with it is not added. */
  key?: string;
}

interface Runs<I> {
  add(input: I, delay: Duration | undefined, key: string | undefined): Promise<void>;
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
  readonly #runs: Runs<I>;

  constructor(run: (input: I) => Promise<void>, options: TaskOptions) {
    const { retries = RETRIES, backoff = BACKOFF, concurrency = CONCURRENCY } = options;
    if (retries < 0 || concurrency < 1) {
      throw new RangeError("A task has at least one run at once, and no fewer than zero retries");
    }
    const policy = { attempts: retries + 1, backoff, concurrency };
    const { queue = "core" } = options;
    if (queue === "core") {
      this.#runs = new OwnRuns(run, policy);
    } else {
      const name = taskName(options.name);
      this.#runs = new SharedRuns(name, queue.tasks$(name), run, policy);
    }
  }

  /** Leaves a run with a copy of `input`, which starts after `delay`. */
  async enqueue(input: I, { delay, key }: EnqueueOptions = {}): Promise<void> {
    await this.#runs.add(input, delay, key);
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
