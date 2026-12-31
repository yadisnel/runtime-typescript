// The types of `rt:time` in JSON: each one is written as its ISO text and is read from it.
// @filename: main.ts
import { json } from "rt:json";
import { Duration, PlainDate, PlainDateTime, PlainTime, Timestamp, ZonedDateTime } from "rt:time";
import { ValidationError } from "rt:validate";
import { late } from "./late.ts";

interface Everything {
  at: Timestamp;
  day: PlainDate;
  time: PlainTime;
  local: PlainDateTime;
  there: ZonedDateTime;
  lasts: Duration;
}

interface Dated {
  at: Date;
  end: Date | null;
}

interface Loose {
  at?: Timestamp;
  end: Timestamp | null;
  when: PlainDate | i32 | "never";
  days: PlainDate[];
  either: PlainDate | PlainTime;
}

function problems(run: () => void): string {
  try {
    run();
    return "no problem";
  } catch (error) {
    return error instanceof ValidationError
      ? error.issues.map((issue) => `${issue.path} ${issue.code}: ${issue.message}`).join("\n")
      : String(error);
  }
}

function round(value: Everything): string {
  const text = json.stringify(value);
  const read = json.parse<Everything>(text);
  const again = json.stringify(read);
  // They are objects of their classes, with their methods.
  const next = read.day.add({ days: 1 }).toString();
  const hours = read.lasts.totalSeconds() / 3600;
  return `${text}\n${again === text} ${read.at.compare(value.at)} ${next} ${hours} ${read.there.zone.id}`;
}

export function run(): string {
  const value: Everything = {
    at: Timestamp.parse("2026-12-30T10:20:30.123456789Z"),
    day: new PlainDate(2024, 2, 29),
    time: new PlainTime(23, 59, 59),
    local: PlainDateTime.parse("1969-12-31T00:00:00.5"),
    there: ZonedDateTime.parse("2026-10-25T02:30:00+01:00[Europe/Madrid]"),
    lasts: Duration.minutes(90),
  };
  const lines = [round(value)];
  const loose = json.parse<Loose>(
    `{"end":null,"when":"never","days":["2026-01-31","0001-01-01"],"either":"10:20:30"}`,
  );
  lines.push(json.stringify(loose), String(loose.either instanceof PlainTime));
  const others = json.parse<Loose>(
    `{"at":"2026-01-01T00:00:00+02:00","end":"2026-01-01T00:00:00Z","when":7,"days":[],"either":"2026-01-31"}`,
  );
  lines.push(json.stringify(others), String(others.either instanceof PlainDate));
  lines.push(problems(() => json.parse<Everything>(
    `{"at":"2026-02-30T00:00:00Z","day":"tomorrow","time":10,"local":null,"there":"2026-01-01T00:00:00Z[Mars/Base]","lasts":{}}`,
  )));
  lines.push(problems(() => json.parse<Loose>(
    `{"at":"","end":"x","when":"2026-13-01","days":["2026-01-31",""],"either":"now"}`,
  )));
  const dated = json.parse<Dated>(`{"at":"2026-12-30T10:20:30.123Z","end":null}`);
  lines.push(json.stringify(dated), String(dated.at instanceof Date));
  for (const text of [
    "2026-01-01T00:00:00+02:00",
    "2026-01-01T00:00:00Z",
    "+012026-01-01T00:00:00.000Z",
    "2026-01-01T00:00:00",
    "2026-01-01",
    "2026-02-30T00:00:00Z",
    "Thu, 01 Jan 2026 00:00:00 GMT",
    "",
  ]) {
    lines.push(problems(() => {
      lines.push(json.parse<Dated>(json.stringify({ at: text, end: null })).at.toISOString());
    }));
  }
  lines.push(late(`{"born":"1990-05-17"}`));
  return lines.join("\n");
}
// @filename: late.ts
import { json } from "rt:json";
// The class is here in a type alone.
import type { PlainDate } from "rt:time";

export function late(text: string): string {
  return `${json.parse<{ born: PlainDate }>(text).born.year}`;
}
