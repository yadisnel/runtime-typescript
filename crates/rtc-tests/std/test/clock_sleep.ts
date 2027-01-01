// A wait ends with a clock that is between two milliseconds, where that of the machine is nearly always.

import { mockClock } from "rt:test";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

export async function run(): Promise<string> {
  const lines: string[] = [];
  const time = mockClock(Timestamp.parse("2001-09-09T01:46:40.0007009Z"));
  const wait = async (name: string, d: Duration): Promise<void> => {
    await sleep(d);
    lines.push(`${name} at ${Timestamp.now().toString()}`);
  };
  const hour = wait("an hour", Duration.hours(1));
  await time.advance(Duration.hours(1));
  await hour;
  await time.advance(Duration.micros(500));
  const second = wait("a second", Duration.seconds(1));
  const short = wait("a little", Duration.micros(1500));
  await time.advance(Duration.micros(1499));
  lines.push("nothing yet");
  await time.advance(Duration.micros(1));
  await short;
  await time.advance(Duration.micros(998_500));
  await second;
  const timer = new Promise<void>((resolve) => setTimeout(resolve, 2));
  const late = wait("after the timer", Duration.micros(2500));
  await Promise.all([time.runAll(), late, timer.then(() => lines.push("the timer"))]);
  return lines.join("\n");
}
