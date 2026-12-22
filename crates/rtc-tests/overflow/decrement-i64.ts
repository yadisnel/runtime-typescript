// @throws: ERR_INT_OVERFLOW
function overflow(a: i64): i64 {
  return --a;
}
export function run(): string {
  return `${overflow(-9223372036854775808)}`;
}
