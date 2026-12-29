// @dated
// The clock of `rt:time`, a time zone and a locale: the build has the data of all of them.
import { Timestamp, ZonedDateTime } from "rt:time";

const built = comptime(() => Timestamp.now().toString());
const there = comptime(() => ZonedDateTime.now("America/New_York").toString());
const price = comptime(() => new Intl.NumberFormat("de").format(1234567.5));

export function run(): string {
  return `${built} ${there} ${price}`;
}
