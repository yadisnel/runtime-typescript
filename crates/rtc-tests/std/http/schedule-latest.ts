// The last of the runs that were missed, and then those of the schedule (044 FR-021).
// @setting: jobs.storage=/tmp/rt-program/jobs
// @setting: jobs.catch_up=latest
import { mkdir, readText, remove, writeText } from "rt:fs";
import { schedule } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const FOLDER = "/tmp/rt-program/jobs";

const lines: string[] = [];

async function follow(name: string, cron: string, last: string): Promise<void> {
  await writeText(`${FOLDER}/${name}.jsonl`, `{"scheduledAt":"${last}","result":"done"}\n`);
  schedule(name, cron, async (ctx) => {
    lines.push(`${name} ${ctx.scheduledAt.toString()}`);
  });
}

export async function run(): Promise<string> {
  await mkdir(FOLDER, { recursive: true });
  await follow("minutes", "* * * * *", "2026-12-20T00:00:00Z");
  await follow("yearly", "0 0 1 1 *", "2020-06-01T00:00:00Z");
  // It has just gone by, so it is late and not missed.
  await follow("late", "45 * * * *", "2026-12-22T17:44:00Z");
  await follow("up-to-date", "0 17 * * *", "2026-12-22T17:00:00Z");
  await sleep(Duration.seconds(60));
  lines.sort();
  lines.push((await readText(`${FOLDER}/yearly.jsonl`)).trimEnd());
  await remove("/tmp/rt-program", { recursive: true });
  return lines.join("\n");
}
