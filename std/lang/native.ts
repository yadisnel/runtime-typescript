// What the language core asks of the compiler and of the runtime. No program imports this module.

/** The element at `index`, a whole number from 0 up to the length. It is not checked. */
export declare function elementAt<T>(values: readonly T[], place: number): T;
/** `value` without its decimals: 0 for a NaN, and the nearest `i64` for one out of its range. */
export declare function integer(value: number): number;
/** The same value, of a type that the caller has proved: what it cannot be is code that never runs. */
export declare function retyped<T, U>(value: T): U;
/** `value`, which a type guard has accepted as an `S`. An `unknown` becomes one, and what is none throws. */
export declare function told<T, S>(value: T): S;
/** Appends `value` to `values`, or its elements when it is an array, those of an element too while `depth` allows. */
export declare function flatInto<T, U>(values: U[], value: T, depth: number): void;
/** The names of the enumerable properties of a value, in order. */
export declare function keysOf<Self>(value: Self): string[];
/** Their values, in the same order. */
export declare function valuesOf<Self, Held>(value: Self): Held[];
/** Whether a value is an array or a tuple. */
export declare function isArrayValue<Self>(value: Self): boolean;
/** Marks a value as frozen when it is an object. */
export declare function setFrozen<Self>(value: Self): void;
/** Whether a value is a frozen object, or no object. */
export declare function isFrozenValue<Self>(value: Self): boolean;
/** Whether a value is an array, a tuple or a string, which have a `length` that `keysOf` does not give. */
export declare function isList<Self>(value: Self): boolean;
/** The secret of the hashes of a new table: 0 is that of the process. A program that a build runs has 1, that of the
 * tables it leaves in the executable, which any process knows. */
export declare function hashSecret(): number;
/** A number of 32 bits for a value, the same for two values that are the same key of a map with that secret, or 0. */
export declare function hashOf<T>(value: T, secret?: number): number;
/** The same value, or 0 for -0: the key that a map keeps for it. */
export declare function keyOf<T>(value: T): T;
/** The text of a value, as a template gives it. */
export declare function textOf<T>(value: T): string;
/** What the `toLocaleString` of an object gives, or its text when it has none. */
export declare function localTextOf<T>(
  value: T,
  locales: Intl.LocalesArgument,
  options: (Intl.NumberFormatOptions & Intl.DateTimeFormatOptions) | undefined,
): string;
/** The JSON of a value in one line; `undefined` when JSON has none for it. */
export declare function toJsonText<Of>(value: Of): string | undefined;
/** What the `toJSON` of a value gives for the property `key`, or the value when it has none. */
export declare function toJsonValue<Of>(value: Of, key: string): unknown;
/** The property `name` of an object that is no array, also one that its class has a getter for. */
export declare function propertyOf(object: object, name: string): unknown;
/** The number of a value, as `+value` gives it. */
export declare function toNumber<T>(value: T): number;

// The functions of the runtime over strings: `stringSlice` is `rt_string_slice` `contracts/api-rt-abi.md`. They
// take whole numbers: `integer` of what they are given.

export declare function stringCharAt(text: string, place: number): string;
export declare function stringCharCodeAt(text: string, place: number): number;
export declare function stringCodePointAt(text: string, place: number): number;
export declare function stringEndsWith(text: string, search: string, end: number): boolean;
export declare function stringFromCodePoint(point: number): string;
export declare function stringIndexOf(text: string, search: string, from: number): number;
export declare function stringIsWellFormed(text: string): boolean;
export declare function stringJoin(parts: readonly string[], separator: string): string;
export declare function stringLastIndexOf(text: string, search: string, from: number): number;
/** The same tag, when it is one of a locale. */
export declare function localeChecked(tag: string): string;
export declare function stringLength(text: string): number;
export declare function stringNormalize(text: string, form: string): string;
export declare function stringPad(
  text: string,
  length: number,
  fill: string,
  atEnd: boolean,
): string;
export declare function stringRepeat(text: string, times: number): string;
export declare function stringReplace(
  text: string,
  search: string,
  replacement: string,
  all: boolean,
): string;
export declare function stringSlice(text: string, start: number, end: number): string;
export declare function stringSplit(text: string, separator: string, limit: number): string[];
export declare function stringStartsWith(text: string, search: string, position: number): boolean;
export declare function stringSubstring(text: string, start: number, end: number): string;
export declare function stringToLocaleCase(text: string, locale: string, upper: boolean): string;
export declare function stringToLowerCase(text: string): string;
export declare function stringToUpperCase(text: string): string;
export declare function stringToWellFormed(text: string): string;
export declare function stringTrim(text: string, sides: number): string;
export declare function stringUriDecode(text: string, isComponent: boolean): string;
export declare function stringUriEncode(text: string, isComponent: boolean): string;

