// @throws: ERR_INT_OVERFLOW
function overflow(a: i32): i32 {
  return -a;
}
export function run(): string {
  return `${overflow(-2147483648)}`;
}
