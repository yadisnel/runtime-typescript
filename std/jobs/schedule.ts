// The scheduled jobs of `rt:http` (044 `contracts/api-jobs.md`).

import type { Duration } from "../time/duration.ts";
import { Cron } from "./cron.ts";
import { badName, noLeader, repeatedName } from "./errors.ts";
import { type CatchUp, Job, type JobContext, type Overlap } from "./job.ts";
import { Leader, sharedBoard } from "./leader.ts";
import { coreId, detached, programSetting } from "./native.ts";
import { Records } from "./record.ts";

export type { JobContext } from "./job.ts";

interface ScheduleOptions {
  timezone?: string;
  overlap?: Overlap;
  timeout?: Duration;
  retries?: i32;
}

/** The core that runs the jobs of a process. */
const RUNNER: i32 = 0;
const LOCAL = "local";
const STORAGE = ".rt/jobs";
/** The name of a job is the one of its file. */
const NAME = /^[A-Za-z0-9][A-Za-z0-9._-]*$/u;

const names = new Set<string>();

function catchUp(): CatchUp {
  const written = programSetting("jobs.catch_up");
  return written === "latest" || written === "all" ? written : "none";
}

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
  if (coreId() !== RUNNER) {
    return;
  }
  const policy = {
    overlap: options.overlap ?? "skip",
    timeout: options.timeout,
    retries: options.retries ?? 0,
    catchUp: catchUp(),
  };
  if (board === undefined || leader === LOCAL) {
    const records = new Records(programSetting("jobs.storage") || STORAGE, name);
    detached(new Job(name, times, f, policy, records).follow());
  } else {
    const shared = new Leader(board, name);
    detached(new Job(name, times, f, policy, shared, shared).follow());
  }
}
