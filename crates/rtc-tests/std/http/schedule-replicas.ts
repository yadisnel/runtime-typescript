// The runs of a job among three processes (044 FR-020, SC-007), which are here three jobs that share a server.
// @std: jobs/cron
// @std: jobs/job
// @std: jobs/leader

import { Cron } from "rt:jobs/cron";
import { Job, type JobContext, type Overlap } from "rt:jobs/job";
import { Leader, type Stored } from "rt:jobs/leader";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

/** What the three processes share. */
const states = new Map<string, Stored>();
const records = new Map<string, string[]>();

/** The server as a process sees it, unless its network is cut. */
class Link {
  isCut = false;

  async #reach(): Promise<void> {
    await sleep(Duration.millis(1));
    if (this.isCut) {
      throw new Error("no network");
    }
  }

  async read(job: string): Promise<Stored | undefined> {
    await this.#reach();
    return states.get(job);
  }

  async write(job: string, state: string, revision: i64): Promise<boolean> {
    await this.#reach();
    if ((states.get(job)?.revision ?? 0) !== revision) {
      return false;
    }
    states.set(job, { state, revision: revision + 1 });
    return true;
  }

  async record(job: string, place: i64, line: string): Promise<void> {
    await this.#reach();
    const kept = records.get(job) ?? [];
    records.set(job, kept);
    kept.push(`${place} ${line}`);
  }

  async line(job: string, place: i64): Promise<string | undefined> {
    await this.#reach();
    return records.get(job)?.find((line) => line.startsWith(`${place} `));
  }
}

const links = [new Link(), new Link(), new Link()];

/** Follows a job in the three processes; `f` gets the number of the one that runs it. */
function follow(
  name: string,
  cron: string,
  f: (process: number, ctx: JobContext) => Promise<void>,
  overlap: Overlap = "skip",
): void {
  for (const [process, link] of links.entries()) {
    const leader = new Leader(link, name);
    const policy = { overlap, timeout: undefined, retries: 0, catchUp: "none" as const };
    const job = new Job(
      name,
      new Cron(cron, "UTC"),
      (ctx) => f(process, ctx),
      policy,
      leader,
      leader,
    );
    void job.follow().catch(() => {});
  }
}

function hour(time: Timestamp): string {
  return time.toString().slice(11, 19);
}

/** A run each five minutes of a day. */
async function day(): Promise<void> {
  const runs = new Map<string, number>();
  let isOpen = true;
  follow("day", "*/5 * * * *", async (_process, { scheduledAt }) => {
    if (isOpen) {
      const time = scheduledAt.toString();
      runs.set(time, (runs.get(time) ?? 0) + 1);
    }
  });
  await sleep(Duration.hours(24));
  isOpen = false;
  lines.push(`times: ${runs.size}, most runs of one: ${Math.max(...runs.values())}`);
  lines.push(`records: ${(records.get("day") ?? []).length}`);
}

/** The process that does a run loses its network, and another one does it. */
async function death(): Promise<void> {
  const cut: number[] = [];
  follow("death", "50 17 * * *", async (process, { scheduledAt, signal }) => {
    const link = links[process];
    lines.push(`death ${hour(scheduledAt)} begins ${hour(Timestamp.now())}`);
    if (cut.length === 0 && link !== undefined) {
      cut.push(process);
      link.isCut = true;
      try {
        await sleep(Duration.minutes(10), signal);
      } catch {
        lines.push(`death ${hour(scheduledAt)} is told to stop ${hour(Timestamp.now())}`);
      }
    }
  });
  await sleep(Duration.minutes(10));
  for (const link of links) {
    link.isCut = false;
  }
  await sleep(Duration.minutes(1));
  for (const line of records.get("death") ?? []) {
    lines.push(line.replace(/\.\d+Z/g, "Z"));
  }
}

/** A run that lasts longer than what there is between two of them. */
async function long(): Promise<void> {
  for (const overlap of ["skip", "queue"] as const) {
    const name = `long-${overlap}`;
    follow(
      name,
      "0-2 18 * * *",
      async (_process, { scheduledAt }) => {
        const begins = hour(Timestamp.now());
        await sleep(Duration.seconds(90));
        lines.push(`${name} ${hour(scheduledAt)} from ${begins} to ${hour(Timestamp.now())}`);
      },
      overlap,
    );
  }
  await sleep(Duration.minutes(10));
  const skipped = (records.get("long-skip") ?? []).filter((line) => line.includes("skipped"));
  lines.push(`skipped: ${skipped.length}`);
}

export async function run(): Promise<string> {
  await day();
  await death();
  await long();
  return lines.join("\n");
}
