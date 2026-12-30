// The end of the process with runs that have not ended (044 FR-023): none begins, and those left are told to stop.
// @std: jobs/cron
// @std: jobs/job

import { Cron } from "rt:jobs/cron";
import { Job } from "rt:jobs/job";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

/** The records of a job, which are shown. */
class Shown {
  async open(): Promise<i64 | undefined> {
    return undefined;
  }

  async add({ attempt, result }: { attempt: i32; result: string }): Promise<void> {
    lines.push(`recorded: attempt ${attempt} ${result}`);
  }

  async recent(_count: i32): Promise<string[]> {
    return [];
  }
}

function job(run: (signal: AbortSignal) => Promise<void>): Job {
  const policy = {
    overlap: "allow" as const,
    timeout: undefined,
    retries: 5 as i32,
    catchUp: "none" as const,
  };
  return new Job(
    "job",
    new Cron("* * * * *", "UTC"),
    ({ signal }) => run(signal),
    policy,
    new Shown(),
  );
}

export async function run(): Promise<string> {
  const idle = job(async () => {});
  await idle.close();
  await idle.runNow();
  lines.push("an idle job ends at once and runs no more");

  const short = job(async () => {
    await sleep(Duration.seconds(5));
    lines.push("the short run ends");
  });
  const long = job(async (signal) => {
    await sleep(Duration.hours(1), signal);
  });
  const runs = [short.runNow(), long.runNow()];
  await sleep(Duration.seconds(1));
  await short.close();
  lines.push("the short one is closed");
  const closed = long.close();
  long.abort();
  await closed;
  lines.push("the long one is closed");
  await Promise.all(runs);
  await sleep(Duration.minutes(5));
  return lines.join("\n");
}
