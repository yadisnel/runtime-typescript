// `Intl` (`contracts/language/api-intl.md`). A formatter keeps the options that the runtime resolved, as one text, and each
// member asks the runtime with them. The texts and the options go one after another with `END` at the end of each part
// and `FIELD` between the fields of a part.
import {
  bigintFromString,
  bigintToString,
  dateNow,
  intlAsk,
  intlCompare,
  intlDate,
  intlNumber,
  intlResolve,
  intlValues,
  integer,
  isArrayValue,
  mathAbs,
  mathTrunc,
  numberParseFloat,
  propertyOf,
  retyped,
  stringCodePointAt,
  stringIndexOf,
  stringJoin,
  stringSplit,
  stringTrim,
  textIsWord,
  textOf,
  textSegments,
  toNumber,
} from "./native.ts";

const END = "\u001e";
const FIELD = "\u001f";
/** What is written for a character of a value that could be read as the end of a part: no tag nor option has it. */
const INVALID = "!";
const NO_LIMIT = -1;
const BOTH_SIDES = 3;
const LOWER_CASE = 0x20;
const ZERO = 0x30;
const B = 0x62;
const O = 0x6f;
const X = 0x78;
/** The instants go this far from the epoch. */
const LIMIT = 8.64e15;

/** The numbers of the constructors in the runtime. */
const NUMBER = 0;
const MOMENT = 1;
export const DATE_AND_TIME = 2;
export const DATE = 3;
export const TIME = 4;
const PLURAL = 5;
const COLLATOR = 6;
const RELATIVE = 7;
const LIST = 8;
const NAMES = 9;
const SEGMENTER = 10;

/** What `intlValues` gives. */
const CANONICAL = 0;
const SUPPORTED = 1;
const VALUES = 2;

/** The names of the options that each constructor reads, as one constant each: no list is made until one is used. */
const NUMBER_OPTIONS =
  "localeMatcher style currency currencyDisplay currencySign unit unitDisplay notation " +
  "compactDisplay numberingSystem useGrouping signDisplay minimumIntegerDigits " +
  "minimumFractionDigits maximumFractionDigits minimumSignificantDigits " +
  "maximumSignificantDigits roundingIncrement roundingMode roundingPriority " +
  "trailingZeroDisplay";
const DATE_OPTIONS =
  "localeMatcher calendar numberingSystem hour12 hourCycle timeZone weekday era year month " +
  "day dayPeriod hour minute second fractionalSecondDigits timeZoneName formatMatcher " +
  "dateStyle timeStyle";
const COLLATOR_OPTIONS =
  "usage localeMatcher collation numeric caseFirst sensitivity ignorePunctuation";
/** Those of the constructors with few options, and of `supportedLocalesOf`. */
const WORD_OPTIONS =
  "localeMatcher type style numeric numberingSystem fallback languageDisplay granularity";
const PLURAL_OPTIONS = "type";
const MATCHER = "localeMatcher";

/** `text` without the characters that end a part. */
function clean(text: string): string {
  if (stringIndexOf(text, END, 0) < 0 && stringIndexOf(text, FIELD, 0) < 0) {
    return text;
  }
  const parts = stringSplit(text, END, NO_LIMIT).flatMap((part) =>
    stringSplit(part, FIELD, NO_LIMIT));
  return stringJoin(parts, INVALID);
}

/** A tag with the space that ends it. One in the tag, which no tag has, is written as another character that none has. */
function tag(text: string): string {
  const parts = stringSplit(text, " ", NO_LIMIT);
  return `${parts.length < 2 ? text : stringJoin(parts, "\u00a0")} `;
}

function tagsOf(locales: Intl.LocalesArgument): string {
  if (locales === undefined) {
    return "";
  }
  if (typeof locales === "string") {
    return tag(locales);
  }
  if (!isArrayValue(locales)) {
    return tag(textOf(locales));
  }
  let tags = "";
  const list = retyped<typeof locales, readonly (string | Intl.Locale)[]>(locales);
  for (const locale of list) {
    tags += tag(textOf(locale));
  }
  return tags;
}

