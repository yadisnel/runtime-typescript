// The fields of a date past their range, and the texts that `Date` reads and gives.

const TEXTS = ["2024-02-29", "2024-02-29T23:59:59.999Z", "2024-12-31T23:00:00-01:30", "+012345-01-01T00:00:00Z", "not a date"];

function shown(date: Date): string {
  return Number.isNaN(date.getTime()) ? "invalid" : date.toISOString();
}

export function run(): string {
  const lines = TEXTS.map((text) => `${text}: ${shown(new Date(text))}`);
  const months = Array.from({ length: 5 }, (_, at) => shown(new Date(Date.UTC(2024, at * 7 - 9, 31, 25, -1, 61, 1500))));
  lines.push(...months, shown(new Date(Date.UTC(99, 0))), shown(new Date(8.64e15)), shown(new Date(8.64e15 + 1)));
  const date = new Date(Date.UTC(2024, 0, 31, 10, 20, 30, 40));
  date.setUTCMonth(1);
  lines.push(shown(date));
  date.setUTCDate(0);
  date.setUTCHours(-1, 70);
  lines.push(shown(date), `${date.getUTCDay()} ${date.getUTCFullYear()} ${date.getTimezoneOffset()} ${date.valueOf()}`);
  date.setUTCFullYear(NaN);
  lines.push(`${shown(date)} ${JSON.stringify({ date })} ${JSON.stringify(new Date(0))}`);
  try {
    date.toISOString();
  } catch (error) {
    lines.push(error instanceof RangeError ? error.name : "another error");
  }
  lines.push(`${new Date(2024, 0, 1) < new Date(2024, 0, 2)} ${+new Date(5) - +new Date(2)}`);
  return lines.join("\n");
}

console.log(run());
