// A frame takes one line of the terminal: the next one would not delete the others.
// @terminal: 20
// @exits: 0

import { exit, progress } from "rt:cli";
import { mockClock } from "rt:test";
import { Duration, Timestamp } from "rt:time";

export async function run(): Promise<string> {
  const time = mockClock(Timestamp.fromEpochSeconds(0));
  const bar = progress.bar({ total: 4, label: "A long copy" });
  await time.advance(Duration.millis(50));
  bar.update(
    2,
    "\u{65e5}\u{672c}\u{65e5}\u{672c}\u{65e5}\u{672c}\u{65e5}\u{672c}\u{65e5}\u{672c}\u{65e5}",
  );
  bar.finish("Copied");
  const spinner = progress.spinner("Wait for the other computer");
  spinner.stop();
  return exit();
}
