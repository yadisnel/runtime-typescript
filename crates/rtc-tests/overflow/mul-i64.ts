// @throws: ERR_INT_OVERFLOW
function overflow(a: i64, b: i64): i64 {
  return a * b;
}
export function run(): string {
  return `${overflow(4611686018427387904, 2)}`;
}
