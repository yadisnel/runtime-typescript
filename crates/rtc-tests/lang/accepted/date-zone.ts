// milestone: M1
// Without `TZ` the zone is UTC in rt; the runs of this suite set `TZ` to UTC for the reference engine.
const summer = new Date(2026, 6, 1, 12, 30);
console.log(summer.toISOString(), summer.getTimezoneOffset(), summer.getHours());
console.log(summer.toString());
console.log(new Date("2026-07-01").getTime() === Date.UTC(2026, 6, 1));
console.log(new Date("2026-07-01T00:00").getTime() === Date.UTC(2026, 6, 1));
console.log(new Date(NaN).getTime(), Number.isNaN(Date.parse("not a date")), Date.parse("2026-13-01"));
const before = Date.now();
console.log(Number.isInteger(before), Date.now() >= before);
