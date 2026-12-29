import { clock, Duration, Instant, PlainDate, Timestamp, ZonedDateTime } from "rt:time";

// Points in time and the clocks (028 FR-004, FR-008). The clock of the tests stands at 2026-12-22T17:45:06.123456789Z.

function failure(run: () => Timestamp | Duration): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}: ${error.message}` : "";
  }
}

export function run(): string {
  const lines: string[] = [];
  const texts = [
    "2026-12-11T10:00:00Z", "2026-12-11t10:00:00.123456789+01:00", "1969-12-31 23:59:59.999Z", "2016-12-31T23:59:60Z",
    "2026-12-11T10:00:00", "2026-12-11", "2026-13-11T10:00:00Z", "2026-12-11T10:00:00Zx", "+275760-09-13T00:00:00Z",
    "+275760-09-13T00:00:00.1Z", "-271821-04-20T00:00:00Z", "2026-02-29T00:00:00Z",
  ];
  lines.push(...texts.map((text) => failure(() => Timestamp.parse(text))));
  const t = Timestamp.parse("1969-12-31T23:59:59.999999999Z");
  lines.push(`${t.epochMillis} ${t.epochSeconds} ${t.epochNanos}`);
  lines.push(`${Timestamp.fromEpochMillis(-1)} ${Timestamp.fromEpochSeconds(-1)} ${Timestamp.fromEpochNanos(-1n)}`);
  lines.push(`${Timestamp.fromEpochNanos(1_797_961_506_123_456_789n)} ${Timestamp.fromEpochMillis(1_797_961_506_123)}`);
  lines.push(failure(() => Timestamp.fromEpochNanos(10n ** 40n)), failure(() => Timestamp.fromEpochSeconds(8_640_000_000_001)));
  lines.push(`${t.add(Duration.nanos(1))} ${t.sub(Duration.parse("1.5s"))} ${t.until(Timestamp.fromEpochSeconds(1))}`);
  const far = Timestamp.fromEpochSeconds(8_640_000_000_000);
  lines.push(failure(() => t.until(far)), `${t.compare(far)} ${far.compare(t)} ${t.compare(t)}`);
  const near = Timestamp.fromEpochNanos(900_000_000n);
  const end = Timestamp.fromEpochNanos(9_223_372_037_754_775_807n);
  lines.push(`${near.until(end)} ${end.until(near)} ${near.add(near.until(end)).compare(end)} ${end.sub(near.until(end)).compare(near)}`);
  lines.push(failure(() => near.until(end.add(Duration.nanos(1)))), failure(() => end.add(Duration.nanos(1)).until(near)));
  lines.push(`${t.compare(t.add(Duration.nanos(-1)))} ${JSON.stringify({ t })}`);
  const date = new Date(1_797_961_506_123);
  lines.push(`${Timestamp.fromDate(date)} ${Timestamp.fromDate(date).toDate().toISOString()}`);
  lines.push(failure(() => Timestamp.fromDate(new Date(NaN))));
  lines.push(`${Timestamp.now()} ${clock.now()} ${PlainDate.today()} ${ZonedDateTime.now("Asia/Tokyo")} ${PlainDate.today("Asia/Tokyo")}`);
  const start = Instant.now();
  const later = start.add(Duration.millis(5));
  lines.push(`${later.since(start)} ${start.since(later)} ${start.sub(Duration.seconds(1)).since(start)} ${start.elapsed()}`);
  lines.push(`${start.compare(later)} ${later.compare(start)} ${start.compare(clock.monotonic())}`);
  const most: i64 = 9223372036854775807;
  const longest = Duration.nanos(most);
  lines.push(failure(() => start.add(longest).since(start)));
  lines.push(failure(() => start.sub(longest).since(start.add(Duration.seconds(5)))));
  return lines.join("\n");
}
