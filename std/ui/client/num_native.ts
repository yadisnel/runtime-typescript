// What `std/num/decimal.ts` and `std/num/bigint.ts` ask of the compiler, for the browser: `crates/rtc-client` gives them
// this file in place of `std/num/native.ts`. The arithmetic is that of `crates/rt-abi/src/decimal_math.rs`.

/** The digits of a `decimal` as an integer with its sign, and how many of them are after the point. */
export interface Digits {
  readonly value: bigint;
  readonly scale: number;
}

const MAX_DIGITS = 28;
/** The first integer with too many digits. */
const END = 10n ** 28n;
const I64_BITS = 64;
const TEXT = /^([+-]?)(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$/;

// The modes, by their places in `RoundingMode`.
const HALF_EVEN = 0;
const HALF_UP = 1;
const HALF_DOWN = 2;
const UP = 3;
const DOWN = 4;
const CEIL = 5;
const FLOOR = 6;

function failed(error: Error, code: string): Error {
  error.code = code;
  return error;
}

function outOfDigits(): Error {
  const message = "A decimal has up to 28 digits, and from 0 to 28 of them after the point";
  return failed(new RangeError(message), "ERR_DECIMAL_RANGE");
}

function divisionByZero(): Error {
  return failed(new RangeError("Division by zero"), "ERR_DIV_ZERO");
}

function magnitude(value: bigint): bigint {
  return value < 0n ? -value : value;
}

function power(digits: number): bigint {
  return 10n ** BigInt(digits);
}

function checkedScale(scale: number): number {
  if (scale < 0 || scale > MAX_DIGITS) {
    throw outOfDigits();
  }
  return scale;
}

function made(value: bigint, scale: number): Digits {
  if (magnitude(value) >= END) {
    throw outOfDigits();
  }
  return { value, scale };
}

/** `value` with fewer zeros at the end when it does not fit with all of them. */
function fitted(value: bigint, scale: number): Digits {
  let left = value;
  let digits = scale;
  while (magnitude(left) >= END || digits > MAX_DIGITS) {
    if (left % 10n !== 0n || digits === 0) {
      throw outOfDigits();
    }
    left /= 10n;
    digits -= 1;
  }
  return { value: left, scale: digits };
}

/** `whole`, a magnitude, rounded for the `rest` that a division by `unit` left; `isMore` when something is below it. */
function rounded(
  whole: bigint,
  [rest, unit, isMore]: readonly [bigint, bigint, boolean],
  isNegative: boolean,
  mode: number,
): bigint {
  if (rest === 0n && !isMore) {
    return whole;
  }
  const twice = rest * 2n;
  const isHalf = twice === unit && !isMore;
  const isAbove = twice > unit || twice === unit && isMore;
  switch (mode) {
    case HALF_EVEN:
      return isAbove || isHalf && whole % 2n === 1n ? whole + 1n : whole;
    case HALF_UP:
      return isAbove || isHalf ? whole + 1n : whole;
    case HALF_DOWN:
      return isAbove ? whole + 1n : whole;
    case UP:
      return whole + 1n;
    case CEIL:
      return isNegative ? whole : whole + 1n;
    case FLOOR:
      return isNegative ? whole + 1n : whole;
    case DOWN:
    default:
      return whole;
  }
}

function signed(isNegative: boolean, size: bigint): bigint {
  return isNegative ? -size : size;
}

/** The two values with the digits after the point of the one that has more. */
function aligned(a: Digits, b: Digits): readonly [bigint, bigint, number] {
  const scale = Math.max(a.scale, b.scale);
  return [a.value * power(scale - a.scale), b.value * power(scale - b.scale), scale];
}

export function decimalAdd(a: Digits, b: Digits): Digits {
  const [left, right, scale] = aligned(a, b);
  return fitted(left + right, scale);
}

export function decimalMultiply(a: Digits, b: Digits): Digits {
  return fitted(a.value * b.value, a.scale + b.scale);
}

function trimmed(value: Digits): Digits {
  let left = value.value;
  let scale = value.scale;
  while (scale > 0 && left % 10n === 0n) {
    left /= 10n;
    scale -= 1;
  }
  return { value: left, scale };
}

export function decimalDivide(a: Digits, b: Digits, scale: number, mode: number): Digits {
  const isFree = scale < 0;
  const end = isFree ? MAX_DIGITS : checkedScale(scale);
  const divisor = magnitude(b.value);
  if (divisor === 0n) {
    throw divisionByZero();
  }
  const isNegative = a.value < 0n !== b.value < 0n;
  let whole = magnitude(a.value) / divisor;
  let rest = magnitude(a.value) % divisor;
  // The quotient has `at` digits after the point, and takes more while it has room for them.
  let at = a.scale - b.scale;
  while (at < end && whole < END / 10n) {
    rest *= 10n;
    whole = whole * 10n + rest / divisor;
    rest %= divisor;
    at += 1;
  }
  if (at < 0 || !isFree && at < end) {
    throw outOfDigits();
  }
  const unit = power(Math.max(at - end, 0));
  const size = at > end
    ? rounded(whole / unit, [whole % unit, unit, rest !== 0n], isNegative, mode)
    : rounded(whole, [rest, divisor, false], isNegative, mode);
  const result = fitted(signed(isNegative, size), Math.min(at, end));
  if (isFree) {
    return trimmed(result);
  }
  if (result.scale !== scale) {
    throw outOfDigits();
  }
  return result;
}

export function decimalRemainder(a: Digits, b: Digits): Digits {
  if (b.value === 0n) {
    throw divisionByZero();
  }
  const [left, right, scale] = aligned(a, b);
  return made(left % right, scale);
}

export function decimalNegate(a: Digits): Digits {
  return { value: -a.value, scale: a.scale };
}

export function decimalCompare(a: Digits, b: Digits): number {
  const [left, right] = aligned(a, b);
  if (left === right) {
    return 0;
  }
  return left < right ? -1 : 1;
}

export function decimalRound(a: Digits, scale: number, mode: number): Digits {
  const digits = a.scale - checkedScale(scale);
  if (digits < 0) {
    return a;
  }
  const unit = power(digits);
  const size = magnitude(a.value);
  const isNegative = a.value < 0n;
  const kept = rounded(size / unit, [size % unit, unit, false], isNegative, mode);
  return made(signed(isNegative, kept), scale);
}

export function decimalWithScale(a: Digits, scale: number): Digits {
  const missing = checkedScale(scale) - a.scale;
  if (missing >= 0) {
    return made(a.value * power(missing), scale);
  }
  const unit = power(-missing);
  if (a.value % unit !== 0n) {
    throw outOfDigits();
  }
  return { value: a.value / unit, scale };
}

export function decimalScale(a: Digits): number {
  return a.scale;
}

export function decimalParse(text: string): Digits {
  const parts = TEXT.exec(text);
  const [, sign = "", whole = "", fraction = "", exponent = "0"] = parts ?? [];
  const digits = whole + fraction;
  if (parts === null || digits === "") {
    throw failed(new SyntaxError("The text is not a number of decimal"), "ERR_NUM_PARSE");
  }
  const given = fraction.length - Number(exponent);
  const sure = digits.replace(/0+$/, "");
  const first = sure.replace(/^0+/, "");
  if (first === "") {
    return { value: 0n, scale: Math.min(Math.max(given, 0), MAX_DIGITS) };
  }
  // As many of the zeros at the end as the text has and fit; those below the point are part of the scale.
  const zeros = digits.length - sure.length;
  const room = Math.min(MAX_DIGITS - first.length, MAX_DIGITS - (given - zeros));
  const kept = Math.max(Math.min(zeros, room), 0, zeros - given);
  const scale = given - zeros + kept;
  if (first.length + kept > MAX_DIGITS || scale > MAX_DIGITS) {
    throw outOfDigits();
  }
  return { value: signed(sign === "-", BigInt(first) * power(kept)), scale };
}

export function decimalFromLong(value: number | bigint): Digits {
  return { value: BigInt(value), scale: 0 };
}

export function decimalFromNumber(value: number, scale: number, mode: number): Digits {
  if (!Number.isFinite(value)) {
    throw failed(new RangeError("The number has no value of decimal"), "ERR_NOT_FINITE");
  }
  // Every finite number is an integer after some doublings, which are exact.
  let whole = Math.abs(value);
  let halvings = 0;
  while (!Number.isInteger(whole)) {
    whole *= 2;
    halvings += 1;
  }
  const units = BigInt(whole) * power(checkedScale(scale));
  const unit = 1n << BigInt(halvings);
  const kept = rounded(units / unit, [units % unit, unit, false], value < 0, mode);
  return made(signed(value < 0, kept), scale);
}

export function decimalToLong(a: Digits, mode: number): bigint {
  const whole = decimalRound(a, 0, mode).value;
  if (BigInt.asIntN(I64_BITS, whole) !== whole) {
    throw failed(new RangeError("The decimal is out of the range of i64"), "ERR_INT_RANGE");
  }
  return whole;
}

export function decimalToString(a: Digits): string {
  const digits = magnitude(a.value).toString().padStart(a.scale + 1, "0");
  const sign = a.value < 0n ? "-" : "";
  if (a.scale === 0) {
    return `${sign}${digits}`;
  }
  const point = digits.length - a.scale;
  return `${sign}${digits.slice(0, point)}.${digits.slice(point)}`;
}

export function decimalToNumber(a: Digits): number {
  return Number(decimalToString(a));
}

/** The number, an integer, as an `i64`: the only type for which those two modules ask for it. */
export function wrapped(value: number | bigint): bigint {
  return BigInt.asIntN(I64_BITS, BigInt(value));
}

/** What `std/lang/intl.ts` gives with this name: the number that `digits` is, with every digit. */
export function digitsText(
  digits: string,
  locale: string,
  options?: Intl.NumberFormatOptions,
): string {
  return new Intl.NumberFormat(locale, options).format(digits as `${number}`);
}