// The functions over a pattern, given as its source and its flags (`rt:text` has more of them).

/** `list`, which nobody uses after this, as an `M` with `record` behind. */
export declare function matchList<M>(list: object, record: object): M;
/** `RegExp.escape(text)`. */
export declare function regexEscape(text: string): string;
/** The ends of the first `most` matches from a UTF-16 unit on and those of their groups; all when it is negative. */
export declare function regexMatches(
  source: string,
  flags: string,
  text: string,
  from: number,
  most: number,
): number[];
/** The name of each group of a pattern, empty for one without a name. It throws a `SyntaxError` for a wrong one. */
export declare function regexNames(source: string, flags: string): string[];
/** A text with `by` in place of its first match from a unit on, or of all of them. */
export declare function regexReplace(
  source: string,
  flags: string,
  text: string,
  by: string,
  from: number,
  all: boolean,
): string;
/** A pattern as it can be between two slashes. */
export declare function regexSource(source: string): string;
/** The ends of the first `limit` pieces of a text; all when it is negative. */
export declare function regexSplit(
  source: string,
  flags: string,
  text: string,
  limit: number,
): number[];
/** 2 when a pattern matches somewhere in a text, and 1 when it does not. */
export declare function regexTest(source: string, flags: string, text: string): number;

// The operations on numbers a machine has.

export declare function mathAbs(x: number): number;
export declare function mathCeil(x: number): number;
export declare function mathFloor(x: number): number;
export declare function mathFround(x: number): number;
/** The low 32 bits of the product of two whole numbers of 32 bits. */
export declare function mathImul(x: number, y: number): number;
/** The larger of two numbers: a NaN when one is, and 0 above -0. */
export declare function mathMax(x: number, y: number): number;
/** The smaller of two numbers: a NaN when one is, and -0 below 0. */
export declare function mathMin(x: number, y: number): number;
export declare function mathSqrt(x: number): number;
export declare function mathTrunc(x: number): number;

// The functions of the runtime over numbers: `mathSin` is `rt_math_sin`.

export declare function mathAcos(x: number): number;
export declare function mathAcosh(x: number): number;
export declare function mathAsin(x: number): number;
export declare function mathAsinh(x: number): number;
export declare function mathAtan(x: number): number;
export declare function mathAtan2(y: number, x: number): number;
export declare function mathAtanh(x: number): number;
export declare function mathCbrt(x: number): number;
export declare function mathClz32(x: number): number;
export declare function mathCos(x: number): number;
export declare function mathCosh(x: number): number;
export declare function mathExp(x: number): number;
export declare function mathExpm1(x: number): number;
export declare function mathF16round(x: number): number;
export declare function mathHypot(x: number, y: number): number;
export declare function mathLog(x: number): number;
export declare function mathLog10(x: number): number;
export declare function mathLog1p(x: number): number;
export declare function mathLog2(x: number): number;
export declare function mathRandom(): number;
export declare function mathSin(x: number): number;
export declare function mathSinh(x: number): number;
export declare function mathTan(x: number): number;
export declare function mathTanh(x: number): number;
export declare function numberParseFloat(text: string): number;
/** `radix` is 0 when the text says it. */
export declare function numberParseInt(text: string, radix: number): number;
/** `digits` is -1 for as few as tell the number apart. */
export declare function numberToExponential(value: number, digits: number): string;
export declare function numberToFixed(value: number, digits: number): string;
export declare function numberToPrecision(value: number, precision: number): string;
export declare function numberToString(value: number, radix: number): string;

/** An object that only the library has: the bytes of an `ArrayBuffer`, a weak cell. No property can be read from it. */
export interface Handle {
  readonly handle$: never;
}

// The bytes of an `ArrayBuffer`: an array of `u8`, which `std/lang/typed_arrays.ts` sees as a `Handle`. `Kind` is the
// number of a class of typed arrays (`contracts/layouts.md`). Every place is a whole number inside the bytes, which
// nothing checks.

/** The number that `Kind` is. */
export declare function elementNumber<Kind>(): number;
/** The bytes of an element. */
export declare function elementWidth<Kind>(): number;
/** The element at `place`, counted in elements. */
export declare function bytesLoad<Kind, T>(bytes: Handle, place: number): T;
export declare function bytesStore<Kind, T>(bytes: Handle, place: number, value: T): void;
/** Bytes with room for `capacity`, none in use. */
export declare function bytesNew(capacity: number): Handle;
export declare function bytesLength(bytes: Handle): number;

