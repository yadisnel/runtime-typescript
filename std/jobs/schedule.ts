// The scheduled jobs of `rt:http` (044 `contracts/api-jobs.md`).

import type { Duration } from "../time/duration.ts";
import { Cron } from "./cron.ts";
import { badName, noLeader, repeatedName } from "./errors.ts";
import { type CatchUp, Job, type JobContext, type Overlap } from "./job.ts";
import { follow, RUNNER, showJobs } from "./jobs.ts";
import { Leader, sharedBoard } from "./leader.ts";
import { coreId, programSetting } from "./native.ts";
import { Records } from "./record.ts";

export type { JobContext } from "./job.ts";

interface ScheduleOptions {
  timezone?: string;
  overlap?: Overlap;
  timeout?: Duration;
  retries?: i32;
}

const LOCAL = "local";
const STORAGE = ".rt/jobs";
/** The name of a job is the one of its file. */
const NAME = /^[A-Za-z0-9][A-Za-z0-9._-]*$/u;

const names = new Set<string>();

function catchUp(): CatchUp {
  const written = programSetting("jobs.catch_up");
  return written === "latest" || written === "all" ? written : "none";
}

/**
 * Runs `f` at the times of a cron expression, on one core of one server.
 * @example
 * ```ts
 * schedule("clean", "0 3 * * *", async (job) => {
 *   job.log.info("cleaning", { attempt: job.attempt });
 * });
 * ```
 */
export function schedule(
  name: string,
  cron: string,
  f: (ctx: JobContext) => Promise<void>,
  options: ScheduleOptions = {},
): void {
  if (!NAME.test(name)) {
    throw badName(name);
  }
  if (names.has(name)) {
    throw repeatedName(name);
  }
  const leader = programSetting("jobs.leader") || LOCAL;
  const board = sharedBoard();
  if (leader !== LOCAL && board === undefined) {
    throw noLeader(leader);
  }
  const times = new Cron(cron, options.timezone ?? "UTC");
  names.add(name);
  showJobs();
  if (coreId() !== RUNNER) {
    return;
  }
  const policy = {
    overlap: options.overlap ?? "skip",
    timeout: options.timeout,
    retries: options.retries ?? 0,
    catchUp: catchUp(),
  };
  const storage = programSetting("jobs.storage") || STORAGE;
  if (board === undefined || leader === LOCAL) {
    follow(new Job(name, times, f, policy, new Records(storage, name)), storage);
  } else {
    const shared = new Leader(board, name);
    follow(new Job(name, times, f, policy, shared, shared), storage);
  }
}
