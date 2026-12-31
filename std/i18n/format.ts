// Numbers, dates and lists in a locale, over `Intl`.

import { decimal } from "rt:num";
import { clock, Duration, PlainDate, Timestamp, ZonedDateTime } from "rt:time";

import {
  categoryOf,
  formatDigits,
  formatDistance,
  formatInstant,
  formatItems,
  type ListType,
  nameOf,
  type NameType,
  orderOf,
  type PluralCategory,
} from "./formatters.ts";
import { currentLocale } from "./request.ts";

type NumberOptions = Intl.NumberFormatOptions & { locale?: string };
type DateOptions = Intl.DateTimeFormatOptions & { locale?: string };
type Numeric = number | decimal | i64;
type Moment = Date | Timestamp | ZonedDateTime | PlainDate;
const UTC = "UTC";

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
  return formatInstant(millis, locale, timeZone === undefined ? options : { ...options, timeZone });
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
  const millis = d instanceof Duration
    ? d.totalMillis()
    : Number(d.epochMillis) - Number(clock.now().epochMillis);
  return formatDistance(millis, locale, options.numeric ?? "always");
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
  return formatItems(items, locale, options.type ?? "conjunction");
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
  return nameOf(code, type, locale);
}

/**
 * Which of two texts goes first in the order of a language: below zero, zero or above zero.
 * @example
 * ```ts
 * console.log(["zeta", "ñu", "nube"].sort((a, b) => compare(a, b, "es")).join()); // nube,ñu,zeta
 * ```
 */
export function compare(a: string, b: string, locale: string = currentLocale()): i32 {
  return orderOf(a, b, locale);
}
