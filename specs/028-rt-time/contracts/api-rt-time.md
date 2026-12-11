# Contract: `rt:time`

Exports of `rt:time`. Format pattern letters: `yyyy` year, `MM` month, `MMMM` month name, `dd` day, `EEE` weekday name, `HH` hour, `mm` minute, `ss` second, `SSS` milliseconds, `XXX` offset, `VV` zone id.

### `Duration`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.nanos`

```ts
static nanos(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.micros`

```ts
static micros(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.millis`

```ts
static millis(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.seconds`

```ts
static seconds(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.minutes`

```ts
static minutes(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.hours`

```ts
static hours(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.days`

```ts
static days(n: i64 | f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.parse`

```ts
static parse(s: string): Duration;
```

Accepts `90s`, `1h30m`, `250ms`, `1.5h` and ISO 8601 durations (`PT1H30M`); a literal argument is parsed at compile time.

### `Duration.ZERO`

```ts
static readonly ZERO: Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.totalNanos`

```ts
readonly totalNanos: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.totalMillis`

```ts
totalMillis(): f64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.totalSeconds`

```ts
totalSeconds(): f64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.add`

```ts
add(o: Duration): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.sub`

```ts
sub(o: Duration): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.mul`

```ts
mul(k: f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.div`

```ts
div(k: f64): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.compare`

```ts
compare(o: Duration): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.isZero`

```ts
isZero(): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.isNegative`

```ts
isNegative(): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.abs`

```ts
abs(): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.toString`

```ts
toString(): string;
```

Shortest of the `1h30m` form.

### `Duration.prototype.toISO`

```ts
toISO(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Duration.prototype.toJSON`

```ts
toJSON(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant.now`

```ts
static now(): Instant;
```

Monotonic clock (`CLOCK_MONOTONIC`), nanoseconds; never goes back; mockable by `rt:test`.

### `Instant.prototype.elapsed`

```ts
elapsed(): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant.prototype.since`

```ts
since(earlier: Instant): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant.prototype.add`

```ts
add(d: Duration): Instant;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant.prototype.sub`

```ts
sub(d: Duration): Instant;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Instant.prototype.compare`

```ts
compare(o: Instant): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.now`

```ts
static now(): Timestamp;
```

Wall clock (`CLOCK_REALTIME`), nanosecond precision; mockable.

### `Timestamp.fromEpochMillis`

```ts
static fromEpochMillis(ms: i64): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.fromEpochSeconds`

```ts
static fromEpochSeconds(s: i64): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.fromEpochNanos`

```ts
static fromEpochNanos(ns: bigint): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.parse`

```ts
static parse(s: string): Timestamp;
```

RFC 3339 with offset or `Z`.

### `Timestamp.fromDate`

```ts
static fromDate(d: Date): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.epochMillis`

```ts
readonly epochMillis: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.epochSeconds`

```ts
readonly epochSeconds: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.epochNanos`

```ts
readonly epochNanos: bigint;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.add`

```ts
add(d: Duration): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.sub`

```ts
sub(d: Duration): Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.until`

```ts
until(o: Timestamp): Duration;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.compare`

```ts
compare(o: Timestamp): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string): ZonedDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.toString`

```ts
toString(): string;
```

RFC 3339 in UTC.

### `Timestamp.prototype.toJSON`

```ts
toJSON(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Timestamp.prototype.toDate`

```ts
toDate(): Date;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate`

```ts
constructor(year: i32, month: i32, day: i32);
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.parse`

```ts
static parse(s: string): PlainDate;
```

ISO 8601 `YYYY-MM-DD`.

### `PlainDate.today`

```ts
static today(zone?: TimeZone | string): PlainDate;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.year`

```ts
readonly year: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.month`

```ts
readonly month: i32;
```

1 to 12.

### `PlainDate.prototype.day`

```ts
readonly day: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.dayOfWeek`

```ts
readonly dayOfWeek: i32;
```

ISO: Monday 1.

### `PlainDate.prototype.dayOfYear`

```ts
readonly dayOfYear: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.weekOfYear`

```ts
readonly weekOfYear: i32;
```

ISO week.

### `PlainDate.prototype.daysInMonth`

```ts
readonly daysInMonth: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.inLeapYear`

```ts
readonly inLeapYear: boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.add`

