// A job runs also when its records cannot be read or written, and the log says so (044 FR-022).
// @setting: jobs.storage=/dev/null/jobs
import { schedule } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

schedule("one", "46 * * * *", async (ctx) => {
  lines.push(`one ${ctx.scheduledAt.toString()}`);
});

export async function run(): Promise<string> {
  await sleep(Duration.seconds(60));
  return lines.join("\n");
}
