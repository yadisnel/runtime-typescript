// Writes what the reference engine gives for the time zones and the texts of `Date`, one case per line:
//   zone <tab> name <tab> instant <tab> offset in ms <tab> name of the zone at that instant
//   utc <tab> name <tab> local time as if it were UTC <tab> instant
//   parse <tab> name <tab> text as JSON <tab> instant, or NaN
// Run with the pinned Node.js, in the folder of the crate: node tests/date/cases.mjs > tests/date/node.tsv
import { readFileSync } from "node:fs";

const source = readFileSync("../rt-tz/src/tzdata.rs", "utf8");
const names = [...source.slice(source.indexOf("NAMES")).matchAll(/\("([^"]+)", \d+\)/g)].map((match) => match[1]);
const lines = [];
const inZone = (name, run) => {
  process.env.TZ = name;
  run();
};
const localOf = (date) => {
  const fields = [date.getMonth(), date.getDate(), date.getHours(), date.getMinutes(), date.getSeconds(), date.getMilliseconds()];
  const utc = new Date(0);
  utc.setUTCFullYear(date.getFullYear(), fields[0], fields[1]);
  return utc.setUTCHours(...fields.slice(2));
};
const row = (name, instant) => {
  const date = new Date(instant);
  const shown = /\((.*)\)$/.exec(date.toString())[1];
  lines.push(["zone", name, instant, localOf(date) - instant, shown].join("\t"));
};
for (const name of names) {
  inZone(name, () => {
    row(name, Date.UTC(2024, 0, 15));
    row(name, Date.UTC(2024, 6, 15));
  });
}
const some = ["Europe/Madrid", "Europe/Dublin", "America/New_York", "America/St_Johns", "America/Sao_Paulo",
  "Australia/Lord_Howe", "Asia/Kolkata", "Asia/Tehran", "Pacific/Apia", "Africa/Cairo", "UTC"];
const HOUR = 3_600_000;
for (const name of some) {
  inZone(name, () => {
    for (const instant of [-1, 0, 999, -8.6e15, 8.6e15, -6e13, -2.3e12, -1e12, 4.1e12, 1e14]) row(name, instant);
    // The changes of the clock of 2024 and those of 1985, half an hour to each side and at each half hour of a day.
    for (const year of [1985, 2011, 2024]) {
      for (let instant = Date.UTC(year, 0, 1); instant < Date.UTC(year + 1, 0, 1); instant += HOUR) {
        const change = new Date(instant).getTimezoneOffset() !== new Date(instant + HOUR).getTimezoneOffset();
        if (!change) continue;
        row(name, instant + HOUR - 1);
        row(name, instant + HOUR);
        const around = localOf(new Date(instant));
        for (let local = around - 2 * HOUR; local <= around + 4 * HOUR; local += HOUR / 4) {
          const utc = new Date(local + 1);
          const fields = [utc.getUTCHours(), utc.getUTCMinutes(), utc.getUTCSeconds(), utc.getUTCMilliseconds()];
          const made = new Date(utc.getUTCFullYear(), utc.getUTCMonth(), utc.getUTCDate(), ...fields);
          lines.push(["utc", name, local + 1, made.getTime()].join("\t"));
        }
      }
    }
  });
}
const texts = [
  "1970", "1970-01", "1970-01-01", "2026-12-22", "2024-02-29", "2000-02-29", "+002026-12-22", "-000001-01-01",
  "+275760-09-13T00:00:00.000Z", "+275760-09-13T00:00:00.001Z", "-271821-04-20T00:00:00.000Z", "-271821-04-19T23:59:59.999Z",
  "1970T00:00", "1970-01T00:00Z", "1970-01-01T00:00", "1970-01-01T00:00:00", "1970-01-01T00:00:00.5",
  "1970-01-01T00:00:00.123456Z", "1970-01-01T24:00Z", "1970-01-01T24:00:00.000", "1970-01-01T00:00+05:30",
  "1970-01-01T00:00:00-08:00", "2024-03-10T02:30", "2024-11-03T01:30", "0000-01-01T00:00:00Z", "0099-06-01",
  "Thu, 01 Jan 1970 00:00:00 GMT", "Sat, 13 Sep 275760 00:00:00 GMT",
  "Thu Jan 01 1970 00:00:00 GMT+0000 (Coordinated Universal Time)", "Tue Dec 22 2026 18:45:06 GMT-0500 (Eastern Standard Time)",
  "Tue Dec 22 2026 18:45:06 GMT+0530",
];
inZone("America/New_York", () => {
  for (const text of texts) lines.push(["parse", "America/New_York", JSON.stringify(text), Date.parse(text)].join("\t"));
});
process.stdout.write(`${lines.join("\n")}\n`);
