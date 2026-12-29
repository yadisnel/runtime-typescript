// The progress in a terminal is one line that is written again, at most 20 times a second (039 FR-006).
// @terminal: 80
// @exits: 0

import { exit, progress } from "rt:cli";
import { mockClock } from "rt:test";
import { Duration, Timestamp } from "rt:time";

export async function run(): Promise<string> {
  const time = mockClock(Timestamp.fromEpochSeconds(0));
  const bar = progress.bar({ total: 4 });
  bar.update(1);
  await time.advance(Duration.millis(50));
  bar.update(9, "Copy");
  bar.finish("Copied");
  bar.update(1);
  progress.bar({ total: 0 }).finish();
  const spinner = progress.spinner("Wait");
  await time.advance(Duration.millis(250));
  spinner.stop();
  spinner.stop();
  return exit();
}
