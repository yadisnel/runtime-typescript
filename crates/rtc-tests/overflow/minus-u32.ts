// @throws: ERR_INT_OVERFLOW
function overflow(a: u32): u32 {
  return -a;
}
export function run(): string {
  return `${overflow(1)}`;
}
