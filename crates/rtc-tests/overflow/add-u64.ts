// @throws: ERR_INT_OVERFLOW
function overflow(a: u64, b: u64): u64 {
  return a + b;
}
export function run(): string {
  return `${overflow(18446744073709551615, 2)}`;
}