/** The options of `options` that `names` lists, as the runtime reads them. */
function given(options: object | undefined, names: string): string {
  let text = "";
  if (options === undefined) {
    return text;
  }
  for (const name of stringSplit(names, " ", NO_LIMIT)) {
    const value = propertyOf(options, name);
    if (value !== undefined) {
      text += `${name}${FIELD}${typeof value === "boolean" ? `!${value}` : clean(textOf(value))}${END}`;
    }
  }
  return text;
}

/** The texts of `text`, which end each with `end`. */
function ended(text: string, end: string): string[] {
  const parts = stringSplit(text, end, NO_LIMIT);
  parts.pop();
  return parts;
}

/** The parts of an answer, each with its fields. */
function partsOf(answer: string): string[][] {
  return ended(answer, END).map((part) => stringSplit(part, FIELD, NO_LIMIT));
}

function supported(locales: Intl.LocalesArgument, options: object | undefined): string[] {
  return ended(intlValues(SUPPORTED, tagsOf(locales), given(options, MATCHER)), " ");
}

/** The options that a formatter resolved, by their names. */
class Resolved {
  readonly #options: Map<string, string>;

  constructor(resolved: string) {
    const options = new Map<string, string>();
    for (const [name = "", value = ""] of partsOf(resolved)) {
      options.set(name, value);
    }
    this.#options = options;
  }

  text(name: string): string {
    return this.#options.get(name) ?? "";
  }

  /** The value of an option that is one of the names of `T`. */
  one<T>(name: string): T {
    return retyped<string, T>(this.text(name));
  }

  has(name: string): boolean {
    return this.#options.has(name);
  }

  number(name: string): number {
    return numberParseFloat(this.text(name));
  }

  is(name: string): boolean {
    return this.text(name) === "true";
  }
}

type Numeric = number | bigint | string;

/** The digits of a value for the runtime, all of them. */
function digitsOf(value: Numeric | undefined): string {
  if (typeof value === "string") {
    const text = stringTrim(value, BOTH_SIDES);
    const base = stringCodePointAt(text, 1) | LOWER_CASE;
    if (stringCodePointAt(text, 0) === ZERO && (base === X || base === O || base === B)) {
      return isNaN(toNumber(text)) ? "NaN" : bigintToString(bigintFromString(text), 10);
    }
    return text === "" ? "0" : clean(text);
  }
  if (value === undefined) {
    return "NaN";
  }
  return typeof value === "number" && value === 0 && 1 / value < 0 ? "-0" : textOf(value);
}

function rangeOfNumbers(start: Numeric, end: Numeric): string {
  const ends = [digitsOf(start), digitsOf(end)];
  if (ends.some((digits) => isNaN(toNumber(digits)))) {
    const error = new RangeError("A range has two numbers");
    error.code = "ERR_INTL_VALUE";
    throw error;
  }
  return stringJoin(ends, FIELD);
}

