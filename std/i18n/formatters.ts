// The formatters of `Intl`, for the server and for the browser. Making one costs more than using it, so each one is kept
// by its locale and its options.

export type ListType = "conjunction" | "disjunction" | "unit";
export type NameType = "region" | "language" | "currency" | "script";
export type PluralCategory = "zero" | "one" | "two" | "few" | "many" | "other";

/** The formatters that are kept of each kind: a program that makes its options from outside does not fill the memory. */
const MOST_KEPT = 256;
const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** The units of a relative time, from the greatest, in milliseconds. */
const UNITS: readonly [Intl.RelativeTimeFormatUnitSingular, number][] = [
  ["year", 365 * DAY],
  ["month", 30 * DAY],
  ["day", DAY],
  ["hour", HOUR],
  ["minute", MINUTE],
];

const numbers = new Map<string, Intl.NumberFormat>();
const dates = new Map<string, Intl.DateTimeFormat>();
const relatives = new Map<string, Intl.RelativeTimeFormat>();
const lists = new Map<string, Intl.ListFormat>();
const plurals = new Map<string, Intl.PluralRules>();
const names = new Map<string, Intl.DisplayNames>();
const collators = new Map<string, Intl.Collator>();

/** The formatter of `key`, which is made once. */
function kept<T>(all: Map<string, T>, key: string, make: () => T): T {
  const found = all.get(key);
  if (found !== undefined) {
    return found;
  }
  if (all.size >= MOST_KEPT) {
    all.clear();
  }
  const made = make();
  all.set(key, made);
  return made;
}

/** The text of the number `value`, whose digits are `digits`: an integer of 64 bits may have more than a `number` holds. */
export function formatDigits(
  value: number,
  digits: string,
  locale: string,
  options: Intl.NumberFormatOptions,
): string {
  const format = kept(
    numbers,
    `${locale} ${JSON.stringify(options)}`,
    () => new Intl.NumberFormat(locale, options),
  );
  return `${value}` === digits ? format.format(value) : format.format(BigInt(digits));
}

/** The text of the instant `millis`. */
export function formatInstant(
  millis: number,
  locale: string,
  options: Intl.DateTimeFormatOptions,
): string {
  const format = kept(
    dates,
    `${locale} ${JSON.stringify(options)}`,
    () => new Intl.DateTimeFormat(locale, options),
  );
  return format.format(millis);
}

/** The text of a time that is `millis` from now. */
export function formatDistance(millis: number, locale: string, numeric: "always" | "auto"): string {
  const [unit, length] = UNITS.find(([, one]) => Math.abs(millis) >= one) ?? ["second", SECOND];
  const format = kept(
    relatives,
    `${locale} ${numeric}`,
    () => new Intl.RelativeTimeFormat(locale, { numeric }),
  );
  return format.format(Math.trunc(millis / length), unit);
}

export function formatItems(items: readonly string[], locale: string, type: ListType): string {
  return kept(lists, `${locale} ${type}`, () => new Intl.ListFormat(locale, { type })).format(
    items,
  );
}

/** The category of a number that says how many, or which one. */
export function categoryOf(
  n: number,
  locale: string,
  type: "cardinal" | "ordinal",
): PluralCategory {
  return kept(plurals, `${locale} ${type}`, () => new Intl.PluralRules(locale, { type })).select(n);
}

export function nameOf(code: string, type: NameType, locale: string): string {
  const format = kept(names, `${locale} ${type}`, () => new Intl.DisplayNames(locale, { type }));
  return format.of(code) ?? code;
}

export function orderOf(a: string, b: string, locale: string): i32 {
  const order = kept(collators, locale, () => new Intl.Collator(locale)).compare(a, b);
  return order < 0 ? -1 : order > 0 ? 1 : 0;
}
