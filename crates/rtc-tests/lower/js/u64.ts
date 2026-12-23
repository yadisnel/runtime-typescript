// A `u32` times 1000 is a `number`; the bits of a `u64` need a `bigint`.
function isShort(seconds: u32): boolean {
  const wide: u64 = seconds;
  return wide * 1000 < 5000;
}
function mixed(a: u64, b: u64): u64 {
  return (a ^ b) * 3;
}
export function run(): string {
  return `${isShort(4)} ${isShort(5)} ${mixed(18446744073709551615, 18446744073709551614)}`;
}
