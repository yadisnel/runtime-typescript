// @throws: ERR_INT_OVERFLOW
function overflow(a: i32, b: i32): i32 {
  return a + b;
}
export function run(): string {
  return `${overflow(2147483647, 1)}`;
}
