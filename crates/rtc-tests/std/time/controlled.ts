// @filename: rt:test/mod.ts
// What `rt:test` does with the clock of `rt:time` (028 FR-008).
import { replaceClock } from "../time/clock.ts";
import type { Duration, Timestamp } from "../time/mod.ts";

let start: i64 = 0;
let passed: i64 = 0;

export function stopAt(t: Timestamp): void {
  start = t.epochSeconds * 1_000_000_000;
  passed = 0;
  replaceClock({ now: (): i64 => start + passed, monotonic: (): i64 => passed });
}

export function advance(by: Duration): void {
  passed += by.totalNanos;
}

export function restore(): void {
  replaceClock(null);
}
// @filename: main.ts
import { clock, Duration, Instant, PlainDate, Timestamp, ZonedDateTime } from "rt:time";
import { advance, restore, stopAt } from "rt:test";

export function run(): string {
  const lines: string[] = [];
  const show = (): void => {
    lines.push(`${clock.now()} ${Timestamp.now()} ${PlainDate.today()} ${ZonedDateTime.now("Europe/Madrid")}`);
  };
  stopAt(Timestamp.parse("2026-03-29T00:59:59Z"));
  const start = Instant.now();
  show();
  advance(Duration.seconds(1));
  show();
  lines.push(`${start.elapsed()} ${clock.monotonic().since(start)}`);
  restore();
  show();
  return lines.join("\n");
}