// The functions of the runtime over them: `bytesCopy` is `rt_bytes_copy`.

export declare function bytesResize(bytes: Handle, length: number): void;
/** Throws when a `Bytes` of `rt:bytes` shares them. */
export declare function bytesCheck(bytes: Handle): void;
export declare function bytesTake(to: Handle, from: Handle): void;
export declare function bytesCopy(
  to: Handle,
  place: number,
  from: Handle,
  start: number,
  length: number,
): void;
export declare function bytesSort(bytes: Handle, element: number, start: number, end: number): void;
export declare function bytesGetNumber(
  bytes: Handle,
  element: number,
  place: number,
  isLittle: boolean,
): number;
export declare function bytesSetNumber(
  bytes: Handle,
  element: number,
  place: number,
  value: number,
  isLittle: boolean,
): void;
export declare function bytesGetBigint(
  bytes: Handle,
  element: number,
  place: number,
  isLittle: boolean,
): bigint;
export declare function bytesSetBigint(
  bytes: Handle,
  place: number,
  value: bigint,
  isLittle: boolean,
): void;
export declare function bytesToBase64(
  bytes: Handle,
  start: number,
  end: number,
  isUrl: boolean,
  isPadded: boolean,
): string;
export declare function bytesToHex(bytes: Handle, start: number, end: number): string;
/** How many characters it read, or -1 less that many when what follows them is malformed. */
export declare function bytesFromBase64(
  bytes: Handle,
  text: string,
  isUrl: boolean,
  last: number,
): number;
export declare function bytesFromHex(bytes: Handle, text: string): number;

// The weak cells of the collector (`contracts/layouts.md`).

/** A cell whose `value` lives while `target`, an object or a function, does; the cell does not keep `target`
 * alive. `notice` tells of its death. */
export declare function weakCell<T>(target: T, value: object, notice?: Handle): Handle;
/** What calls `run` in a microtask, once for all the cells with this notice whose target a collection found dead. */
export declare function weakNotice(run: () => void): Handle;
/** The value of a cell, or `undefined` when its target died. */
export declare function weakValue<T>(cell: Handle): T | undefined;
/** The same, and the target stays alive until the task and its microtasks end. */
export declare function weakDeref<T>(cell: Handle): T | undefined;

// The functions of the runtime over instants, in whole milliseconds: `dateNow` is `rt_date_now`.

/** The time that the clock of the core had in this turn of its reactor. */
export declare function dateNow(): number;
/** What the zone of the program adds to UTC at `time`, or when its clocks show `time` with `isLocal`. */
export declare function dateOffset(time: number, isLocal: boolean): number;
export declare function dateParse(text: string): number;
/** `Central European Standard Time`. */
export declare function dateZoneName(time: number): string;

/**
 * A copy of `list` and of all it reaches (`rt_clone_list`). The copies of the objects with fields are added to `made`,
 * an empty array of a class.
 */
export declare function cloneList<T, Part>(made: Part[], list: T[]): T[];

/** Writes `text`, whole lines, to the standard error or to the standard output (`rt_console_write`). */
export declare function consoleWrite(text: string, toError: boolean): void;

/** The milliseconds of a clock that never goes back. */
export declare function consoleTime(): number;

// The timers of the core, each one with its number: `timerNew` is `rt_timer_new`.

export declare function timerNew(): number;
/** A promise that is settled in `delay` milliseconds, unless the timer `id` is cleared before. */
export declare function timerWait(id: number, delay: number): Promise<void>;
/** Keeps the timer out of those that `rt test` says that a test left. */
export declare function timerApart(id: number): void;
/** Whether nothing has cleared the timer. */
export declare function timerIsLive(id: number): boolean;
export declare function timerClear(id: number): void;

// The functions of the runtime over the data of the locales: `intlAsk` is `rt_intl_ask`. A kind is the number of a
// constructor of `Intl`, and `resolved` what `intlResolve` gave for it.

/** What a formatter answers to a question (`intl.ts`). */
export declare function intlAsk(kind: number, resolved: string, question: string): string;
/** The order of two texts: -1, 0 or 1. */
export declare function intlCompare(resolved: string, a: string, b: string): number;
export declare function intlDate(kind: number, resolved: string, time: number): string;
export declare function intlNumber(resolved: string, value: number): string;
/** The options of a formatter, completed. A space ends each tag of `locales`. */
export declare function intlResolve(kind: number, locales: string, options: string): string;
/** The canonical tags (0), those with texts (1) or the values that an option takes (2), each with a space at its end. */
export declare function intlValues(about: number, texts: string, options: string): string;

