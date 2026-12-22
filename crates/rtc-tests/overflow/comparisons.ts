// Two numbers of any types are compared by their exact values.
function order(a: i64, b: number): string {
  return `${a < b}${a <= b}${a > b}${a >= b}${a === b}${a !== b}`;
}
function flipped(a: number, b: u64): string {
  return `${a < b}${a <= b}${a > b}${a >= b}${a === b}${a !== b}`;
}
function signs(a: i64, b: u64): string {
  return `${a < b}${a <= b}${a > b}${a >= b}${a === b}${b < a}`;
}
function beside(a: bigint, b: u64, c: i32): string {
  return `${a < b}${b <= a}${a > c}${c >= a}`;
}
export function run(): string {
  const edge: i64 = 9007199254740993;
  const near: number = 9007199254740992;
  const most: i64 = 9223372036854775807;
  const longest: u64 = 18446744073709551615;
  const minus: i64 = -1;
  const word: u32 = 4294967295;
  const int: i32 = -1;
  return [
    order(edge, near),
    order(most, 9223372036854775808),
    order(most, NaN),
    order(minus, -1.5),
    order(minus, -0.5),
    order(0, -0),
    flipped(-1, 0),
    flipped(-0.5, 0),
    flipped(18446744073709551616, longest),
    signs(minus, longest),
    signs(most, 9223372036854775807),
    beside(9007199254740993n, 9007199254740994, 5),
    `${word > int}${word === int}${int < 0.5}${word === 4294967295}`,
  ].join("\n");
}
