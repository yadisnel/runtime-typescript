// @environment
// What takes any value and asks whether it is a number says yes for a native one, alone or in a union.
type Any = number | i32 | i64;

const five: i64 = 5;
const small: i32 = -7;
/** The first integer that no `number` is. */
const long: i64 = 9007199254740993;
const longs: i64[] = [long, -9007199254740993];
const all: Any[] = [five, small, long, 1.5, -0, 1 / 0];

function facts(value: Any): string {
  const is = [
    Number.isInteger(value),
    Number.isSafeInteger(value),
    Number.isFinite(value),
    Number.isNaN(value),
    Object.is(value, -0),
    Object.is(value, value),
  ];
  return is.map((one) => one ? "y" : "n").join("");
}

/** A type parameter keeps the native type after the test. */
function doubled<T>(value: T): string {
  return typeof value === "number" ? String(value) + String(value) : "none";
}

/** Every digit of an integer of 64 bits, where a `number` has none for the last one. */
function digits(): string {
  const last: u64 = 18446744073709551615;
  const maybe = longs.find((one) => one < 0);
  return [
    last.toLocaleString("en"),
    long.toString(16),
    last.toString(2).length,
    maybe?.toString(36),
    long.toString(),
    long.toFixed(2),
    long.toFixed(),
    long.toLocaleString("de"),
    longs.toLocaleString("en"),
    five.toLocaleString("en", { minimumFractionDigits: 1 }),
  ].join(" ");
}

function range(): string {
  try {
    return long.toFixed(101);
  } catch (error) {
    return error instanceof RangeError ? "RangeError" : "other";
  }
}

export function run(): string {
  const alone = [
    Number.isInteger(five),
    Number.isSafeInteger(long),
    Number.isFinite(small),
    Number.isNaN(long),
    Object.is(five, five),
  ];
  const texts = [
    doubled(five),
    doubled(small),
    doubled("a"),
    doubled<Any>(long),
    doubled<Any>(1.5),
  ];
  const lists = [five, 1234567].toLocaleString();
  return [
    alone.join(" "),
    all.map(facts).join(" "),
    texts.join(" "),
    lists,
    digits(),
    range(),
  ].join("\n");
}
