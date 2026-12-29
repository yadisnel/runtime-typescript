// The exports of `rt:time` as its contracts declare them, for the programs of the suites until `std/time` exists.

export declare function parseHttpDate(s: string): Timestamp;

export declare function formatHttpDate(t: Timestamp): string;

export declare function parseRfc2822(s: string): Timestamp;

export declare const clock: { now(): Timestamp; monotonic(): Instant };

export declare class Duration {
  private constructor();
  static nanos(n: i64 | f64): Duration;
  static micros(n: i64 | f64): Duration;
  static millis(n: i64 | f64): Duration;
  static seconds(n: i64 | f64): Duration;
  static minutes(n: i64 | f64): Duration;
  static hours(n: i64 | f64): Duration;
  static days(n: i64 | f64): Duration;
  static parse(s: string): Duration;
  static readonly ZERO: Duration;
  readonly totalNanos: i64;
  totalMillis(): f64;
  totalSeconds(): f64;
  add(o: Duration): Duration;
  sub(o: Duration): Duration;
  mul(k: f64): Duration;
  div(k: f64): Duration;
  compare(o: Duration): -1 | 0 | 1;
  isZero(): boolean;
  isNegative(): boolean;
  abs(): Duration;
  toString(): string;
  toISO(): string;
  toJSON(): string;
}

export declare class Instant {
  private constructor();
  static now(): Instant;
  elapsed(): Duration;
  since(earlier: Instant): Duration;
  add(d: Duration): Instant;
  sub(d: Duration): Instant;
  compare(o: Instant): -1 | 0 | 1;
}

export declare class Timestamp {
  private constructor();
  static now(): Timestamp;
  static fromEpochMillis(ms: i64): Timestamp;
  static fromEpochSeconds(s: i64): Timestamp;
  static fromEpochNanos(ns: bigint): Timestamp;
  static parse(s: string): Timestamp;
  static fromDate(d: Date): Timestamp;
  readonly epochMillis: i64;
  readonly epochSeconds: i64;
  readonly epochNanos: bigint;
  add(d: Duration): Timestamp;
  sub(d: Duration): Timestamp;
  until(o: Timestamp): Duration;
  compare(o: Timestamp): -1 | 0 | 1;
  toZoned(zone: TimeZone | string): ZonedDateTime;
  toString(): string;
  toJSON(): string;
  toDate(): Date;
}

export declare class PlainDate {
  constructor(year: i32, month: i32, day: i32);
  static parse(s: string): PlainDate;
  static today(zone?: TimeZone | string): PlainDate;
  readonly year: i32;
  readonly month: i32;
  readonly day: i32;
  readonly dayOfWeek: i32;
  readonly dayOfYear: i32;
  readonly weekOfYear: i32;
  readonly daysInMonth: i32;
  readonly inLeapYear: boolean;
  add(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }, overflow?: "constrain" | "reject"): PlainDate;
  subtract(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }): PlainDate;
  until(o: PlainDate, unit?: "days" | "weeks" | "months" | "years"): DatePeriod;
  with(p: { year?: i32; month?: i32; day?: i32 }): PlainDate;
  compare(o: PlainDate): -1 | 0 | 1;
  equals(o: PlainDate): boolean;
  toPlainDateTime(t?: PlainTime): PlainDateTime;
  toZoned(zone: TimeZone | string, t?: PlainTime): ZonedDateTime;
  toString(): string;
  toJSON(): string;
  format(pattern: string, locale?: string): string;
}

export declare class PlainTime {
  constructor(hour?: i32, minute?: i32, second?: i32, nanosecond?: i32);
  static parse(s: string): PlainTime;
  readonly hour: i32;
  readonly minute: i32;
  readonly second: i32;
  readonly nanosecond: i32;
  add(d: Duration): PlainTime;
  compare(o: PlainTime): -1 | 0 | 1;
  toString(): string;
  format(pattern: string, locale?: string): string;
}

export declare class PlainDateTime {
  constructor(date: PlainDate, time?: PlainTime);
  static parse(s: string): PlainDateTime;
  readonly date: PlainDate;
  readonly time: PlainTime;
  add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): PlainDateTime;
  compare(o: PlainDateTime): -1 | 0 | 1;
  toZoned(zone: TimeZone | string, disambiguation?: "compatible" | "earlier" | "later" | "reject"): ZonedDateTime;
  toString(): string;
  format(pattern: string, locale?: string): string;
}

export declare class ZonedDateTime {
  private constructor();
  static now(zone: TimeZone | string): ZonedDateTime;
  static parse(s: string): ZonedDateTime;
  readonly zone: TimeZone;
  readonly offsetSeconds: i32;
  readonly timestamp: Timestamp;
  readonly dateTime: PlainDateTime;
  add(p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 }): ZonedDateTime;
  withZone(zone: TimeZone | string): ZonedDateTime;
  startOfDay(): ZonedDateTime;
  compare(o: ZonedDateTime): -1 | 0 | 1;
  toString(): string;
  toJSON(): string;
  format(pattern: string, locale?: string): string;
  toHttpDate(): string;
}

export declare class TimeZone {
  private constructor();
  static of(id: string): TimeZone;
  static readonly UTC: TimeZone;
  static system(): TimeZone;
  static ids(): string[];
  readonly id: string;
  offsetAt(t: Timestamp): i32;
  transitions(from: Timestamp, to: Timestamp): Timestamp[];
}

// What the contracts name and do not declare.

export interface DatePeriod { readonly years: i32; readonly months: i32; readonly weeks: i32; readonly days: i32 }
