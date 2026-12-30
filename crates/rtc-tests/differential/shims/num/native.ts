// The stand-in of the runtime for the `decimal` of `rt:num` (020 FR-003). The operations on integers have none: the type
// of their numbers is gone from the program that runs here.

/** `coefficient × 10^−scale`. */
interface Digits {
  readonly coefficient: bigint;
  readonly scale: number;
}

const MAX_SCALE = 28;
const END = 10n ** 28n;
const NUMBER = /^([+-]?)(?=\.?\d)(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$/;
const [HALF_EVEN, HALF_UP, HALF_DOWN, UP, DOWN, CEIL] = [0, 1, 2, 3, 4, 5];

function failure(error: RangeError | SyntaxError, code: string): Error {
  return Object.assign(error, { code });
}

function outOfRange(): Error {
  return failure(new RangeError("The decimal has more than 28 digits"), "ERR_DECIMAL_RANGE");
}

function power(digits: number): bigint {
  return 10n ** BigInt(digits);
}

function sizeOf(value: bigint): bigint {
  return value < 0n ? -value : value;
}

/** The value with fewer zeros at the end when it does not fit with all of them. */
function fitted(coefficient: bigint, scale: number): Digits {
  let [left, places] = [coefficient, scale];
  while (sizeOf(left) >= END || places > MAX_SCALE) {
    if (left % 10n !== 0n || places === 0) {
      throw outOfRange();
    }
    [left, places] = [left / 10n, places - 1];
  }
  return { coefficient: left, scale: places };
}

function made(coefficient: bigint, scale: number): Digits {
  if (sizeOf(coefficient) >= END) {
    throw outOfRange();
  }
  return { coefficient, scale };
}

function checkScale(scale: number): void {
  if (scale < 0 || scale > MAX_SCALE) {
    throw outOfRange();
  }
}

/** `top / bottom`, which is above 0, rounded to an integer. */
function rounded(top: bigint, bottom: bigint, mode: number): bigint {
  const isNegative = top < 0n;
  const kept = sizeOf(top) / bottom;
  const rest = sizeOf(top) % bottom;
  const isHalf = rest * 2n === bottom;
  const isAbove = rest * 2n > bottom;
  let grows = false;
  switch (mode) {
    case HALF_EVEN:
      grows = isAbove || (isHalf && kept % 2n === 1n);
      break;
    case HALF_UP:
      grows = isAbove || isHalf;
      break;
    case HALF_DOWN:
      grows = isAbove;
      break;
    case UP:
      grows = rest > 0n;
      break;
    case DOWN:
      break;
    default:
      grows = rest > 0n && (mode === CEIL) !== isNegative;
  }
  const size = grows ? kept + 1n : kept;
  return isNegative ? -size : size;
}

/** The coefficients of two values with the scale of the one that has more. */
function together(a: Digits, b: Digits): [bigint, bigint, number] {
  const scale = Math.max(a.scale, b.scale);
  return [a.coefficient * power(scale - a.scale), b.coefficient * power(scale - b.scale), scale];
}

export function wrapped(value: number): number {
  return Math.trunc(value);
}

export function decimalAdd(a: Digits, b: Digits): Digits {
  const [left, right, scale] = together(a, b);
  return fitted(left + right, scale);
}

export function decimalNegate(a: Digits): Digits {
  return { coefficient: -a.coefficient, scale: a.scale };
}

export function decimalMultiply(a: Digits, b: Digits): Digits {
  return fitted(a.coefficient * b.coefficient, a.scale + b.scale);
}

function checkDivisor(b: Digits): void {
  if (b.coefficient === 0n) {
    throw failure(new RangeError("Division by zero"), "ERR_DIV_ZERO");
  }
}

export function decimalDivide(a: Digits, b: Digits, scale: number, mode: number): Digits {
  checkDivisor(b);
  const [left, right] = together(a, b);
  const [top, bottom] = right < 0n ? [-left, -right] : [left, right];
  if (scale >= 0) {
    checkScale(scale);
    return made(rounded(top * power(scale), bottom, mode), scale);
  }
  const whole = sizeOf(top) / bottom;
  if (whole >= END) {
    throw outOfRange();
  }
  let places = MAX_SCALE - (whole === 0n ? 0 : whole.toString().length);
  if (whole === 0n) {
    // The digits start after some zeros.
    while (places < MAX_SCALE && sizeOf(top) * power(places + 1) / bottom < END) {
      places += 1;
    }
  }
  const { coefficient, scale: kept } = fitted(rounded(top * power(places), bottom, mode), places);
  return trimmed(coefficient, kept);
}

function trimmed(coefficient: bigint, scale: number): Digits {
  let [left, places] = [coefficient, scale];
  while (places > 0 && left % 10n === 0n) {
    [left, places] = [left / 10n, places - 1];
  }
  return { coefficient: left, scale: places };
}

export function decimalRemainder(a: Digits, b: Digits): Digits {
  checkDivisor(b);
  const [left, right, scale] = together(a, b);
  return made(left % right, scale);
}

export function decimalCompare(a: Digits, b: Digits): number {
  const [left, right] = together(a, b);
  return left < right ? -1 : left > right ? 1 : 0;
}

export function decimalRound(a: Digits, scale: number, mode: number): Digits {
  checkScale(scale);
  return a.scale <= scale ? a : made(rounded(a.coefficient, power(a.scale - scale), mode), scale);
}

export function decimalWithScale(a: Digits, scale: number): Digits {
  checkScale(scale);
  if (a.scale <= scale) {
    return made(a.coefficient * power(scale - a.scale), scale);
  }
  const unit = power(a.scale - scale);
  if (a.coefficient % unit !== 0n) {
    throw outOfRange();
  }
  return made(a.coefficient / unit, scale);
}

export function decimalScale(a: Digits): number {
  return a.scale;
}

export function decimalParse(text: string): Digits {
  const [found, sign, whole = "", fraction = "", exponent = "0"] = NUMBER.exec(text) ?? [];
  if (found === undefined) {
    throw failure(new SyntaxError("The text is not a number of decimal"), "ERR_NUM_PARSE");
  }
  const size = BigInt(whole + fraction);
  const scale = fraction.length - Number(exponent);
  if (size === 0n) {
    return { coefficient: 0n, scale: Math.min(Math.max(scale, 0), MAX_SCALE) };
  }
  const coefficient = sign === "-" ? -size : size;
  return scale < 0 ? made(coefficient * power(Math.min(-scale, 2 * MAX_SCALE)), 0) : fitted(coefficient, scale);
}

export function decimalFromLong(value: number): Digits {
  return { coefficient: BigInt(value), scale: 0 };
}

export function decimalFromNumber(value: number, scale: number, mode: number): Digits {
  if (!Number.isFinite(value)) {
    throw failure(new RangeError("The number has no value of decimal"), "ERR_NOT_FINITE");
  }
  checkScale(scale);
  let [top, bottom] = [value, 1n];
  while (!Number.isInteger(top)) {
    [top, bottom] = [top * 2, bottom * 2n];
  }
  return made(rounded(BigInt(top) * power(scale), bottom, mode), scale);
}

export function decimalToLong(a: Digits, mode: number): number {
  const { coefficient } = decimalRound(a, 0, mode);
  if (BigInt.asIntN(64, coefficient) !== coefficient) {
    throw failure(new RangeError("The decimal is out of the range of i64"), "ERR_INT_RANGE");
  }
  return Number(coefficient);
}

export function decimalToNumber(a: Digits): number {
  return Number(decimalToString(a));
}

export function decimalToString({ coefficient, scale }: Digits): string {
  const sign = coefficient < 0n ? "-" : "";
  const digits = sizeOf(coefficient).toString().padStart(scale + 1, "0");
  return scale === 0 ? sign + digits : `${sign}${digits.slice(0, -scale)}.${digits.slice(-scale)}`;
}
