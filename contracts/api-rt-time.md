# Contract: `rt:time`

Exports of `rt:time`. Format pattern letters: `yyyy` year, `MM` month, `MMMM` month name, `dd` day, `EEE` weekday name, `HH` hour, `mm` minute, `ss` second, `SSS` milliseconds, `XXX` offset, `VV` zone id.
A text between single quotes is copied, and two quotes together are one. Another letter, or one for a part that the value
does not have, throws `SyntaxError` `ERR_FORMAT`. The names are those of the CLDR locale, English without one.

A text that is not in the format asked throws `SyntaxError` `ERR_TIME_PARSE`. A date that the calendar does not have, or
a result out of the range, throws `RangeError` `ERR_TIME_RANGE`: a `Duration` and an `Instant` have 64 bits of nanoseconds,
a `Timestamp` goes 100,000,000 days away from the epoch, and a `PlainDate` from -271821-04-19 to +275760-09-13. `add`,
`sub` and `subtract` give a new value.

### `Duration`

```ts
private constructor();
```

A length of time in whole nanoseconds, up to 292 years.

### `Duration.nanos`

```ts
static nanos(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.micros`

```ts
static micros(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.millis`

```ts
static millis(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.seconds`

```ts
static seconds(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.minutes`

```ts
static minutes(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.hours`

```ts
static hours(n: i64 | f64): Duration;
```

The part under a nanosecond is rounded.

### `Duration.days`

```ts
static days(n: i64 | f64): Duration;
```

Days of 24 hours. The part under a nanosecond is rounded.

### `Duration.parse`

```ts
static parse(s: string): Duration;
```

Accepts `90s`, `1h30m`, `250ms`, `1.5h` and ISO 8601 durations (`PT1H30M`); a literal argument is parsed at compile time.

### `Duration.ZERO`

```ts
static readonly ZERO: Duration;
```

No time.

### `Duration.prototype.totalNanos`

```ts
readonly totalNanos: i64;
```

The whole length, negative for a negative duration.

### `Duration.prototype.totalMillis`

```ts
totalMillis(): f64;
```

With its fraction.

### `Duration.prototype.totalSeconds`

```ts
totalSeconds(): f64;
```

With its fraction.

### `Duration.prototype.add`

```ts
add(o: Duration): Duration;
```

The sum.

### `Duration.prototype.sub`

```ts
sub(o: Duration): Duration;
```

The difference.

### `Duration.prototype.mul`

```ts
mul(k: f64): Duration;
```

`k` times as long, to the nearest nanosecond. A whole `k` gives the exact product.

### `Duration.prototype.div`

```ts
div(k: f64): Duration;
```

The nearest nanosecond. A division by 0 throws `ERR_TIME_RANGE`.

### `Duration.prototype.compare`

```ts
compare(o: Duration): -1 | 0 | 1;
```

-1 when it is shorter than `o`, 1 when it is longer.

### `Duration.prototype.isZero`

```ts
isZero(): boolean;
```

Whether it is `Duration.ZERO`.

### `Duration.prototype.isNegative`

```ts
isNegative(): boolean;
```

Whether it is under `Duration.ZERO`.

### `Duration.prototype.abs`

```ts
abs(): Duration;
```

The same length without a sign.

### `Duration.prototype.toString`

```ts
toString(): string;
```

Shortest of the `1h30m` form.

### `Duration.prototype.toISO`

```ts
toISO(): string;
```

`PT1H30M`, with hours as the greatest unit.

### `Duration.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toISO`.

### `Instant`

```ts
private constructor();
```

A point of the monotonic clock, to measure how long something takes.

### `Instant.now`

```ts
static now(): Instant;
```

Monotonic clock (`CLOCK_MONOTONIC`), nanoseconds; never goes back; mockable by `rt:test`.

### `Instant.prototype.elapsed`

```ts
elapsed(): Duration;
```

The time from this instant until now.

### `Instant.prototype.since`

```ts
since(earlier: Instant): Duration;
```

The time from `earlier` to this instant, negative when `earlier` comes after.

### `Instant.prototype.add`

```ts
add(d: Duration): Instant;
```

