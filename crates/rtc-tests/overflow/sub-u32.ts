// @throws: ERR_INT_OVERFLOW
function overflow(a: u32, b: u32): u32 {
  return a - b;
}
export function run(): string {
  return `${overflow(0, 1)}`;
}
