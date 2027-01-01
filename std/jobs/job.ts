// A job and its policies: the runs that overlap, those that fail, and those that were missed.

import { json, type JsonValue } from "../json/mod.ts";
import { type Logger, logger } from "../log/mod.ts";
import { Duration } from "../time/duration.ts";
import { Timestamp } from "../time/timestamp.ts";
import { pause, pauseApart } from "../timer/pause.ts";
import { withTimeout } from "../timer/sleep.ts";
import type { Cron } from "./cron.ts";
import type { Leader } from "./leader.ts";
import { coreId, detached } from "./native.ts";
import { type Result, type RunRecords, textOf } from "./record.ts";

export type Overlap = "skip" | "queue" | "allow";
export type CatchUp = "none" | "latest" | "all";

/** What a scheduled job knows of its run. */
export interface JobContext {
  readonly scheduledAt: Timestamp;
  readonly attempt: i32;
  readonly signal: AbortSignal;
  readonly log: Logger;
}

interface Policy {
  readonly overlap: Overlap;
  readonly timeout: Duration | undefined;
  readonly retries: i32;
  readonly catchUp: CatchUp;
}

/**
 * The seconds after which a run is missed instead of late. It is also the longest wait: the clock of the system may
 * change, so a job looks at it once a minute.
 */
const LATE: i64 = 60;
/** The seconds before the second attempt, and the most that there are before another one. */
const FIRST_DELAY: i64 = 1;
const MAX_DELAY: i64 = 60;

/** A job as `/_rt/jobs` shows it. */
interface JobStatus {
  readonly name: string;
  readonly cron: string;
  readonly timezone: string;
  readonly next: string | null;
  /** The runs that this process does or waits for. */
  readonly running: i32;
  /** The last record. */
  readonly last: JsonValue | null;
}

export class Job {
  readonly name: string;
  readonly #cron: Cron;
  readonly #run: (ctx: JobContext) => Promise<void>;
  readonly #policy: Policy;
  readonly #records: RunRecords;
  /** What gives the run to one of the processes; none when there is only this one. */
  readonly #leader: Leader | undefined;
  readonly #log: Logger;
  /** The runs that have not ended. */
  #running: i32 = 0;
  /** The run that another process does and this one waits for. */
  #awaited: i64 | undefined = undefined;
  /**
   * Aborted when the process ends: no run begins, and none waits for its time, for its next attempt or for another
   * process.
   */
  readonly #closing = new AbortController();
  /** Aborted when the process waits for the runs no more. */
  readonly #ending = new AbortController();
  /** Called when the last run ends. */
  #onIdle: () => void = () => {};
  /** The end of the last run, for those that wait for it. */
  #last: Promise<void> = Promise.resolve();

  constructor(
    name: string,
    cron: Cron,
    run: (ctx: JobContext) => Promise<void>,
    policy: Policy,
    records: RunRecords,
    leader?: Leader,
  ) {
    this.name = name;
    this.#cron = cron;
    this.#run = run;
    this.#policy = policy;
    this.#records = records;
    this.#leader = leader;
    this.#log = logger("jobs").child({ job: name });
  }

