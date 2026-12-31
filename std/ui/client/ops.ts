// What the JavaScript of an island calls where an operation of rt is not one of JavaScript. An integer of 64
// bits is a `bigint` there, so it is one here.

function failed(error: Error, code: string): Error {
  error.code = code;
  return error;
}

/** `value`, the result of an operation of integers, which throws when it is out of the range of its type. */
export function fits<T extends number | bigint>(value: T, least: T, most: T): T {
  if (value < least || value > most) {
    throw failed(new RangeError("The result does not fit in its integer type"), "ERR_INT_OVERFLOW");
  }
  // An integer has no -0.
  return value === 0 ? 0 as T : value;
}

/** `value` as an integer of 64 bits, when it is a number. */
export function long<T>(value: T): T | bigint {
  return typeof value === "number" ? BigInt(value) : value;
}

/** `value` as a `number`, when it is an integer of 64 bits that a test has left with values of that type. */
export function short<T>(value: T): T | number {
  return typeof value === "bigint" ? Number(value) : value;
}

/** The remainder of two integers. */
export function rest(value: number | bigint, by: number | bigint): number | bigint {
  if (by === 0 || by === 0n) {
    throw failed(new RangeError("Division by zero"), "ERR_DIV_ZERO");
  }
  if (typeof value === "bigint" && typeof by === "bigint") {
    return value % by;
  }
  const left = Number(value) % Number(by);
  return left === 0 ? 0 : left;
}

function sameNumber(long: bigint, other: number): boolean {
  return Number.isInteger(other) && BigInt(other) === long;
}

/** `===`, where a `bigint` and a `number` with one value are the same number. */
export function same(a: unknown, b: unknown): boolean {
  if (typeof a === "bigint" && typeof b === "number") {
    return sameNumber(a, b);
  }
  if (typeof a === "number" && typeof b === "bigint") {
    return sameNumber(b, a);
  }
  return a === b;
}

/** `value!` */
export function present<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) {
    throw failed(new TypeError("The value is null or undefined"), "ERR_NULL_ASSERTION");
  }
  return value;
}

/** `typeof value`, where `value` may be an integer of 64 bits: a `bigint` that none of them holds is one. */
export function kind(value: unknown): string {
  const isLong =
    typeof value === "bigint" &&
    (BigInt.asIntN(64, value) === value || BigInt.asUintN(64, value) === value);
  return isLong ? "number" : typeof value;
}
