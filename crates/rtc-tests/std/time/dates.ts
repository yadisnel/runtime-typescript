import { PlainDate, PlainTime } from "rt:time";

// The calendar (028 FR-002): the first lines are what Python's `datetime` gives, and the rest is of Temporal.

const CASES: readonly (readonly [string, i32, i32])[] = [
  ["1762-02-22", 94603, -333],
  ["2383-04-06", 56568, -236],
  ["1924-12-30", -65267, 350],
  ["2199-05-25", -44709, -164],
  ["1807-02-28", 2675, -267],
  ["1788-03-10", 58964, -216],
  ["1888-11-07", -92714, 233],
  ["1944-05-06", -81770, -406],
  ["2203-06-16", -17542, -335],
  ["1853-03-14", 32763, 464],
  ["1988-07-23", 60533, -124],
  ["2244-06-10", -65548, -191],
  ["1618-12-30", -25473, -68],
  ["1712-11-28", 36404, 492],
  ["2000-05-11", 90224, -347],
  ["2198-12-03", -56081, -187],
  ["2128-05-26", -81854, -534],
  ["2216-04-09", 27968, 165],
  ["1828-12-19", -1033, -73],
  ["2154-05-25", 32213, -242],
  ["1930-07-14", -54816, 32],
  ["1872-05-19", 96452, 496],
  ["2204-05-18", -91860, -146],
  ["1883-10-01", -83904, 60],
  ["2115-01-23", 76852, 216],
  ["1752-07-30", 30842, -295],
  ["2315-08-14", 36564, -179],
  ["2381-11-01", 17504, 564],
  ["2212-04-05", -58250, 254],
  ["1949-09-12", 22041, 2],
  ["2271-03-22", -39360, -117],
  ["1647-11-24", -96039, 291],
  ["2184-05-20", 80207, 531],
  ["1962-03-19", 15305, -319],
  ["2349-01-16", 32189, -593],
  ["2253-04-29", -4192, 136],
  ["1722-06-11", -42436, 226],
  ["1881-12-29", 45920, -390],
  ["1788-07-25", -68978, 6],
  ["2333-04-22", 59100, 315],
];

function failure(run: () => PlainDate): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof Error ? `${error.code ?? ""}: ${error.message}` : "";
  }
}

function period(from: string, to: string, unit?: "days" | "weeks" | "months" | "years"): string {
  const p = PlainDate.parse(from).until(PlainDate.parse(to), unit);
  return `${p.years} ${p.months} ${p.weeks} ${p.days}`;
}

export function run(): string {
  const lines: string[] = [];
  for (const [text, days, months] of CASES) {
    const d = PlainDate.parse(text);
    const later = d.add({ days });
    const fields = `${d.dayOfWeek} ${d.dayOfYear} ${d.weekOfYear} ${d.daysInMonth} ${d.inLeapYear}`;
    lines.push(`${later} ${d.add({ months })} ${fields} ${d.until(later).days}`);
  }
  const d = new PlainDate(2024, 1, 31);
  lines.push(d.add({ months: 1 }).toString(), d.add({ years: 1, months: 1, weeks: 1, days: 1 }).toString());
  lines.push(d.subtract({ months: 2 }).toString(), d.subtract({ weeks: 5 }).toString());
  lines.push(failure(() => d.add({ months: 1 }, "reject")), failure(() => new PlainDate(2023, 2, 29)));
  lines.push(failure(() => new PlainDate(2023, 13, 1)), failure(() => new PlainDate(300000, 1, 1)));
  lines.push(failure(() => new PlainDate(275760, 9, 13).add({ days: 1 })));
  lines.push(failure(() => new PlainDate(-271821, 4, 19)), failure(() => new PlainDate(-271821, 4, 18)));
  lines.push(failure(() => PlainDate.parse("2024-1-31")), failure(() => PlainDate.parse("-000000-01-01")));
  lines.push(failure(() => PlainDate.parse("+012024-01-31")), failure(() => PlainDate.parse("-000044-03-15")));
  lines.push(d.with({ month: 2 }).toString(), d.with({ year: 2020, day: 5 }).toString());
  lines.push(failure(() => d.with({ month: 13 })));
  lines.push(period("2024-01-31", "2024-03-01"), period("2024-01-31", "2024-03-01", "weeks"));
  lines.push(period("2024-01-31", "2024-03-01", "months"), period("2020-02-29", "2024-02-28", "years"));
  lines.push(period("2024-02-28", "2020-02-29", "years"), period("2024-03-01", "2024-01-31", "months"));
  lines.push(`${d.compare(new PlainDate(2024, 2, 1))} ${d.equals(PlainDate.parse("2024-01-31"))} ${d.equals(d.add({ days: 1 }))}`);
  lines.push(`${d.toPlainDateTime()} ${d.toPlainDateTime(new PlainTime(9, 5))}`, JSON.stringify([d]));
  lines.push(`${d.format("yyyy/MM/dd 'day' EEE, dd MMMM ''")} ${d.format("EEE dd MMMM", "es")}`);
  lines.push(failure(() => PlainDate.parse(d.format("HH"))), failure(() => PlainDate.parse(d.format("'a"))));
  lines.push(failure(() => PlainDate.parse(d.format("yyyy", "not a tag"))).slice(0, 10));
  return lines.join("\n");
}
