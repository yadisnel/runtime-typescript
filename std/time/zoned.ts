// `ZonedDateTime`: an instant with the clocks of a place, by the rules of Temporal.

import { readAsText } from "../json/classes.ts";
import {
  checkedDays,
  daysOf,
  floorDiv,
  floorMod,
  offsetMinutes,
  offsetText,
  SECONDS_PER_DAY,
  small,
} from "./calendar.ts";
import { clock } from "./clock.ts";
import { notA, outOfRange } from "./errors.ts";
import { formatted } from "./format.ts";
import { formatHttpDate } from "./http.ts";
import {
  dateOf,
  epochDays,
  monthsIn,
  movedDate,
  PlainDateTime,
  secondOf,
  secondsIn,
  timeAt,
} from "./plain.ts";
import { type OffsetParts, Reader } from "./read.ts";
import { nanosOf, type Timestamp, timestampOf } from "./timestamp.ts";
import {
  dayStart,
  type Disambiguation,
  instantIn,
  offsetIn,
  TimeZone,
  usualInstantIn,
  zoneOf,
} from "./zone.ts";

let made: (zone: TimeZone, timestamp: Timestamp, offset: i64) => ZonedDateTime;

/** An instant with the clocks of a zone. */
export function zonedAt(zone: TimeZone, timestamp: Timestamp): ZonedDateTime {
  return made(zone, timestamp, offsetIn(zone, timestamp.epochSeconds));
}

/** The second that a date and a time would be in UTC. */
function localSecond(dateTime: PlainDateTime): i64 {
  return epochDays(dateTime.date) * SECONDS_PER_DAY + secondOf(dateTime.time);
}

/** The instant at which the clocks of a zone show a date and a time. */
export function zonedFrom(
  zone: TimeZone,
  dateTime: PlainDateTime,
  disambiguation: Disambiguation,
): ZonedDateTime {
  const second = instantIn(zone, localSecond(dateTime), disambiguation, () => dateTime.toString());
  return zonedAt(zone, timestampOf(second, dateTime.time.nanosecond));
}

/** The instant of a local time with the offset of a text, which has to be one of the zone at that time. */
function withOffset(zone: TimeZone, dateTime: PlainDateTime, offset: OffsetParts): ZonedDateTime {
  const local = localSecond(dateTime);
  if (offset.isZulu) {
    return zonedAt(zone, timestampOf(local, dateTime.time.nanosecond));
  }
  for (const disambiguation of ["earlier", "later"] as const) {
    const second = instantIn(zone, local, disambiguation, () => dateTime.toString());
    const own = offsetIn(zone, second);
    const isOwn =
      own === offset.seconds || (!offset.isExact && offsetMinutes(own) * 60 === offset.seconds);
    if (isOwn && second + own === local) {
      return zonedAt(zone, timestampOf(second, dateTime.time.nanosecond));
    }
  }
  const text = offsetText(offset.seconds, false);
  throw outOfRange(`The clocks of ${zone.id} are not at ${text} at ${dateTime.toString()}`);
}

/** The name of the zone in brackets that comes next, after which only annotations may come. */
function zoneIn(reader: Reader): string | null {
  const id = reader.eat("[") ? reader.until("]") : null;
  while (reader.eat("[")) {
    const annotation = reader.until("]");
    // Only the ISO 8601 calendar exists here; a mark says that the reader has to know the annotation.
    if (annotation === null || (annotation.startsWith("!") && annotation !== "!u-ca=iso8601")) {
      return null;
    }
  }
  return reader.isAtEnd() ? id : null;
}

/**
 * A moment as the clocks of a time zone show it.
 * @example
 * ```ts
 * const call = Timestamp.parse("2026-07-01T10:00:00Z").toZoned("Europe/Madrid");
 * console.log(call.dateTime.toString()); // 2026-07-01T12:00:00
 * ```
 */