The instant `d` later.

### `Instant.prototype.sub`

```ts
sub(d: Duration): Instant;
```

The instant `d` earlier.

### `Instant.prototype.compare`

```ts
compare(o: Instant): -1 | 0 | 1;
```

-1 when it comes before `o`, 1 when it comes after.

### `Timestamp`

```ts
private constructor();
```

A point in real time, to the nanosecond.

### `Timestamp.now`

```ts
static now(): Timestamp;
```

Wall clock (`CLOCK_REALTIME`), nanosecond precision; mockable.

### `Timestamp.fromEpochMillis`

```ts
static fromEpochMillis(ms: i64): Timestamp;
```

The milliseconds since 1970-01-01T00:00:00Z.

### `Timestamp.fromEpochSeconds`

```ts
static fromEpochSeconds(s: i64): Timestamp;
```

The seconds since the epoch.

### `Timestamp.fromEpochNanos`

```ts
static fromEpochNanos(ns: bigint): Timestamp;
```

The nanoseconds since the epoch.

### `Timestamp.parse`

```ts
static parse(s: string): Timestamp;
```

RFC 3339 with offset or `Z`. The second 60 is read as 59, as everywhere in the module: no instant is a leap second.

### `Timestamp.fromDate`

```ts
static fromDate(d: Date): Timestamp;
```

The instant of a `Date`. An invalid one throws `ERR_TIME_RANGE`.

### `Timestamp.prototype.epochMillis`

```ts
readonly epochMillis: i64;
```

Rounded down.

### `Timestamp.prototype.epochSeconds`

```ts
readonly epochSeconds: i64;
```

Rounded down.

### `Timestamp.prototype.epochNanos`

```ts
readonly epochNanos: bigint;
```

The nanoseconds since the epoch.

### `Timestamp.prototype.add`

```ts
add(d: Duration): Timestamp;
```

The instant `d` later.

### `Timestamp.prototype.sub`

```ts
sub(d: Duration): Timestamp;
```

The instant `d` earlier.

### `Timestamp.prototype.until`

```ts
until(o: Timestamp): Duration;
```

The time from this instant to `o`.

### `Timestamp.prototype.compare`

```ts
compare(o: Timestamp): -1 | 0 | 1;
```

-1 when it comes before `o`, 1 when it comes after.

### `Timestamp.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string): ZonedDateTime;
```

The same instant with the clocks of a zone.

### `Timestamp.prototype.toString`

```ts
toString(): string;
```

RFC 3339 in UTC.

### `Timestamp.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toString`.

### `Timestamp.prototype.toDate`

```ts
toDate(): Date;
```

Without what is under a millisecond.

### `PlainDate`

```ts
constructor(year: i32, month: i32, day: i32);
```

A date of the ISO 8601 calendar without a place. One that the calendar does not have throws
`ERR_TIME_RANGE`.

### `PlainDate.parse`

```ts
static parse(s: string): PlainDate;
```

ISO 8601 `YYYY-MM-DD`.

### `PlainDate.today`

```ts
static today(zone?: TimeZone | string): PlainDate;
```

The date that the clocks of a zone show now. It is the zone of the system without one.

### `PlainDate.prototype.year`

```ts
readonly year: i32;
```

The year 0 is the one before the year 1.

### `PlainDate.prototype.month`

```ts
readonly month: i32;
```

1 to 12.

### `PlainDate.prototype.day`

```ts
readonly day: i32;
```

1 to 31.

### `PlainDate.prototype.dayOfWeek`

```ts
readonly dayOfWeek: i32;
```

ISO: Monday 1.

### `PlainDate.prototype.dayOfYear`

```ts
readonly dayOfYear: i32;
```

1 to 366.

### `PlainDate.prototype.weekOfYear`

```ts
readonly weekOfYear: i32;
```

ISO week.

### `PlainDate.prototype.daysInMonth`

```ts
readonly daysInMonth: i32;
```

28 to 31.

### `PlainDate.prototype.inLeapYear`

```ts
readonly inLeapYear: boolean;
```

Whether the year has 366 days.

### `PlainDate.prototype.add`

```ts
add(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }, overflow?: "constrain" | "reject"): PlainDate;
```

Temporal arithmetic.

### `PlainDate.prototype.subtract`

```ts
subtract(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }): PlainDate;
```

Like `add` with the signs changed. A day that the month does not have becomes its last one.

### `PlainDate.prototype.until`

```ts
until(o: PlainDate, unit?: "days" | "weeks" | "months" | "years"): DatePeriod;
```

The time from this date to `o`, with `unit` as the greatest one: `days` without it.

### `PlainDate.prototype.with`

```ts
with(p: { year?: i32; month?: i32; day?: i32 }): PlainDate;
```

The same date with other fields. A day that the month does not have becomes its last one.

### `PlainDate.prototype.compare`

```ts
compare(o: PlainDate): -1 | 0 | 1;
```

-1 when it comes before `o`, 1 when it comes after.

### `PlainDate.prototype.equals`

```ts
equals(o: PlainDate): boolean;
```

Whether it is the same day.

### `PlainDate.prototype.toPlainDateTime`

```ts
toPlainDateTime(t?: PlainTime): PlainDateTime;
```

Midnight without a time.

### `PlainDate.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string, t?: PlainTime): ZonedDateTime;
```

The first instant of the day in the zone without a time. With one it is resolved as `compatible`.

### `PlainDate.prototype.toString`

```ts
toString(): string;
```

`2026-12-23`, and `+012026-12-23` for a year without four digits.

### `PlainDate.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toString`.

### `PlainDate.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Patterns of the contract table.

