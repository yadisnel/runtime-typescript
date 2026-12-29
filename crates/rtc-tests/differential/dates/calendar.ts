// The parts of a `Date` in UTC, the dates past the end of a month, the texts and the limits.

const TIMES = [0, -1, 951782400000, 1709164799999, 4102444800000, -62198755200000, 8.64e15, 253402300800000];
const READ = [
  "2026-12-29",
  "2026-12-29T10:20:30Z",
  "2026-12-29T10:20:30.123+02:30",
  "2026-12-29T24:00:00Z",
  "2026-13-01",
  "+012026-01-01T00:00:00Z",
  "-000001-01-01T00:00:00Z",
  "2024-02-29",
  "Tue, 29 Dec 2026 10:20:30 GMT",
  "2026",
];

function parts(date: Date): string {
  const day = [date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate(), date.getUTCDay()];
  return [...day, date.getUTCHours(), date.getUTCMinutes(), date.getUTCSeconds(), date.getUTCMilliseconds()].join();
}

export function run(): string {
  const lines = TIMES.map((time) => `${parts(new Date(time))} ${new Date(time).toISOString()}`);
  lines.push(...READ.map((text) => `${text}: ${Date.parse(text)}`));
  lines.push(String(Date.UTC(2026, 0, 31, 25)), String(Date.UTC(99, 1)), String(Date.UTC(2026, 14, -1)));
  const date = new Date(Date.UTC(2024, 0, 31, 12));
  date.setUTCMonth(1);
  lines.push(date.toISOString());
  date.setUTCDate(0);
  lines.push(date.toISOString(), String(date.setUTCHours(-1, 90, 61, 1001)));
  date.setUTCFullYear(2023, 1, 29);
  lines.push(date.toISOString(), date.toUTCString(), JSON.stringify({ date }), String(new Date(8.64e15 + 1).getTime()));
  lines.push(String(new Date(2024, 1, 29) > new Date(2024, 1, 28)), `${+new Date(5) - +new Date(3)}`);
  return lines.join("\n");
}

console.log(run());
