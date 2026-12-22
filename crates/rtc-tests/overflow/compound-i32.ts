// @throws: ERR_INT_OVERFLOW
function overflow(a: i32): i32 {
  a *= 65536;
  return a;
}
export function run(): string {
  return `${overflow(65537)}`;
}