### `DatePeriod`

```ts
interface DatePeriod { readonly years: i32; readonly months: i32; readonly weeks: i32; readonly days: i32 }
```

The time between two dates. Its parts have the same sign, and those over the unit asked are 0.

### `PlainTime`

```ts
constructor(hour?: i32, minute?: i32, second?: i32, nanosecond?: i32);
```

A time of day without a place, midnight without arguments. A field out of its range throws `ERR_TIME_RANGE`.

### `PlainTime.parse`

```ts
static parse(s: string): PlainTime;
```

`10:30`, `10:30:15` or `10:30:15.123456789`.

### `PlainTime.prototype.hour`

```ts
readonly hour: i32;
```

0 to 23.

### `PlainTime.prototype.minute`

```ts
readonly minute: i32;
```

0 to 59.

### `PlainTime.prototype.second`

```ts
readonly second: i32;
```

0 to 59.

### `PlainTime.prototype.nanosecond`

```ts
readonly nanosecond: i32;
```

0 to 999,999,999.

### `PlainTime.prototype.add`

```ts
add(d: Duration): PlainTime;
```

Wraps around midnight.

### `PlainTime.prototype.compare`

```ts
compare(o: PlainTime): -1 | 0 | 1;
```

-1 when it comes before `o`, 1 when it comes after.

### `PlainTime.prototype.toString`

```ts
toString(): string;
```

`10:30:00`, with the digits of the fraction that are not final zeros.

### `PlainTime.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toString`.

### `PlainTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

The letters of the time.

### `PlainDateTime`

```ts
constructor(date: PlainDate, time?: PlainTime);
```

A date and a time without a place, at midnight without a time.

### `PlainDateTime.parse`

```ts
static parse(s: string): PlainDateTime;
```

`2026-12-23T10:30:00`, or a date alone.

### `PlainDateTime.prototype.date`

```ts
readonly date: PlainDate;
```

The date.

### `PlainDateTime.prototype.time`

```ts
readonly time: PlainTime;
```

The time of day.

### `PlainDateTime.prototype.add`

```ts
add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): PlainDateTime;
```

The years and months first, then the rest, with days of 24 hours.

### `PlainDateTime.prototype.compare`

```ts
compare(o: PlainDateTime): -1 | 0 | 1;
```

-1 when it comes before `o`, 1 when it comes after.

### `PlainDateTime.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string, disambiguation?: "compatible" | "earlier" | "later" | "reject"): ZonedDateTime;
```

DST gaps and overlaps resolved as Temporal does.

### `PlainDateTime.prototype.toString`

```ts
toString(): string;
```

`2026-12-23T10:30:00`.

### `PlainDateTime.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toString`.

### `PlainDateTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