  get #isClosed(): boolean {
    return this.#closing.signal.aborted;
  }

  /** Runs the job at the times of its schedule, until it has no more. */
  async follow(): Promise<void> {
    let last = (await this.#opened()) ?? Timestamp.now().epochSeconds;
    for (;;) {
      const next = this.#cron.after(last);
      if (next === undefined || this.#isClosed) {
        return;
      }
      const now = Timestamp.now();
      const missed = now.epochSeconds - LATE;
      if (next <= missed) {
        await this.#catchUp(last, missed);
        last = missed;
      } else if (next <= now.epochSeconds) {
        detached(this.#due(next));
        last = next;
      } else {
        const wait = now.until(Timestamp.fromEpochSeconds(next));
        const most = Duration.seconds(LATE);
        await pauseApart(wait.compare(most) < 0 ? wait : most, this.#closing.signal);
      }
    }
  }

  async status(): Promise<JobStatus> {
    const next = this.#cron.after(Timestamp.now().epochSeconds);
    const [last] = await this.recent(1);
    return {
      name: this.name,
      cron: this.#cron.text,
      timezone: this.#cron.timezone,
      next: next === undefined ? null : Timestamp.fromEpochSeconds(next).toString(),
      running: this.#running,
      last: last === undefined ? null : json.value(last),
    };
  }

  /** Begins no more runs, and waits for the end of those that there are. */
  async close(): Promise<void> {
    this.#closing.abort();
    if (this.#running > 0) {
      const { promise, resolve } = Promise.withResolvers<void>();
      this.#onIdle = resolve;
      await promise;
    }
  }

  /** Tells the runs to stop. */
  abort(): void {
    this.#ending.abort();
  }

  /** Does a run whose time is now, as one of the schedule, and waits until it ends. */
  async runNow(): Promise<void> {
    await this.#due(Timestamp.now().epochSeconds);
  }

  /** The lines of the last records, the newest first. */
  async recent(count: i32): Promise<string[]> {
    return await this.#records.recent(count);
  }

  /** The time of the last run that is recorded. Without records the job runs all the same. */
  async #opened(): Promise<i64 | undefined> {
    try {
      return await this.#records.open();
    } catch (error) {
      this.#log.error("The records of the job cannot be read", { error: textOf(error) });
      return undefined;
    }
  }

  /** Runs what was missed after `from` and up to `to`, one run after another. */
  async #catchUp(from: i64, to: i64): Promise<void> {
    if (this.#policy.catchUp === "latest") {
      const last = this.#cron.lastBetween(from, to);
      if (last !== undefined) {
        await this.#attempts(last);
      }
    } else if (this.#policy.catchUp === "all") {
      let next = this.#cron.after(from);
      while (next !== undefined && next <= to) {
        await this.#attempts(next);
        next = this.#cron.after(next);
      }
    }
  }

  /** A run whose time has come. */
  async #due(second: i64): Promise<void> {
    if (this.#policy.overlap === "skip" && await this.#isRunning()) {
      await this.#skip(second);
      return;
    }
    const before = this.#last;
    const { promise, resolve } = Promise.withResolvers<void>();
    this.#last = promise;
    if (this.#policy.overlap === "queue") {
      await before;
    }
    await this.#attempts(second);
    resolve();
  }

  /** Whether the run before has not ended, here or in the process that does it. */
  async #isRunning(): Promise<boolean> {
    const awaited = this.#awaited;
    return this.#running > 0 &&
      (this.#leader === undefined || awaited === undefined || await this.#leader.isHeld(awaited));
  }

  async #skip(second: i64): Promise<void> {
    const now = Timestamp.now();
    const turn = await this.#leader?.claim(second, this.#closing.signal);
    if (this.#leader === undefined || turn !== undefined) {
      await this.#record(second, now, 0, "skipped", undefined);
      await turn?.end();
    }
  }

  /** Does a run, unless another process does it. */
  async #attempts(second: i64): Promise<void> {
    if (this.#isClosed) {
      return;
    }
    this.#running += 1;
    if (this.#leader === undefined) {
      await this.#tries(second, undefined);
    } else {
      this.#awaited = second;
      const turn = await this.#leader.claim(second, this.#closing.signal);
      if (this.#awaited === second) {
        this.#awaited = undefined;
      }
      if (turn !== undefined) {
        await this.#tries(second, turn.lost);
        await turn.end();
      }
    }
    this.#running -= 1;
    if (this.#running === 0) {
      this.#onIdle();
    }
  }

  /** Runs the job until an attempt ends well, there are no more, or another process may do the run. */
  async #tries(second: i64, lost: AbortSignal | undefined): Promise<void> {
    let delay = FIRST_DELAY;
    for (let attempt: i32 = 1; !(await this.#attempt(second, attempt, lost)); attempt += 1) {
      if (attempt > this.#policy.retries) {
        break;
      }
      await pause(Duration.seconds(delay), this.#closing.signal);
      if (this.#isClosed) {
        break;
      }
      delay = delay * 2 < MAX_DELAY ? delay * 2 : MAX_DELAY;
    }
  }

  /** Whether an attempt is the last one: it ends well, or another process may do the run. */
  async #attempt(second: i64, attempt: i32, lost: AbortSignal | undefined): Promise<boolean> {
    if (lost?.aborted === true) {
      return true;
    }
    const log = this.#log.child({ attempt });
    const scheduledAt = Timestamp.fromEpochSeconds(second);
    const startedAt = Timestamp.now();
    const { timeout } = this.#policy;
    const run = (own: AbortSignal): Promise<void> => {
      const ending = this.#ending.signal;
      const signal = AbortSignal.any(lost === undefined ? [own, ending] : [own, ending, lost]);
      return this.#run({ scheduledAt, attempt, signal, log });
    };
    let wrong: string | undefined = undefined;
    try {
      await (timeout === undefined ? run(new AbortController().signal) : withTimeout(timeout, run));
    } catch (error) {
      wrong = textOf(error);
      log.error("The job failed", { scheduledAt: scheduledAt.toString(), error: wrong });
    }
    await this.#record(second, startedAt, attempt, wrong === undefined ? "done" : "failed", wrong);
    return wrong === undefined;
  }

  async #record(
    second: i64,
    startedAt: Timestamp,
    attempt: i32,
    result: Result,
    error: string | undefined,
  ): Promise<void> {
    const scheduledAt = Timestamp.fromEpochSeconds(second);
    const record = {
      scheduledAt,
      startedAt,
      endedAt: Timestamp.now(),
      attempt,
      result,
      core: coreId(),
    };
    try {
      await this.#records.add(error === undefined ? record : { ...record, error });
    } catch (problem) {
      this.#log.error("A run of the job cannot be recorded", { error: textOf(problem) });
    }
  }
}
