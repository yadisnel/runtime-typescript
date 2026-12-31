import { asCore } from "../core/as_core.ts";
// The runs of a task that several processes share. The server keeps a run until some process says that it
// ended, so that the end of a process loses none. A run may be done twice when its process ends before it says so.
import { decode, encode } from "../encoding/msgpack.ts";
import { error as report } from "../lang/console.ts";
import { Duration } from "../time/duration.ts";
import { pause } from "../timer/pause.ts";
import { retry } from "../timer/retry.ts";
import { sleep } from "../timer/sleep.ts";
import { unattended } from "../web/unattended.ts";
import { LONGEST, type TaskPolicy } from "./own_runs.ts";
import { enter } from "./task_drain.ts";
import type { TakenRun, TaskStore } from "./task_store.ts";

/** How often a process says that it still does a run: three times in a `LEASE`. */
const BEAT = Duration.seconds(10);
/** The wait before the server is asked again after an error. */
const AWAY = Duration.seconds(1);
const NOW = Duration.seconds(0);
/** How many times the end of a run is told to a server that does not answer. */
const TELLS: i32 = 5;
const NAME = /^[A-Za-z0-9][A-Za-z0-9_-]*$/;

const names = new Set<string>();

/** `name`, once it is known that the runs of no other task of this core have it. */
export function taskName(name: string | undefined): string {
  if (name === undefined || !NAME.test(name)) {
    throw new RangeError(
      'A task with a shared queue needs a `name` of letters, digits, "_" and "-", which is the same in every process',
    );
  }
  if (names.has(name)) {
    throw new RangeError(`There are two tasks with the name ${JSON.stringify(name)}`);
  }
  names.add(name);
  return name;
}

export class SharedRuns<I> {
  readonly #name: string;
  readonly #store: TaskStore;
  readonly #run: (input: I) => Promise<void>;
  readonly #policy: TaskPolicy;
  #running: i32 = 0;
  #isClosed = false;
  /** Whether the server of a test closed it, so that another test may use the task again. */
  #isResting = false;
  #isFollowing = false;
  /** Settled when a run ends, or when no more are taken. */
  #change = Promise.withResolvers<void>();

  constructor(
    name: string,
    store: TaskStore,
    run: (input: I) => Promise<void>,
    policy: TaskPolicy,
  ) {
    this.#name = name;
    this.#store = store;
    this.#run = run;
    this.#policy = policy;
    enter(this);
    asCore(() => unattended(this.#follow()));
  }

  async add(input: I, delay: Duration = NOW, key?: string): Promise<void> {
    if (this.#isResting) {
      this.#isResting = false;
      this.#isClosed = false;
      if (!this.#isFollowing) {
        asCore(() => unattended(this.#follow()));
      }
    }
    await this.#store.add(encode<I>(input).toBase64(), delay, key);
  }

  /** Takes no more runs, and waits for those of this process, for the server of a test until it is `over` at most. */
  async drain(over: Promise<void> | undefined): Promise<void> {
    this.#isClosed = true;
    await (over === undefined ? this.#idle() : Promise.race([this.#idle(), over]));
    this.#isResting = over !== undefined;
  }

  async #idle(): Promise<void> {
    while (this.#running > 0) {
      await this.#change.promise;
    }
  }

  #changed(): void {
    const { resolve } = this.#change;
    this.#change = Promise.withResolvers<void>();
    resolve();
  }

  /** Takes runs while the process lives. The loop itself counts as one of them, for those that are on their way. */
  async #follow(): Promise<void> {
    this.#isFollowing = true;
    this.#running += 1;
    while (!this.#isClosed) {
      const free = this.#policy.concurrency + 1 - this.#running;
      if (free > 0) {
        await this.#take(free);
      } else {
        await this.#change.promise;
      }
    }
    this.#isFollowing = false;
    this.#running -= 1;
    this.#changed();
  }

  async #take(count: i32): Promise<void> {
    try {
      for await (const taken of this.#store.take(count)) {
        this.#running += 1;
        unattended(this.#work(taken));
      }
    } catch (error) {
      report(error);
      await sleep(AWAY);
    }
  }

  async #work(taken: TakenRun): Promise<void> {
    const ended = new AbortController();
    unattended(this.#keep(taken, ended.signal));
    const wait = await this.#attempt(taken);
    ended.abort();
    try {
      await retry(
        () => (wait === undefined ? taken.end() : taken.again(wait)),
        { attempts: TELLS, base: AWAY, jitter: false },
      );
    } catch (error) {
      report(error);
    }
    this.#running -= 1;
    this.#changed();
  }

  /** Runs the task. Gives the wait before the next attempt when there has to be one. */
  async #attempt({ attempt, data }: TakenRun): Promise<Duration | undefined> {
    const { attempts, backoff } = this.#policy;
    if (attempt > attempts) {
      report(
        `No attempt of a run of the task ${this.#name} came to its end, and there are no more`,
      );
      return undefined;
    }
    try {
      await this.#run(decode<I>(Uint8Array.fromBase64(data)));
      return undefined;
    } catch (error) {
      if (attempt < attempts && error instanceof Error) {
        const millis = backoff.totalMillis() * 2 ** (attempt - 1);
        return Duration.millis(Math.min(millis, LONGEST.totalMillis()));
      }
      report(error);
      return undefined;
    }
  }

  async #keep(taken: TakenRun, ended: AbortSignal): Promise<void> {
    await pause(BEAT, ended);
    while (!ended.aborted) {
      try {
        await taken.keep();
      } catch (error) {
        report(error);
      }
      await pause(BEAT, ended);
    }
  }
}
