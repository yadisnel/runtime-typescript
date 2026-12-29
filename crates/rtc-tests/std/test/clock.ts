// The clock that a test moves (055 FR-004): that of `Date`, of `rt:time` and of the timers.

import { mockClock } from "rt:test";
import { clock, Duration, Timestamp } from "rt:time";

export async function run(): Promise<string> {
  const lines: string[] = [];
  const say = (what: string): void => {
    lines.push(`${new Date().toISOString()} ${what}`);
  };
  const time = mockClock(Timestamp.fromEpochSeconds(1_000_000_000));
  say(`starts at ${Timestamp.now().toString()}`);
  const start = clock.monotonic();
  setTimeout(() => say("ten minutes"), 600_000);
  setTimeout(() => {
    say("one second");
    setTimeout(() => say("one second and a half"), 500);
  }, 1000);
  const every = setInterval(() => say("four minutes"), 240_000);
  await time.advance(Duration.millis(999));
  say("nothing yet");
  await time.advance(Duration.minutes(9));
  clearInterval(every);
  await time.runAll();
  say(`took ${start.elapsed().toString()}`);
  await time.set(Timestamp.fromEpochSeconds(1_000_010_000));
  say("set");
  try {
    mockClock();
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "another error");
  }
  return lines.join("\n");
}