export class ZonedDateTime {
  readonly zone: TimeZone;
  readonly timestamp: Timestamp;
  readonly offsetSeconds: i32;

  static {
    made = (zone, timestamp, offset) => new ZonedDateTime(zone, timestamp, offset);
  }

  private constructor(zone: TimeZone, timestamp: Timestamp, offset: i64) {
    this.zone = zone;
    this.timestamp = timestamp;
    this.offsetSeconds = small(offset);
  }

  static now(zone: TimeZone | string): ZonedDateTime {
    return zonedAt(zoneOf(zone), clock.now());
  }

  static parse(s: string): ZonedDateTime {
    const reader = new Reader(s);
    const date = reader.date();
    const time = date !== null && reader.hasTimeMark() ? reader.time() : null;
    const offset = reader.offset();
    const id = zoneIn(reader);
    if (date === null || time === null || id === null) {
      throw notA("a date and a time with a zone as in RFC 9557", s);
    }
    const zone = TimeZone.of(id.startsWith("!") ? id.slice(1) : id);
    const day = dateOf(daysOf(date.year, date.month, date.day));
    const dateTime = new PlainDateTime(day, timeAt(time.second, time.nanos));
    return offset === null
      ? zonedFrom(zone, dateTime, "compatible")
      : withOffset(zone, dateTime, offset);
  }

  get dateTime(): PlainDateTime {
    const local = this.timestamp.epochSeconds + this.offsetSeconds;
    const date = dateOf(floorDiv(local, SECONDS_PER_DAY));
    return new PlainDateTime(
      date,
      timeAt(floorMod(local, SECONDS_PER_DAY), nanosOf(this.timestamp)),
    );
  }

  add(
    p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 },
  ): ZonedDateTime {
    const months = monthsIn(p);
    const days: i64 = p.days ?? 0;
    const exact = secondsIn(p);
    if (months === 0 && days === 0) {
      return this.#later(exact);
    }
    // The time of the day stays, so only its day is worked out.
    const local = this.timestamp.epochSeconds + this.offsetSeconds;
    const day = floorDiv(local, SECONDS_PER_DAY);
    const other = months === 0
      ? checkedDays(day + days)
      : epochDays(movedDate(dateOf(day), months, days, "constrain"));
    const second = usualInstantIn(this.zone, local + (other - day) * SECONDS_PER_DAY);
    const moved = zonedAt(this.zone, timestampOf(second, nanosOf(this.timestamp)));
    return exact === 0 ? moved : moved.#later(exact);
  }

  /** The same place some seconds later. */
  #later(seconds: i64): ZonedDateTime {
    const second = this.timestamp.epochSeconds + seconds;
    return zonedAt(this.zone, timestampOf(second, nanosOf(this.timestamp)));
  }

  withZone(zone: TimeZone | string): ZonedDateTime {
    return zonedAt(zoneOf(zone), this.timestamp);
  }

  startOfDay(): ZonedDateTime {
    const day = floorDiv(this.timestamp.epochSeconds + this.offsetSeconds, SECONDS_PER_DAY);
    return zonedAt(this.zone, timestampOf(dayStart(this.zone, day * SECONDS_PER_DAY), 0));
  }

  compare(o: ZonedDateTime): -1 | 0 | 1 {
    return this.timestamp.compare(o.timestamp);
  }

  toString(): string {
    return `${this.dateTime.toString()}${offsetText(this.offsetSeconds, false)}[${this.zone.id}]`;
  }

  toJSON(): string {
    return this.toString();
  }

  format(pattern: string, locale?: string): string {
    const { date, time } = this.dateTime;
    return formatted(
      pattern,
      { date, time, offset: this.offsetSeconds, zone: this.zone.id },
      locale,
    );
  }

  toHttpDate(): string {
    return formatHttpDate(this.timestamp);
  }
}

readAsText("ZonedDateTime", (text) => ZonedDateTime.parse(text));
