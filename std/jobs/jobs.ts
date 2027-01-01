// The jobs of the process: their list, for `/_rt/jobs` and `rt jobs`, and the run of one now.

import { submitTo } from "../core/smp.ts";
import { onStop } from "../http/lifecycle.ts";
import { logger } from "../log/mod.ts";
import { pause } from "../timer/pause.ts";
import { scrape } from "../web/scrape.ts";
import { openConsole } from "./console.ts";
import { timeForRuns } from "./drain.ts";
import type { Job } from "./job.ts";
import { detached } from "./native.ts";
import { textOf } from "./record.ts";

/** The core that runs the jobs of a process. */
export const RUNNER: i32 = 0;
/** The runs that `rt jobs history` shows. */
const SHOWN: i32 = 20;

/** Those of this core, which are all of them in the one that runs them. */
const jobs = new Map<string, Job>();

async function listed(): Promise<string> {
  const all = await Promise.all([...jobs.values()].map((job) => job.status()));
  return JSON.stringify(all);
}

/** What `question` asks: `list`, `run <name>` or `history <name>`. */
async function answered(question: string): Promise<string> {
  const [action = "", name = ""] = question.split(" ");
  if (action === "list") {
    return await listed();
  }
  const job = jobs.get(name);
  if (job === undefined) {
    return JSON.stringify({ error: `There is no job with the name ${JSON.stringify(name)}` });
  }
  if (action === "run") {
    await job.runNow();
    const [last = "null"] = await job.recent(1);
    return last;
  }
  return `[${(await job.recent(SHOWN)).join(",")}]`;
}

async function open(storage: string): Promise<void> {
  try {
    await openConsole(storage, answered);
  } catch (error) {
    const reason = { error: textOf(error) };
    logger("jobs").warn("`rt jobs` cannot ask this process, whose jobs run all the same", reason);
  }
}

/** Waits for the runs, and tells those that are left to stop when little of the time for it is left. */
async function stop(): Promise<void> {
  const all = [...jobs.values()];
  const ended = Promise.all(all.map((job) => job.close()));
  const waiting = new AbortController();
  await Promise.race([ended, pause(timeForRuns(), waiting.signal)]);
  waiting.abort();
  for (const job of all) {
    job.abort();
  }
  await ended;
}

/** Has `/_rt/jobs` answer, on every core. */
export function showJobs(): void {
  scrape.jobs ??= () => submitTo(RUNNER, listed);
}

/** Follows a job on the core that runs them. */
export function follow(job: Job, storage: string): void {
  if (jobs.size === 0) {
    detached(open(storage));
    onStop(stop);
  }
  jobs.set(job.name, job);
  detached(job.follow());
}
