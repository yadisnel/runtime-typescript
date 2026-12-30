// The texts that `Date` reads and writes, and the times that it does not have.

const TEXTS = [
  "2024-02-29",
  "2024-02-29T12:30",
  "2024-02-29T12:30:15.5Z",
  "2024-02-29T12:30:15.123456+02:30",
  "2023-02-28",
  "2024-13-01",
  "2024",
  "2024-06",
  "+012024-01-01T00:00:00Z",
  "-000001-01-01T00:00:00Z",
  "-000000-01-01T00:00:00Z",
  "2024-01-01T24:00:00Z",
  "2024-01-01T24:00:01Z",
  "Thu, 29 Feb 2024 10:00:00 GMT",
  "nothing",
  "",
];

function shown(date: Date): string {
  return Number.isNaN(date.getTime()) ? "invalid" : date.toISOString();
}

export function run(): string {
  const lines = TEXTS.map((text) => `${text} = ${shown(new Date(text))}`);
  const date = new Date(Date.UTC(2024, 1, 29, 23, 59, 59, 999));
  lines.push(String(date), date.toUTCString(), date.toDateString(), date.toTimeString(), JSON.stringify({ date }));
  lines.push(shown(new Date(8.64e15)), shown(new Date(8.64e15 + 1)), shown(new Date(-8.64e15)), String(new Date(Number.NaN)));
  lines.push(`${Date.UTC(99, 0)} ${Date.UTC(2024, 12, 0)} ${Date.UTC(2024, 0, 1, 25)} ${new Date(2024, 0, 31).getMonth()}`);
  const moved = new Date(Date.UTC(2024, 0, 31));
  moved.setUTCMonth(1);
  lines.push(shown(moved), String(moved.setUTCDate(0)), shown(moved), String(moved.setUTCHours(-1, 90)), shown(moved));
  lines.push(`${new Date(1.9).getTime()} ${new Date(-1.9).getTime()} ${Object.is(new Date(-0.5).getTime(), 0)}`);
  try {
    lines.push(new Date("nothing").toISOString());
  } catch (error) {
    lines.push(error instanceof Error ? error.name : "another error");
  }
  return lines.join("\n");
}

console.log(run());