```ts
add(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }, overflow?: "constrain" | "reject"): PlainDate;
```

Temporal arithmetic.

### `PlainDate.prototype.subtract`

```ts
subtract(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }): PlainDate;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.until`

```ts
until(o: PlainDate, unit?: "days" | "weeks" | "months" | "years"): DatePeriod;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.with`

```ts
with(p: { year?: i32; month?: i32; day?: i32 }): PlainDate;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.compare`

```ts
compare(o: PlainDate): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.equals`

```ts
equals(o: PlainDate): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.toPlainDateTime`

```ts
toPlainDateTime(t?: PlainTime): PlainDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string, t?: PlainTime): ZonedDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.toString`

```ts
toString(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.toJSON`

```ts
toJSON(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDate.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Patterns of the contract table.

### `PlainTime`

```ts
constructor(hour?: i32, minute?: i32, second?: i32, nanosecond?: i32);
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.parse`

```ts
static parse(s: string): PlainTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.hour`

```ts
readonly hour: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.minute`

```ts
readonly minute: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.second`

```ts
readonly second: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.nanosecond`

```ts
readonly nanosecond: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.add`

```ts
add(d: Duration): PlainTime;
```

Wraps around midnight.

### `PlainTime.prototype.compare`

```ts
compare(o: PlainTime): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.toString`

```ts
toString(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime`

```ts
constructor(date: PlainDate, time?: PlainTime);
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.parse`

```ts
static parse(s: string): PlainDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.date`

```ts
readonly date: PlainDate;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.time`

```ts
readonly time: PlainTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.add`

```ts
add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): PlainDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.compare`

```ts
compare(o: PlainDateTime): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.toZoned`

```ts
toZoned(zone: TimeZone | string, disambiguation?: "compatible" | "earlier" | "later" | "reject"): ZonedDateTime;
```

DST gaps and overlaps resolved as Temporal does.

### `PlainDateTime.prototype.toString`

```ts
toString(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `PlainDateTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.now`

```ts
static now(zone: TimeZone | string): ZonedDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.parse`

```ts
static parse(s: string): ZonedDateTime;
```

RFC 9557 (`2026-12-11T10:00:00+01:00[Europe/Madrid]`).

### `ZonedDateTime.prototype.zone`

```ts
readonly zone: TimeZone;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.offsetSeconds`

```ts
readonly offsetSeconds: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.timestamp`

```ts
readonly timestamp: Timestamp;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.dateTime`

```ts
readonly dateTime: PlainDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.add`

```ts
add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): ZonedDateTime;
```

Calendar units in wall time, exact units in elapsed time, as Temporal.

### `ZonedDateTime.prototype.withZone`

```ts
withZone(zone: TimeZone | string): ZonedDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.startOfDay`

```ts
startOfDay(): ZonedDateTime;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.compare`

```ts
compare(o: ZonedDateTime): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.toString`

```ts
toString(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.toJSON`

```ts
toJSON(): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.format`

```ts
format(pattern: string, locale?: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ZonedDateTime.prototype.toHttpDate`

```ts
toHttpDate(): string;
```

RFC 9110 IMF-fixdate in GMT.

### `TimeZone`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `TimeZone.of`

```ts
static of(id: string): TimeZone;
```

IANA identifiers from the embedded database; `RangeError` `ERR_TZ_UNKNOWN`.

### `TimeZone.UTC`

```ts
static readonly UTC: TimeZone;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TimeZone.system`

```ts
static system(): TimeZone;
```

From `TZ` read at startup, UTC otherwise.

### `TimeZone.ids`

```ts
static ids(): string[];
```

Behaviour as described; errors carry the stable codes of this specification.

### `TimeZone.prototype.id`

```ts
readonly id: string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TimeZone.prototype.offsetAt`

```ts
offsetAt(t: Timestamp): i32;
```

Seconds east of UTC.

### `TimeZone.prototype.transitions`

```ts
transitions(from: Timestamp, to: Timestamp): Timestamp[];
```

Behaviour as described; errors carry the stable codes of this specification.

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

Behaviour as described; errors carry the stable codes of this specification.

### `clock`

```ts
const clock: { now(): Timestamp; monotonic(): Instant };
```

The clock every function of the module reads; `rt:test` replaces it (055).
