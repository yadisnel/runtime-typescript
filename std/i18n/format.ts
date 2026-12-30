// Numbers, dates and lists in a locale (049 FR-005), over `Intl`. Making a formatter costs more than using it, so each one
// is kept by its locale and its options.

import { decimal } from "rt:num";
import { clock, Duration, PlainDate, Timestamp, ZonedDateTime } from "rt:time";

import { currentLocale } from "./request.ts";

type NumberOptions = Intl.NumberFormatOptions & { locale?: string };
type DateOptions = Intl.DateTimeFormatOptions & { locale?: string };
type Numeric = number | decimal | i64;
export type Moment = Date | Timestamp | ZonedDateTime | PlainDate;
type ListType = "conjunction" | "disjunction" | "unit";
type NameType = "region" | "language" | "currency" | "script";
type PluralCategory = "zero" | "one" | "two" | "few" | "many" | "other";

/** The formatters that a core keeps of each kind: a program that makes its options from outside does not fill the memory. */
const MOST_KEPT = 256;
const UTC = "UTC";
const MILLIS_PER_DAY = 86_400_000;
const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;

/** The units of a relative time, from the greatest, in milliseconds. */
const UNITS: readonly [Intl.RelativeTimeFormatUnitSingular, number][] = [
  ["year", 365 * MILLIS_PER_DAY],
  ["month", 30 * MILLIS_PER_DAY],
  ["day", MILLIS_PER_DAY],
  ["hour", HOUR],
  ["minute", MINUTE],
];

/** What is made once for each key. */
class Kept<T> {
  readonly #made = new Map<string, T>();

  get(key: string, make: () => T): T {
    const found = this.#made.get(key);
    if (found !== undefined) {
      return found;
    }
    if (this.#made.size >= MOST_KEPT) {
      this.#made.clear();
    }
    const made = make();
    this.#made.set(key, made);
    return made;
  }
}

const numbers = new Kept<Intl.NumberFormat>();
const dates = new Kept<Intl.DateTimeFormat>();
const relatives = new Kept<Intl.RelativeTimeFormat>();
const lists = new Kept<Intl.ListFormat>();
const plurals = new Kept<Intl.PluralRules>();
const names = new Kept<Intl.DisplayNames>();
const collators = new Kept<Intl.Collator>();

/**
 * A number, a price or a percentage as the people of a language write it.
 * @example
 * ```ts
 * console.log(formatNumber(1234.5, { locale: "en" })); // 1,234.5
 * ```
 */
export function formatNumber(n: Numeric, options: NumberOptions = {}): string {
  const locale = options.locale ?? currentLocale();
  return n instanceof decimal
    ? n.format(locale, options)
    : formatDigits(Number(n), `${n}`, locale, options);
}

/** The text of the number `value`, whose digits are `digits`: an integer of 64 bits may have more than a `number` holds. */
export function formatDigits(
  value: number,
  digits: string,
  locale: string,
  options: Intl.NumberFormatOptions,
): string {
  const format = numbers.get(
    `${locale} ${JSON.stringify(options)}`,
    () => new Intl.NumberFormat(locale, options),
  );
  return `${value}` === digits ? format.format(value) : format.format(BigInt(digits));
}

/** The instant of a date in milliseconds, and the zone that its fields are of when it has one. */
function momentOf(d: Moment): { millis: number; zone: string | undefined } {
  if (d instanceof Date) {
    return { millis: d.getTime(), zone: undefined };
  }
  if (d instanceof ZonedDateTime) {
    return { millis: Number(d.timestamp.epochMillis), zone: d.zone.id };
  }
  if (d instanceof Timestamp) {
    return { millis: Number(d.epochMillis), zone: undefined };
  }
  return { millis: Date.UTC(d.year, d.month - 1, d.day), zone: UTC };
}

/**
 * A date as the people of a language write it.
 * @example
 * ```ts
 * import { PlainDate } from "rt:time";
 * console.log(formatDate(PlainDate.parse("2026-03-10"), { locale: "en", dateStyle: "long" })); // March 10, 2026
 * ```
 */
export function formatDate(d: Moment, options: DateOptions = {}): string {
  const locale = options.locale ?? currentLocale();
  const { millis, zone } = momentOf(d);
  // A date without a time has the same day in every zone.
  const timeZone = d instanceof PlainDate ? UTC : options.timeZone ?? zone;
  const format = dates.get(
    `${locale} ${timeZone ?? ""} ${JSON.stringify(options)}`,
    () =>
      new Intl.DateTimeFormat(locale, timeZone === undefined ? options : { ...options, timeZone }),
  );
  return format.format(millis);
}

/**
 * How long ago something was, or how long it will take.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * console.log(formatRelative(Duration.days(-3), { locale: "en" })); // 3 days ago
 * ```
 */
export function formatRelative(
  d: Duration | Timestamp,
  options: { locale?: string; numeric?: "always" | "auto" } = {},
): string {
  const locale = options.locale ?? currentLocale();
  const numeric = options.numeric ?? "always";
  const millis = d instanceof Duration
    ? d.totalMillis()
    : Number(d.epochMillis) - Number(clock.now().epochMillis);
  const [unit, length] = UNITS.find(([, one]) => Math.abs(millis) >= one) ?? ["second", SECOND];
  const format = relatives.get(
    `${locale} ${numeric}`,
    () => new Intl.RelativeTimeFormat(locale, { numeric }),
  );
  return format.format(Math.trunc(millis / length), unit);
}

/**
 * Some texts as a list in a sentence.
 * @example
 * ```ts
 * console.log(formatList(["red", "green", "blue"], { locale: "en" })); // red, green, and blue
 * ```
 */
export function formatList(
  items: readonly string[],
  options: { locale?: string; type?: ListType } = {},
): string {
  const locale = options.locale ?? currentLocale();
  const type = options.type ?? "conjunction";
  return lists.get(`${locale} ${type}`, () => new Intl.ListFormat(locale, { type })).format(items);
}

/** The category of a number that says how many, or which one. */
export function categoryOf(
  n: number,
  locale: string,
  type: "cardinal" | "ordinal",
): PluralCategory {
  return plurals.get(`${locale} ${type}`, () => new Intl.PluralRules(locale, { type })).select(n);
}

/**
 * The plural form that a number takes in a language.
 * @example
 * ```ts
 * console.log(plural(1, "en")); // one
 * console.log(plural(5, "en")); // other
 * ```
 */
export function plural(n: number | i64, locale: string = currentLocale()): PluralCategory {
  return categoryOf(Number(n), locale, "cardinal");
}

/**
 * The name of a country, a language or a currency in another language.
 * @example
 * ```ts
 * console.log(displayName("ES", "region", "en")); // Spain
 * ```
 */
export function displayName(
  code: string,
  type: NameType,
  locale: string = currentLocale(),
): string {
  const format = names.get(`${locale} ${type}`, () => new Intl.DisplayNames(locale, { type }));
  return format.of(code) ?? code;
}

/**
 * Which of two texts goes first in the order of a language: below zero, zero or above zero.
 * @example
 * ```ts
 * console.log(["zeta", "ñu", "nube"].sort((a, b) => compare(a, b, "es")).join()); // nube,ñu,zeta
 * ```
 */
export function compare(a: string, b: string, locale: string = currentLocale()): i32 {
  const order = collators.get(locale, () => new Intl.Collator(locale)).compare(a, b);
  return order < 0 ? -1 : order > 0 ? 1 : 0;
}
