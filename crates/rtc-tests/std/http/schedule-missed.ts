// The runs that were missed, all of them, also those of the days on which the clock changes (044 FR-019, FR-021, SC-009).
// @setting: jobs.storage=/tmp/rt-program/jobs
// @setting: jobs.catch_up=all
import { mkdir, readText, remove, writeText } from "rt:fs";
import { schedule } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const FOLDER = "/tmp/rt-program/jobs";
/** The last run that each job has in its records. */
const BEFORE = '{"scheduledAt":"2026-03-01T00:00:00Z","result":"done"}\n';

const lines: string[] = [];

/** Follows a job in Madrid whose records end in March. */
async function follow(name: string, cron: string, records: string): Promise<void> {
  await writeText(`${FOLDER}/${name}.jsonl`, records);
  schedule(name, cron, async (ctx) => {
    lines.push(`${name} ${ctx.scheduledAt.toString()}`);
  }, { timezone: "Europe/Madrid" });
}

export async function run(): Promise<string> {
  await mkdir(FOLDER, { recursive: true });
  // 02:30 is not on the clock on March 29, and is there twice on October 25.
  await follow("spring", "30 2 28-30 3 *", BEFORE);
  await follow("autumn", "30 2 24-26 10 *", BEFORE);
  await follow("hourly", "30 * 25 10 *", '{"scheduledAt":"2026-10-24T23:30:00Z","result":"done"}\n');
  // The process ended while it wrote the last line.
  await follow("torn", "0 12 22 12 *", `${BEFORE}{"scheduledAt":"2026-12-22T11:0`);
  schedule("new", "0 12 22 12 *", async () => {
    lines.push("a job without records has missed nothing");
  });
  await sleep(Duration.seconds(5));
  lines.sort();
  lines.push((await readText(`${FOLDER}/torn.jsonl`)).trimEnd());
  await remove("/tmp/rt-program", { recursive: true });
  return lines.join("\n");
}
