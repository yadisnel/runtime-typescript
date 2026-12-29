import { Duration, PlainDate, PlainDateTime, PlainTime } from "rt:time";

// Times of day, and dates with one (028 FR-002).

function failure(run: () => PlainTime | PlainDateTime): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof Error ? `${error.code ?? ""}: ${error.message}` : "";
  }
}

export function run(): string {
  const lines: string[] = [];
  const texts = ["10:30", "23:59:60", "00:00:00.5", "12:34:56,123456789", "24:00", "1:00", "10:60", "10:00:", "10:00:00.1234567890", "10:00:00."];
  lines.push(...texts.map((text) => failure(() => PlainTime.parse(text))));
  const t = new PlainTime(23, 30, 15, 500_000_000);
  lines.push(`${t.hour} ${t.minute} ${t.second} ${t.nanosecond} ${new PlainTime()}`);
  lines.push(`${t.add(Duration.parse("45m"))} ${t.add(Duration.parse("-23h30m15.6s"))} ${t.add(Duration.days(3))}`);
  lines.push(`${t.compare(new PlainTime(23))} ${t.compare(new PlainTime(23, 30, 15, 500_000_001))} ${t.compare(t)}`);
  lines.push(t.format("HH:mm:ss.SSS"), failure(() => new PlainTime(24)), failure(() => new PlainTime(1, 60)));
  lines.push(failure(() => new PlainTime(1, 1, 60)), failure(() => new PlainTime(1, 1, 1, -1)));
  lines.push(failure(() => PlainTime.parse(t.format("yyyy"))));
  const all = ["2024-02-28T23:59:59", "2024-02-28 10:00", "2024-02-28", "2024-02-28T", "2024-02-28T10:00Z", "2024-02-30T10:00"];
  lines.push(...all.map((text) => failure(() => PlainDateTime.parse(text))));
  const at = new PlainDateTime(new PlainDate(2024, 1, 31), t);
  lines.push(`${at.date} ${at.time} ${at.add({ months: 1, seconds: 1800 })} ${at.add({ hours: -48, minutes: 30 })}`);
  lines.push(`${at.compare(at.add({ seconds: 1 }))} ${at.compare(at.add({ days: -1 }))} ${at.compare(at)}`);
  lines.push(at.format("EEE dd/MM/yyyy HH:mm"), JSON.stringify({ at, t }), failure(() => PlainTime.parse(at.format("XXX"))));
  return lines.join("\n");
}
