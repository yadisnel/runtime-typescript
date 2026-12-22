import { Date } from "./rt:lang/date.ts";

export function run(): string {
  const lines: string[] = [];
  const show = (name: string, ...values: (number | string)[]): void => {
    lines.push(`${name} ${values.join(" | ")}`);
  };
  const LIMIT = 8.64e15;
  const samples = [
    0, -1, 1, 951782400000, 951868799999, -62198755200000, -62167219200000, -62167219200001, 253402300800000,
    1797961506123, 1e12 + 0.9, -1.5, LIMIT, -LIMIT, LIMIT + 1, -LIMIT - 1, Infinity, NaN,
  ];
  for (const sample of samples) {
    const date = new Date(sample);
    show(`${sample}`, date.getTime(), date.valueOf(), date.toString(), date.toUTCString());
    show("fields", date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate(), date.getUTCDay());
    show("time", date.getUTCHours(), date.getUTCMinutes(), date.getUTCSeconds(), date.getUTCMilliseconds());
    show("local", date.getFullYear(), date.getMonth(), date.getDate(), date.getDay(), date.getTimezoneOffset());
    show("local time", date.getHours(), date.getMinutes(), date.getSeconds(), date.getMilliseconds());
    show("texts", date.toDateString(), date.toTimeString());
    if (Number.isNaN(date.getTime())) {
      try {
        show("iso", date.toISOString());
      } catch (error) {
        show("iso", error instanceof RangeError ? error.name : "another error");
      }
    } else {
      show("iso", date.toISOString(), date.toJSON());
      show("round trip", Date.parse(date.toISOString()) - date.getTime());
    }
  }
  show("zero", 1 / new Date(-0).getTime(), 1 / new Date(-0.5).getTime());
  show("UTC", Date.UTC(2026), Date.UTC(2026, 11), Date.UTC(2026, 11, 22, 18, 45, 6, 123), Date.UTC(99, 0), Date.UTC(100, 0));
  show("UTC", Date.UTC(2026, 14, -3, 25, -61, 3600, -1), Date.UTC(1970, -13.9, 1.9), Date.UTC(275760, 8, 13), Date.UTC(275760, 8, 13, 0, 0, 0, 1));
  show("UTC", Date.UTC(-271821, 3, 20), Date.UTC(-271821, 3, 19, 24), Date.UTC(1970, 0, 1, NaN), Date.UTC(1970, Infinity), Date.UTC(1e300, 0));
  show("missing", new Date(2026, 1, undefined).getTime(), Date.UTC(2026, undefined), Date.UTC(2026, 1));
  show("fields", new Date(2026, 1).getTime(), new Date(26, 1, 3, 4, 5, 6, 7).getTime(), new Date(0, 0).getTime(), new Date(-1, 0).getTime());
  show("copy", new Date(new Date(1234)).getTime(), new Date("2026-12-22T18:45:06.123Z").getTime(), new Date("no").getTime());
  const date = new Date(1797961506123);
  show("set", date.setUTCMilliseconds(1500), date.setUTCSeconds(70, 5), date.setUTCMinutes(-1), date.setUTCMinutes(5, 6, 7));
  show("set", date.setUTCHours(30), date.setUTCHours(1, 2, 3, 4), date.setUTCDate(0), date.setUTCDate(45.9), date.setUTCMonth(12));
  show("set", date.setUTCMonth(1, 31), date.setUTCFullYear(2024), date.setUTCFullYear(2024, 1, 29), date.setUTCFullYear(2023), date.setUTCFullYear(-5, 0));
  show("set local", date.setMilliseconds(1), date.setSeconds(2), date.setMinutes(3), date.setHours(4), date.setDate(5), date.setMonth(6), date.setFullYear(7));
  show("set local", date.setHours(23, undefined), date.getTime(), date.setDate(1), date.setHours(1), date.setMonth(3), date.setFullYear(2020), date.setTime(LIMIT));
  show("set", date.setUTCMilliseconds(1), date.setTime(5.9), date.setTime(-0.1), date.setTime(NaN), date.setUTCFullYear(1970, 5));
  const now = Date.now();
  show("now", `${Number.isInteger(now)}`, `${now > 1.7e12}`, `${new Date().getTime() >= now}`);
  return lines.join("\n");
}
