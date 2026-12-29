// @environment
// What takes any value and asks whether it is a number says yes for a native one, alone or in a union.
type Any = number | i32 | i64;

const five: i64 = 5;
const small: i32 = -7;
/** The first integer that no `number` is. */
const long: i64 = 9007199254740993;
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
  return `${alone.join(" ")}\n${all.map(facts).join(" ")}\n${texts.join(" ")}\n${[five, 1234567].toLocaleString()}`;
}
