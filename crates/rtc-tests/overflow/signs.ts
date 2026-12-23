// The integers with a sign and without in one union, and through a type parameter: each one keeps its value.
class Box<T> {
  value: T;
  constructor(value: T) {
    this.value = value;
  }
}
function either(value: u32 | i32 | string): string {
  return `${value}`;
}
function sign(value: u64 | i64): string {
  return value < 0 ? `below ${value}` : `above ${value}`;
}
function same(a: u32 | i32, b: i32 | u32): string {
  return `${a === b} ${a <= b} ${1 < a}`;
}
function next(value: u32 | undefined): string {
  return value === undefined ? "none" : `${value + 1}`;
}
export function run(): string {
  const word: u32 = 4294967295;
  const int: i32 = -1;
  const long: u64 = 9223372036854775808;
  const far: i64 = -4;
  return [
    `${either(word)} ${either(int)} ${either("text")} ${sign(long)} ${sign(far)}`,
    `${same(word, int)} ${same(int, word)} ${same(word, word)} ${same(int, int)}`,
    `${new Box(word).value} ${new Box(int).value} ${next(3000000000)} ${next(undefined)}`,
  ].join("\n");
}
