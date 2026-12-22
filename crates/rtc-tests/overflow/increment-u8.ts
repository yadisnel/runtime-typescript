// @throws: ERR_INT_OVERFLOW
function overflow(a: u8): u8 {
  a++;
  return a;
}
export function run(): string {
  return `${overflow(255)}`;
}