The letters of the date and those of the time.

### `ZonedDateTime`

```ts
private constructor();
```

An instant with the clocks of a zone.

### `ZonedDateTime.now`

```ts
static now(zone: TimeZone | string): ZonedDateTime;
```

This instant in a zone.

### `ZonedDateTime.parse`

```ts
static parse(s: string): ZonedDateTime;
```

RFC 9557 (`2026-12-11T10:00:00+01:00[Europe/Madrid]`).

### `ZonedDateTime.prototype.zone`

```ts
readonly zone: TimeZone;
```

The zone whose clocks it shows.

### `ZonedDateTime.prototype.offsetSeconds`

```ts
readonly offsetSeconds: i32;
```

Seconds east of UTC at that instant.

### `ZonedDateTime.prototype.timestamp`

```ts
readonly timestamp: Timestamp;
```

The instant.

### `ZonedDateTime.prototype.dateTime`

```ts
readonly dateTime: PlainDateTime;
```

What the clocks show.

### `ZonedDateTime.prototype.add`

```ts
add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): ZonedDateTime;
```

Calendar units in wall time, exact units in elapsed time, as Temporal.

### `ZonedDateTime.prototype.withZone`

```ts
withZone(zone: TimeZone | string): ZonedDateTime;
```

The same instant in another zone.

### `ZonedDateTime.prototype.startOfDay`

```ts
startOfDay(): ZonedDateTime;
```

The first instant of its day, which is after midnight where the clocks jump over it.

### `ZonedDateTime.prototype.compare`

```ts
compare(o: ZonedDateTime): -1 | 0 | 1;
```

By the instants.

### `ZonedDateTime.prototype.toString`

```ts
toString(): string;
```

RFC 9557, the form that `parse` reads.

### `ZonedDateTime.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toString`.

### `ZonedDateTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Every letter.

### `ZonedDateTime.prototype.toHttpDate`

```ts
toHttpDate(): string;
```

RFC 9110 IMF-fixdate in GMT.

### `TimeZone`

```ts
private constructor();
```

A zone of the IANA database.

### `TimeZone.of`

```ts
static of(id: string): TimeZone;
```

IANA identifiers from the embedded database, in upper or lower case; `RangeError` `ERR_TZ_UNKNOWN`.

### `TimeZone.UTC`

```ts
static readonly UTC: TimeZone;
```

The zone without changes.

### `TimeZone.system`

```ts
static system(): TimeZone;
```

From `TZ` read at startup, UTC otherwise.

### `TimeZone.ids`

```ts
static ids(): string[];
```

Every name of the database, in order.

### `TimeZone.prototype.id`

```ts
readonly id: string;
```

The name that was asked for, as the database writes it.

### `TimeZone.prototype.offsetAt`

```ts
offsetAt(t: Timestamp): i32;
```

Seconds east of UTC.

### `TimeZone.prototype.transitions`

```ts
transitions(from: Timestamp, to: Timestamp): Timestamp[];
```

The instants from `from` on and before `to` at which the offset changes.

### `parseHttpDate`

```ts
function parseHttpDate(s: string): Timestamp;
```

RFC 9110 IMF-fixdate, RFC 850 and asctime forms.

### `formatHttpDate`

```ts
function formatHttpDate(t: Timestamp): string;
```

Cached per second per core.

### `parseRfc2822`

```ts
function parseRfc2822(s: string): Timestamp;
```

The dates of mail, with the old names of zones and the comments that RFC 2822 allows.

### `clock`

```ts
const clock: { now(): Timestamp; monotonic(): Instant };
```

The clock every function of the module reads; `rt:test` replaces it.

### The clock of the tests

```ts
interface ClockSource { now(): i64; monotonic(): i64 }
function replaceClock(replacement: ClockSource | null): void;
```

`rt:test` calls this function of `rt:time/clock`, which `rt:time` does not export. From then on every function of the
module reads the nanoseconds of `replacement`: `now` since the epoch, `monotonic` from any start. `null` puts the clocks of
the system back.
