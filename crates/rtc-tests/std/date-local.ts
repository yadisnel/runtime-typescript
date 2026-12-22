// @tz: Europe/Madrid
import { Date } from "./rt:lang/date.ts";

export function run(): string {
  const lines: string[] = [];
  const show = (name: string, date: Date): void => {
    const day = `${date.getFullYear()} ${date.getMonth()} ${date.getDate()} ${date.getDay()}`;
    const time = `${date.getHours()} ${date.getMinutes()} ${date.getSeconds()} ${date.getMilliseconds()}`;
    lines.push(`${name}: ${date.getTime()} ${day} ${time} ${date.getTimezoneOffset()} ${date.toString()}`);
  };
  show("winter", new Date(2026, 0, 15, 12, 30, 15, 250));
  show("summer", new Date(2026, 6, 15, 12, 30, 15, 250));
  // The clocks go from 02:00 to 03:00 on 29 March, and from 03:00 back to 02:00 on 25 October.
  for (const minutes of [119, 120, 150, 179, 180]) {
    show(`gap ${minutes}`, new Date(2026, 2, 29, 0, minutes));
    show(`twice ${minutes}`, new Date(2026, 9, 25, 0, minutes));
  }
  for (const time of [1774745999999, 1774746000000, 1792889999999, 1792890000000]) {
    show("change", new Date(time));
  }
  const date = new Date(2026, 2, 28, 2, 30);
  date.setDate(29);
  show("into the gap", date);
  date.setHours(2);
  show("again", date);
  date.setMonth(9, 25);
  show("into the repeated hour", date);
  date.setHours(2, 30, 0, 0);
  show("first of the two", date);
  date.setMinutes(90);
  show("after them", date);
  date.setSeconds(-1, 5);
  show("seconds", date);
  date.setFullYear(2019, 6, 17);
  show("another year", date);
  date.setTime(NaN);
  date.setFullYear(2000);
  show("from nothing", date);
  show("without a time", new Date("2026-07-15"));
  show("without an offset", new Date("2026-07-15T00:00"));
  show("its own text", new Date(new Date(2026, 6, 15, 1, 2, 3).toString()));
  lines.push(new Date(2026, 6, 15).toDateString(), new Date(2026, 6, 15).toTimeString(), new Date(2026, 6, 15).toISOString());
  return lines.join("\n");
}
