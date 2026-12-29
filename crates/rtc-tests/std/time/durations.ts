import { Duration } from "rt:time";

// The grammar table of durations and their arithmetic (028 FR-006).

function failure(run: () => Duration): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}: ${error.message}` : "";
  }
}

export function run(): string {
  const lines: string[] = [];
  const texts = ["90s", "1h30m", "250ms", "1.5h", "36h", "1.5s", "1500us", "999ns", "0s", "-10m", "PT1H30M", "P1DT12H", "PT0.25S"];
  for (const text of texts) {
    const d = Duration.parse(text);
    lines.push(`${text} ${d.toString()} ${d.toISO()} ${d.totalNanos}`);
  }
  for (const text of ["", "10", "1x", "P1Y"]) {
    lines.push(failure(() => Duration.parse(text)));
  }
  lines.push(failure(() => Duration.parse("200000d")));
  const units = [Duration.nanos(1), Duration.micros(1), Duration.millis(1), Duration.seconds(1), Duration.minutes(1)];
  units.push(Duration.hours(1), Duration.days(1), Duration.seconds(1.5), Duration.seconds(-0.0000000015), Duration.nanos(2.5));
  lines.push(units.map((d) => d.toString()).join(" "));
  const big: i64 = 9007199254740993;
  lines.push(`${Duration.nanos(big).totalNanos} ${Duration.micros(9007199254740).totalNanos}`);
  const limits = [() => Duration.days(200000), () => Duration.seconds(NaN), () => Duration.seconds(1).div(0)];
  lines.push(...limits.map((f) => failure(f)));
  const a = Duration.parse("1h30m");
  const b = Duration.parse("45m");
  const made = [a.add(b), a.sub(b), b.sub(a), a.mul(2), a.mul(0.5), a.div(4), b.sub(a).abs(), a.abs()];
  lines.push(made.map((d) => d.toString()).join(" "));
  lines.push(`${a.totalMillis()} ${a.totalSeconds()} ${a.compare(b)} ${b.compare(a)} ${a.compare(a)}`);
  lines.push(`${Duration.ZERO.isZero()} ${a.isZero()} ${a.isNegative()} ${b.sub(a).isNegative()}`);
  const most: i64 = 9223372036854775807;
  const longest = Duration.nanos(most);
  lines.push(failure(() => longest.add(Duration.nanos(1))), failure(() => longest.mul(-1)));
  lines.push(failure(() => longest.mul(-1).sub(Duration.nanos(1))), JSON.stringify({ a }));
  return lines.join("\n");
}