export class NumberFormat {
  readonly #resolved: string;
  readonly #format: (value: Numeric) => string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions) {
    const resolved = intlResolve(NUMBER, tagsOf(locales), given(options, NUMBER_OPTIONS));
    this.#resolved = resolved;
    this.#format = (value) =>
      typeof value === "number"
        ? intlNumber(resolved, value)
        : intlAsk(NUMBER, resolved, `f${digitsOf(value)}`);
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: Intl.NumberFormatOptions,
  ): string[] {
    return supported(locales, options);
  }

  get format(): (value: Numeric) => string {
    return this.#format;
  }

  formatToParts(value?: Numeric): Intl.NumberFormatPart[] {
    const parts = partsOf(intlAsk(NUMBER, this.#resolved, `p${digitsOf(value)}`));
    return parts.map(([type = "", text = ""]) => ({
      type: retyped<string, Intl.NumberFormatPartTypes>(type),
      value: text,
    }));
  }

  formatRange(start: Numeric, end: Numeric): string {
    return intlAsk(NUMBER, this.#resolved, `r${rangeOfNumbers(start, end)}`);
  }

  formatRangeToParts(start: Numeric, end: Numeric): Intl.NumberRangeFormatPart[] {
    const parts = partsOf(intlAsk(NUMBER, this.#resolved, `s${rangeOfNumbers(start, end)}`));
    return parts.map(([type = "", text = "", source = ""]) => ({
      type: retyped<string, Intl.NumberFormatRangePartTypes>(type),
      value: text,
      source: retyped<string, Intl.NumberRangeFormatPart["source"]>(source),
    }));
  }

  resolvedOptions(): Intl.ResolvedNumberFormatOptions {
    const options = new Resolved(this.#resolved);
    const grouping = options.text("useGrouping");
    const made: Intl.ResolvedNumberFormatOptions = {
      locale: options.text("locale"),
      numberingSystem: options.text("numberingSystem"),
      style: options.one("style"),
      minimumIntegerDigits: options.number("minimumIntegerDigits"),
      useGrouping: grouping === "false" ? false : options.one("useGrouping"),
      notation: options.one("notation"),
      signDisplay: options.one("signDisplay"),
      roundingIncrement: retyped(options.number("roundingIncrement")),
      roundingMode: options.one("roundingMode"),
      roundingPriority: options.one("roundingPriority"),
      trailingZeroDisplay: options.one("trailingZeroDisplay"),
    };
    if (options.has("currency")) {
      made.currency = options.one("currency");
    }
    if (options.has("currencyDisplay")) {
      made.currencyDisplay = options.one("currencyDisplay");
    }
    if (options.has("currencySign")) {
      made.currencySign = options.one("currencySign");
    }
    if (options.has("unit")) {
      made.unit = options.one("unit");
    }
    if (options.has("unitDisplay")) {
      made.unitDisplay = options.one("unitDisplay");
    }
    if (options.has("minimumFractionDigits")) {
      made.minimumFractionDigits = options.number("minimumFractionDigits");
    }
    if (options.has("maximumFractionDigits")) {
      made.maximumFractionDigits = options.number("maximumFractionDigits");
    }
    if (options.has("minimumSignificantDigits")) {
      made.minimumSignificantDigits = options.number("minimumSignificantDigits");
    }
    if (options.has("maximumSignificantDigits")) {
      made.maximumSignificantDigits = options.number("maximumSignificantDigits");
    }
    if (options.has("compactDisplay")) {
      made.compactDisplay = options.one("compactDisplay");
    }
    return made;
  }
}

/** The instant of a date, or an error when it has none. */
function instantOf(date: Date | number | bigint | undefined): number {
  const time = date === undefined
    ? dateNow()
    : toNumber(typeof date === "object" ? date.getTime() : date);
  if (!(mathAbs(time) <= LIMIT)) {
    const error = new RangeError("The date is invalid");
    error.code = "ERR_DATE_INVALID";
    throw error;
  }
  return mathTrunc(time) + 0;
}

function rangeOfDates(start: Date | number | bigint, end: Date | number | bigint): string {
  return `${instantOf(start)}${FIELD}${instantOf(end)}`;
}

export class DateTimeFormat {
  readonly #resolved: string;
  readonly #format: (date?: Date | number) => string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions) {
    const resolved = intlResolve(MOMENT, tagsOf(locales), given(options, DATE_OPTIONS));
    this.#resolved = resolved;
    this.#format = (date?: Date | number) => intlDate(MOMENT, resolved, instantOf(date));
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: Intl.DateTimeFormatOptions,
  ): string[] {
    return supported(locales, options);
  }

  get format(): (date?: Date | number) => string {
    return this.#format;
  }

  formatToParts(date?: Date | number): Intl.DateTimeFormatPart[] {
    const parts = partsOf(intlAsk(MOMENT, this.#resolved, `p${instantOf(date)}`));
    return parts.map(([type = "", text = ""]) => ({
      type: retyped<string, Intl.DateTimeFormatPartTypes>(type),
      value: text,
    }));
  }

  formatRange(startDate: Date | number | bigint, endDate: Date | number | bigint): string {
    return intlAsk(MOMENT, this.#resolved, `r${rangeOfDates(startDate, endDate)}`);
  }

  formatRangeToParts(
    startDate: Date | number | bigint,
    endDate: Date | number | bigint,
  ): Intl.DateTimeRangeFormatPart[] {
    const parts = partsOf(intlAsk(MOMENT, this.#resolved, `s${rangeOfDates(startDate, endDate)}`));
    return parts.map(([type = "", text = "", source = ""]) => ({
      type: retyped<string, Intl.DateTimeFormatPartTypes>(type),
      value: text,
      source: retyped<string, Intl.DateTimeRangeFormatPart["source"]>(source),
    }));
  }

  resolvedOptions(): Intl.ResolvedDateTimeFormatOptions {
    const options = new Resolved(intlAsk(MOMENT, this.#resolved, "o"));
    const made: Intl.ResolvedDateTimeFormatOptions = {
      locale: options.text("locale"),
      calendar: options.text("calendar"),
      numberingSystem: options.text("numberingSystem"),
      timeZone: options.text("timeZone"),
    };
    if (options.has("hourCycle")) {
      made.hourCycle = options.one("hourCycle");
    }
    if (options.has("hour12")) {
      made.hour12 = options.is("hour12");
    }
    if (options.has("weekday")) {
      made.weekday = options.one("weekday");
    }
    if (options.has("era")) {
      made.era = options.one("era");
    }
    if (options.has("year")) {
      made.year = options.one("year");
    }
    if (options.has("month")) {
      made.month = options.one("month");
    }
    if (options.has("day")) {
      made.day = options.one("day");
    }
    if (options.has("dayPeriod")) {
      made.dayPeriod = options.one("dayPeriod");
    }
    if (options.has("hour")) {
      made.hour = options.one("hour");
    }
    if (options.has("minute")) {
      made.minute = options.one("minute");
    }
    if (options.has("second")) {
      made.second = options.one("second");
    }
    if (options.has("fractionalSecondDigits")) {
      made.fractionalSecondDigits = retyped(options.number("fractionalSecondDigits"));
    }
    if (options.has("timeZoneName")) {
      made.timeZoneName = options.one("timeZoneName");
    }
    if (options.has("dateStyle")) {
      made.dateStyle = options.one("dateStyle");
    }
    if (options.has("timeStyle")) {
      made.timeStyle = options.one("timeStyle");
    }
    return made;
  }
}

export class PluralRules {
  readonly #resolved: string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.PluralRulesOptions) {
    const asked = given(options, NUMBER_OPTIONS) + given(options, PLURAL_OPTIONS);
    this.#resolved = intlResolve(PLURAL, tagsOf(locales), asked);
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: { localeMatcher?: "lookup" | "best fit" },
  ): string[] {
    return supported(locales, options);
  }

  select(n: number): Intl.LDMLPluralRule {
    return retyped(intlAsk(PLURAL, this.#resolved, `c${digitsOf(n)}`));
  }

  selectRange(start: number, end: number): Intl.LDMLPluralRule {
    return retyped(intlAsk(PLURAL, this.#resolved, `d${rangeOfNumbers(start, end)}`));
  }

  resolvedOptions(): Intl.ResolvedPluralRulesOptions {
    const options = new Resolved(this.#resolved);
    const made: Intl.ResolvedPluralRulesOptions = {
      locale: options.text("locale"),
      type: options.one("type"),
      minimumIntegerDigits: options.number("minimumIntegerDigits"),
      minimumFractionDigits: options.number("minimumFractionDigits"),
      maximumFractionDigits: options.number("maximumFractionDigits"),
      pluralCategories: retyped(stringSplit(options.text("pluralCategories"), ",", NO_LIMIT)),
    };
    if (options.has("minimumSignificantDigits")) {
      made.minimumSignificantDigits = options.number("minimumSignificantDigits");
    }
    if (options.has("maximumSignificantDigits")) {
      made.maximumSignificantDigits = options.number("maximumSignificantDigits");
    }
    return made;
  }
}

export class Collator {
  readonly #resolved: string;
  readonly #compare: (x: string, y: string) => number;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.CollatorOptions) {
    const resolved = intlResolve(COLLATOR, tagsOf(locales), given(options, COLLATOR_OPTIONS));
    this.#resolved = resolved;
    this.#compare = (x, y) => intlCompare(resolved, x, y);
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: Intl.CollatorOptions,
  ): string[] {
    return supported(locales, options);
  }

  get compare(): (x: string, y: string) => number {
    return this.#compare;
  }

  resolvedOptions(): Intl.ResolvedCollatorOptions {
    const options = new Resolved(this.#resolved);
    return {
      locale: options.text("locale"),
      usage: options.text("usage"),
      sensitivity: options.text("sensitivity"),
      ignorePunctuation: options.is("ignorePunctuation"),
      collation: options.text("collation"),
      numeric: options.is("numeric"),
      caseFirst: options.text("caseFirst"),
    };
  }
}

export class RelativeTimeFormat {
  readonly #resolved: string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.RelativeTimeFormatOptions) {
    this.#resolved = intlResolve(RELATIVE, tagsOf(locales), given(options, WORD_OPTIONS));
  }

  static supportedLocalesOf(
    locales?: Intl.LocalesArgument,
    options?: Intl.RelativeTimeFormatOptions,
  ): string[] {
    return supported(locales, options);
  }

  #ask(about: string, value: number, unit: string): string {
    return intlAsk(RELATIVE, this.#resolved, `${about}${digitsOf(value)}${FIELD}${clean(unit)}`);
  }

  format(value: number, unit: Intl.RelativeTimeFormatUnit): string {
    return this.#ask("f", value, unit);
  }

  formatToParts(value: number, unit: Intl.RelativeTimeFormatUnit): Intl.RelativeTimeFormatPart[] {
    return partsOf(this.#ask("p", value, unit)).map(
      ([type = "", text = "", of]): Intl.RelativeTimeFormatPart =>
        of === undefined
          ? { type: "literal", value: text }
          : {
              type: retyped<string, Exclude<Intl.NumberFormatPartTypes, "literal">>(type),
              value: text,
              unit: retyped<string, Intl.RelativeTimeFormatUnitSingular>(of),
            },
    );
  }

  resolvedOptions(): Intl.ResolvedRelativeTimeFormatOptions {
    const options = new Resolved(this.#resolved);
    return {
      locale: options.text("locale"),
      style: options.one("style"),
      numeric: options.one("numeric"),
      numberingSystem: options.text("numberingSystem"),
    };
  }
}

export class ListFormat {
  readonly #resolved: string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.ListFormatOptions) {
    this.#resolved = intlResolve(LIST, tagsOf(locales), given(options, WORD_OPTIONS));
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: Pick<Intl.ListFormatOptions, "localeMatcher">,
  ): string[] {
    return supported(locales, options);
  }

  formatToParts(list: Iterable<string>): { type: "element" | "literal"; value: string }[] {
    const elements: string[] = [];
    let question = "l";
    for (const element of list) {
      elements.push(element);
      question += `${clean(element)}${END}`;
    }
    const literals = ended(intlAsk(LIST, this.#resolved, question), END);
    const parts: { type: "element" | "literal"; value: string }[] = [];
    for (const [at, literal] of literals.entries()) {
      if (literal !== "") {
        parts.push({ type: "literal", value: literal });
      }
      const element = elements[at];
      if (element !== undefined) {
        parts.push({ type: "element", value: element });
      }
    }
    return parts;
  }

  format(list: Iterable<string>): string {
    let text = "";
    for (const part of this.formatToParts(list)) {
      text += part.value;
    }
    return text;
  }

  resolvedOptions(): Intl.ResolvedListFormatOptions {
    const options = new Resolved(this.#resolved);
    return {
      locale: options.text("locale"),
      type: options.one("type"),
      style: options.one("style"),
    };
  }
}

export class DisplayNames {
  readonly #resolved: string;

  constructor(locales: Intl.LocalesArgument, options: Intl.DisplayNamesOptions) {
    this.#resolved = intlResolve(NAMES, tagsOf(locales), given(options, WORD_OPTIONS));
  }

  static supportedLocalesOf(
    locales?: Intl.LocalesArgument,
    options?: { localeMatcher?: Intl.RelativeTimeFormatLocaleMatcher },
  ): string[] {
    return supported(locales, options);
  }

  of(code: string): string | undefined {
    const [name] = ended(intlAsk(NAMES, this.#resolved, `c${clean(code)}`), END);
    return name;
  }

  resolvedOptions(): Intl.ResolvedDisplayNamesOptions {
    const options = new Resolved(this.#resolved);
    const made: Intl.ResolvedDisplayNamesOptions = {
      locale: options.text("locale"),
      style: options.one("style"),
      type: options.one("type"),
      fallback: options.one("fallback"),
    };
    if (options.has("languageDisplay")) {
      made.languageDisplay = options.one("languageDisplay");
    }
    return made;
  }
}

const WORD = "word";
/** The numbers of `textSegments`, by granularity. */
const GRANULARITIES = ["grapheme", WORD, "sentence"];

/** The segments of a text, which are looked for once, when the first one is asked for. */
export class Segments {
  readonly #input: string;
  readonly #granularity: string;
  #found: string[] | undefined;
  /** Where each segment starts. */
  readonly #starts: number[] = [];

  constructor(input: string, granularity: string) {
    this.#input = input;
    this.#granularity = granularity;
  }

  #segments(): string[] {
    if (this.#found === undefined) {
      this.#found = textSegments(this.#input, GRANULARITIES.indexOf(this.#granularity));
      let start = 0;
      for (const segment of this.#found) {
        this.#starts.push(start);
        start += segment.length;
      }
    }
    return this.#found;
  }

  #data(segment: string, at: number): Intl.SegmentData {
    const data: Intl.SegmentData = { segment, index: this.#starts[at] ?? 0, input: this.#input };
    if (this.#granularity === WORD) {
      data.isWordLike = textIsWord(segment) === 1;
    }
    return data;
  }

  containing(at?: number): Intl.SegmentData | undefined {
    const wanted = integer(at ?? 0);
    if (wanted < 0 || wanted >= this.#input.length) {
      return undefined;
    }
    const segments = this.#segments();
    // The last segment that starts at `wanted` or before it.
    let low = 0;
    let high = segments.length;
    while (high - low > 1) {
      const middle = mathTrunc((low + high) / 2);
      if ((this.#starts[middle] ?? 0) <= wanted) {
        low = middle;
      } else {
        high = middle;
      }
    }
    return this.#data(segments[low] ?? "", low);
  }

  [Symbol.iterator](): Intl.SegmentIterator<Intl.SegmentData> {
    return this.#segments().values().map((segment, at) => this.#data(segment, at));
  }
}

export class Segmenter {
  readonly #resolved: string;
  readonly #granularity: string;

  constructor(locales?: Intl.LocalesArgument, options?: Intl.SegmenterOptions) {
    this.#resolved = intlResolve(SEGMENTER, tagsOf(locales), given(options, WORD_OPTIONS));
    this.#granularity = new Resolved(this.#resolved).text("granularity");
  }

  static supportedLocalesOf(
    locales: Intl.LocalesArgument,
    options?: Pick<Intl.SegmenterOptions, "localeMatcher">,
  ): string[] {
    return supported(locales, options);
  }

  segment(input: string): Segments {
    return new Segments(input, this.#granularity);
  }

  resolvedOptions(): Intl.ResolvedSegmenterOptions {
    const options = new Resolved(this.#resolved);
    return { locale: options.text("locale"), granularity: options.one("granularity") };
  }
}

/** `toLocaleString` of a number. */
export function numberText(
  value: number | bigint,
  locales: Intl.LocalesArgument,
  options: object | undefined,
): string {
  const resolved = intlResolve(NUMBER, tagsOf(locales), given(options, NUMBER_OPTIONS));
  return typeof value === "number"
    ? intlNumber(resolved, value)
    : intlAsk(NUMBER, resolved, `f${digitsOf(value)}`);
}

/** The same of the number that `digits` is, with every digit: what `String` gives for a `decimal`. */
export function digitsText(
  digits: string,
  locales: Intl.LocalesArgument,
  options: object | undefined,
): string {
  const resolved = intlResolve(NUMBER, tagsOf(locales), given(options, NUMBER_OPTIONS));
  return intlAsk(NUMBER, resolved, `f${digits}`);
}

/** The text of an instant that is not `NaN`. `kind` says the fields that it has when no option asks for one. */
export function instantText(
  kind: number,
  time: number,
  locales: Intl.LocalesArgument,
  options: object | undefined,
): string {
  return intlDate(kind, intlResolve(kind, tagsOf(locales), given(options, DATE_OPTIONS)), time);
}

/** `localeCompare`. */
export function comparedTexts(
  a: string,
  b: string,
  locales: Intl.LocalesArgument,
  options: object | undefined,
): number {
  return intlCompare(
    intlResolve(COLLATOR, tagsOf(locales), given(options, COLLATOR_OPTIONS)),
    a,
    b,
  );
}

export function getCanonicalLocales(locales?: string | readonly string[]): string[] {
  return ended(intlValues(CANONICAL, tagsOf(locales), ""), " ");
}

export function supportedValuesOf(
  key: "calendar" | "collation" | "currency" | "numberingSystem" | "timeZone" | "unit",
): string[] {
  return ended(intlValues(VALUES, clean(key), ""), " ");
}
