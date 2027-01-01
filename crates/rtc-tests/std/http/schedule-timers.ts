// @std: http/lifecycle
// @arg: a.test.ts
// @arg: 7
// @exits: 0
// @setting: jobs.storage=/tmp/rt-program/jobs-timers
// A test that runs while a job waits for its time has not left the timer of the job, and the end of the process leaves
// none of the time that it has for the runs.

import { remove } from "rt:fs";
import { schedule } from "rt:http";
import { stopHooks } from "rt:http/lifecycle";
import { expect, test } from "rt:test";
import { file, main } from "rt:test/runner";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

function register(): void {
  file("a.test.ts");
  test("has a job that waits", async () => {
    let runs = 0;
    schedule("waits", "0 0 1 1 *", async () => {
      runs += 1;
    });
    await sleep(Duration.millis(50));
    await stopHooks(0);
    expect(runs).toBe(0);
  });
}

export async function run(): Promise<string> {
  register();
  await main();
  await remove("/tmp/rt-program", { recursive: true });
  return "";
}