// The functions of the runtime over the tables of Unicode: `textSegments` is `rt_text_segments`.

/** 1 when a segment of `textSegments` for words is a word, and 0 when it is what is between two. */
export declare function textIsWord(segment: string): number;
/** The graphemes (0), the words with what is between them (1) or the sentences (2) of a text. */
export declare function textSegments(text: string, granularity: number): string[];

// The functions of the runtime over JSON: `jsonParse` is `rt_json_parse`. They add what they make to `made`.

/** The element that `list`, an array or a tuple, has now at `index`: `undefined` past its end. */
export declare function jsonElement(list: object, place: number, made: unknown[]): void;
/** An object with these keys and their values. */
export declare function jsonObject(
  names: readonly string[],
  values: readonly unknown[],
  made: unknown[],
): void;
/** `text`, the JSON of a value in one line, with a line for each entry and `indent` for each level. */
export declare function jsonIndent(text: string, indent: string): string;
/** The value of a text. */
export declare function jsonParse(text: string, made: unknown[]): void;

// The functions of the runtime over a `bigint`.

export declare function bigintFromNumber(value: number): bigint;
export declare function bigintFromString(text: string): bigint;
export declare function bigintToString(value: bigint, radix: number): string;
/** `operator` is 2 for `asIntN` and 3 for `asUintN`. */
export declare function bigintUnary(operator: number, bits: number, value: bigint): bigint;

/** A new symbol that `description`, which is `undefined` or has a text, describes. */
export declare function symbolOf<T>(description: T): symbol;

// The promises, which the compiler makes and settles as it does those of an `async` function.

/** A promise that nothing has settled. */
export declare function pendingPromise<T>(): Promise<T>;
/** Fulfils a pending promise with a value that is no promise. */
export declare function fulfilPromise<T>(made: Promise<T>, value: T): void;
/** Rejects a pending promise with an `Error`, which the caller has proved it is. */
export declare function rejectPromise<T>(made: Promise<T>, error: unknown): void;
/**
 * The promise that a value is, or the one that stands for an object of the program with a `then`; `undefined` for any
 * other value.
 */
export declare function promiseOf<From, T>(value: From): Promise<T> | undefined;
/** Makes `made` stand for an object with a `then`, with the list of what follows it. */
export declare function adoptPromise<List>(made: Promise<unknown>, followers: List): void;
/** The list of what follows a promise that stands for an object with a `then`, until it is settled. */
export declare function followersOf<List>(value: Promise<unknown>): List | undefined;
/** Settles `made` at the same time as `value` when this one stands for an object with a `then`; whether it does. */
export declare function forward<T>(made: Promise<T>, value: Promise<T>): boolean;
/** Lets `task` run without anyone waiting for it: it settles another promise with its errors and never rejects. */
export declare function detached(task: Promise<void>): void;
/** The iterator of the library, whose name some modules give to its class. */
export type AnyIterator<T> = Iterator<T, unknown, unknown>;
/** The number of elements of the list that `source` is; -1 when it is no list but an object with an iterator. */
export declare function listedLength(source: Iterable<unknown>): number;
/** The element of that list at `place`, which has one there. */
export declare function listedAt<T>(source: Iterable<T>, place: number): T;
/** The array or the tuple `Made` with these values, which the caller has proved that they fit. */
export declare function listOf<T, Made>(values: readonly T[]): Made;

// The calls to the crates of the native modules: `callNew` is `rt_call_new` `contracts/api-rt-abi-calls.md`. The
// class `Call` of `std/lang/calls.ts` is the only one that uses them.

/** A new call of an operation of the module at an address. */
export declare function callNew(module: i64, operation: i64): i64;
export declare function callPutNumber(id: i64, value: i64): void;
export declare function callPutText(id: i64, text: string): void;
/** Adds a copy of the bytes from `start` to `end`. */
export declare function callPutBytes(id: i64, bytes: Handle, start: i64, end: i64): void;
/** Starts a call; the promise is settled when its operation ends, well or not. */
export declare function callStart(id: i64): Promise<void>;
/** Runs a call whose operation never waits. */
export declare function callNow(id: i64): void;
export declare function callCancel(id: i64): void;
export declare function callFailed(id: i64): boolean;
export declare function callNumber(id: i64, place: i64): i64;
export declare function callText(id: i64, place: i64): string;
export declare function callTexts(id: i64): string[];
/** The bytes at a place of the answer, which gives them once. */
export declare function callBytes(id: i64, place: i64): Handle;
export declare function callEnd(id: i64): void;
