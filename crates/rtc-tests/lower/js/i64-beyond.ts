// The product of two `i32` reaches 2^62, and nobody knows how large an `i64` that comes from outside is.
function isOver(width: i32, height: i32): boolean {
  const wide: i64 = width;
  return wide * height > 100;
}
function next(id: i64): i64 {
  return id + 1;
}
export function run(): string {
  return `${isOver(2147483647, 2147483647)} ${next(9007199254740992)}`;
}
