// @throws: ERR_INT_OVERFLOW
function overflow(a: u8, b: u8): u8 {
  return a + b;
}
export function run(): string {
  return `${overflow(250, 10)}`;
}
